use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixStream;
use std::process::Command;
use std::time::Duration;
use std::{env, error::Error, path::Path, thread};

type Result<T> = std::result::Result<T, Box<dyn Error>>;
const GHOSTTY: &str = "com.mitchellh.ghostty";

fn request(socket: &str, method: &str, params: Value) -> Result<Value> {
    let mut stream = UnixStream::connect(socket)?;
    let timeout = Some(Duration::from_secs(5));
    stream.set_read_timeout(timeout)?;
    stream.set_write_timeout(timeout)?;
    let payload = json!({"id":"agent-notifications", "method":method, "params":params});
    writeln!(stream, "{payload}")?;
    let mut line = String::new();
    BufReader::new(stream).read_line(&mut line)?;
    let mut reply: Value = serde_json::from_str(&line)?;
    if let Some(error) = reply.get("error") {
        return Err(format!("{method}: {}", error["code"]).into());
    }
    Ok(reply
        .get_mut("result")
        .ok_or("Missing Herdr result")?
        .take())
}

fn focus(socket: &str, pane: &str, terminal: &str) -> Result<()> {
    let params = json!({"pane_id":pane});
    // A previous session may have used the same pane number.
    if request(socket, "pane.get", params.clone())?["pane"]["terminal_id"] == terminal {
        request(socket, "pane.focus", params)?;
    }
    Ok(())
}

fn click_command(binary: &str, socket: &str, pane: &str, terminal: &str) -> String {
    // terminal-notifier passes -execute to /bin/sh, never include notification text.
    [binary, "focus", socket, pane, terminal]
        .map(|s| format!("'{}'", s.replace('\'', "'\\''")))
        .join(" ")
}

fn prompt(screen: &str) -> &str {
    const FALLBACK: &str = "Needs your input";
    let mut lines = screen
        .lines()
        .rev()
        .map(|s| s.trim_matches([' ', '│', '┃', '•', '╰', '╯', '─', '●']))
        .filter(|s| !s.is_empty())
        .skip_while(|s| {
            s.trim_start_matches(['❯', '›', ' '])
                .split_once(". ")
                .is_some_and(|(n, _)| n.parse::<u8>().is_ok())
        });
    let mut line = lines.next().unwrap_or_default();
    if line.starts_with("$ ") {
        line = lines.next().unwrap_or_default();
        if !line.starts_with("Reason: ") && line != "Would you like to run the following command?" {
            return FALLBACK;
        }
    }
    let line = line.strip_prefix("Reason: ").unwrap_or(line).trim();
    let lower = line.to_ascii_lowercase();
    if lower == "do you want to proceed?" {
        return if screen.contains("Bash command") {
            "Allow this shell command?"
        } else {
            "Approve this action?"
        };
    }
    let question = [
        "do you ",
        "would you ",
        "allow ",
        "should ",
        "which ",
        "what ",
        "how ",
        "can i ",
        "where ",
        "when ",
        "is it ",
        "may i ",
        "are you ",
    ]
    .iter()
    .any(|prefix| lower.starts_with(prefix));
    let sensitive = [
        "token",
        "password",
        "secret",
        "api key",
        "credential",
        "private key",
        "bearer ",
        "api_key",
    ]
    .iter()
    .any(|word| lower.contains(word));
    if !line.ends_with('?')
        || !question
        || sensitive
        || line.chars().count() > 135
        || line.split_whitespace().any(|word| word.len() > 32)
        || line.contains(['`', '$', '|', '=', '<', '>', '/', '\\', ';', '@'])
        || line.chars().any(|c| {
            c.is_control() || matches!(c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
        })
    {
        return FALLBACK;
    }
    line
}

fn field<'a>(record: &'a Value, key: &str) -> Option<&'a str> {
    record[key]
        .as_str()
        .map(str::trim)
        .filter(|s| !s.is_empty())
}

fn labels(context: &Value, agent: &Value) -> (String, String) {
    let workspace = field(context, "workspace_label").unwrap_or("Herdr");
    let repo = field(&context["worktree"], "repo_name").or_else(|| {
        Path::new(field(context, "workspace_cwd")?)
            .file_name()?
            .to_str()
    });
    let project = match repo {
        Some(repo) if repo != workspace => format!("{repo} · {workspace}"),
        _ => workspace.to_owned(),
    };
    let kind = match field(agent, "display_agent").or_else(|| field(agent, "agent")) {
        Some("claude") => "Claude",
        Some("codex") => "Codex",
        Some(other) => other,
        None => "Agent",
    };
    let mut parts = vec![kind];
    if let Some(name) = field(agent, "name")
        && name != kind
    {
        parts.push(name);
    }
    if let Some(tab) = field(context, "tab_label")
        && !tab.chars().all(|c| c.is_ascii_digit())
    {
        parts.push(tab);
    }
    if parts.len() == 1
        && let Some(id) = field(agent, "pane_id")
    {
        parts.push(id);
    }
    let clean = |s: &str| {
        s.trim_start_matches('-')
            .chars()
            .filter(|c| !c.is_control())
            .take(90)
            .collect()
    };
    (clean(&project), clean(&parts.join(" · ")))
}

fn ghostty_active() -> bool {
    Command::new("/usr/bin/osascript")
        .args(["-l", "JavaScript", "-e", "ObjC.import('AppKit'); $.NSWorkspace.sharedWorkspace.frontmostApplication.bundleIdentifier.js"])
        .output()
        .is_ok_and(|out| String::from_utf8_lossy(&out.stdout).trim() == GHOSTTY)
}

fn notify() -> Result<()> {
    let event: Value = serde_json::from_str(&env::var("HERDR_PLUGIN_EVENT_JSON")?)?;
    let data = &event["data"];
    let Some(status @ ("blocked" | "done")) = field(data, "agent_status") else {
        return Ok(());
    };
    let pane = field(data, "pane_id").ok_or("Missing pane ID")?;
    let socket = env::var("HERDR_SOCKET_PATH")?;
    let context: Value = serde_json::from_str(&env::var("HERDR_PLUGIN_CONTEXT_JSON")?)?;
    thread::sleep(Duration::from_secs(1));
    let agent = &request(&socket, "agent.get", json!({"target": pane}))?["agent"];
    if agent["agent_status"] != status
        || agent["pane_id"] != pane
        || agent["agent"] != data["agent"]
        || (agent["focused"] == true && ghostty_active())
    {
        return Ok(());
    }
    let terminal = field(agent, "terminal_id").ok_or("Missing terminal ID")?;
    let (title, subtitle) = labels(&context, agent);
    let message = if status == "blocked" {
        let read = request(
            &socket,
            "pane.read",
            json!({"pane_id":pane,"source":"visible","lines":18,"strip_ansi":true}),
        )
        .unwrap_or_default();
        let current = &request(&socket, "agent.get", json!({"target": pane}))?["agent"];
        if current["terminal_id"] != terminal
            || current["agent_status"] != status
            || current["state_change_seq"] != agent["state_change_seq"]
        {
            return Ok(());
        }
        prompt(read["read"]["text"].as_str().unwrap_or_default()).to_owned()
    } else {
        "Finished".to_owned()
    };
    let binary = env::current_exe()?;
    let click = click_command(
        binary.to_str().ok_or("Invalid plugin path")?,
        &socket,
        pane,
        terminal,
    );
    let result = Command::new("terminal-notifier")
        .args([
            "-title",
            &title,
            "-subtitle",
            &subtitle,
            "-message",
            &message,
        ])
        .args(["-group", &format!("herdr-{terminal}")])
        .args(["-activate", GHOSTTY, "-execute", &click])
        .status()?;
    if !result.success() {
        return Err(format!("terminal-notifier exited with {result}").into());
    }
    Ok(())
}

fn main() -> Result<()> {
    match env::args().skip(1).collect::<Vec<_>>().as_slice() {
        [] => notify(),
        [action, socket, pane, terminal] if action == "focus" => focus(socket, pane, terminal),
        _ => Err("Invalid arguments".into()),
    }
}

#[cfg(test)]
mod tests;

use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixStream;
use std::path::{Component, Path, PathBuf};
use std::time::Duration;
use std::{env, error::Error};

type Result<T> = std::result::Result<T, Box<dyn Error>>;
const DEFAULT_GROUP: &str = "Default";

struct Group {
    root: PathBuf,
    title: String,
}

#[derive(Deserialize)]
struct Snapshot {
    workspaces: Vec<Workspace>,
    panes: Vec<Pane>,
}

#[derive(Deserialize)]
struct Workspace {
    workspace_id: String,
    worktree: Option<Worktree>,
    #[serde(default)]
    tokens: HashMap<String, String>,
}

#[derive(Deserialize)]
struct Worktree {
    repo_key: String,
    repo_root: PathBuf,
    is_linked_worktree: bool,
}

#[derive(Deserialize)]
struct Pane {
    workspace_id: String,
    cwd: Option<PathBuf>,
}

// A configured directory or a restored pane may not exist yet.
fn resolve(path: &Path) -> PathBuf {
    for parent in path.ancestors() {
        if let Ok(mut root) = parent.canonicalize() {
            for part in path.strip_prefix(parent).unwrap().components() {
                if part == Component::ParentDir {
                    root.pop();
                } else {
                    root.push(part);
                }
            }
            return root;
        }
    }
    path.to_owned()
}

fn read_groups(input: &str) -> Result<Vec<Group>> {
    let config: toml::Table = toml::from_str(input)?;
    let entries = config
        .get("groups")
        .and_then(toml::Value::as_table)
        .filter(|t| !t.is_empty())
        .ok_or("Expected at least one [groups.Title] section")?;
    let mut groups: Vec<Group> = Vec::new();
    for (title, entry) in entries {
        if title.trim().is_empty()
            || title
                .chars()
                .any(|c| c.is_control() || matches!(c, '\u{2028}' | '\u{2029}'))
        {
            return Err("Each group needs a non-empty, single-line title".into());
        }
        let title = title.trim();
        if title == DEFAULT_GROUP {
            return Err("Default is reserved for unmatched spaces".into());
        }
        if groups.iter().any(|g| g.title == title) {
            return Err(format!("Duplicate group title {title}").into());
        }
        let directory = entry
            .get("directory")
            .and_then(toml::Value::as_str)
            .filter(|s| s.starts_with('/') || s.starts_with("~/"))
            .ok_or_else(|| format!("{title} needs an absolute or ~/ directory"))?;
        let path = match directory.strip_prefix("~/") {
            Some(rest) => PathBuf::from(env::var("HOME")?).join(rest.trim_start_matches('/')),
            None => PathBuf::from(directory),
        };
        let root = resolve(&path);
        if groups.iter().any(|g| g.root == root) {
            return Err(format!("Duplicate directory {}", root.display()).into());
        }
        groups.push(Group {
            root,
            title: title.to_owned(),
        });
    }
    Ok(groups)
}

// Herdr displays the main checkout before its linked worktrees.
fn header_index(spaces: &[&Workspace]) -> usize {
    if let Some(tree) = &spaces[0].worktree
        && tree.is_linked_worktree
    {
        for (i, space) in spaces.iter().enumerate() {
            if let Some(other) = &space.worktree
                && other.repo_key == tree.repo_key
                && !other.is_linked_worktree
            {
                return i;
            }
        }
    }
    0
}

fn changes(snapshot: &Snapshot, groups: &[Group]) -> Vec<(&'static str, Value)> {
    let mut paths = HashMap::new();
    for pane in &snapshot.panes {
        if let Some(cwd) = &pane.cwd
            && !cwd.as_os_str().is_empty()
        {
            paths.entry(&pane.workspace_id).or_insert(cwd);
        }
    }
    let mut buckets = vec![Vec::new(); groups.len() + 1];
    for space in &snapshot.workspaces {
        let path = space
            .worktree
            .as_ref()
            .map(|tree| &tree.repo_root)
            .filter(|root| !root.as_os_str().is_empty())
            .or_else(|| paths.get(&space.workspace_id).copied());
        let index = path
            .and_then(|path| {
                resolve(path)
                    .ancestors()
                    .find_map(|root| groups.iter().position(|g| g.root == root))
            })
            .unwrap_or(groups.len());
        buckets[index].push(space);
    }

    let mut updates = Vec::new();
    let order = buckets.iter().flatten().map(|space| &space.workspace_id);
    if order
        .clone()
        .ne(snapshot.workspaces.iter().map(|s| &s.workspace_id))
    {
        updates.push((
            "workspace.move_block",
            json!({"workspace_ids": order.collect::<Vec<_>>()}),
        ));
    }
    for (index, spaces) in buckets.iter().enumerate() {
        if spaces.is_empty() {
            continue;
        }
        let visible = header_index(spaces);
        let title = groups
            .get(index)
            .map_or(DEFAULT_GROUP, |g| g.title.as_str());
        let header = format!("{:─<21.80}", format!("── {title} ──"));
        for (i, space) in spaces.iter().enumerate() {
            let desired = (i == visible).then_some(&header);
            if space.tokens.get("space_group") != desired {
                updates.push((
                    "workspace.report_metadata",
                    json!({
                        "workspace_id": space.workspace_id,
                        "source": "palicand.space-groups",
                        "tokens": {"space_group": desired}
                    }),
                ));
            }
        }
    }
    updates
}

fn request(method: &str, params: Value) -> Result<Value> {
    let mut socket = UnixStream::connect(env::var("HERDR_SOCKET_PATH")?)?;
    let timeout = Some(Duration::from_secs(5));
    socket.set_read_timeout(timeout)?;
    socket.set_write_timeout(timeout)?;
    let payload = json!({"id": "space-groups", "method": method, "params": params});
    writeln!(socket, "{payload}")?;
    let mut line = String::new();
    BufReader::new(socket).read_line(&mut line)?;
    let mut response: Value = serde_json::from_str(&line)?;
    if let Some(error) = response.get("error") {
        return Err(format!("{method} failed: {error}").into());
    }
    Ok(response
        .get_mut("result")
        .ok_or("Missing Herdr result")?
        .take())
}

fn main() -> Result<()> {
    let state = PathBuf::from(env::var("HERDR_PLUGIN_STATE_DIR")?);
    let lock = File::options()
        .create(true)
        .append(true)
        .open(state.join("refresh.lock"))?;
    // A reorder emits its own event. Serialize hooks before reading the snapshot.
    lock.lock()?;
    let config = PathBuf::from(env::var("HERDR_PLUGIN_CONFIG_DIR")?).join("config.toml");
    let groups = read_groups(&fs::read_to_string(config)?)?;
    let snapshot =
        serde_json::from_value(request("session.snapshot", json!({}))?["snapshot"].take())?;
    let mut result = Ok(());
    for (method, params) in changes(&snapshot, &groups) {
        let update = request(method, params).map(|_| ());
        if method == "workspace.report_metadata" {
            result = result.and(update);
        } else {
            update?;
        }
    }
    result
}

#[cfg(test)]
mod tests;

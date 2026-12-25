use super::*;

#[test]
fn only_recognizable_questions_leave_the_pane() {
    assert_eq!(
        prompt("secret transcript\n│ Which client should I use? │\n› 1. Foo\n 2. Bar\n╰─────╯"),
        "Which client should I use?"
    );
    assert_eq!(
        prompt("Bash command\n  cat .env\nDo you want to proceed?"),
        "Allow this shell command?"
    );
    assert_eq!(
        prompt("Reason: Would you like to run the tests?\n$ cargo test"),
        "Would you like to run the tests?"
    );
    for screen in [
        "$ cat .env",
        "Do you want to send the API key?",
        "Do you want to run $(id)?",
        "some log?",
    ] {
        assert_eq!(prompt(screen), "Needs your input");
    }
}

#[test]
fn worktree_project_and_named_agent() {
    let ctx = json!({"worktree":{"repo_name":"website"},"workspace_label":"fix-login","tab_label":"Tests"});
    let agent = json!({"agent":"claude","name":"Reviewer"});
    assert_eq!(
        labels(&ctx, &agent),
        (
            "website · fix-login".into(),
            "Claude · Reviewer · Tests".into()
        )
    );
}

#[test]
fn unnamed_agent_uses_pane_instead_of_task_title() {
    let agent = json!({"agent":"codex","title":"Investigate Acme","pane_id":"w2:p1"});
    assert_eq!(labels(&json!({"tab_label":"1"}), &agent).1, "Codex · w2:p1");
}

#[test]
fn callback_quotes_paths_and_ids() {
    let command = click_command("/bin/echo", "/tmp/agent's socket", "w2:p3", "$(false)");
    let out = Command::new("/bin/sh")
        .args(["-c", &command])
        .output()
        .unwrap();
    assert_eq!(
        String::from_utf8(out.stdout).unwrap(),
        "focus /tmp/agent's socket w2:p3 $(false)\n"
    );
}

#[test]
fn no_fallback_to_previous_questions_or_command_output() {
    for screen in [
        "What is your project?\nDo you want to share a password?",
        "Which test should I run?\nBuild complete\nPress Enter to continue",
        "What is your project?\nChoose a team\n1. A\n2. B",
        "Which customer?\n$ cargo test",
        "Which customer?\n❯",
        "› What is my recovery code?",
    ] {
        assert_eq!(prompt(screen), "Needs your input", "{screen}");
    }
    assert_eq!(
        prompt(
            "Would you like to run the following command?\n  $ curl example.test\n  1. Yes, proceed"
        ),
        "Would you like to run the following command?"
    );
}

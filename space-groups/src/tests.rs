use super::*;

#[test]
fn nested_directories_and_default() {
    let groups = read_groups(include_str!("../config.example.toml")).unwrap();
    let projects = PathBuf::from(env::var("HOME").unwrap()).join("projects");
    let snapshot = serde_json::from_value(json!({
        "workspaces": [
            {"workspace_id":"outside"}, {"workspace_id":"nested"}, {"workspace_id":"sibling"},
            {"workspace_id":"exact"}, {"workspace_id":"missing"}
        ],
        "panes": [
            {"workspace_id":"outside","cwd":"/"},
            {"workspace_id":"nested","cwd":projects.join("client/repo")},
            {"workspace_id":"sibling","cwd":projects.join("client-tools")},
            {"workspace_id":"sibling","cwd":projects.join("client")},
            {"workspace_id":"exact","cwd":projects.join("client")}
        ]
    }))
    .unwrap();
    let updates = changes(&snapshot, &groups);
    assert_eq!(updates.len(), 4);
    assert_eq!(
        updates[0],
        (
            "workspace.move_block",
            json!({"workspace_ids":["sibling","nested","exact","outside","missing"]})
        )
    );
    for ((method, params), (id, title)) in updates[1..].iter().zip([
        ("sibling", "Personal"),
        ("nested", "Client"),
        ("outside", "Default"),
    ]) {
        assert_eq!(*method, "workspace.report_metadata");
        assert_eq!(params["workspace_id"], id);
        assert!(
            params["tokens"]["space_group"]
                .as_str()
                .unwrap()
                .contains(title)
        );
    }
}

#[test]
fn refresh_moves_a_missed_project_space_above_default() {
    let groups = read_groups(include_str!("../config.example.toml")).unwrap();
    let projects = PathBuf::from(env::var("HOME").unwrap()).join("projects");
    let snapshot = serde_json::from_value(json!({
        "workspaces": [
            {"workspace_id":"repo","tokens":{"space_group":"── Personal ─────────"}},
            {"workspace_id":"home","tokens":{"space_group":"── Default ──────────"}},
            {"workspace_id":"new"}
        ],
        "panes": [
            {"workspace_id":"repo","cwd":projects.join("repo")},
            {"workspace_id":"new","cwd":projects}
        ]
    }))
    .unwrap();
    assert_eq!(
        changes(&snapshot, &groups),
        [(
            "workspace.move_block",
            json!({"workspace_ids":["repo","new","home"]})
        )]
    );
}

#[test]
fn linked_worktree_uses_main_checkout_and_visible_header() {
    let groups = read_groups("[groups.Acme]\ndirectory = '/projects/acme'").unwrap();
    let snapshot = serde_json::from_value(json!({
        "workspaces":[
            {"workspace_id":"child","worktree":{"repo_key":"tools","repo_root":"/projects/acme/tools","is_linked_worktree":true}},
            {"workspace_id":"main","worktree":{"repo_key":"tools","repo_root":"/projects/acme/tools","is_linked_worktree":false}}
        ],
        "panes":[{"workspace_id":"child","cwd":"/elsewhere"}]
    })).unwrap();
    let updates = changes(&snapshot, &groups);
    assert_eq!(updates.len(), 1);
    assert_eq!(updates[0].1["workspace_id"], "main");
    assert_eq!(
        updates[0].1["tokens"]["space_group"],
        "── Acme ─────────────"
    );
}

#[test]
fn clears_old_header_and_skips_unchanged_writes() {
    let mut snapshot: Snapshot = serde_json::from_value(json!({
        "workspaces":[
            {"workspace_id":"first","tokens":{"space_group":"── Default ──────────"}},
            {"workspace_id":"second","tokens":{"space_group":"old"}}
        ],"panes":[]
    }))
    .unwrap();
    assert_eq!(
        changes(&snapshot, &[]),
        [(
            "workspace.report_metadata",
            json!({
                "workspace_id":"second","source":"palicand.space-groups","tokens":{"space_group":null}
            })
        )]
    );
    snapshot.workspaces[1].tokens.clear();
    assert!(changes(&snapshot, &[]).is_empty());
}

#[test]
fn rejects_invalid_groups() {
    for input in [
        "",
        "[groups]",
        "[groups.' ']\ndirectory='/'",
        "[groups.Default]\ndirectory='/'",
        "[groups.' Default ']\ndirectory='/'",
        "[groups.' Acme']\ndirectory='/a'\n[groups.'Acme ']\ndirectory='/b'",
        "[groups.X]\ndirectory='relative'",
        "[groups.X]\ndirectory='/projects'\n[groups.Y]\ndirectory='/projects/.'",
    ] {
        assert!(read_groups(input).is_err(), "{input}");
    }
}

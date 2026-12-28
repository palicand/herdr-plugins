# Herdr plugins

This repository contains two independently installable [Herdr plugins][plugins]
and a shared Rust library. Each directory is a separate Cargo package with
its own lockfile and pinned toolchain. Both binaries depend on
`../herdr-client` by relative path. Keep the directories together.

## Architecture

Herdr reads each plugin's `herdr-plugin.toml` and launches a short-lived
binary for each matching hook or action. Start with the manifest to find
the trigger, then follow the entry point in `src/main.rs`.

- [herdr-client](herdr-client/src/lib.rs) handles the [socket API][socket].
  Each request opens a Unix connection, exchanges one line of JSON in each
  direction and returns the result. Keep the read and write timeouts.
  Report the method and error code only, since server messages can contain
  private pane text. Keep plugin-specific behavior in the binaries.
- [Agent Notifications](agent-notifications/src/main.rs) handles blocked
  and done events on macOS. It rechecks agent state before sending an alert
  through `terminal-notifier`. For blocked agents, `prompt` filters visible
  pane text and falls back to “Needs your input” when uncertain. Keep pane
  text out of the shell command. The click callback checks the terminal ID
  before focusing the pane because pane IDs can be reused.
- [Space Groups](space-groups/src/main.rs) handles startup, workspace events
  and manual refreshes on macOS and Linux. It locks before reading the session
  snapshot because reordering can trigger another refresh. `changes` computes
  the workspace order and `space_group` divider updates. Match worktrees by
  repository root, prefer the deepest configured directory, preserve order
  within groups and put unmatched spaces last. An unchanged snapshot should
  produce no writes.

## Development

Run these commands from each affected package directory. For client changes,
check all three packages. Unit tests live in each package's `src/tests.rs`.

```sh
cargo fmt --check
cargo test --locked
cargo build --release --locked --target-dir target
```

For local testing, follow the [notification setup](agent-notifications/README.md)
or [grouping setup](space-groups/README.md). Rebuild after Rust changes and
relink after manifest changes. Switching a linked checkout to a branch without
its manifest stops hooks. Use a separate Herdr session for tests that reorder
workspaces and a stub notifier for tests that read pane content.

[plugins]: https://herdr.dev/tui/docs/plugins/
[socket]: https://herdr.dev/tui/docs/socket-api/

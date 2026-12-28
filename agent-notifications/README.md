# Agent Notifications

Send [Herdr][herdr] alerts to macOS Notification Center. Click a banner to activate Ghostty and select the originating space, tab and pane. The callback checks the terminal ID before focusing, so a reused pane number won't redirect an old alert.

> **website · fix-login**
> Claude · Reviewer · Tests
> Which browser should I test first?

The plugin listens for `blocked` and `done` events. It rechecks the agent after one second and skips the focused pane when Ghostty is frontmost. A new alert replaces the previous one for that terminal. Named agents and tabs are shown when available. With neither, the subtitle includes the pane ID.

For blocked agents, the plugin looks for a short English question at the bottom of the last 18 visible lines. It recognizes numbered choices and command approval previews. If newer output follows the question or the prompt is unclear, the alert says “Needs your input”. Completed tasks show “Finished”. No transcripts, command output or replies are attached. A recognized question can still contain private text. Check the macOS notification preview setting before enabling this on a shared screen.

## Setup

Requires macOS, Ghostty, Herdr 0.9.5 or later, [terminal-notifier][notifier] 3.1 or later on the Herdr server's PATH, and Rust 1.100.1 or later to build. Use this on the local Mac running Herdr. The click brings Ghostty forward and selects the pane within the running Herdr session. It does not choose between multiple Ghostty windows.

1. Run `terminal-notifier -message 'Herdr test' -activate com.mitchellh.ghostty`. Allow notifications and confirm delivery with `terminal-notifier -diagnose`.
2. From this directory run `cargo build --release --locked --target-dir target`, then `herdr plugin link . --enabled`. Herdr builds the plugin automatically on GitHub installs.
3. In `~/.config/herdr/config.toml`, set `delivery = "off"` under `[ui.toast]` and run `herdr server reload-config`. This disables all built-in popups to prevent duplicates. Herdr still handles sounds separately.

Run `cargo test --locked` for local checks. Inspect failures with `herdr plugin log list --plugin palicand.agent-notifications`. To revert, disable the plugin and restore the previous toast delivery setting, then reload Herdr.

[herdr]: https://herdr.dev/tui/docs/plugins/
[notifier]: https://github.com/julienXX/terminal-notifier

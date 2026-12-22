# Herdr plugins

| Plugin | What it does |
| --- | --- |
| [Agent Notifications](agent-notifications/) | Shows project and agent details in macOS notifications. Click to focus the requesting pane in Ghostty. |
| [Space Groups](space-groups/) | Sorts spaces by directory and adds titled dividers to the expanded sidebar. |

## Local development

Each plugin directory contains a [Herdr manifest][plugins] and setup instructions. Build each plugin before linking locally. For example, to install Agent Notifications, first follow its macOS setup instructions.

```sh
cd agent-notifications
cargo test --locked
cargo build --release --locked --target-dir target
herdr plugin link . --enabled
```

Rebuild after editing Rust code. Relink after editing the manifest.

## Sharing

Herdr discovers plugins from individual manifests. To list this collection on the [Herdr marketplace][marketplace], publish the repository on GitHub and add the topic `herdr-plugin`. Each new plugin directory with a valid manifest on the default branch appears under the same listing. Keep personal configuration outside the checkout.

Install a published plugin with `herdr plugin install OWNER/REPO/space-groups`, substituting the GitHub owner and repository name. Use `herdr plugin update palicand.space-groups` for subsequent releases.

[plugins]: https://herdr.dev/tui/docs/plugins/
[marketplace]: https://herdr.dev/tui/docs/marketplace/

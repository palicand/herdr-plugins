# Space Groups

Group spaces by directory in Herdr's expanded sidebar. Requires Herdr 0.9.5 or later on macOS or Linux. Building requires [Rust 1.100.1 or later and Cargo][rust].

```text
 ── Personal ─────────
   · notes
 ── Client ───────────
   · web
 · api
 ── Default ──────────
   · home
```

**Grouping changes workspace order and numbered shortcuts.** It preserves focus and relative order within each group. Each divider is a [custom sidebar row][sidebar] on the first visible space in a group. Herdr indents that space's label by two extra columns.

## Set up

1. From this directory, copy the example to the plugin's [config directory][plugins] and edit it. Keep an existing config if present.

   ```sh
   cp -n config.example.toml "$(herdr plugin config-dir palicand.space-groups)/config.toml"
   ```

2. Add [sidebar.toml](sidebar.toml) to `~/.config/herdr/config.toml`. If you already have `[ui.sidebar.spaces]`, prepend `[{ token = "$space_group", bold = true }]` to its existing `rows` array instead. Run `herdr server reload-config` for a running session.

3. For local development, build and link from this directory in a worktree that keeps the plugin checked out. [GitHub installs][plugins] run the build automatically.

   ```sh
   cargo build --release --locked --target-dir target
   herdr plugin link . --enabled
   ```

4. Run the refresh action in each already-running session.

   ```sh
   herdr plugin action invoke palicand.space-groups.refresh
   ```

## Directory rules

```toml
[groups.Personal]
directory = "~/projects"

[groups.Client]
directory = "~/projects/client"
```

Use one section per directory. The key after `groups.` is the title. Quote keys with spaces or dots, such as `[groups."Acme Inc."]`. Titles must be unique after trimming surrounding whitespace. `Default` is reserved for unmatched spaces and spaces without paths.

Absolute paths and `~/` paths work. A directory matches itself and its descendants. The deepest match wins, so `~/projects/client/app` goes under Client and `~/projects/client-tools` under Personal. Nonempty groups appear in file order using the [`preserve_order` feature][toml]. A formatter that sorts tables will change the display order. Default appears last.

The plugin uses the repository root reported by Herdr for worktrees, including checkouts stored elsewhere. Otherwise it uses the first pane with a working directory in the [session snapshot][socket].

The plugin refreshes at server startup and when spaces are created, updated, moved, reordered or closed. A shell directory change alone may not trigger a refresh. Run the refresh action after editing the TOML or changing directories. Check failures with `herdr plugin log list --plugin palicand.space-groups`.

## New spaces appear under Default after switching branches

Run `herdr plugin list --plugin palicand.space-groups`. If it reports `manifest unavailable`, Herdr cannot run the creation hook. Restore the branch containing `herdr-plugin.toml` in the linked checkout or repeat step 3 from a dedicated worktree. Then run the refresh action in step 4 to regroup existing spaces.

## Removal

To remove the plugin, run `herdr plugin uninstall palicand.space-groups`, remove the custom row and reload the config. The current space order remains.

[sidebar]: https://herdr.dev/tui/docs/config-reference/
[plugins]: https://herdr.dev/tui/docs/plugins/
[socket]: https://herdr.dev/tui/docs/socket-api/
[rust]: https://rustup.rs/
[toml]: https://docs.rs/toml/latest/toml/type.Table.html

# Configuration and Storage

AriaWatch creates a default configuration file on its first launch. Changes to this file take effect the next time AriaWatch starts.

## Configuration file

| Platform | Location |
|---|---|
| Linux | `~/.config/ariawatch/config.toml` |
| Windows | `%APPDATA%\ariawatch\config.toml` |

### Example

```toml
[downloads]
directory = "~/Downloads"

[theme]
preset = "native"
ascii-fallback = false

[theme.colors]
# Optional six-digit RGB overrides.
# green = "#50FA7B"
# bright-green = "#50FA7B"

[aria2]
max-concurrent-downloads = 5
max-overall-download-limit = 0
max-overall-upload-limit = 0
optimize-concurrent-downloads = false

[aria2.options]
# Additional global aria2 options.
# Use option names without the leading "--".
# split = "4"
```

### Downloads

`downloads.directory` sets the default destination for new downloads.

- Relative paths are resolved against your home directory.
- `~` and `~/...` are expanded to your home directory.
- Absolute paths are used as specified.
- The initial default is your system Downloads directory, falling back to `~/Downloads`.

For example, use `D:/Downloads` on Windows or `/mnt/storage/Downloads` on Linux.

### Themes

Available presets:

- `native` — use your terminal's colors (default).
- `catppuccin-mocha`
- `tokyo-night-dark`
- `dracula`
- `gruvbox-dark`
- `everforest`
- `rose-pine`

Set `ascii-fallback = true` to use ASCII symbols instead of Unicode glyphs.

You can override individual terminal colors under `[theme.colors]`. Values must be six-digit hexadecimal RGB colors, with or without the `#` prefix. Unspecified colors retain the selected preset or terminal defaults.

### aria2 settings

| Option | Default | Description |
|---|---:|---|
| `max-concurrent-downloads` | `5` | Maximum simultaneous downloads |
| `max-overall-download-limit` | `0` | Overall download speed limit, in bytes per second |
| `max-overall-upload-limit` | `0` | Overall upload speed limit, in bytes per second |
| `optimize-concurrent-downloads` | `false` | Let aria2 adjust concurrent downloads |

A speed limit of `0` means unlimited.

Use `[aria2.options]` for additional **global** aria2 options. Option names must use lowercase kebab-case without the leading `--`; values are strings.

AriaWatch manages certain aria2 settings itself. RPC, session, download-directory and other application-managed options cannot be overridden here. Per-download options also do not belong in this section.

## External aria2 connection

External mode connects to an existing aria2 JSON-RPC server.

| Setting | Purpose |
|---|---|
| `--external` | Enable external mode |
| `--rpc-url URL` | Set the RPC endpoint; requires `--external` |
| `ARIA2_RPC_URL` | Provide the RPC endpoint when `--rpc-url` is not supplied |
| `ARIA2_RPC_SECRET` | Provide the RPC authentication secret |

Default endpoint: `http://127.0.0.1:6800/jsonrpc`

Example:

```sh
ariawatch --external --rpc-url http://127.0.0.1:6800/jsonrpc
```

## Storage locations

AriaWatch keeps configuration, application data, state and runtime files separate.

### Linux

| Data | Location |
|---|---|
| Application data | `${XDG_DATA_HOME:-~/.local/share}/ariawatch` |
| Configuration | `${XDG_CONFIG_HOME:-~/.config}/ariawatch` |
| State and logs | `${XDG_STATE_HOME:-~/.local/state}/ariawatch` |
| Runtime files | `$XDG_RUNTIME_DIR/ariawatch`, falling back to `~/.cache/ariawatch/runtime` |

AriaWatch uses the corresponding XDG environment variables when they are set to absolute paths.

### Windows

| Data | Location |
|---|---|
| Application data | `%LOCALAPPDATA%\ariawatch` |
| Configuration | `%APPDATA%\ariawatch` |
| State and logs | `%LOCALAPPDATA%\ariawatch\state` |
| Runtime files | `%LOCALAPPDATA%\ariawatch\runtime` |

### Important files

- `history.sqlite3` — persistent download history.
- `aria2.session` — aria2's unfinished-download session.
- `ariawatch.log` — application log, stored in the state directory.

External connections use a separate history database for each RPC endpoint. This keeps their history separate from managed-mode downloads and from other external servers.

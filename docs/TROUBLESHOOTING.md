# Troubleshooting

## `aria2c` not found

Managed mode needs an aria2 executable.

- **Linux:** Install aria2 and make sure `aria2c` is available on `PATH`.
- **Windows portable:** Keep `aria2c.exe` beside `ariawatch.exe`.
- **Windows standalone:** Install aria2 separately and add its installation directory to `PATH`.

External mode does not require a local aria2 executable.

## Unable to connect to aria2

For external mode, check that:

1. The aria2 server is running.
2. JSON-RPC is enabled.
3. The RPC endpoint and port are correct.
4. The authentication secret is correct, when configured.

The default endpoint is `http://127.0.0.1:6800/jsonrpc`.

Use `--rpc-url` or `ARIA2_RPC_URL` to specify a different endpoint. Set `ARIA2_RPC_SECRET` for RPC authentication.

## Managed controller fails to start

Check that aria2 is installed, the configured RPC port is available, and the application can create its runtime files.

Inspect the application log:

- **Linux:** `~/.local/state/ariawatch/ariawatch.log`
- **Windows:** `%LOCALAPPDATA%\ariawatch\state\ariawatch.log`

The previous rotated log is stored as `ariawatch.log.1`.

## Source file is rejected

Make sure the source exists and is a regular file.

Supported local source extensions are:

- `.torrent`
- `.txt`
- `.links`
- `.list`

Link files must contain one supported download URL per line. Blank lines and lines beginning with `#` are ignored. Magnet links must be added directly, not through a link file.

## Directory browsing is unavailable

The local directory picker works only in managed mode. In external mode, enter a destination path that exists on the aria2 server's filesystem.

## File deletion is unavailable

Removing a download and deleting its files is supported only in managed mode. In external mode, AriaWatch cannot safely manage files on the remote server.

## Configuration file errors

Check that `config.toml` contains valid TOML and uses only supported configuration fields.

Theme color overrides must be six-digit hexadecimal RGB values. Additional aria2 options must be global options, with lowercase kebab-case names and no leading `--`.

See [Configuration and Storage](CONFIGURATION.md) for the supported settings and examples.

## Still having problems?

Check the application log and open an issue with the error message and steps to reproduce it:

[AriaWatch Issues](https://github.com/AnkitKumarDhal/ariawatch/issues)

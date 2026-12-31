# AriaWatch

**A keyboard-driven terminal download manager for [aria2](https://aria2.github.io/), written in Rust.**

AriaWatch gives you a terminal interface to manage downloads without interacting with aria2 directly. It supports both managed and external aria2 instances.

## Features

- **Live queue** — progress, speed, ETA, filtering, search and sorting.
- **Download management** — add, pause, resume and remove downloads.
- **Torrents** — magnet links, `.torrent` files, file selection and per-file progress.
- **Batch downloads** — import multiple links, organize them into groups and control them together.
- **History** — persistent download records backed by SQLite.
- **Session recovery** — restore unfinished downloads through aria2's session.
- **Cross-platform** — Linux and Windows (x86_64).

## Installation

Download a prebuilt package from [GitHub Releases](https://github.com/AnkitKumarDhal/ariawatch/releases).

| Platform | Package | aria2 |
|---|---|---|
| Linux x86_64 | `.tar.gz` | Install separately |
| Windows x86_64 | Portable `.zip` | Included |
| Windows x86_64 | Standalone `.zip` | Install separately |

For managed mode, AriaWatch needs `aria2c` available beside the executable or on `PATH`. The Windows portable package already includes it.

## Build from source

Requirements: Rust 1.89 or newer, Cargo, and `aria2c` for managed mode.

```sh
git clone https://github.com/AnkitKumarDhal/ariawatch.git
cd ariawatch
cargo build --release --locked
```

Run on Linux:

```sh
./target/release/ariawatch
```

Run on Windows PowerShell:

```powershell
.\target\release\ariawatch.exe
```

## Connecting to aria2

AriaWatch starts and manages a local aria2 instance by default.

To connect to an existing aria2 instance instead:

```sh
ariawatch --external
```

The default RPC endpoint is `http://127.0.0.1:6800/jsonrpc`. Use `--rpc-url` or `ARIA2_RPC_URL` to specify another endpoint. Set `ARIA2_RPC_SECRET` when the server requires authentication.

## Documentation

- [Usage guide](docs/USAGE.md)
- [Keyboard shortcuts](docs/KEYBINDINGS.md)
- [Configuration and storage](docs/CONFIGURATION.md)
- [Troubleshooting](docs/TROUBLESHOOTING.md)
- [Changelog](CHANGELOG.md)

## License

[MIT](LICENSE)


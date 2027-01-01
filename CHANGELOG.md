# Changelog

All mentionable changes in AriaWatch are written here.

## [0.6.0] - 01-01-2027

### Added
- Add persistent batch download groups with aggregate progress, status and error counts
- Add queue filters with live status counts, search, sorting, multi-selection and group-aware operations
- Add per-download aria2 options, including connection and split counts
- Add custom filenames and interactive destination directory browsing
- Add HTTP(S) source previews and cancellable magnet metadata retrieval
- Add context-aware inspector tabs for download overview and torrent files
- Add a scrollable session log inspector
- Add built-in theme presets, native terminal colors, ANSI palette overrides and ASCII fallback symbols
- Add collapsible entries for multi-file torrents

### Improved
- Redesign the queue, inspector, footer and help interfaces with contextual keyboard guidance
- Improve keyboard navigation, half-page scrolling and directory picker navigation
- Make tables, dialogs and inspector content responsive to terminal dimensions
- Support validated aria2 global options for managed instances while protecting controller-critical options
- Improve queue reconciliation and performance
- Reduce session log overhead and reuse the source-preview HTTP client
- Expand documentation with dedicated usage, keybindings, configuration and troubleshooting guides

### Fixed
- Preserve queue selection and viewport position when batch groups or snapshots change
- Ensure batch imports display all submitted entries with accurate names and aggregate status
- Fix add-download input editing, option defaults, destination and filename handling
- Fix queue navigation, picker scrolling, dialog layout and help rendering edge cases
- Correct aria2 global-options RPC lookup
- Resolve Windows portability, compilation and Clippy issues
- Align per-file torrent progress with the dedicated Proress column in expanded torrent rows

## [0.5.0] - 24-11-2026

### Added
- Add Windows x86_64 support
- Add portable and standalone Windows release packages
- Bundle aria2 in the Windows portable package
- Add automated Linux and Windows release packaging
- Add an Arch Linux PKGBUILD for AUR distribution

### Improved
- Make controller IPC and process lifecycle handling cross-platform
- Make application paths, configuration, and logging work on Windows
- Discover bundled aria2c beside AriaWatch executable, with PATH fallback
- Expand docs for Windows installation, configuration, persistence and troubleshooting

## [0.4.0] - 08-11-2026

### Added
- Add TOML-based user configuration at `~/.config/ariawatch/config.toml`
- Add support for custom managed download directories through user configuration
- Add interactive file selection for magnet and local `.torrent` downloads
- Add a torrent prep progress dialog while fetching metadata
- Add a file-list dialog for vieweing individual files in multi-file downloads
- Add torrent statistics (seeders, peers, upload speed, uploaded data)
- Add a dedicated seeding status for completed torrents that are still uploading
- Add batch download importing from plain-text link files (`.txt`, `.links`, `.list`)

### Improved
- Move torrent prep and batch link imports to background workers to keep the TUI responsive
- Presercve downloaded magnet metadata across restarts
- Support `~/` expansion in download paths
- Display more accurate torrent names and download destinations
- Improve torrent preparation and metadata cleanup

### Fixed
- Fix torrent removal across different download states
- Fix torrent file deletion by correctly resolving download paths
- Remove stale aria2 downlaod results after removal
- Remove empty parent directories after successful file deletion
- Fix torrent metadata entries remaining in the download list after preparation failure
- Fix parsing of torrent file progress information

---

## [0.3.1] - 01-11-2026

### Fixed
- Fixed download deletion thingy across all the different download states
- Fix downloaded file deletion for paused and completed downloads
- Improve error reporting for failrd JSON-RPC requests.
- Improve terminal resotration when the TUI exits unexpectedly.

### Security
- Harden log file creation and rotation against symlink attacks.
- Apply restrictive permissions to application log files.
- Validate downloaded file paths before deletion.
- Refuse to delete symlinks and files outsdie the managed download directory.

### Internal
- Refactor aria2 integration into dedicated modules
- Separate monitoring, keyboard handling and TUI rendering into focused modules
- Simpllify the download domain model
- First initial pass at GitHub Actions CI for formatting, compilation, tests and clippy

# Keyboard Shortcuts

Shortcuts depend on the currently active pane or dialog.

## Dashboard

### Global

| Key | Action |
|---|---|
| `?` | Open keyboard shortcuts |
| `Tab` / `Shift+Tab` | Focus next / previous pane |
| `Esc` | Return focus to the queue |
| `Enter` | Return focus to the queue when another pane is focused |
| `a` | Add a download |
| `h` | Open download history |
| `f` | Open the selected download's file list |
| `L` | Open the session log |
| `q` / `Q` | Open exit options or leave external mode |

### Queue

| Key | Action |
|---|---|
| `↑` / `↓`, `j` / `k` | Move selection |
| `Ctrl+D` / `Ctrl+U` | Move half a page |
| `PageDown` / `PageUp` | Move one page |
| `Space` | Mark / unmark selected download or batch |
| `u` | Clear all marks |
| `Enter` | Expand / collapse a batch or multi-file torrent |
| `/` | Search downloads |
| `s` / `S` | Cycle sort mode forward / backward |
| `p` / `r` | Pause / resume selected targets |
| `P` / `R` | Pause / resume all downloads |
| `x` | Remove selected downloads, keeping files |
| `X` | Remove selected downloads and delete files (managed mode only) |
| `g` | Ungroup the selected batch |

When a batch parent is selected, marking or download operations target its tracked children. Selecting a batch child targets that download individually. Marked downloads take priority over cursor selection for download operations.

Searching supports download names, GIDs and file paths within multi-file torrents.

### Filters

| Key | Action |
|---|---|
| `↑` / `↓`, `j` / `k` | Move between filters |
| `[` / `]` | Previous / next filter |
| `Ctrl+D` / `Ctrl+U` | Move half a page |

### Inspector

| Key | Action |
|---|---|
| `←` / `→` | Switch inspector tabs |
| `↑` / `↓`, `j` / `k` | Select files or scroll the session log |
| `Ctrl+D` / `Ctrl+U` | Move half a page in the Files tab |
| `PageDown` / `PageUp` | Scroll the session log by a page |
| `Home` / `End` | Move to the oldest / newest session log entry |

## Add Download form

| Key | Action |
|---|---|
| `Tab` / `Shift+Tab` | Move between fields |
| `Ctrl+B` | Browse for a source or destination (managed mode only) |
| `Enter` | Add the download |
| `Esc` | Cancel |

## Search

| Key | Action |
|---|---|
| `Enter` | Apply search |
| `Esc` | Cancel search |

## Torrent file selection

| Key | Action |
|---|---|
| `↑` / `↓`, `j` / `k` | Move through files |
| `Ctrl+D` / `Ctrl+U` | Move half a page |
| `Space` | Toggle file selection |
| `a` / `A` | Select all files |
| `n` / `N` | Deselect all files |
| `Enter` | Confirm selection and start download |
| `Esc` | Cancel preparation |

## Download file list

| Key | Action |
|---|---|
| `↑` / `↓`, `j` / `k` | Move through files |
| `Ctrl+D` / `Ctrl+U` | Move half a page |
| `f` / `Esc` | Close the file list |

## Directory picker

| Key | Action |
|---|---|
| `↑` / `↓`, `j` / `k` | Move through entries |
| `Ctrl+D` / `Ctrl+U` | Move half a page |
| `l` | Enter the selected directory |
| `h` / `Backspace` | Go to the parent directory |
| `.` | Show / hide hidden entries |
| `Enter` | Open the selected entry |
| `Tab` | Select the current directory as destination |
| `Esc` | Close the picker |

The directory picker is available in managed mode only.

## Download history

| Key | Action |
|---|---|
| `↑` / `↓`, `j` / `k` | Move through entries |
| `Ctrl+D` / `Ctrl+U` | Move half a page |
| `r` | Refresh history |
| `h` / `Esc` | Close history |

## Exit options

| Key | Action |
|---|---|
| `↑` / `↓`, `←` / `→` | Select an option |
| `Enter` | Confirm |
| `L` | Leave aria2 running |
| `S` | Stop aria2 |
| `C` / `Esc` | Cancel |

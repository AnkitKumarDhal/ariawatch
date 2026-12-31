# Usage

AriaWatch is the interface; **aria2 performs the actual downloads**. AriaWatch can start aria2 for you or connect to an existing instance.

## Add a download

Press `a` to open the Add Download form.

The source can be any of the following:

| Source | Supported input |
|---|---|
| Direct download | HTTP, HTTPS, FTP, FTPS or SFTP URL |
| Magnet | Magnet URI |
| Torrent | Local `.torrent` file |
| Link file | Local `.txt`, `.links` or `.list` file |

The form also lets you configure:

- Download destination
- Maximum download speed
- Maximum connections per server
- Split count (`-s`)
- Custom output filename, when supported

Press `Enter` to submit or `Esc` to cancel. Use `Tab` and `Shift+Tab` to move between fields.

Use `Ctrl+B` while the Source or Destination field is focused to open the directory picker. Browsing the local filesystem is available in managed mode only.

A custom filename is not supported for magnet or torrent downloads. For a link file, it can only be used when the file contains exactly one link.

## Import multiple links

Create a plain-text file with one download URL per line.

```text
https://example.com/archive-1.zip
https://example.com/archive-2.zip

# Lines beginning with # are ignored.
https://example.com/archive-3.zip
```

Blank lines and comments are ignored. Supported URL protocols are HTTP, HTTPS, FTP, FTPS and SFTP. Magnet links are handled separately through the torrent workflow.

Add the file through the Source field. AriaWatch checks the links before importing them. A link file containing multiple links becomes a batch group.

Batch groups can be expanded or collapsed, marked together and controlled as a group. You can also select an individual child download. Use `g` to remove the group without removing its downloads.

## Download torrents

Enter a magnet URI or select a local `.torrent` file as the source.

AriaWatch retrieves the torrent metadata in the background and opens the file-selection dialog. Select the files you want and confirm to start the download.

After adding a multi-file torrent:

- Its files appear beneath the torrent entry in the queue.
- Press `Enter` on the torrent to expand or collapse its file list.
- Each file row shows its path and individual progress.
- Queue operations such as pause, resume and removal apply to the torrent as a whole.

Use `f` to open the selected download's file list.

## Manage the queue

The queue supports filtering by status, searching, sorting and selecting multiple downloads.

Search can match a download name, GID or a file path inside a multi-file torrent. Batch groups remain visible when one of their children matches.

You can mark downloads individually or mark a batch parent to target its tracked children. When downloads are marked, bulk operations target the marked downloads instead of the current selection.

- `p` / `r` — pause or resume the selected target(s).
- `P` / `R` — pause or resume all downloads.
- `x` — remove downloads while keeping their files.
- `X` — remove downloads and delete their files (managed mode only).

## History and recovery

AriaWatch stores completed and removed download records in a SQLite database. Press `h` to view recent history.

Unfinished downloads are restored using aria2's session file. History and session recovery serve different purposes and are stored separately.

## Managed and external modes

**Managed mode** is the default. AriaWatch starts and manages a local aria2 process. It needs `aria2c` beside the application or available on `PATH`.

**External mode** connects to an already running aria2 instance:

```sh
ariawatch --external
```

The default RPC endpoint is `http://127.0.0.1:6800/jsonrpc`. You can change it with `--rpc-url` or `ARIA2_RPC_URL`. Set `ARIA2_RPC_SECRET` when authentication is required.

In external mode, download paths refer to the filesystem accessible to the aria2 server. The local directory picker and file deletion are unavailable.

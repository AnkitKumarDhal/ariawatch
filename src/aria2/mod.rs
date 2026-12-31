// Handles aria2 JSON-RPC requests and responses
mod downloads;
mod operations;
mod options;
mod rpc;
mod torrents;
pub use downloads::{
    Aria2DownloadResponse, build_tell_active_request, fetch_all_downloads, fetch_downloads,
};
pub use operations::{
    DownloadFileInfo, add_magnet_for_selection, add_paused_torrent_file, add_uri,
    add_uri_with_options, get_download_defaults, get_download_file_info, has_supported_scheme,
    pause_all, pause_download, remove_download, resume_all, resume_download, validate_download_uri,
};
pub use options::{DownloadDefaults, DownloadOptions};
pub use rpc::{build_get_version_request, call_rpc_method, parse_rpc_response, send_rpc_request};
pub use torrents::{
    TorrentFile, TorrentMetadataStatus, get_torrent_files, get_torrent_metadata_status,
    set_torrent_file_selection, set_torrent_file_selection_with_options,
};

#[cfg(windows)]
pub use rpc::build_rpc_request;

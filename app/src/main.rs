#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::fmt;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::Arc;
use std::time::Duration;

use clap::Parser;
use resonance_api::Api;
use resonance_api::command::{Request, Response};
use resonance_api::data_folder::default_data_folder;
use resonance_api::error::{ApiError, ErrorCode};
use resonance_api::overviews;
use resonance_core::identify::{ReleaseUrl, store_pages};
use resonance_db::{Database, FILE_NAME};
use tauri::http::header::{CACHE_CONTROL, CONTENT_TYPE};
use tauri::http::{Request as ProtocolRequest, Response as ProtocolResponse, StatusCode};
use tauri::utils::config::AppDirectoriesOverride;
use tauri::webview::NewWindowResponse;
use tauri::{
    AppHandle, Emitter, Manager, State, Url, WebviewUrl, WebviewWindow, WebviewWindowBuilder,
};

/// The window the user looks through a store's search in. It shows the store's own pages and
/// is given no capabilities, so nothing in it can call the app.
const STORE_WINDOW: &str = "store-search";
/// How often the store window's address is read. SoundCloud changes pages without a
/// navigation, so the address is watched rather than waited for.
const STORE_WATCH_INTERVAL: Duration = Duration::from_millis(400);

#[derive(Parser)]
#[command(name = "resonance-app", version, about = "Resonance for the desktop")]
struct Options {
    /// Keep the library and the webview's data in this folder instead of the platform's app folder
    #[arg(long, value_name = "FOLDER")]
    data_folder: Option<PathBuf>,
}

#[derive(Debug)]
enum AppError {
    DataFolder(ApiError),
    Window(tauri::Error),
}

impl fmt::Display for AppError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::DataFolder(source) => source.fmt(f),
            Self::Window(source) => ApiError::internal(source).fmt(f),
        }
    }
}

impl std::error::Error for AppError {}

#[tauri::command]
async fn dispatch(
    request: Request,
    api: State<'_, Result<Arc<Api>, ApiError>>,
) -> Result<Response, ApiError> {
    let api = match api.inner() {
        Ok(api) => Arc::clone(api),
        Err(error) => return Err(error.clone()),
    };
    tauri::async_runtime::spawn_blocking(move || api.handle(request))
        .await
        .map_err(ApiError::internal)?
}

#[tauri::command]
async fn pick_audio_file() -> Result<Option<String>, ApiError> {
    tauri::async_runtime::spawn_blocking(|| {
        Ok(rfd::FileDialog::new()
            .set_title("Locate audio file")
            .add_filter(
                "Audio files",
                &["wav", "aiff", "aif", "flac", "mp3", "m4a", "mp4"],
            )
            .pick_file()
            .map(|path| path.to_string_lossy().into_owned()))
    })
    .await
    .map_err(ApiError::internal)?
}

#[tauri::command]
async fn pick_folder() -> Result<Option<String>, ApiError> {
    tauri::async_runtime::spawn_blocking(|| {
        Ok(rfd::FileDialog::new()
            .set_title("Select folder to search")
            .pick_folder()
            .map(|path| path.to_string_lossy().into_owned()))
    })
    .await
    .map_err(ApiError::internal)?
}

#[tauri::command]
async fn pick_playlist_file() -> Result<Option<String>, ApiError> {
    tauri::async_runtime::spawn_blocking(|| {
        Ok(rfd::FileDialog::new()
            .set_title("Import playlist")
            .add_filter("M3U playlists", &["m3u", "m3u8"])
            .pick_file()
            .map(|path| path.to_string_lossy().into_owned()))
    })
    .await
    .map_err(ApiError::internal)?
}

#[tauri::command]
async fn pick_playlist_save_path(
    folder: Option<String>,
    name: String,
) -> Result<Option<String>, ApiError> {
    tauri::async_runtime::spawn_blocking(move || {
        let mut dialog = rfd::FileDialog::new()
            .set_title("Export to M3U8")
            .add_filter("M3U8 playlist", &["m3u8"])
            .set_file_name(name);
        if let Some(folder) = folder {
            dialog = dialog.set_directory(folder);
        }
        Ok(dialog
            .save_file()
            .map(|path| path.to_string_lossy().into_owned()))
    })
    .await
    .map_err(ApiError::internal)?
}

fn validate_external_url(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty()
        || trimmed.len() > 2048
        || trimmed.chars().any(|c| c.is_control() || c.is_whitespace())
    {
        return Err(
            "External URL must be a single line without control characters or spaces.".to_owned(),
        );
    }
    if trimmed.contains(['"', ',', '\\']) {
        return Err("External URL contains unsupported punctuation.".to_owned());
    }
    let parsed = Url::parse(trimmed).map_err(|_| "External URL is not valid.".to_owned())?;
    if parsed.scheme() != "https" {
        return Err("Only https:// URLs may be opened externally.".to_owned());
    }
    if !parsed.username().is_empty() || parsed.password().is_some() {
        return Err("External URL must not include userinfo.".to_owned());
    }
    let Some(host) = parsed.domain() else {
        return Err("External URL must include a valid domain host.".to_owned());
    };
    if !host.contains('.')
        || host.split('.').any(|label| label.is_empty())
        || host.eq_ignore_ascii_case("localhost")
        || host.to_ascii_lowercase().ends_with(".localhost")
    {
        return Err("External URL host is not valid.".to_owned());
    }
    let clean = parsed.as_str();
    if clean.contains(['"', ',', '\\']) {
        return Err("External URL contains unsupported punctuation.".to_owned());
    }
    Ok(clean.to_owned())
}

#[tauri::command]
async fn open_external_url(url: String) -> Result<(), ApiError> {
    let clean = validate_external_url(&url).map_err(ApiError::invalid_input)?;
    tauri::async_runtime::spawn_blocking(move || {
        #[cfg(target_os = "windows")]
        let status = std::process::Command::new("rundll32")
            .args(["url.dll,FileProtocolHandler", &clean])
            .status();
        #[cfg(target_os = "macos")]
        let status = std::process::Command::new("open").arg(&clean).status();
        #[cfg(all(unix, not(target_os = "macos")))]
        let status = std::process::Command::new("xdg-open").arg(&clean).status();
        let exit = status.map_err(ApiError::internal)?;
        if !exit.success() {
            return Err(ApiError::internal(
                "Could not open link in default browser.",
            ));
        }
        Ok(())
    })
    .await
    .map_err(ApiError::internal)?
}

/// A path as Explorer takes it, without the `\\?\` that canonical paths start with.
#[cfg(target_os = "windows")]
fn explorer_path(path: &Path) -> String {
    let path = path.to_string_lossy();
    if let Some(share) = path.strip_prefix(r"\\?\UNC\") {
        format!(r"\\{share}")
    } else {
        path.strip_prefix(r"\\?\").unwrap_or(&path).to_owned()
    }
}

/// Opens the system's file manager with the file selected, or its folder where the desktop has no
/// way to select one.
fn reveal(path: &Path) -> std::io::Result<()> {
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        std::process::Command::new("explorer.exe")
            .raw_arg(format!("/select,\"{}\"", explorer_path(path)))
            .spawn()?;
    }
    #[cfg(target_os = "macos")]
    std::process::Command::new("open")
        .arg("-R")
        .arg(path)
        .status()?;
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let selected = Url::from_file_path(path).is_ok_and(|url| {
            std::process::Command::new("gdbus")
                .args(["call", "--session"])
                .args(["--dest", "org.freedesktop.FileManager1"])
                .args(["--object-path", "/org/freedesktop/FileManager1"])
                .args(["--method", "org.freedesktop.FileManager1.ShowItems"])
                .arg(format!("['{}']", url.as_str().replace('\'', "%27")))
                .arg("")
                .status()
                .is_ok_and(|status| status.success())
        });
        if !selected && let Some(folder) = path.parent() {
            std::process::Command::new("xdg-open")
                .arg(folder)
                .status()?;
        }
    }
    Ok(())
}

/// Takes a track and not a path, so the page can only open folders that hold the library.
#[tauri::command]
async fn show_in_folder(
    track_id: i64,
    api: State<'_, Result<Arc<Api>, ApiError>>,
) -> Result<(), ApiError> {
    let api = match api.inner() {
        Ok(api) => Arc::clone(api),
        Err(error) => return Err(error.clone()),
    };
    tauri::async_runtime::spawn_blocking(move || {
        let path = api.track_file(track_id)?;
        if path.exists() {
            return reveal(&path).map_err(ApiError::internal);
        }
        rfd::MessageDialog::new()
            .set_title("The file is not there")
            .set_description(
                "It has been moved, renamed or deleted. Check for changes in Settings, then \
                 relink the track.",
            )
            .set_level(rfd::MessageLevel::Warning)
            .show();
        Ok(())
    })
    .await
    .map_err(ApiError::internal)?
}

/// Only the search pages the core builds, on the stores' own sites, open in the store window.
fn store_search_page(raw: &str) -> Option<Url> {
    let url = Url::parse(raw).ok()?;
    let allowed = url.scheme() == "https"
        && matches!(url.host_str(), Some("bandcamp.com" | "soundcloud.com"))
        && url.path().starts_with("/search")
        && url.username().is_empty()
        && url.port().is_none();
    allowed.then_some(url)
}

#[tauri::command]
async fn open_store_search(app: AppHandle, url: String) -> Result<(), ApiError> {
    let page = store_search_page(&url).ok_or_else(|| {
        ApiError::invalid_input("Only a Bandcamp or SoundCloud search opens here.")
    })?;
    if let Some(window) = app.get_webview_window(STORE_WINDOW) {
        window.navigate(page).map_err(ApiError::internal)?;
        let _ = window.unminimize();
        return window.set_focus().map_err(ApiError::internal);
    }
    let window = WebviewWindowBuilder::new(&app, STORE_WINDOW, WebviewUrl::External(page))
        .title("Find the release")
        .inner_size(1040.0, 780.0)
        .min_inner_size(480.0, 400.0)
        .on_navigation(|url| url.scheme() == "https")
        .on_new_window(|_, _| NewWindowResponse::Deny)
        .build()
        .map_err(ApiError::internal)?;
    watch_store_window(app, window);
    Ok(())
}

/// Tells the main window each time the store window shows a release page, so Prep can offer
/// to use it. Stops when the store window closes.
fn watch_store_window(app: AppHandle, window: WebviewWindow) {
    std::thread::spawn(move || {
        let mut last = None;
        while app.get_webview_window(STORE_WINDOW).is_some() {
            std::thread::sleep(STORE_WATCH_INTERVAL);
            let Ok(current) = window.url() else {
                break;
            };
            let page = store_pages([current.as_str()]).into_iter().next();
            if page != last {
                if let Some(ReleaseUrl::Bandcamp(url) | ReleaseUrl::SoundCloud(url)) = &page {
                    let _ = app.emit_to("main", "resonance://store-page", url);
                }
                last = page;
            }
        }
    });
}

/// A stored picture for `artwork://<hash>`, the desktop's way to the same files the local
/// socket serves at `/artwork/<hash>`.
fn artwork_response(
    api: Option<&Api>,
    request: &ProtocolRequest<Vec<u8>>,
) -> ProtocolResponse<Vec<u8>> {
    let hash = request.uri().path().trim_start_matches('/');
    let found = api
        .and_then(|api| api.artwork_file(hash))
        .and_then(|file| Some((file.mime, std::fs::read(&file.path).ok()?)));
    match found {
        Some((mime, bytes)) => ProtocolResponse::builder()
            .header(CONTENT_TYPE, mime)
            .header(CACHE_CONTROL, "private, max-age=31536000, immutable")
            .body(bytes)
            .unwrap_or_default(),
        None => ProtocolResponse::builder()
            .status(StatusCode::NOT_FOUND)
            .body(Vec::new())
            .unwrap_or_default(),
    }
}

/// Waveform overviews for `waveforms://localhost/?tracks=<id>,<id>`, and one track's whole
/// waveform for `?track=<id>`: the desktop's way to the same bodies the local socket serves at
/// `/waveforms`.
fn overviews_response(
    api: Option<&Api>,
    request: &ProtocolRequest<Vec<u8>>,
) -> ProtocolResponse<Vec<u8>> {
    let Some(query) = request
        .uri()
        .query()
        .and_then(overviews::WaveformQuery::parse)
    else {
        return ProtocolResponse::builder()
            .status(StatusCode::BAD_REQUEST)
            .body(Vec::new())
            .unwrap_or_default();
    };
    match api.map(|api| api.waveforms(&query)) {
        Some(Ok(body)) => ProtocolResponse::builder()
            .header(CONTENT_TYPE, "application/octet-stream")
            .header(CACHE_CONTROL, "no-store")
            .body(body)
            .unwrap_or_default(),
        Some(Err(error)) => ProtocolResponse::builder()
            .status(match error.code {
                ErrorCode::FileMissing => StatusCode::NOT_FOUND,
                _ => StatusCode::INTERNAL_SERVER_ERROR,
            })
            .header(CONTENT_TYPE, "text/plain; charset=utf-8")
            .header(CACHE_CONTROL, "no-store")
            .body(error.message.into_bytes())
            .unwrap_or_default(),
        None => ProtocolResponse::builder()
            .status(StatusCode::INTERNAL_SERVER_ERROR)
            .body(Vec::new())
            .unwrap_or_default(),
    }
}

fn local_page(url: &Url) -> bool {
    url.username().is_empty()
        && url.password().is_none()
        && url.port().is_none()
        && matches!(
            (url.scheme(), url.host_str()),
            ("tauri", Some("localhost")) | ("https", Some("tauri.localhost"))
        )
}

fn run(options: Options) -> Result<(), AppError> {
    let folder = options
        .data_folder
        .or_else(default_data_folder)
        .ok_or_else(|| AppError::DataFolder(ApiError::data_folder_unavailable()))?;
    let folder = std::path::absolute(folder)
        .map_err(|source| AppError::DataFolder(ApiError::internal(source)))?;
    let api = Database::open(&folder.join(FILE_NAME))
        .map(|library| Arc::new(Api::new(library).with_data_folder(folder.clone())))
        .map_err(ApiError::library_unavailable);

    let watch_revisions = api.as_ref().ok().map(|api| api.watch_revisions());
    let activity_revisions = api.as_ref().ok().map(|api| api.activity_revisions());

    let mut context = tauri::generate_context!();
    context.config_mut().app.app_directories_override = Some(AppDirectoriesOverride::Root(folder));

    tauri::Builder::default()
        .manage(api)
        .register_asynchronous_uri_scheme_protocol("artwork", |context, request, responder| {
            let api = context
                .app_handle()
                .state::<Result<Arc<Api>, ApiError>>()
                .inner()
                .as_ref()
                .ok()
                .map(Arc::clone);
            tauri::async_runtime::spawn_blocking(move || {
                responder.respond(artwork_response(api.as_deref(), &request));
            });
        })
        .register_asynchronous_uri_scheme_protocol("waveforms", |context, request, responder| {
            let api = context
                .app_handle()
                .state::<Result<Arc<Api>, ApiError>>()
                .inner()
                .as_ref()
                .ok()
                .map(Arc::clone);
            tauri::async_runtime::spawn_blocking(move || {
                responder.respond(overviews_response(api.as_deref(), &request));
            });
        })
        .invoke_handler(tauri::generate_handler![
            dispatch,
            pick_audio_file,
            pick_folder,
            pick_playlist_file,
            pick_playlist_save_path,
            open_external_url,
            show_in_folder,
            open_store_search
        ])
        .setup(move |app| {
            let window =
                WebviewWindowBuilder::new(app, "main", WebviewUrl::App("index.html".into()))
                    .title("Resonance")
                    .inner_size(1440.0, 900.0)
                    .min_inner_size(760.0, 480.0)
                    .use_https_scheme(true)
                    .on_navigation(local_page)
                    .on_new_window(|_, _| NewWindowResponse::Deny)
                    .build()?;
            if let Some(mut revisions) = watch_revisions {
                let library_window = window.clone();
                tauri::async_runtime::spawn(async move {
                    while revisions.changed().await.is_ok() {
                        let revision = *revisions.borrow_and_update();
                        if library_window
                            .emit("resonance://library-changed", revision)
                            .is_err()
                        {
                            break;
                        }
                    }
                });
            }
            if let Some(mut revisions) = activity_revisions {
                tauri::async_runtime::spawn(async move {
                    while revisions.changed().await.is_ok() {
                        let revision = *revisions.borrow_and_update();
                        if window
                            .emit("resonance://activity-changed", revision)
                            .is_err()
                        {
                            break;
                        }
                    }
                });
            }
            Ok(())
        })
        .run(context)
        .map_err(AppError::Window)
}

fn main() -> ExitCode {
    match run(Options::parse()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            rfd::MessageDialog::new()
                .set_title("Resonance could not start")
                .set_description(error.to_string())
                .set_level(rfd::MessageLevel::Error)
                .show();
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_window_only_navigates_to_bundled_pages() {
        for address in [
            "tauri://localhost/index.html",
            "https://tauri.localhost/index.html#library",
        ] {
            assert!(local_page(&address.parse().unwrap()), "{address}");
        }

        for address in [
            "https://example.com",
            "https://tauri.localhost.example.com",
            "https://tauri.localhost:5173",
            "https://user@tauri.localhost",
            "http://tauri.localhost",
            "http://localhost:5173",
            "tauri://example.com/index.html",
            "file:///index.html",
            "data:text/html,hello",
        ] {
            assert!(!local_page(&address.parse().unwrap()), "{address}");
        }
    }

    #[test]
    fn the_window_may_call_every_command_in_the_invoke_handler() {
        let (_, handler) = include_str!("main.rs")
            .split_once("generate_handler![")
            .unwrap();
        let (handler, _) = handler.split_once(']').unwrap();
        let commands: Vec<_> = handler
            .split(',')
            .map(str::trim)
            .filter(|command| !command.is_empty())
            .collect();
        assert!(commands.contains(&"dispatch"));

        for command in commands {
            assert!(
                include_str!("../build.rs").contains(&format!("\"{command}\"")),
                "{command} is missing from build.rs"
            );
            let permission = format!("\"allow-{}\"", command.replace('_', "-"));
            assert!(
                include_str!("../capabilities/main.json").contains(&permission),
                "{permission} is missing from capabilities/main.json"
            );
        }
    }

    #[cfg(target_os = "windows")]
    #[test]
    fn explorer_gets_a_path_without_the_canonical_prefix() {
        for (canonical, shown) in [
            (r"\\?\D:\Sets\One.wav", r"D:\Sets\One.wav"),
            (r"\\?\UNC\nas\sets\One.wav", r"\\nas\sets\One.wav"),
            (r"D:\Sets\One.wav", r"D:\Sets\One.wav"),
        ] {
            assert_eq!(explorer_path(Path::new(canonical)), shown);
        }
    }

    #[test]
    fn a_data_folder_can_be_named_without_changing_the_platform_default() {
        let options =
            Options::try_parse_from(["resonance-app", "--data-folder", "target/dev/desktop"])
                .unwrap();

        assert_eq!(options.data_folder, Some("target/dev/desktop".into()));
        assert!(
            Options::try_parse_from(["resonance-app"])
                .unwrap()
                .data_folder
                .is_none()
        );
    }

    #[test]
    fn the_store_window_opens_only_store_search_pages() {
        for address in [
            "https://bandcamp.com/search?q=Night+Drive&item_type=t",
            "https://soundcloud.com/search/sounds?q=Night+Drive",
        ] {
            assert!(store_search_page(address).is_some(), "{address}");
        }
        for address in [
            "http://bandcamp.com/search?q=x",
            "https://someone.bandcamp.com/search?q=x",
            "https://bandcamp.com/api/x",
            "https://soundcloud.com/someone/track",
            "https://user@soundcloud.com/search?q=x",
            "https://soundcloud.com:8443/search?q=x",
            "https://example.com/search?q=x",
            "file:///search",
        ] {
            assert!(store_search_page(address).is_none(), "{address}");
        }
    }

    #[test]
    fn external_url_validation_allows_https_and_blocks_unsafe_schemes_or_chars() {
        assert_eq!(
            validate_external_url(" https://www.discogs.com/release/123 "),
            Ok("https://www.discogs.com/release/123".to_owned())
        );
        for bad in [
            "",
            "http://example.com",
            "file:///C:/Windows/System32/calc.exe",
            "javascript:alert(1)",
            "https://example.com/a b",
            "https://example.com/\nfoo",
            "https://user@example.com",
            "https://localhost/test",
            "https://sub.localhost/test",
            "https://127.0.0.1/release/1",
            "https://example.com:abc/",
            "https://a..b.com/test",
            "https://example.com/a,b",
            "https://example.com/a\"b",
            "https://example.com/a\\b",
        ] {
            assert!(validate_external_url(bad).is_err(), "{bad}");
        }
    }
}

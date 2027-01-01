//! GrandMath Studio: the lessons, in a window of their own. The page gets two commands and
//! nothing else of the system: the scene named at the start, and saving a scene where the
//! learner says.

// No console window next to the app on Windows.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod files;

use std::path::PathBuf;

use files::FileError;
use tauri::webview::NewWindowResponse;
use tauri::{AppHandle, State, Url, WebviewUrl, WebviewWindowBuilder};
use tauri_plugin_dialog::DialogExt as _;

/// The file named on the command line, such as by a double click on a scene.
struct Named(Option<PathBuf>);

/// The text of the scene to show first, if there is one.
#[tauri::command]
fn named_scene(named: State<'_, Named>) -> Result<Option<String>, FileError> {
    named.0.as_deref().map(files::read).transpose()
}

/// Asks where to save, and says whether it was saved.
#[tauri::command]
async fn save_scene(app: AppHandle, name: String, text: String) -> Result<bool, FileError> {
    let (send, mut chosen) = tauri::async_runtime::channel(1);
    let name: String = name
        .chars()
        .filter(|sign| sign.is_alphanumeric() || *sign == '-')
        .take(80)
        .collect();
    app.dialog()
        .file()
        .set_file_name(format!("{name}.scene.json"))
        .add_filter("GrandMath scene", &["json"])
        .save_file(move |path| {
            // The app may be closing.
            send.try_send(path).ok();
        });
    let Some(path) = chosen.recv().await.flatten() else {
        return Ok(false);
    };
    let path = path
        .into_path()
        .map_err(|error| FileError::Write(std::io::Error::other(error)))?;
    files::write(&path, &text).map(|()| true)
}

/// Studio shows its own pages only.
fn is_own(address: &Url) -> bool {
    match address.scheme() {
        "tauri" => true,
        // Windows serves the same pages under this name.
        "http" | "https" if address.host_str() == Some("tauri.localhost") => true,
        "http" => cfg!(debug_assertions) && address.host_str() == Some("localhost"),
        _ => false,
    }
}

fn main() -> Result<(), tauri::Error> {
    let named = std::env::args_os().nth(1).map(PathBuf::from);
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(Named(named))
        .invoke_handler(tauri::generate_handler![named_scene, save_scene])
        .setup(|app| {
            WebviewWindowBuilder::new(app, "studio", WebviewUrl::App("index.html".into()))
                .title("GrandMath Studio")
                .inner_size(1200., 800.)
                .min_inner_size(480., 480.)
                .on_navigation(is_own)
                .on_new_window(|_, _| NewWindowResponse::Deny)
                .build()?;
            Ok(())
        })
        .run(tauri::generate_context!())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_its_own_pages_are_shown() {
        for own in [
            "tauri://localhost/index.html",
            "http://tauri.localhost/#clock",
        ] {
            assert!(is_own(&own.parse().unwrap()), "{own}");
        }
        for other in [
            "https://example.org/",
            "https://tauri.localhost.example.org/",
            "file:///etc/passwd",
            "data:text/html,x",
        ] {
            assert!(!is_own(&other.parse().unwrap()), "{other}");
        }
    }
}

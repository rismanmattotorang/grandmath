//! The GrandMath desktop app: an overlay that links Zed's crates at one pinned commit and
//! starts only the parts GrandMath needs (`SPECS.md`, section 4).

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod arguments;
mod brand;
mod network;
mod parts;

use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::Arc;

use anyhow::{Context as _, Result};
use arguments::{Arguments, USAGE};
use assets::Assets;
use client::{Client, UserStore};
use fs::{Fs, RealFs};
use gm_panel::{Assistant, Atlas, lean::Lens};
use gpui::{
    App, AppContext as _, AsyncApp, BorrowAppContext as _, Bounds, KeyBinding, Menu, MenuItem,
    OsAction, TitlebarOptions, WindowBounds, WindowOptions, px, size,
};
use language::LanguageRegistry;
use network::WithoutZed;
use open_path_prompt::OpenPathPrompt;
use project::{Project, trusted_worktrees};
use reqwest_client::ReqwestClient;
use session::{AppSession, Session};
use settings::{
    DEFAULT_KEYMAP_PATH, KeymapFile, ReduceMotionMode, RegisterSetting, Settings, SettingsContent,
    SettingsStore,
};
use theme::{ActiveTheme as _, GlobalTheme};
use util::ResultExt as _;
use uuid::Uuid;
use workspace::{
    AppState, CloseWindow, MultiWorkspace, NewFile, OpenOptions, Workspace, WorkspaceStore,
};
use zed_actions::Quit;

const NAME: &str = "GrandMath";
const IDENTIFIER: &str = "id.gaussian.grandmath";

fn main() -> ExitCode {
    // The editor starts this program again to talk to Lean.
    if let Some(served) = gm_panel::lean::serve(std::env::args_os().skip(1)) {
        return match served {
            Ok(()) => ExitCode::SUCCESS,
            Err(error) => {
                eprintln!("the connection to Lean ended: {error}");
                ExitCode::FAILURE
            }
        };
    }
    // And to run a local model (GM-LOC-4).
    if let Some(served) = gm_panel::serve_model(std::env::args_os().skip(1)) {
        return match served {
            Ok(()) => ExitCode::SUCCESS,
            Err(error) => {
                eprintln!("the local model ended: {error}");
                ExitCode::FAILURE
            }
        };
    }
    // And from the learner's login shell, to learn the settings there.
    if std::env::args_os()
        .nth(1)
        .is_some_and(|first| first == "--printenv")
    {
        util::shell_env::print_env();
        return ExitCode::SUCCESS;
    }
    let arguments = match Arguments::parse(std::env::args_os().skip(1)) {
        Ok(arguments) => arguments,
        Err(problem) => {
            eprintln!("{problem}\n{USAGE}");
            return ExitCode::from(2);
        }
    };
    match start(arguments) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("GrandMath could not start: {error:#}");
            ExitCode::FAILURE
        }
    }
}

fn start(arguments: Arguments) -> Result<()> {
    prepare_folders(arguments.data_dir)?;
    start_log();

    gpui_platform::application()
        .with_assets(Assets)
        .run(move |cx| {
            // An app that the Finder starts does not know where Lean, Rust and Git are.
            #[cfg(target_os = "macos")]
            if !std::io::IsTerminal::is_terminal(&std::io::stdout()) {
                cx.background_spawn(async {
                    util::load_login_shell_environment().await.log_err();
                })
                .detach();
            }
            if let Err(error) = open(arguments.paths, cx) {
                log::error!("GrandMath could not start: {error:#}");
                eprintln!("GrandMath could not start: {error:#}");
                cx.quit();
            }
        });
    Ok(())
}

fn prepare_folders(data_dir: Option<PathBuf>) -> Result<()> {
    // Must come before anything else reads a path (GM-SHELL-3).
    if let Some(folder) = data_dir {
        let folder = folder
            .to_str()
            .with_context(|| format!("{} is not valid Unicode", folder.display()))?;
        std::fs::create_dir_all(folder).with_context(|| format!("cannot create {folder}"))?;
        paths::set_custom_data_dir(folder);
    }
    for folder in [
        paths::config_dir(),
        paths::database_dir(),
        paths::languages_dir(),
        paths::logs_dir(),
        paths::temp_dir(),
    ] {
        std::fs::create_dir_all(folder)
            .with_context(|| format!("cannot create {}", folder.display()))?;
    }
    Ok(())
}

fn start_log() {
    zlog::init();
    if let Err(error) = zlog::init_output_file(paths::log_file(), Some(paths::old_log_file())) {
        eprintln!("cannot write the log: {error}");
    }
}

/// Starts the kept parts of Zed in the order its own start-up uses, then opens a window.
/// Left out on purpose: sign-in, telemetry, crash upload, Zed's updater and
/// collaboration (GM-SHELL-7).
fn open(paths: Vec<PathBuf>, cx: &mut App) -> Result<()> {
    cx.set_global(db::AppDatabase::new());
    let trusted = workspace::WorkspaceDb::global(cx)
        .fetch_trusted_worktrees()
        .log_err()
        .unwrap_or_default();
    trusted_worktrees::init(trusted, cx);
    release_channel::init(
        release_channel::AppVersion::load(env!("CARGO_PKG_VERSION"), None, None),
        cx,
    );
    cx.set_app_identity(IDENTIFIER, NAME);
    settings::init(cx);

    let fs = RealFs::new(None, cx.background_executor().clone());
    <dyn Fs>::set_global(fs.clone(), cx);
    cx.update_global(|store: &mut SettingsStore, cx| {
        store.update_default_settings(cx, |defaults| {
            let telemetry = defaults.telemetry.get_or_insert_default();
            telemetry.diagnostics = Some(false);
            telemetry.metrics = Some(false);
            // Zed's assistant is not part of GrandMath, and this removes its button for threads
            // from the status bar.
            defaults.project.disable_ai = Some(true.into());
            brand::choose(&mut defaults.theme);
            gm_panel::lean::choose_defaults(defaults);
            parts::choose_defaults(defaults);
        });
        store.watch_settings_files(fs.clone(), cx, |_, result, _| {
            if let Some(error) = result.parse_error() {
                log::error!("the settings file has a mistake: {error}");
            }
        });
    });

    let http = ReqwestClient::user_agent(&format!("{NAME}/{}", env!("CARGO_PKG_VERSION")))?;
    cx.set_http_client(Arc::new(WithoutZed::new(http)));
    let client = Client::production(cx);
    cx.set_http_client(client.http_client());
    Client::set_global(client.clone(), cx);

    let managed_resources = AppState::create_managed_resources(fs.clone(), cx);
    let mut languages = LanguageRegistry::new(cx.background_executor().clone());
    languages.set_language_server_download_dir(paths::languages_dir().clone());
    let languages = Arc::new(languages);
    Project::init(&client, cx);
    client::init(&client, cx);

    let session = cx.foreground_executor().block_on(Session::new(
        Uuid::new_v4().to_string(),
        db::kvp::KeyValueStore::global(cx),
    ));
    let app_state = Arc::new(AppState {
        managed_resources,
        languages: languages.clone(),
        user_store: cx.new(|cx| UserStore::new(client.clone(), cx)),
        workspace_store: cx.new(|cx| WorkspaceStore::new(client.clone(), cx)),
        client,
        fs: fs.clone(),
        build_window_options,
        session: cx.new(|cx| AppSession::new(session, cx)),
    });
    AppState::set_global(app_state.clone(), cx);

    theme_settings::init(theme::LoadThemes::All(Box::new(Assets)), cx);
    Assets.load_fonts(cx)?;
    brand::load(cx)?;
    editor::init(cx);
    workspace::init(app_state.clone(), cx);
    // Before our own panels, because of two bindings for one key the later one wins.
    bind_keys(cx)?;
    languages::init(
        app_state.languages.clone(),
        fs,
        app_state.managed_resources.clone(),
        cx,
    );
    colour_languages(&app_state.languages, cx);
    gm_panel::lean::init(&app_state.languages, cx).map_err(anyhow::Error::msg)?;
    ui_prompt::init(cx);
    parts::init(cx);
    gm_panel::init(cx);

    set_menus(cx);
    follow_reduced_motion(cx);
    prepare_windows(cx);
    open_first_window(paths, app_state, cx);
    cx.activate(true);
    Ok(())
}

/// Code takes its colours from the theme, also after the learner changes it.
fn colour_languages(languages: &Arc<LanguageRegistry>, cx: &mut App) {
    let languages = languages.clone();
    languages.set_theme(cx.theme().clone());
    cx.observe_global::<GlobalTheme>(move |cx| languages.set_theme(cx.theme().clone()))
        .detach();
}

fn bind_keys(cx: &mut App) -> Result<()> {
    // The keymap names actions of parts that GrandMath leaves out; those bindings are
    // skipped and the rest are kept.
    cx.bind_keys(KeymapFile::load_asset_allow_partial_failure(
        DEFAULT_KEYMAP_PATH,
        cx,
    )?);
    let quit = if cfg!(target_os = "macos") {
        "cmd-q"
    } else {
        "ctrl-q"
    };
    cx.bind_keys([KeyBinding::new(quit, Quit, None)]);
    Ok(())
}

fn set_menus(cx: &mut App) {
    cx.set_menus(vec![
        Menu::new(NAME).items([
            MenuItem::action("Check for Updates…", gm_panel::CheckForUpdates),
            MenuItem::separator(),
            MenuItem::action("Settings File…", zed_actions::OpenSettingsFile),
            MenuItem::separator(),
            MenuItem::action("Quit GrandMath", Quit),
        ]),
        Menu::new("File").items([
            MenuItem::action("New", NewFile),
            MenuItem::action("Open…", workspace::Open::default()),
            MenuItem::separator(),
            MenuItem::action("Add Repository…", gm_panel::AddRepository),
            MenuItem::action("Attach Folder…", gm_panel::AttachFolder),
            MenuItem::separator(),
            MenuItem::action("Save", workspace::Save { save_intent: None }),
            MenuItem::action("Close Window", CloseWindow),
        ]),
        Menu::new("Edit").items([
            MenuItem::os_action("Undo", editor::actions::Undo, OsAction::Undo),
            MenuItem::os_action("Redo", editor::actions::Redo, OsAction::Redo),
            MenuItem::separator(),
            MenuItem::os_action("Cut", editor::actions::Cut, OsAction::Cut),
            MenuItem::os_action("Copy", editor::actions::Copy, OsAction::Copy),
            MenuItem::os_action("Paste", editor::actions::Paste, OsAction::Paste),
            MenuItem::separator(),
            MenuItem::action("Find", search::buffer_search::Deploy::find()),
            MenuItem::action("Find in Files", workspace::DeploySearch::default()),
        ]),
        Menu::new("View").items([
            MenuItem::action("Atlas", gm_panel::ToggleAtlas),
            MenuItem::action("Lens", gm_panel::ToggleLens),
            MenuItem::action("Assistant", gm_panel::ToggleAssistant),
            MenuItem::action("Stage", gm_panel::OpenStage),
            MenuItem::separator(),
            MenuItem::action("Files", zed_actions::project_panel::ToggleFocus),
            MenuItem::action("Problems", diagnostics::Deploy),
            MenuItem::action("Terminal", terminal_view::terminal_panel::Toggle),
            MenuItem::separator(),
            MenuItem::action("Animate Declaration", gm_panel::AnimateDeclaration),
            MenuItem::action("Show Connections", gm_panel::ShowConnections),
            MenuItem::action("Translate Rust to Lean", gm_panel::RustToLean),
        ]),
        Menu::new("Go").items([
            MenuItem::action("File…", workspace::ToggleFileFinder::default()),
            MenuItem::action("Line…", editor::actions::ToggleGoToLine),
            MenuItem::action("Name in This File…", zed_actions::outline::ToggleOutline),
            MenuItem::separator(),
            MenuItem::action("Command…", zed_actions::command_palette::Toggle),
        ]),
    ]);
}

fn build_window_options(display: Option<Uuid>, cx: &mut App) -> WindowOptions {
    let display_id = display.and_then(|wanted| {
        cx.displays()
            .into_iter()
            .find(|display| display.uuid().ok() == Some(wanted))
            .map(|display| display.id())
    });
    WindowOptions {
        titlebar: Some(TitlebarOptions {
            title: Some(NAME.into()),
            ..TitlebarOptions::default()
        }),
        window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
            display_id,
            size(px(1280.), px(800.)),
            cx,
        ))),
        display_id,
        app_id: Some(IDENTIFIER.into()),
        icon: brand::window_icon(),
        ..WindowOptions::default()
    }
}

/// The setting `reduce_motion`. Zed's own type for it is in its binary.
#[derive(RegisterSetting)]
struct ReducedMotion(bool);

impl Settings for ReducedMotion {
    fn from_settings(content: &SettingsContent) -> Self {
        Self(content.reduce_motion == Some(ReduceMotionMode::On))
    }
}

/// Lessons show steps without movement when the learner asks for that (GM-A11Y-2).
fn follow_reduced_motion(cx: &mut App) {
    let apply = |cx: &mut App| {
        let reduced = ReducedMotion::get_global(cx).0;
        cx.set_reduce_motion(reduced);
    };
    apply(cx);
    cx.observe_global::<SettingsStore>(apply).detach();
}

/// Adds GrandMath to every window, and asks about unsaved work before one closes.
fn prepare_windows(cx: &mut App) {
    cx.observe_new(|workspace: &mut Workspace, window, cx| {
        let Some(window) = window else { return };
        // For systems without a file dialog of their own. Without it, Open would crash.
        OpenPathPrompt::register(workspace, Some(window), cx);
        OpenPathPrompt::register_new_path(workspace, Some(window), cx);
        // An empty pane would otherwise greet the learner with Zed's name and logo.
        workspace.active_pane().clone().update(cx, |pane, _| {
            pane.set_should_display_welcome_page(false);
        });
        parts::prepare(workspace, window, cx);
        let workspace = cx.entity();
        // The workspace is still being built here.
        window.defer(cx, move |window, cx| {
            workspace.update(cx, |workspace, cx| {
                let handle = cx.entity().downgrade();
                let atlas = cx.new(|cx| Atlas::new(handle, cx));
                workspace.add_panel(atlas, window, cx);
            });
            let lens = cx.new(|cx| Lens::new(&workspace, window, cx));
            workspace.update(cx, |workspace, cx| workspace.add_panel(lens, window, cx));
            let assistant = cx.new(|cx| Assistant::new(&workspace, window, cx));
            workspace.update(cx, |workspace, cx| {
                workspace.add_panel(assistant, window, cx);
            });
            parts::load_panels(&workspace.downgrade(), window, cx);
        });
    })
    .detach();

    cx.observe_new(|_: &mut MultiWorkspace, window, cx| {
        let Some(window) = window else { return };
        let this = cx.entity().downgrade();
        window.on_window_should_close(cx, move |window, cx| {
            this.update(cx, |this, cx| this.close_window(&CloseWindow, window, cx))
                .is_err()
        });
    })
    .detach();

    cx.on_window_closed(|cx, _| {
        if cx.windows().is_empty() {
            cx.quit();
        }
    })
    .detach();

    // Each window asks about its unsaved work; the last one to close ends the app.
    cx.on_action(|_: &Quit, cx| {
        cx.defer(|cx| {
            for window in cx.windows() {
                if let Some(window) = window.downcast::<MultiWorkspace>() {
                    window
                        .update(cx, |this, window, cx| {
                            this.close_window(&CloseWindow, window, cx)
                        })
                        .log_err();
                }
            }
        });
    });
}

fn open_first_window(paths: Vec<PathBuf>, app_state: Arc<AppState>, cx: &mut App) {
    cx.spawn(async move |cx| {
        match open_window(paths, app_state, cx).await {
            // `check_window.py` waits for this line.
            Ok(()) => log::info!("the first window is open"),
            Err(error) => {
                log::error!("the first window could not open: {error:#}");
                cx.update(|cx| cx.quit());
            }
        }
    })
    .detach();
}

/// Opens the given paths, or the first lesson when there are none.
async fn open_window(
    paths: Vec<PathBuf>,
    app_state: Arc<AppState>,
    cx: &mut AsyncApp,
) -> Result<()> {
    let show_lesson = paths.is_empty();
    let opened = cx
        .update(|cx| workspace::open_paths(&paths, app_state, OpenOptions::default(), cx))
        .await?;
    opened.window.update(cx, |_, window, cx| {
        window.activate_window();
        if show_lesson {
            opened.workspace.update(cx, |workspace, cx| {
                gm_panel::open_first_scene(workspace, window, cx);
            });
        }
    })
}

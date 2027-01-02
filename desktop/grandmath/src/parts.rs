//! The parts of Zed's editor that a learner needs around code: the file tree, find, go to a
//! file, line or name, the command palette, the terminal and the list of problems
//! (`SPECS.md`, section 4.1). Zed puts them together in its binary, which cannot be linked.

use gpui::{
    App, AppContext as _, AsyncWindowContext, Context, Entity, TaskExt as _, WeakEntity, Window,
};
use project_panel::ProjectPanel;
use settings::{DockSide, SettingsContent};
use terminal_view::terminal_panel::TerminalPanel;
use util::ResultExt as _;
use workspace::{Event, Pane, Panel, Workspace, with_active_or_new_workspace};
use zed_actions::{OpenSettings, OpenSettingsFile};

/// Zed's own first file carries its name and its themes.
const FIRST_SETTINGS: &str = r#"// Settings of GrandMath. A change counts as soon as the file is saved.
{
  // "system" follows the computer. "light" and "dark" stay as they are.
  "theme": {
    "mode": "system",
    "light": "GrandMath Light",
    "dark": "GrandMath Dark",
  },
  "ui_font_size": 16,
  "buffer_font_size": 15,
  // "on" shows the steps of a lesson without movement.
  "reduce_motion": "off",
}
"#;

/// The Atlas comes first on the left, so the file tree waits there until it is asked for.
pub fn choose_defaults(defaults: &mut SettingsContent) {
    let files = defaults.project_panel.get_or_insert_default();
    files.dock = Some(DockSide::Left);
    files.starts_open = Some(false);
}

pub fn init(cx: &mut App) {
    command_palette::init(cx);
    diagnostics::init(cx);
    file_finder::init(cx);
    go_to_line::init(cx);
    outline::init(cx);
    project_panel::init(cx);
    search::init(cx);
    terminal_view::init(cx);

    // GrandMath has no window for settings. The file explains itself.
    cx.on_action(|_: &OpenSettingsFile, cx| open_settings(cx));
    cx.on_action(|_: &OpenSettings, cx| open_settings(cx));
}

fn open_settings(cx: &mut App) {
    with_active_or_new_workspace(cx, |_, window, cx| {
        workspace::create_and_open_local_file(paths::settings_file(), window, cx, || {
            FIRST_SETTINGS.into()
        })
        .detach_and_log_err(cx);
    });
}

/// Adds the parts to a window that is being built.
pub fn prepare(workspace: &mut Workspace, window: &mut Window, cx: &mut Context<Workspace>) {
    let pane = workspace.active_pane().clone();
    prepare_pane(workspace, &pane, window, cx);
    cx.subscribe_in(&cx.entity(), window, |workspace, _, event, window, cx| {
        if let Event::PaneAdded(pane) = event {
            prepare_pane(workspace, pane, window, cx);
        }
    })
    .detach();

    let find = cx.new(|_| search::search_status_button::SearchButton::new());
    let problems = cx.new(|cx| diagnostics::items::DiagnosticIndicator::new(workspace, cx));
    let cursor = cx.new(|_| go_to_line::cursor_position::CursorPosition::new(workspace));
    workspace.status_bar().update(cx, |bar, cx| {
        bar.add_left_item(find, window, cx);
        bar.add_left_item(problems, window, cx);
        bar.add_right_item(cursor, window, cx);
    });
}

fn prepare_pane(
    workspace: &Workspace,
    pane: &Entity<Pane>,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    let languages = workspace.project().read(cx).languages().clone();
    let bar = pane.read(cx).toolbar().clone();
    bar.update(cx, |bar, cx| {
        let in_file = cx.new(|cx| search::BufferSearchBar::new(Some(languages), window, cx));
        bar.add_item(in_file, window, cx);
        let in_project = cx.new(|_| search::project_search::ProjectSearchBar::new());
        bar.add_item(in_project, window, cx);
        let problems = cx.new(|_| diagnostics::ToolbarControls::new());
        bar.add_item(problems, window, cx);
    });
}

/// The file tree and the terminal remember how they were left, so they load on their own.
pub fn load_panels(workspace: &WeakEntity<Workspace>, window: &Window, cx: &App) {
    let files = workspace.clone();
    window
        .spawn(cx, async move |cx| {
            let panel = ProjectPanel::load(files.clone(), cx.clone()).await;
            add(panel, &files, cx);
        })
        .detach();
    let terminal = workspace.clone();
    window
        .spawn(cx, async move |cx| {
            let panel = TerminalPanel::load(terminal.clone(), cx.clone()).await;
            add(panel, &terminal, cx);
        })
        .detach();
}

fn add<P: Panel>(
    panel: anyhow::Result<Entity<P>>,
    workspace: &WeakEntity<Workspace>,
    cx: &mut AsyncWindowContext,
) {
    let Some(panel) = panel.log_err() else { return };
    workspace
        .update_in(cx, |workspace, window, cx| {
            workspace.add_panel(panel, window, cx);
        })
        .log_err();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_first_settings_file_is_understood() {
        let read = settings::parse_json_with_comments::<SettingsContent>(FIRST_SETTINGS);
        let read = read.unwrap();
        assert!(read.theme.theme.is_some() && read.theme.ui_font_size.is_some());
        assert!(read.reduce_motion.is_some());
    }
}

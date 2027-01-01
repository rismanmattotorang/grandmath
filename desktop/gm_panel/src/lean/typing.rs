//! Unicode input: `\alpha` becomes `α` while typing in a Lean file.

use editor::{Editor, EditorEvent};
use gpui::{App, Context, Window};
use language::Point;

use super::LEAN;

/// No abbreviation is longer than this many characters.
const LONGEST: u32 = 40;

pub(super) fn init(cx: &mut App) {
    cx.observe_new(|_: &mut Editor, window, cx| {
        let Some(window) = window else { return };
        let this = cx.entity();
        cx.subscribe_in(&this, window, |editor, _, event, window, cx| {
            if let EditorEvent::InputHandled { text, .. } = event
                && !text.is_empty()
            {
                expand(editor, window, cx);
            }
        })
        .detach();
    })
    .detach();
}

fn expand(editor: &mut Editor, window: &mut Window, cx: &mut Context<Editor>) {
    let snapshot = editor.display_snapshot(cx);
    // With several cursors, every one would need its own look at its own line.
    let [cursor] = &editor.selections.all::<Point>(&snapshot)[..] else {
        return;
    };
    if !cursor.is_empty() {
        return;
    }
    let buffer = snapshot.buffer_snapshot();
    let end = cursor.head();
    let start = Point::new(end.row, end.column.saturating_sub(LONGEST * 4));
    let start = buffer.clip_point(start, language::Bias::Left);
    let before: String = buffer.text_for_range(start..end).collect();
    let Some(change) = gm_lean::replacement(&before) else {
        return;
    };
    let in_lean = buffer
        .language_at(end)
        .is_some_and(|language| language.name().as_ref() == LEAN);
    if !in_lean {
        return;
    }
    let replaced: usize = before
        .chars()
        .rev()
        .take(change.characters)
        .map(char::len_utf8)
        .sum();
    let Ok(replaced) = u32::try_from(replaced) else {
        return;
    };
    let from = Point::new(end.row, end.column - replaced);
    let cursor = u32::try_from(change.cursor)
        .map_or(from, |cursor| Point::new(from.row, from.column + cursor));
    editor.transact(window, cx, |editor, window, cx| {
        editor.edit([(from..end, change.text)], cx);
        editor.change_selections(Default::default(), window, cx, |selections| {
            selections.select_ranges([cursor..cursor]);
        });
    });
}

// Ported from rvw (local checkout ~/Projects/rvw): crates/rvw-gui/src/text_area/keys.rs, MIT, same author.
// Copied into gm-ui from the b-text spike (removed from the tree; see git history: git show 7932c61:spikes/b-text/FINDINGS.md).
//! The area's actions and their key bindings.

use gpui::{App, actions};

use super::KEY_CONTEXT;

actions!(
    text_area,
    [
        Newline,
        Cancel,
        Left,
        Right,
        Up,
        Down,
        SelectLeft,
        SelectRight,
        SelectUp,
        SelectDown,
        WordLeft,
        WordRight,
        SelectWordLeft,
        SelectWordRight,
        LineStart,
        LineEnd,
        SelectLineStart,
        SelectLineEnd,
        DocStart,
        DocEnd,
        SelectDocStart,
        SelectDocEnd,
        Backspace,
        Delete,
        DeleteWordLeft,
        DeleteWordRight,
        DeleteToLineStart,
        SelectAll,
        Undo,
        Redo,
        Cut,
        Copy,
        Paste,
        ShowCharacterPalette,
    ]
);

/// Registers the area's keys under the `TextArea` key context. Call once
/// at startup. `secondary` is Cmd on macOS and Ctrl elsewhere; where Ctrl
/// already moves by word, line moves use `cmd-` (macOS) and Home/End.
pub fn bind_keys(cx: &mut App) {
    let c = Some(KEY_CONTEXT);
    cx.bind_keys([
        crate::key_binding::bind("enter", Newline, c),
        crate::key_binding::bind("shift-enter", Newline, c),
        crate::key_binding::bind("escape", Cancel, c),
        crate::key_binding::bind("left", Left, c),
        crate::key_binding::bind("right", Right, c),
        crate::key_binding::bind("up", Up, c),
        crate::key_binding::bind("down", Down, c),
        crate::key_binding::bind("shift-left", SelectLeft, c),
        crate::key_binding::bind("shift-right", SelectRight, c),
        crate::key_binding::bind("shift-up", SelectUp, c),
        crate::key_binding::bind("shift-down", SelectDown, c),
        crate::key_binding::bind("alt-left", WordLeft, c),
        crate::key_binding::bind("ctrl-left", WordLeft, c),
        crate::key_binding::bind("alt-right", WordRight, c),
        crate::key_binding::bind("ctrl-right", WordRight, c),
        crate::key_binding::bind("shift-alt-left", SelectWordLeft, c),
        crate::key_binding::bind("shift-ctrl-left", SelectWordLeft, c),
        crate::key_binding::bind("shift-alt-right", SelectWordRight, c),
        crate::key_binding::bind("shift-ctrl-right", SelectWordRight, c),
        crate::key_binding::bind("home", LineStart, c),
        crate::key_binding::bind("end", LineEnd, c),
        crate::key_binding::bind("cmd-left", LineStart, c),
        crate::key_binding::bind("cmd-right", LineEnd, c),
        crate::key_binding::bind("shift-home", SelectLineStart, c),
        crate::key_binding::bind("shift-end", SelectLineEnd, c),
        crate::key_binding::bind("shift-cmd-left", SelectLineStart, c),
        crate::key_binding::bind("shift-cmd-right", SelectLineEnd, c),
        crate::key_binding::bind("secondary-up", DocStart, c),
        crate::key_binding::bind("secondary-down", DocEnd, c),
        crate::key_binding::bind("ctrl-home", DocStart, c),
        crate::key_binding::bind("ctrl-end", DocEnd, c),
        crate::key_binding::bind("secondary-shift-up", SelectDocStart, c),
        crate::key_binding::bind("secondary-shift-down", SelectDocEnd, c),
        crate::key_binding::bind("ctrl-shift-home", SelectDocStart, c),
        crate::key_binding::bind("ctrl-shift-end", SelectDocEnd, c),
        crate::key_binding::bind("backspace", Backspace, c),
        crate::key_binding::bind("delete", Delete, c),
        crate::key_binding::bind("alt-backspace", DeleteWordLeft, c),
        crate::key_binding::bind("ctrl-backspace", DeleteWordLeft, c),
        crate::key_binding::bind("alt-delete", DeleteWordRight, c),
        crate::key_binding::bind("ctrl-delete", DeleteWordRight, c),
        crate::key_binding::bind("cmd-backspace", DeleteToLineStart, c),
        crate::key_binding::bind("secondary-a", SelectAll, c),
        crate::key_binding::bind("secondary-z", Undo, c),
        crate::key_binding::bind("secondary-shift-z", Redo, c),
        crate::key_binding::bind("secondary-y", Redo, c),
        crate::key_binding::bind("secondary-x", Cut, c),
        crate::key_binding::bind("secondary-c", Copy, c),
        crate::key_binding::bind("secondary-v", Paste, c),
        crate::key_binding::bind("ctrl-cmd-space", ShowCharacterPalette, c),
    ]);
}

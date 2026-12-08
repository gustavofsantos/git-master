//! A text box: one line or several, editable or read-only, drawn by GPUI Kit's
//! input. This wrapper keeps the app's small surface over the kit:
//!
//! - its text is read without a window (`text`), and set without one
//!   (`set_text`): the kit's state needs the window, so a new text waits for the
//!   next frame and `text` already answers it;
//! - Escape is a `TextAreaEvent::Cancel` for the owner;
//! - the owner is notified on every change, so `cx.observe` follows typing.
//!
//! The kit's state is made at the first frame or focus, when a window is at
//! hand; until then the box keeps its text, placeholder and lines itself.

use gpui::component::input::{Escape, Input, InputEvent, InputState, Textarea, TextareaState};
use gpui::prelude::FluentBuilder as _;
use gpui::{
    App, AppContext as _, Context, Entity, EventEmitter, FocusHandle, Focusable, FontWeight,
    InteractiveElement, IntoElement, ParentElement, Render, SharedString, Styled, Subscription,
    Window, div, px,
};

use crate::theme;

/// The kit's actions that owners capture to steer a list from its filter box.
pub use gpui::component::input::{Enter as Newline, MoveDown as Down, MoveUp as Up};

pub const BASE_FONT_SIZE: f32 = 12.;
pub const LINE_HEIGHT: f32 = 20.;

/// How the box sets its text. The composer keeps the default; the read-only
/// boxes of the detail panels set their own size, row height and weight.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TextStyle {
    pub size: f32,
    pub line_height: f32,
    pub weight: FontWeight,
    /// The code font instead of the UI font.
    pub mono: bool,
}

impl Default for TextStyle {
    fn default() -> Self {
        Self {
            size: BASE_FONT_SIZE,
            line_height: LINE_HEIGHT,
            weight: FontWeight::NORMAL,
            mono: false,
        }
    }
}

/// What the box asks its owner to do. Typing is read from the box.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextAreaEvent {
    Cancel,
}

/// The kit's state: a one-line input or a multi-line text area.
enum Kit {
    Line(Entity<InputState>),
    Lines(Entity<TextareaState>),
}

pub struct TextArea {
    kit: Option<(Kit, Subscription)>,
    /// The focus the box hands out before the kit's state exists.
    own_focus: FocusHandle,
    text: String,
    /// A text set since the last frame, for the kit's state.
    pending: bool,
    placeholder: SharedString,
    placeholder_pending: bool,
    min_lines: usize,
    max_lines: usize,
    style: TextStyle,
    read_only: bool,
}

impl TextArea {
    pub fn new(placeholder: &str, cx: &mut Context<Self>) -> Self {
        Self {
            kit: None,
            own_focus: cx.focus_handle(),
            text: String::new(),
            pending: false,
            placeholder: placeholder.to_owned().into(),
            placeholder_pending: false,
            min_lines: 3,
            max_lines: 10,
            style: TextStyle::default(),
            read_only: false,
        }
    }

    /// Sets the number of rows the box shows when empty and when full. One and
    /// one makes a one-line field.
    #[must_use]
    pub fn with_lines(mut self, min: usize, max: usize) -> Self {
        self.min_lines = min;
        self.max_lines = max.max(min);
        self
    }

    /// Sets the size, row height, weight and family of the text.
    #[must_use]
    pub fn with_style(mut self, style: TextStyle) -> Self {
        self.style = style;
        self
    }

    /// Makes the box read-only: its text can be selected and copied, it has no
    /// frame and it grows to fit its text.
    #[must_use]
    pub fn read_only(mut self) -> Self {
        self.read_only = true;
        self.min_lines = 1;
        self.max_lines = usize::MAX;
        self
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    /// Replaces the whole content.
    pub fn set_text(&mut self, text: &str, cx: &mut Context<Self>) {
        text.clone_into(&mut self.text);
        self.pending = true;
        cx.notify();
    }

    pub fn clear(&mut self, cx: &mut Context<Self>) {
        self.set_text("", cx);
    }

    /// Changes the text shown while the box is empty.
    pub fn set_placeholder(&mut self, placeholder: &str, cx: &mut Context<Self>) {
        if self.placeholder.as_ref() != placeholder {
            self.placeholder = placeholder.to_owned().into();
            self.placeholder_pending = true;
            cx.notify();
        }
    }

    /// Gives the keyboard to the box.
    pub fn focus(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.ensure_kit(window, cx);
        self.sync(window, cx);
        let handle = self.focus_handle(cx);
        window.focus(&handle, cx);
    }

    fn is_line(&self) -> bool {
        self.max_lines <= 1
    }

    /// Makes the kit's state on first use, with the text and lines kept so far.
    fn ensure_kit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.kit.is_some() {
            return;
        }
        let was_focused = self.own_focus.is_focused(window);
        let text = self.text.clone();
        let placeholder = self.placeholder.clone();
        let (kit, subscription) = if self.is_line() {
            let state = cx.new(|cx| {
                InputState::new(window, cx)
                    .placeholder(placeholder)
                    .default_value(text)
            });
            let subscription = cx.subscribe(&state, |this, state, event: &InputEvent, cx| {
                this.on_kit_event(state.read(cx).value().as_ref(), event, cx);
            });
            (Kit::Line(state), subscription)
        } else {
            let (min, max) = (self.min_lines, self.max_lines);
            let read_only = self.read_only;
            let state = cx.new(|cx| {
                let mut state = TextareaState::new(window, cx)
                    .auto_grow(min, max)
                    .placeholder(placeholder)
                    .default_value(text);
                state.set_readonly(read_only, cx);
                state
            });
            let subscription = cx.subscribe(&state, |this, state, event: &InputEvent, cx| {
                this.on_kit_event(state.read(cx).value().as_ref(), event, cx);
            });
            (Kit::Lines(state), subscription)
        };
        self.kit = Some((kit, subscription));
        self.pending = false;
        self.placeholder_pending = false;
        if was_focused {
            let handle = self.focus_handle(cx);
            window.focus(&handle, cx);
        }
    }

    fn on_kit_event(&mut self, value: &str, event: &InputEvent, cx: &mut Context<Self>) {
        if matches!(event, InputEvent::Change) && self.text != value {
            value.clone_into(&mut self.text);
            cx.notify();
        }
    }

    /// Hands a text or placeholder set since the last frame to the kit's state.
    fn sync(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some((kit, _)) = &self.kit else { return };
        if self.pending {
            self.pending = false;
            let text = self.text.clone();
            match kit {
                Kit::Line(state) => {
                    state.update(cx, |state, cx| state.set_value(text, window, cx));
                }
                Kit::Lines(state) => {
                    state.update(cx, |state, cx| state.set_value(text, window, cx));
                }
            }
        }
        if self.placeholder_pending {
            self.placeholder_pending = false;
            let placeholder = self.placeholder.clone();
            match kit {
                Kit::Line(state) => state.update(cx, |state, cx| {
                    state.set_placeholder(placeholder, window, cx);
                }),
                Kit::Lines(state) => state.update(cx, |state, cx| {
                    state.set_placeholder(placeholder, window, cx);
                }),
            }
        }
    }
}

impl Render for TextArea {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.ensure_kit(window, cx);
        self.sync(window, cx);
        let focused = self.focus_handle(cx).is_focused(window);
        let style = self.style;
        let input = match self.kit.as_ref().map(|(kit, _)| kit) {
            Some(Kit::Line(state)) => Input::new(state).appearance(false).into_any_element(),
            Some(Kit::Lines(state)) => Textarea::new(state)
                .appearance(false)
                .readonly(self.read_only)
                .into_any_element(),
            None => div().into_any_element(),
        };
        div()
            .w_full()
            .font_family(if style.mono {
                theme::code_font()
            } else {
                theme::ui_font()
            })
            .font_weight(style.weight)
            .text_size(px(style.size))
            .line_height(px(style.line_height))
            .text_color(theme::text())
            .on_action(cx.listener(|_, _: &Escape, _, cx| cx.emit(TextAreaEvent::Cancel)))
            // The frame belongs to an editable box: a 1px rule under it whose
            // colour follows focus, so focus never moves the layout.
            .when(!self.read_only, |el| {
                el.px(px(2.))
                    .py(px(4.))
                    .border_b_1()
                    .border_color(if focused {
                        theme::text()
                    } else {
                        theme::muted()
                    })
            })
            .child(input)
    }
}

impl TextArea {
    pub(crate) fn is_focused(&self, window: &Window, cx: &App) -> bool {
        self.focus_handle(cx).is_focused(window)
    }
}

impl EventEmitter<TextAreaEvent> for TextArea {}

impl Focusable for TextArea {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        match self.kit.as_ref().map(|(kit, _)| kit) {
            Some(Kit::Line(state)) => state.read(cx).focus_handle(cx),
            Some(Kit::Lines(state)) => state.read(cx).focus_handle(cx),
            None => self.own_focus.clone(),
        }
    }
}

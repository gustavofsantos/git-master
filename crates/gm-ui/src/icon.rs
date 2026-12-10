//! The Phosphor icons the window draws (MIT, see `assets/icons/LICENSE-phosphor`),
//! painted in the text colour of their parent. Each name has a regular and a
//! fill weight.

use gpui::{Hsla, Pixels, Styled, Svg, px, svg};

/// An icon in a row or a button.
pub const SIZE: Pixels = px(16.);
/// An icon beside small counter text.
pub const SMALL: Pixels = px(14.);

/// Every bundled icon.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Icon {
    CaretDown,
    CaretRight,
    Check,
    Folder,
    GitBranch,
    MagnifyingGlass,
    CheckCircle,
    Minimize,
    Maximize,
    Restore,
    Close,
    Terminal,
    /// A review comment.
    Comment,
    /// A review comment whose last word is an agent's question.
    Question,
    Copy,
    GitDiff,
    History,
    Code,
    TreeStructure,
    SquaresFour,
    Archive,
    Reflog,
    Gear,
    DotsThree,
    Command,
    Shift,
    Return,
    Backspace,
    ArrowUp,
    ArrowDown,
    Plus,
    Lock,
    LockOpen,
    Broom,
    Trash,
}

impl Icon {
    /// Every bundled icon, for the test that checks each one loads.
    #[cfg(test)]
    pub const ALL: &[Icon] = &[
        Self::CaretDown,
        Self::CaretRight,
        Self::Check,
        Self::Folder,
        Self::GitBranch,
        Self::MagnifyingGlass,
        Self::CheckCircle,
        Self::Minimize,
        Self::Maximize,
        Self::Restore,
        Self::Close,
        Self::Terminal,
        Self::Comment,
        Self::Question,
        Self::Copy,
        Self::GitDiff,
        Self::History,
        Self::Code,
        Self::TreeStructure,
        Self::SquaresFour,
        Self::Archive,
        Self::Reflog,
        Self::Gear,
        Self::DotsThree,
        Self::Command,
        Self::Shift,
        Self::Return,
        Self::Backspace,
        Self::ArrowUp,
        Self::ArrowDown,
        Self::Plus,
        Self::Lock,
        Self::LockOpen,
        Self::Broom,
        Self::Trash,
    ];

    fn name(self) -> &'static str {
        match self {
            Self::Maximize => "square",
            Self::CaretDown => "caret-down",
            Self::CaretRight => "caret-right",
            Self::Check => "check",
            Self::Folder => "folder",
            Self::GitBranch => "git-branch",
            Self::MagnifyingGlass => "magnifying-glass",
            Self::CheckCircle => "check-circle",
            Self::Minimize => "minus",
            Self::Restore => "copy",
            Self::Close => "x",
            Self::Terminal => "terminal",
            Self::Comment => "chat-circle",
            Self::Question => "question",
            Self::Copy => "copy",
            Self::GitDiff => "git-diff",
            Self::History => "clock-counter-clockwise",
            Self::Code => "code",
            Self::TreeStructure => "tree-structure",
            Self::SquaresFour => "squares-four",
            Self::Archive => "archive",
            Self::Reflog => "clock-clockwise",
            Self::Gear => "gear",
            Self::DotsThree => "dots-three",
            Self::Command => "command",
            Self::Shift => "arrow-fat-up",
            Self::Return => "arrow-elbow-down-left",
            Self::Backspace => "backspace",
            Self::ArrowUp => "arrow-up",
            Self::ArrowDown => "arrow-down",
            Self::Plus => "plus",
            Self::Lock => "lock",
            Self::LockOpen => "lock-open",
            Self::Broom => "broom",
            Self::Trash => "trash",
        }
    }

    /// Asset path of the regular weight.
    pub fn path(self) -> String {
        format!("icons/{}.svg", self.name())
    }

    /// Asset path of the fill weight, for active or checked states.
    pub fn fill_path(self) -> String {
        format!("icons/{}-fill.svg", self.name())
    }
}

/// The icon as an element of `size`, painted in `colour`.
pub fn view(icon: Icon, size: Pixels, colour: Hsla) -> Svg {
    svg()
        .path(icon.path())
        .size(size)
        .flex_none()
        .text_color(colour)
}

/// The fill weight of the icon.
pub fn filled(icon: Icon, size: Pixels, colour: Hsla) -> Svg {
    svg()
        .path(icon.fill_path())
        .size(size)
        .flex_none()
        .text_color(colour)
}

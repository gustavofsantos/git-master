//! The bundled assets: the Phosphor icons, embedded in the binary so the
//! window never reads a file from disk at runtime.

use std::borrow::Cow;

use gpui::{AssetSource, Result, SharedString};

/// Embeds `assets/icons/<name>.svg` as `("icons/<name>.svg", bytes)`.
macro_rules! icons {
    ($($name:literal),* $(,)?) => {
        &[$((
            concat!("icons/", $name, ".svg"),
            include_bytes!(concat!("../assets/icons/", $name, ".svg")) as &[u8],
        )),*]
    };
}

const ICONS: &[(&str, &[u8])] = icons![
    "check-square",
    "check-square-fill",
    "square",
    "square-fill",
    "caret-down",
    "caret-down-fill",
    "caret-right",
    "caret-right-fill",
    "check",
    "check-fill",
    "folder",
    "folder-fill",
    "git-branch",
    "git-branch-fill",
    "arrow-up",
    "arrow-up-fill",
    "arrow-down",
    "arrow-down-fill",
    "magnifying-glass",
    "magnifying-glass-fill",
    "warning",
    "warning-fill",
    "check-circle",
    "check-circle-fill",
    "minus",
    "minus-fill",
    "copy",
    "copy-fill",
    "x",
    "x-fill",
    "terminal",
    "terminal-fill",
    "chat-circle",
    "chat-circle-fill",
    "question",
    "question-fill",
    "git-diff",
    "git-diff-fill",
    "clock-counter-clockwise",
    "clock-counter-clockwise-fill",
    "code",
    "code-fill",
    "tree-structure",
    "tree-structure-fill",
    "squares-four",
    "squares-four-fill",
    "archive",
    "archive-fill",
    "clock-clockwise",
    "clock-clockwise-fill",
    "gear",
    "gear-fill",
    "dots-three",
    "dots-three-fill",
    "command",
    "command-fill",
    "arrow-fat-up",
    "arrow-fat-up-fill",
    "arrow-elbow-down-left",
    "arrow-elbow-down-left-fill",
    "backspace",
    "backspace-fill",
    "plus",
    "plus-fill",
    "lock",
    "lock-fill",
    "broom",
    "broom-fill",
    "trash",
    "trash-fill",
    "lock-open",
    "lock-open-fill",
];

/// The app icon in both themes, as the PNG sizes the welcome screen draws.
const BRAND: &[(&str, &[u8])] = &[
    (
        "brand/gitmaster-dark-256.png",
        include_bytes!("../../../assets/icons/png/dark/gitmaster-256.png") as &[u8],
    ),
    (
        "brand/gitmaster-light-256.png",
        include_bytes!("../../../assets/icons/png/light/gitmaster-256.png") as &[u8],
    ),
];

/// Ours first; GPUI Kit's own icons (its search field, its menus) after them.
pub struct Assets;

impl AssetSource for Assets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        let ours = ICONS
            .iter()
            .chain(BRAND)
            .find(|(name, _)| *name == path)
            .map(|(_, bytes)| Cow::Borrowed(*bytes));
        match ours {
            Some(bytes) => Ok(Some(bytes)),
            // The kit says a missing file is an error; ours says nothing is there.
            None => Ok(gpui::assets::Assets.load(path).ok().flatten()),
        }
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        let mut names: Vec<SharedString> = ICONS
            .iter()
            .filter(|(name, _)| name.starts_with(path))
            .map(|(name, _)| SharedString::from(*name))
            .collect();
        names.extend(gpui::assets::Assets.list(path)?);
        Ok(names)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::icon::Icon;

    #[test]
    fn every_icon_loads_in_both_weights_and_is_svg() {
        for icon in Icon::ALL {
            for path in [icon.path(), icon.fill_path()] {
                let bytes = Assets
                    .load(&path)
                    .unwrap()
                    .unwrap_or_else(|| panic!("{path} missing"));
                assert!(bytes.starts_with(b"<svg"), "{path} is not an svg");
            }
        }
        assert!(Assets.load("icons/missing.svg").unwrap().is_none());
    }

    #[test]
    fn both_app_icons_load_as_png() {
        for path in [
            "brand/gitmaster-dark-256.png",
            "brand/gitmaster-light-256.png",
        ] {
            let bytes = Assets
                .load(path)
                .unwrap()
                .unwrap_or_else(|| panic!("{path} missing"));
            assert!(bytes.starts_with(b"\x89PNG"), "{path} is not a png");
        }
    }
}

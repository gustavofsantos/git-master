//! Key bindings with the `secondary-` modifier: `cmd` on macOS, `ctrl` elsewhere.
//!
//! GPUI's `KeyBinding::new` takes only explicit modifiers; `secondary-` is resolved
//! here, once per distinct string, so the binding tables keep one spelling for
//! every platform.

use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

use gpui::{Action, KeyBinding};

/// A key binding whose keys may use `secondary-`.
pub fn bind<A: Action>(keys: &'static str, action: A, context: Option<&str>) -> KeyBinding {
    KeyBinding::new(resolve(keys), action, context)
}

/// `keys` with `secondary-` replaced by this platform's modifier.
pub fn resolve(keys: &'static str) -> &'static str {
    if !keys.contains("secondary-") {
        return keys;
    }
    static RESOLVED: OnceLock<Mutex<HashMap<&'static str, &'static str>>> = OnceLock::new();
    let mut resolved = RESOLVED
        .get_or_init(Mutex::default)
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    resolved.entry(keys).or_insert_with(|| {
        let modifier = if cfg!(target_os = "macos") {
            "cmd-"
        } else {
            "ctrl-"
        };
        // Bindings are made once at startup from a fixed table; each distinct string
        // is leaked once, never per call.
        Box::leak(keys.replace("secondary-", modifier).into_boxed_str())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn secondary_becomes_the_platform_modifier_and_other_keys_are_kept() {
        let expected = if cfg!(target_os = "macos") {
            "cmd-shift-k"
        } else {
            "ctrl-shift-k"
        };
        assert_eq!(resolve("secondary-shift-k"), expected);
        assert_eq!(resolve("alt-j"), "alt-j");
        assert!(std::ptr::eq(resolve("secondary-k"), resolve("secondary-k")));
    }
}

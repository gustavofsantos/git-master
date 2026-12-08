//! The checked-out branch's standing against its upstream, and when the window fetches by
//! itself. Push, Pull and Fetch run from the palette and the branch menu (v2: the title bar
//! shows only "↑N"); this file decides nothing about labels.

use std::time::Duration;

use crate::action_registry::Action;

/// How often the window fetches by itself while a repository with an upstream is open.
pub(crate) const BACKGROUND_FETCH: Duration = Duration::from_mins(10);

/// The branch's standing as the status reports it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Standing<'a> {
    pub(crate) branch: Option<&'a str>,
    pub(crate) upstream: Option<&'a str>,
    pub(crate) ahead: u32,
    pub(crate) behind: u32,
    /// The remote operation in flight, if any.
    pub(crate) running: Option<Action>,
}

/// Whether the background fetch may run now: a branch with an upstream, a repository open
/// and nothing remote in flight.
#[must_use]
pub(crate) fn background_fetch_due(standing: Standing<'_>, repo_open: bool) -> bool {
    repo_open && standing.upstream.is_some() && standing.running.is_none()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn standing(ahead: u32, behind: u32) -> Standing<'static> {
        Standing {
            branch: Some("main"),
            upstream: Some("origin/main"),
            ahead,
            behind,
            running: None,
        }
    }

    #[test]
    fn the_background_fetch_waits_for_a_running_operation_and_an_open_repository() {
        let running = Standing {
            running: Some(Action::Pull),
            ..standing(1, 1)
        };
        assert!(!background_fetch_due(running, true));
        assert!(background_fetch_due(standing(0, 0), true));
        assert!(!background_fetch_due(standing(0, 0), false));
        let unpublished = Standing {
            upstream: None,
            ..standing(0, 0)
        };
        assert!(!background_fetch_due(unpublished, true));
    }
}

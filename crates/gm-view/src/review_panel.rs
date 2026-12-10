//! The Review panel beside the diff on the Changes page (docs/guide/review.md, "Agent
//! reviewers"): what the agent reviewers said of the branch's change, worst first, and the
//! comments that are not resolved, the findings with the highest severity first. Pure, so every
//! rule is tested without a window.

use gm_schema::{
    PlacedThread, ReviewPlacement, ReviewSnapshot, ReviewStatus, ReviewVerdict, Reviewer, Severity,
    VerdictStatus,
};

/// One verdict as the panel draws it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VerdictRow<'a> {
    /// The reviewer's title, or its name when it has none or no longer exists.
    pub title: String,
    pub verdict: &'a ReviewVerdict,
    /// `false` when the change has moved on since the verdict: its content or its base differ.
    pub current: bool,
}

/// The verdicts on `branch`, risks first, then attention, then passes, each group by title.
/// A verdict is current when `now` is the change it judged; with no `now` to compare (it could
/// not be read), every verdict reads as current.
#[must_use]
pub fn verdict_rows<'a>(
    verdicts: &'a [ReviewVerdict],
    reviewers: &[Reviewer],
    now: Option<&ReviewSnapshot>,
    branch: &str,
) -> Vec<VerdictRow<'a>> {
    let mut rows: Vec<VerdictRow<'a>> = verdicts
        .iter()
        .filter(|verdict| verdict.snapshot.branch.as_deref() == Some(branch))
        .map(|verdict| VerdictRow {
            title: reviewers
                .iter()
                .find(|reviewer| reviewer.name == verdict.reviewer)
                .map(|reviewer| reviewer.title.trim())
                .filter(|title| !title.is_empty())
                .unwrap_or(&verdict.reviewer)
                .to_owned(),
            verdict,
            current: now.is_none_or(|now| now.same_change(&verdict.snapshot)),
        })
        .collect();
    rows.sort_by(|a, b| {
        rank(a.verdict.status)
            .cmp(&rank(b.verdict.status))
            .then_with(|| a.title.cmp(&b.title))
    });
    rows
}

fn rank(status: VerdictStatus) -> u8 {
    match status {
        VerdictStatus::Risk => 0,
        VerdictStatus::Attention => 1,
        VerdictStatus::Pass => 2,
    }
}

/// "1 risk · 2 attention · 3 pass", the counts that are not zero; `None` with no verdict.
#[must_use]
pub fn tally(rows: &[VerdictRow<'_>]) -> Option<String> {
    let parts: Vec<String> = [
        (VerdictStatus::Risk, "risk"),
        (VerdictStatus::Attention, "attention"),
        (VerdictStatus::Pass, "pass"),
    ]
    .into_iter()
    .filter_map(|(status, word)| {
        let count = rows.iter().filter(|r| r.verdict.status == status).count();
        (count > 0).then(|| format!("{count} {word}"))
    })
    .collect();
    (!parts.is_empty()).then(|| parts.join(" · "))
}

/// The worst verdict among `rows`, for the colour of the header's link.
#[must_use]
pub fn worst(rows: &[VerdictRow<'_>]) -> Option<VerdictStatus> {
    rows.iter()
        .map(|row| row.verdict.status)
        .min_by_key(|s| rank(*s))
}

/// The comments of `threads` that are not resolved: high, medium and low findings first, then
/// the comments with no severity, each group in the order `threads` has them.
#[must_use]
pub fn open_comments<'a>(threads: &[&'a PlacedThread]) -> Vec<&'a PlacedThread> {
    let mut open: Vec<&'a PlacedThread> = threads
        .iter()
        .copied()
        .filter(|placed| placed.thread.status != ReviewStatus::Resolved)
        .collect();
    open.sort_by_key(|placed| severity_rank(placed.thread.severity));
    open
}

fn severity_rank(severity: Option<Severity>) -> u8 {
    match severity {
        Some(Severity::High) => 0,
        Some(Severity::Medium) => 1,
        Some(Severity::Low) => 2,
        None => 3,
    }
}

/// The highest severity of the open findings on `path`, for the mark of its row in the file
/// list; `None` when it has none.
#[must_use]
pub fn file_severity(threads: &[PlacedThread], path: &str) -> Option<Severity> {
    threads
        .iter()
        .filter(|placed| {
            placed.thread.status != ReviewStatus::Resolved && placed.thread.anchor.path == path
        })
        .filter_map(|placed| placed.thread.severity)
        .min_by_key(|severity| severity_rank(Some(*severity)))
}

/// Whether a comment is outdated: the lines it was written on are gone, so no diff shows it and
/// only the panel (or the Review tab) can resolve it.
#[must_use]
pub fn is_outdated(placed: &PlacedThread) -> bool {
    placed.placement == ReviewPlacement::Outdated
}

/// The ids of the comments of `threads` that are outdated and not resolved, in their order:
/// what "Resolve outdated" resolves.
#[must_use]
pub fn outdated_open(threads: &[&PlacedThread]) -> Vec<u64> {
    threads
        .iter()
        .filter(|placed| placed.thread.status != ReviewStatus::Resolved && is_outdated(placed))
        .map(|placed| placed.thread.id)
        .collect()
}

/// Whether the panel has anything to show: a verdict, a finding that is not resolved, or an
/// open comment that is outdated (no diff shows it, so the panel is where it is resolved).
#[must_use]
pub fn has_content(rows: &[VerdictRow<'_>], open: &[&PlacedThread]) -> bool {
    !rows.is_empty()
        || open
            .iter()
            .any(|placed| placed.thread.severity.is_some() || is_outdated(placed))
}

/// The label of a severity as the panel shows it.
#[must_use]
pub fn severity_label(severity: Severity) -> &'static str {
    match severity {
        Severity::High => "High",
        Severity::Medium => "Medium",
        Severity::Low => "Low",
    }
}

/// The first line of a comment, for its row.
#[must_use]
pub fn first_line(body: &str) -> &str {
    body.lines()
        .find(|line| !line.trim().is_empty())
        .unwrap_or("")
        .trim()
}

#[cfg(test)]
mod tests {
    use super::*;
    use gm_schema::{ReviewAnchor, ReviewThread};

    fn snapshot(branch: &str, tree: &str) -> ReviewSnapshot {
        ReviewSnapshot {
            branch: Some(branch.to_owned()),
            head: Some("h".to_owned()),
            base_ref: Some("main".to_owned()),
            base: Some("b".to_owned()),
            tree: tree.to_owned(),
        }
    }

    fn verdict(reviewer: &str, status: VerdictStatus, branch: &str, tree: &str) -> ReviewVerdict {
        ReviewVerdict {
            reviewer: reviewer.to_owned(),
            author: format!("agent:coder/{reviewer}"),
            status,
            summary: "Checked.".to_owned(),
            snapshot: snapshot(branch, tree),
            created_at: 1,
        }
    }

    fn reviewer(name: &str, title: &str) -> Reviewer {
        Reviewer {
            name: name.to_owned(),
            title: title.to_owned(),
            description: String::new(),
        }
    }

    #[test]
    fn verdicts_of_the_branch_come_worst_first_with_their_titles() {
        let verdicts = [
            verdict("money", VerdictStatus::Pass, "topic", "t1"),
            verdict("dupes", VerdictStatus::Risk, "topic", "t1"),
            verdict("other", VerdictStatus::Risk, "main", "t1"),
            verdict("cache", VerdictStatus::Attention, "topic", "t0"),
        ];
        let reviewers = [
            reviewer("dupes", "Duplicate processing"),
            reviewer("money", ""),
        ];
        let now = snapshot("topic", "t1");
        let rows = verdict_rows(&verdicts, &reviewers, Some(&now), "topic");
        let titles: Vec<&str> = rows.iter().map(|r| r.title.as_str()).collect();
        assert_eq!(titles, ["Duplicate processing", "cache", "money"]);
        let current: Vec<bool> = rows.iter().map(|r| r.current).collect();
        assert_eq!(current, [true, false, true]);
        assert_eq!(
            tally(&rows).as_deref(),
            Some("1 risk · 1 attention · 1 pass")
        );
        assert_eq!(worst(&rows), Some(VerdictStatus::Risk));
        assert!(tally(&[]).is_none());
    }

    #[test]
    fn without_the_change_now_every_verdict_reads_current() {
        let verdicts = [verdict("money", VerdictStatus::Pass, "topic", "t0")];
        let rows = verdict_rows(&verdicts, &[], None, "topic");
        assert!(rows[0].current);
    }

    fn placed(
        id: u64,
        path: &str,
        status: ReviewStatus,
        severity: Option<Severity>,
    ) -> PlacedThread {
        PlacedThread {
            thread: ReviewThread {
                id,
                anchor: ReviewAnchor {
                    path: path.into(),
                    start_line: 1,
                    end_line: 1,
                    lines: vec!["let a = 1;".into()],
                    before: Vec::new(),
                    after: Vec::new(),
                    commit: None,
                    branch: Some("topic".into()),
                },
                status,
                author: "human".into(),
                body: "Why one?".into(),
                created_at: 0,
                replies: Vec::new(),
                severity,
            },
            placement: ReviewPlacement::Outdated,
            now: Vec::new(),
        }
    }

    #[test]
    fn open_comments_put_findings_first_by_severity() {
        let all = [
            placed(1, "a.rs", ReviewStatus::Open, None),
            placed(2, "a.rs", ReviewStatus::Open, Some(Severity::Low)),
            placed(3, "b.rs", ReviewStatus::Handled, Some(Severity::High)),
            placed(4, "b.rs", ReviewStatus::Resolved, Some(Severity::High)),
            placed(5, "a.rs", ReviewStatus::Open, Some(Severity::Medium)),
        ];
        let threads: Vec<&PlacedThread> = all.iter().collect();
        let ids: Vec<u64> = open_comments(&threads)
            .iter()
            .map(|p| p.thread.id)
            .collect();
        assert_eq!(ids, [3, 5, 2, 1]);
        assert_eq!(file_severity(&all, "a.rs"), Some(Severity::Medium));
        assert_eq!(file_severity(&all, "b.rs"), Some(Severity::High));
        assert_eq!(file_severity(&all, "c.rs"), None);
        assert!(has_content(&[], &open_comments(&threads)));
    }

    #[test]
    fn an_open_outdated_comment_shows_the_panel_and_is_resolved_in_bulk() {
        let mut placed_at = placed(1, "a.rs", ReviewStatus::Open, None);
        placed_at.placement = ReviewPlacement::At { start: 1, end: 1 };
        let all = [
            placed_at,
            placed(2, "a.rs", ReviewStatus::Open, None),
            placed(3, "b.rs", ReviewStatus::Handled, Some(Severity::High)),
            placed(4, "b.rs", ReviewStatus::Resolved, Some(Severity::High)),
        ];
        let threads: Vec<&PlacedThread> = all.iter().collect();
        // A comment on lines still there, with no severity: the diff shows it, not the panel.
        assert!(!has_content(&[], &open_comments(&threads[..1])));
        // An outdated one, even with no severity: only the panel can show it.
        assert!(has_content(&[], &open_comments(&threads[1..2])));
        assert_eq!(outdated_open(&threads), [2, 3]);
        assert!(outdated_open(&threads[..1]).is_empty());
    }

    #[test]
    fn a_row_shows_the_first_line_with_text() {
        assert_eq!(first_line("\n  Rounds twice.\nSecond."), "Rounds twice.");
        assert_eq!(first_line(""), "");
    }
}

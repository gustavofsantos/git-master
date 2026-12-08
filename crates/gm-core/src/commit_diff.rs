//! The diffs of every file of one commit (H4c): one read of the whole commit's
//! patch, split into one section per file. The split and the parse are pure;
//! the adapter starts git. The read runs on a thread of its own, and its answer
//! is dropped when a newer request superseded it.

use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use gm_schema::{CommitFile, FileDiff, LineKind, OperationId};

use crate::diff::parse_unified;
use crate::port::{GitError, StackRead};

/// One whole-commit read, run on a thread of its own. `stop` is shared with the
/// engine, which sets it when the read is superseded.
pub struct StackJob {
    pub id: OperationId,
    pub read: StackRead,
    pub stop: Arc<AtomicBool>,
}

/// What a stack job answers. A failure carries git's own message.
pub struct StackReport {
    pub id: OperationId,
    pub outcome: Result<Vec<FileDiff>, String>,
}

impl StackJob {
    /// Runs the read to its end, or to the stop request.
    #[must_use]
    pub fn run(self) -> StackReport {
        let outcome = (self.read)(&self.stop).map_err(|error| error.0);
        StackReport {
            id: self.id,
            outcome,
        }
    }
}

/// Splits the output of `git show --format= --patch` into one section per file.
/// A section starts at a line that begins with `diff --git `. No other line can
/// begin that way: every line of a hunk begins with ` `, `+`, `-` or `\`. Text
/// before the first section is dropped.
#[must_use]
pub fn split_sections(raw: &[u8]) -> Vec<&[u8]> {
    let mut starts = Vec::new();
    let mut at = 0;
    while at < raw.len() {
        if raw[at..].starts_with(b"diff --git ") {
            starts.push(at);
        }
        match raw[at..].iter().position(|byte| *byte == b'\n') {
            Some(end) => at += end + 1,
            None => break,
        }
    }
    starts
        .iter()
        .enumerate()
        .map(|(i, &start)| {
            let end = starts.get(i + 1).copied().unwrap_or(raw.len());
            &raw[start..end]
        })
        .collect()
}

/// Parses the whole-commit patch into one `FileDiff` per listed file, in the
/// order of `files`. Git's patch lists the files in the same order as its
/// `--raw` listing, so the first section belongs to the first file. The patch
/// may hold more files than `files` (the detail lists the first
/// `DETAIL_FILE_LIMIT`); those are not parsed.
pub fn parse_stack(files: &[CommitFile], raw: &[u8]) -> Result<Vec<FileDiff>, GitError> {
    let sections = split_sections(raw);
    if sections.len() < files.len() {
        return Err(GitError(format!(
            "git printed {} file sections for {} files",
            sections.len(),
            files.len()
        )));
    }
    files
        .iter()
        .zip(sections)
        .map(|(file, section)| parse_unified(&file.path, section))
        .collect()
}

/// The lines of the new side that each hunk of `diff` added, as `-L` ranges for `git blame`,
/// one per hunk with added lines, with the index of its hunk.
#[must_use]
pub fn added_ranges(diff: &FileDiff) -> Vec<(usize, u32, u32)> {
    diff.hunks
        .iter()
        .enumerate()
        .filter_map(|(index, hunk)| {
            let added = hunk
                .lines
                .iter()
                .filter(|line| line.kind == LineKind::Added)
                .filter_map(|line| line.new_no);
            let (first, last) = added.fold(None, |range: Option<(u32, u32)>, no| {
                Some(range.map_or((no, no), |(a, b)| (a.min(no), b.max(no))))
            })?;
            Some((index, first, last))
        })
        .collect()
}

/// Gives each hunk of `diff` the commit that wrote most of its added lines, from the output
/// of `git blame --porcelain` run with the `-L` ranges of `added_ranges`, in that order. A line
/// git marks `boundary` was written before the range and counts for no commit. Ties go to the
/// newer line's commit, which comes later in the output.
pub fn attribute_hunks(diff: &mut FileDiff, ranges: &[(usize, u32, u32)], porcelain: &str) {
    use std::collections::{HashMap, HashSet};
    let mut boundary: HashSet<&str> = HashSet::new();
    let mut lines: Vec<(&str, u32)> = Vec::new();
    let mut current: Option<&str> = None;
    for row in porcelain.lines() {
        if row.starts_with('\t') {
            continue;
        }
        let mut words = row.split(' ');
        let first = words.next().unwrap_or_default();
        if first.len() == 40 && first.bytes().all(|b| b.is_ascii_hexdigit()) {
            let final_no = words.nth(1).and_then(|n| n.parse().ok());
            current = Some(first);
            if let Some(no) = final_no {
                lines.push((first, no));
            }
        } else if first == "boundary" {
            if let Some(commit) = current {
                boundary.insert(commit);
            }
        }
    }
    for (hunk, start, end) in ranges {
        let mut counts: HashMap<&str, usize> = HashMap::new();
        let mut best: Option<(&str, usize)> = None;
        for (commit, no) in &lines {
            if no < start || no > end || boundary.contains(commit) {
                continue;
            }
            let count = counts.entry(commit).or_default();
            *count += 1;
            if best.is_none_or(|(_, most)| *count >= most) {
                best = Some((commit, *count));
            }
        }
        if let (Some(target), Some((commit, _))) = (diff.hunks.get_mut(*hunk), best) {
            target.commit = Some(commit[..7].to_owned());
        }
    }
}

#[cfg(test)]
mod tests {
    use gm_schema::Change;

    use super::*;

    const TWO_FILES: &str = "\
diff --git a/a.txt b/a.txt
index 1111111..2222222 100644
--- a/a.txt
+++ b/a.txt
@@ -1,2 +1,2 @@
 keep
-old
+new
diff --git a/b.txt b/b.txt
new file mode 100644
index 0000000..3333333
--- /dev/null
+++ b/b.txt
@@ -0,0 +1 @@
+diff --git a/x b/x
";

    fn file(path: &str) -> CommitFile {
        CommitFile {
            path: path.into(),
            old_path: None,
            change: Change::Modified,
            added: 1,
            deleted: 1,
            binary: false,
        }
    }

    #[test]
    fn each_file_starts_a_section_and_a_body_line_does_not() {
        let sections = split_sections(TWO_FILES.as_bytes());
        assert_eq!(sections.len(), 2);
        assert!(sections[0].starts_with(b"diff --git a/a.txt"));
        assert!(sections[1].starts_with(b"diff --git a/b.txt"));
        assert!(sections[1].ends_with(b"+diff --git a/x b/x\n"));
    }

    #[test]
    fn text_before_the_first_file_is_dropped() {
        let raw = format!("\n\n{TWO_FILES}");
        assert_eq!(split_sections(raw.as_bytes()).len(), 2);
        assert_eq!(split_sections(b""), Vec::<&[u8]>::new());
    }

    #[test]
    fn parse_stack_gives_each_listed_file_its_own_hunks_in_order() {
        let files = [file("a.txt"), file("b.txt")];
        let diffs = parse_stack(&files, TWO_FILES.as_bytes()).unwrap();
        assert_eq!(diffs.len(), 2);
        assert_eq!(diffs[0].path, "a.txt");
        assert_eq!(diffs[0].hunks.len(), 1);
        assert_eq!(diffs[1].path, "b.txt");
        assert_eq!(diffs[1].hunks.len(), 1);
        assert_eq!(diffs[1].hunks[0].lines[0].text, "diff --git a/x b/x");
    }

    #[test]
    fn each_hunk_takes_the_commit_that_wrote_most_of_its_added_lines() {
        let files = [file("a.txt"), file("b.txt")];
        let mut diffs = parse_stack(&files, TWO_FILES.as_bytes()).unwrap();
        let ranges = added_ranges(&diffs[0]);
        assert_eq!(ranges, vec![(0, 2, 2)]);
        let a = "a".repeat(40);
        let b = "b".repeat(40);
        let porcelain = format!(
            "{b} 1 1 1\nboundary\nfilename a.txt\n\tkeep\n{a} 2 2 1\nauthor x\nfilename a.txt\n\tnew\n"
        );
        attribute_hunks(&mut diffs[0], &ranges, &porcelain);
        assert_eq!(diffs[0].hunks[0].commit.as_deref(), Some("aaaaaaa"));
    }

    #[test]
    fn a_hunk_written_before_the_range_has_no_commit() {
        let files = [file("a.txt")];
        let mut diffs = parse_stack(&files, TWO_FILES.as_bytes()).unwrap();
        let ranges = added_ranges(&diffs[0]);
        let b = "b".repeat(40);
        let porcelain = format!("{b} 2 2 1\nboundary\nfilename a.txt\n\tnew\n");
        attribute_hunks(&mut diffs[0], &ranges, &porcelain);
        assert_eq!(diffs[0].hunks[0].commit, None);
    }

    #[test]
    fn parse_stack_stops_at_the_listed_files() {
        let diffs = parse_stack(&[file("a.txt")], TWO_FILES.as_bytes()).unwrap();
        assert_eq!(diffs.len(), 1);
    }

    #[test]
    fn parse_stack_refuses_a_patch_with_fewer_files_than_listed() {
        let files = [file("a.txt"), file("b.txt"), file("c.txt")];
        let error = parse_stack(&files, TWO_FILES.as_bytes()).unwrap_err();
        assert!(
            error.0.contains("2 file sections for 3 files"),
            "{}",
            error.0
        );
    }
}

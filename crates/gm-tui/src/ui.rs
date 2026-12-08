//! The companion's state and its actions (`ARCHITECTURE.md`, Front ends): the screen
//! stack, the overlays, the input through the navigator's key maps, and every action by its
//! name. A key, a click and a menu entry only name an action; the action finds its target
//! under the cursor or in the selection. Nothing here draws or touches the terminal.

use std::collections::{BTreeSet, HashMap, VecDeque};
use std::time::{Duration, Instant};

use gm_schema::{
    CommandKind, Event, HistoryScope, LineKind, OperationId, OperationState, RepoStatus,
    StageTarget,
};
use gm_view::diff_rows::{Layout, Row as DiffRow};
use ratatui::crossterm::event::{KeyEvent, KeyEventKind, MouseButton, MouseEvent, MouseEventKind};
use ratatui::layout::{Position, Rect};

use crate::blame_screens;
use crate::commands::{CommandList, Target, update_summary};
use crate::composer::Composer;
use crate::data::{
    ColorJob, ColorTarget, FileText, Group, Repo, blame_color_job, diff_color_jobs, split_colors,
};
use crate::diff_screen::{self, DiffKind};
use crate::history_screens::{self, HistoryList, Keep, Walk};
use crate::nav::Mode;
use crate::nav::action::{Behavior, Registry};
use crate::nav::defaults;
use crate::nav::input::{Input, Outcome};
use crate::nav::keys::{Code, Key};
use crate::nav::prompt::{Answer, Guard};
use crate::nav::sections::Tree;
use crate::nav::stack::{Addressed, Stack};
use crate::picker::Picker;
use crate::spinner::Spinner;
use crate::status::{self, Item, line_of};

pub(crate) mod merge;
pub(crate) use merge::{Columns, Merge, MergeRead};
mod review;

/// Smaller than this, only a message shows.
pub const MIN_WIDTH: u16 = 80;
pub const MIN_HEIGHT: u16 = 24;
/// Rows a turn of the mouse wheel scrolls.
const WHEEL_ROWS: isize = 3;

/// What a screen shows: its sections, with the cursor, folds and selection, and how far it
/// is scrolled.
#[derive(Debug, Default)]
pub struct View {
    pub tree: Tree<Item>,
    pub scroll: usize,
    /// The view was moved by the mouse (the wheel or the scroll bar), not the cursor: the
    /// next draw keeps the view where it is and brings the cursor into it.
    pub scrolled: bool,
}

/// A screen of the stack. Status is the root.
#[derive(Debug)]
pub enum Screen {
    Status(View),
    /// Every key (`?`), as a screen of its own so it scrolls and searches.
    Keys(View),
    /// The branch against its base, or a commit (M4).
    Diff {
        view: View,
        kind: DiffKind,
    },
    /// A whole file of the working tree (M4); `keep` is a line to show and put the cursor on.
    File {
        view: View,
        path: String,
        keep: Option<u32>,
    },
    /// Who last changed each line of a file (M5); `keep` is a line to put the cursor on.
    Blame {
        view: View,
        path: String,
        keep: Option<u32>,
    },
    /// The two sides of a conflicted file over its Result.
    Merge {
        view: View,
        merge: Box<Merge>,
    },
    /// The commits of every ref, with the graph of how they connect.
    History(View),
    /// The review comments: those that wait for the person, the open ones, the resolved ones.
    Review(View),
    /// One review comment, whole, with the code it is on: the next that waits comes after it.
    Comment {
        view: View,
        thread: u64,
    },
}

impl Screen {
    pub fn view(&self) -> &View {
        match self {
            Screen::Status(view)
            | Screen::Keys(view)
            | Screen::Diff { view, .. }
            | Screen::File { view, .. }
            | Screen::Blame { view, .. }
            | Screen::Merge { view, .. }
            | Screen::History(view)
            | Screen::Review(view)
            | Screen::Comment { view, .. } => view,
        }
    }

    pub fn view_mut(&mut self) -> &mut View {
        match self {
            Screen::Status(view)
            | Screen::Keys(view)
            | Screen::Diff { view, .. }
            | Screen::File { view, .. }
            | Screen::Blame { view, .. }
            | Screen::Merge { view, .. }
            | Screen::History(view)
            | Screen::Review(view)
            | Screen::Comment { view, .. } => view,
        }
    }
}

impl Addressed for Screen {
    fn address(&self) -> String {
        match self {
            Screen::Status(_) => "status".to_owned(),
            Screen::Keys(_) => "keys".to_owned(),
            Screen::Diff { kind, .. } => kind.address(),
            Screen::File { path, .. } => format!("file/{path}"),
            Screen::Blame { path, .. } => format!("blame/{path}"),
            Screen::Merge { merge, .. } => format!("merge/{}", merge.state.path()),
            Screen::History(_) => "history".to_owned(),
            Screen::Review(_) => "review".to_owned(),
            Screen::Comment { thread, .. } => format!("comment/{thread}"),
        }
    }
}

/// What a confirmed question does.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Yes {
    Send(Vec<CommandKind>),
    /// Close the text box and lose what it holds.
    DiscardText,
}

/// An overlay over the top screen.
#[derive(Debug)]
pub enum Overlay {
    Text {
        composer: Composer,
        guard: Guard,
    },
    Confirm {
        question: String,
        yes: Yes,
        guard: Guard,
    },
    Search {
        text: String,
        guard: Guard,
    },
    /// The file picker (`g o`).
    Files {
        picker: Picker,
        guard: Guard,
    },
    /// One list of the command list (`Space Space`), stacked on the one below it. Not a
    /// prompt: its guard is open from the start.
    Commands {
        list: CommandList,
        guard: Guard,
    },
}

impl Overlay {
    fn guard(&self) -> &Guard {
        match self {
            Overlay::Text { guard, .. }
            | Overlay::Confirm { guard, .. }
            | Overlay::Search { guard, .. }
            | Overlay::Files { guard, .. }
            | Overlay::Commands { guard, .. } => guard,
        }
    }
}

/// What a click does: the same as a key or an action.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Click {
    /// A row of the top screen, by its index among the rows shown.
    Row(usize),
    /// A menu entry: the key that follows the pending prefix.
    Key(Key),
    /// A step of the trail: back to the screen at this depth.
    Trail(usize),
    /// An answer to the question on screen.
    Answer(Answer),
    /// A file the picker lists, by its index among the hits: it opens.
    Pick(usize),
    /// A row of the command list on top, by its position among the rows shown: it runs.
    Command(usize),
    /// The scroll bar: a press on its thumb grabs it, elsewhere on it jumps there.
    Bar,
    /// The banner's close button.
    CloseBanner,
}

/// A line of news above the mode line, such as the tip shown at start. It stays until
/// closed, and takes no room once it is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Banner {
    /// What kind of news it is, shown first: `Tip`.
    pub label: &'static str,
    pub text: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hit {
    pub area: Rect,
    pub click: Click,
}

/// What the loop has to do with the terminal for an action.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Request {
    Suspend,
    Redraw,
    /// Open the file at `path` (absolute) in `$VISUAL` or `$EDITOR`, at `line`; or in the
    /// program configured for its extension.
    Edit {
        path: String,
        line: u32,
    },
    /// Write these graphics commands to the terminal: images sent, placed, deleted.
    Graphics(String),
    /// Write conflict `index` of the merge screen of `path` in the editor: `text` goes in a
    /// temporary file named after `path`, and what the editor saves comes back through
    /// `App::conflict_edited`.
    EditConflict {
        path: String,
        index: usize,
        text: String,
    },
}

/// What a read or a write in flight is for.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Pending {
    Diff(Group, String),
    Range,
    Stack,
    /// The branch's own commits.
    Commits,
    /// The commit the Diff screen shows, then its diffs.
    CommitDetail,
    CommitStack,
    /// The file the File screen shows.
    File,
    /// The blame the Blame screen shows.
    Blame,
    /// The first page of the History screen's walk.
    HistoryFirst,
    /// A page after it.
    HistoryPage,
    /// An image for the File screen or a diff.
    Image(crate::images::ImageKey),
    Write(&'static str),
    /// A commit of what is staged, written in the text box.
    Commit,
    /// A fetch, a pull or a push.
    Remote(Remote),
    /// A conflicted file the Merge screen opens.
    ConflictRead(Box<MergeRead>),
    /// The Result of the Merge screen sent to the engine, with the conflicted files to open
    /// next.
    Resolve(Vec<String>),
    /// A recorded resolution being forgotten.
    Forget,
    /// A review write, and the thread it is on.
    Review {
        write: review::Write,
        thread: Option<u64>,
    },
}

/// An operation with a remote, as the hint line names it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Remote {
    Fetch,
    Pull,
    Push,
    /// Update Workspace.
    Update,
}

impl Remote {
    fn of(kind: &CommandKind) -> Option<Self> {
        match kind {
            CommandKind::Fetch => Some(Self::Fetch),
            CommandKind::Pull => Some(Self::Pull),
            CommandKind::PushWithLease => Some(Self::Push),
            CommandKind::UpdateWorkspace { .. } => Some(Self::Update),
            _ => None,
        }
    }

    fn running(self) -> &'static str {
        match self {
            Self::Fetch => "Fetching…",
            Self::Pull => "Pulling…",
            Self::Push => "Pushing…",
            Self::Update => "Updating the workspace…",
        }
    }

    fn done(self) -> &'static str {
        match self {
            Self::Fetch => "Fetched.",
            Self::Pull => "Pulled.",
            Self::Push => "Pushed.",
            Self::Update => "Updated.",
        }
    }

    fn failed(self) -> &'static str {
        match self {
            Self::Fetch => "Fetch failed",
            Self::Pull => "Pull failed",
            Self::Push => "Push failed",
            Self::Update => "Update failed",
        }
    }
}

/// How the File screen shows a line longer than the terminal is wide.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LineWrap {
    /// On the next rows, under the code.
    Wrap,
    /// Cut at the edge.
    Cut,
}

/// The narrowest terminal that shows the Split layout.
pub const SPLIT_MIN_WIDTH: u16 = 100;

fn split_too_narrow() -> String {
    format!("Split needs {SPLIT_MIN_WIDTH} columns: the diffs are shown Unified.")
}

pub struct App {
    pub repo: Repo,
    /// The read of the file the File screen shows, whose colors follow its answer.
    file_read: Option<OperationId>,
    pub stack: Stack<Screen>,
    pub input: Input,
    pub registry: Registry,
    pub overlays: Vec<Overlay>,
    /// The last search.
    pub search: Option<String>,
    pub notice: Option<String>,
    /// The banner above the mode line, until it is closed.
    pub banner: Option<Banner>,
    pub watch_notice: Option<String>,
    /// The animation before the notice while a fetch, a pull or a push runs.
    pub spinner: Option<Spinner>,
    /// Rows of the screen's body, as the last draw had them, for moving half a screen.
    pub body_rows: usize,
    pub hits: Vec<Hit>,
    pub requests: Vec<Request>,
    pub quit: bool,
    pub dirty: bool,
    /// The row a press of the left button started on; a drag selects from it.
    drag_from: Option<usize>,
    /// The scroll bar of the top screen as the last draw laid it out: its track and state.
    pub bar: Option<(Rect, crate::scrollbar::Bar)>,
    /// The cell of the thumb the pointer holds while the thumb is dragged.
    grab: Option<usize>,
    commands: Vec<CommandKind>,
    color_jobs: Vec<ColorJob>,
    /// The layout chosen for the diffs, and whether the terminal is wide enough to
    /// show it: Split falls back to Unified in a narrow one.
    pub layout: Layout,
    shown_layout: Layout,
    /// How the File screen shows long lines (`gitmaster.lineWrap`).
    pub wrap: LineWrap,
    /// The terminal's width at the last draw.
    width: u16,
    /// Diffs asked for, in the order their commands go out, to match them to their ids.
    asked: VecDeque<(Group, String)>,
    in_flight: HashMap<OperationId, Pending>,
    range_head: Option<(Option<String>, Option<String>)>,
    /// How images reach the terminal; `None` when they are not drawn.
    pub graphics: Option<crate::kitty::Support>,
    /// The size of a terminal cell in pixels, to keep an image's shape.
    pub cell_px: (u16, u16),
    /// Images sent so far, for their ids; and the ids the terminal holds, to delete at the end.
    pub(crate) image_seq: u32,
    pub image_ids: Vec<u32>,
    pub(crate) decode_jobs: Vec<crate::images::DecodeJob>,
    /// The workspace's folder when the repository is a workspace, so Update Workspace applies
    ///.
    pub workspace: Option<String>,
    /// The program that opens a file of an extension instead of the editor
    /// (`gitmaster-open.<extension>.command`).
    pub openers: std::collections::BTreeMap<String, String>,
    /// What the last Update Workspace did, for the hint line once it ends.
    update_summary: Option<String>,
    /// When `Ctrl+C` was pressed, while a second press would quit.
    quit_armed: Option<Instant>,
    /// What the next `ReadConflict` is for.
    merge_reading: Option<MergeRead>,
    /// The conflicted files to open after the Result being applied is staged.
    merge_applying: Option<Vec<String>>,
    /// Status's Commits section has to be read again once History lets go of the engine's
    /// walk.
    commits_stale: bool,
    /// How review comments show.
    pub review_view: ReviewView,
}

/// How review comments show.
#[derive(Clone, Copy, Debug)]
pub struct ReviewView {
    /// Resolved comments show, folded, under their lines (`Space r h`).
    pub resolved: bool,
    /// The comments were read once: what changes after is news for the hint line.
    pub read: bool,
}

/// How long after a first `Ctrl+C` a second one quits.
pub const QUIT_WINDOW: Duration = Duration::from_secs(2);

impl std::fmt::Debug for App {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("App")
            .field("overlays", &self.overlays)
            .finish_non_exhaustive()
    }
}

impl App {
    pub fn new(status: RepoStatus) -> Self {
        let mut app = Self {
            repo: Repo {
                status,
                ..Repo::default()
            },
            file_read: None,
            stack: Stack::new(Screen::Status(View::default())),
            input: defaults::input(),
            registry: defaults::registry(),
            overlays: Vec::new(),
            search: None,
            notice: None,
            watch_notice: None,
            spinner: None,
            body_rows: 20,
            hits: Vec::new(),
            requests: Vec::new(),
            quit: false,
            dirty: true,
            drag_from: None,
            banner: None,
            bar: None,
            grab: None,
            commands: Vec::new(),
            color_jobs: Vec::new(),
            layout: Layout::Unified,
            shown_layout: Layout::Unified,
            wrap: LineWrap::Wrap,
            width: u16::MAX,
            asked: VecDeque::new(),
            in_flight: HashMap::new(),
            range_head: None,
            graphics: None,
            cell_px: (8, 16),
            image_seq: 0,
            image_ids: Vec::new(),
            decode_jobs: Vec::new(),
            workspace: None,
            openers: std::collections::BTreeMap::new(),
            update_summary: None,
            quit_armed: None,
            merge_reading: None,
            merge_applying: None,
            commits_stale: false,
            review_view: ReviewView {
                resolved: true,
                read: false,
            },
        };
        app.rebuild();
        app.ask_for_reads();
        app
    }

    /// Shows the diffs in the chosen layout if `width` columns hold it, keeping
    /// the cursor of each screen on the same diff line.
    pub fn fit_layout(&mut self, width: u16) {
        self.width = width;
        let shown = if width >= SPLIT_MIN_WIDTH {
            self.layout
        } else {
            Layout::Unified
        };
        if shown == self.shown_layout {
            return;
        }
        let narrowed = self.shown_layout == Layout::Split && self.layout == Layout::Split;
        let at: Vec<Option<(Group, String, usize)>> = self
            .stack
            .iter_mut()
            .map(|screen| {
                let item = &screen.view().tree.current()?.item;
                let (group, path, row) = item.diff_row()?;
                Some((group, path.to_owned(), row))
            })
            .collect();
        self.shown_layout = shown;
        self.rebuild();
        for (screen, at) in self.stack.iter_mut().zip(at) {
            let Some((group, path, row)) = at else {
                continue;
            };
            let tree = &mut screen.view_mut().tree;
            let id = tree.rows().iter().find_map(|r| {
                let (g, p, rows) = r.section.item.diff_rows()?;
                (g == group && p == path && rows.contains(&row)).then(|| r.section.id.clone())
            });
            if let Some(id) = id {
                tree.move_to_id(&id);
            }
        }
        if narrowed {
            self.notice = Some(split_too_narrow());
        } else if shown == Layout::Split && self.notice == Some(split_too_narrow()) {
            self.notice = None;
        }
        self.dirty = true;
    }

    pub fn take_commands(&mut self) -> Vec<CommandKind> {
        self.reconcile_history();
        std::mem::take(&mut self.commands)
    }

    pub(crate) fn push_command(&mut self, kind: CommandKind) {
        self.commands.push(kind);
    }

    pub(crate) fn push_request(&mut self, request: Request) {
        self.requests.push(request);
    }

    pub fn take_color_jobs(&mut self) -> Vec<ColorJob> {
        std::mem::take(&mut self.color_jobs)
    }

    pub fn take_requests(&mut self) -> Vec<Request> {
        std::mem::take(&mut self.requests)
    }

    /// Shows `text` on the hint line.
    /// Shows a tip in the banner, chosen by `seed` from those whose actions have keys.
    pub fn show_tip(&mut self, seed: u64) {
        self.banner = self
            .input
            .map(crate::nav::Mode::Normal)
            .and_then(|map| crate::tips::pick(seed, map))
            .map(|text| Banner { label: "Tip", text });
    }

    pub fn notify(&mut self, text: String) {
        self.notice = Some(text);
        self.dirty = true;
    }

    pub fn set_watch_notice(&mut self, notice: Option<String>) {
        self.watch_notice = notice;
        self.dirty = true;
    }

    /// Whether a prompt on screen still waits before it accepts its keys.
    pub fn guard_closed(&self, now: Instant) -> bool {
        self.overlays
            .last()
            .map(Overlay::guard)
            .is_some_and(|guard| now < guard.opens_at())
    }

    pub fn redraw(&mut self) {
        self.dirty = true;
    }

    /// Whether long lines of code wrap: those of the File screen and of the diffs, on Status
    /// and Diff.
    pub fn wraps(&self) -> bool {
        self.wrap == LineWrap::Wrap
    }

    /// Moves the animation to the frame due at `now`, and asks for a draw only when it moved.
    pub fn tick(&mut self, now: Instant) {
        if let Some(spinner) = &mut self.spinner {
            let due = spinner.frame_at(now);
            if due != spinner.shown {
                spinner.shown = due;
                self.dirty = true;
            }
        }
    }

    /// What the top screen shows.
    pub fn view(&self) -> &View {
        self.stack.top().view()
    }

    pub fn view_mut(&mut self) -> &mut View {
        self.stack.top_mut().view_mut()
    }

    fn tree(&self) -> &Tree<Item> {
        &self.view().tree
    }

    fn tree_mut(&mut self) -> &mut Tree<Item> {
        &mut self.view_mut().tree
    }

    /// Status's sections, wherever the stack is: the engine's answers land there.
    fn status_tree(&self) -> &Tree<Item> {
        &self.stack.root().view().tree
    }

    fn status_tree_mut(&mut self) -> &mut Tree<Item> {
        &mut self.stack.root_mut().view_mut().tree
    }

    /// The mode the keys are read in.
    pub fn mode(&self) -> Mode {
        match self.overlays.last() {
            Some(Overlay::Text { .. } | Overlay::Search { .. } | Overlay::Files { .. }) => {
                Mode::Insert
            }
            _ if self.tree().selection().is_some() => Mode::Visual,
            _ => Mode::Normal,
        }
    }

    // ---- The engine ----

    /// The engine took `kind` as operation `id`: the answers that matter are matched by it.
    pub fn sent(&mut self, id: OperationId, kind: &CommandKind) {
        let pending = match kind {
            CommandKind::LoadDiff { .. } => match self.asked.pop_front() {
                Some((group, path)) => Pending::Diff(group, path),
                None => return,
            },
            CommandKind::LoadBranchChange { .. } => Pending::Range,
            CommandKind::LoadRevisionStack { .. } => Pending::Stack,
            CommandKind::LoadHistory {
                scope: HistoryScope::Ref { .. },
            } => Pending::Commits,
            CommandKind::LoadHistory { .. } => Pending::HistoryFirst,
            CommandKind::LoadHistoryPage { .. } => Pending::HistoryPage,
            CommandKind::LoadCommitDetail { .. } => Pending::CommitDetail,
            CommandKind::LoadBlame { .. } => Pending::Blame,
            CommandKind::ReadImage { path, at } => Pending::Image((path.clone(), at.clone())),
            CommandKind::LoadCommitStack { .. } => Pending::CommitStack,
            CommandKind::ReadFile { .. } => {
                self.file_read = Some(id);
                Pending::File
            }
            CommandKind::SearchFiles { .. } => {
                if let Some(picker) = self.picker_mut() {
                    picker.sent(id);
                }
                return;
            }
            CommandKind::ReadConflict { path } => self.merge_pending(path),
            CommandKind::ResolveConflict { .. } => {
                Pending::Resolve(self.merge_applying.take().unwrap_or_default())
            }
            CommandKind::ForgetRecordedResolution { .. } => Pending::Forget,
            CommandKind::Stage { .. } => Pending::Write("Staging"),
            CommandKind::Unstage { .. } => Pending::Write("Unstaging"),
            CommandKind::Commit { .. } => Pending::Commit,
            CommandKind::AddReviewComment { .. }
            | CommandKind::ReplyReviewComment { .. }
            | CommandKind::ResolveReviewComment { .. }
            | CommandKind::ReopenReviewComment { .. } => review::pending(kind),
            CommandKind::Fetch
            | CommandKind::Pull
            | CommandKind::PushWithLease
            | CommandKind::UpdateWorkspace { .. } => {
                let Some(remote) = Remote::of(kind) else {
                    return;
                };
                self.notice = Some(remote.running().to_owned());
                if self.spinner.is_none() {
                    self.spinner = Some(Spinner::random(Instant::now()));
                }
                self.dirty = true;
                Pending::Remote(remote)
            }
            _ => return,
        };
        // The box sends once: a second `Ctrl+S` waits for the answer to the first.
        if matches!(pending, Pending::Commit | Pending::Review { .. })
            && let Some(Overlay::Text { composer, .. }) = self.overlays.last_mut()
        {
            composer.pending = Some(id);
            composer.error = None;
        }
        self.in_flight.insert(id, pending);
    }

    /// Takes the colors of `job`, unless its target's text changed since it was sent: a late
    /// answer would paint the newer text with the older offsets.
    pub fn colored(&mut self, job: &ColorJob, spans: &[gm_schema::HighlightSpan]) {
        match &job.target {
            ColorTarget::Diff { group, path, .. } => {
                let Some(file) = self.repo.files.get_mut(&(*group, path.clone())) else {
                    return;
                };
                let current = file
                    .diff
                    .as_ref()
                    .is_some_and(|diff| diff_color_jobs(*group, diff).contains(job));
                if current {
                    file.colors.extend(split_colors(job, spans));
                    self.dirty = true;
                }
            }
            ColorTarget::Merge(pane) => {
                let found = self.stack.iter_mut().find_map(|screen| match screen {
                    Screen::Merge { merge, .. } => Some(merge),
                    _ => None,
                });
                if let Some(merge) = found
                    && merge.take_colors(*pane, job, spans)
                {
                    self.dirty = true;
                }
            }
            ColorTarget::Blame => {
                let current = self
                    .repo
                    .blame
                    .as_ref()
                    .and_then(|(path, lines)| blame_color_job(path, lines));
                if current.as_ref() == Some(job) {
                    self.repo.blame_colors = split_colors(job, spans)
                        .into_iter()
                        .map(|((index, _), colors)| (index, colors))
                        .collect();
                    self.dirty = true;
                }
            }
        }
    }

    pub fn apply(&mut self, event: &Event) {
        match event {
            Event::StatusLoaded { status, .. } => {
                self.repo.status.clone_from(status);
                self.ask_for_reads();
                self.history_follows_refs();
                // The Blame screen's file may have changed too: its uncommitted lines move.
                let blamed = self
                    .stack
                    .trail()
                    .iter()
                    .find_map(|a| a.strip_prefix("blame/").map(str::to_owned));
                if let Some(path) = blamed {
                    self.commands.push(CommandKind::LoadBlame { path });
                }
                // The File screen's file may have changed too.
                let file = self
                    .stack
                    .trail()
                    .iter()
                    .find_map(|a| a.strip_prefix("file/").map(str::to_owned));
                if let Some(path) = file {
                    self.read_file(&path);
                }
                // Unfolded files may have changed: read them again; their old diff shows meanwhile.
                for (group, path) in status::unfolded_files(self.status_tree().toggled()) {
                    if group != Group::Branch {
                        self.ask_diff(group, &path);
                    }
                }
            }
            Event::ChangeStatsLoaded { stats, .. } => self.repo.stats.clone_from(stats),
            Event::DiffLoaded { id, diff, .. } => {
                if let Some(Pending::Diff(group, path)) = self.in_flight.remove(id) {
                    self.file_loaded(group, &path, diff.clone());
                }
            }
            Event::RevisionRangeLoaded { id, range }
                if self.in_flight.get(id) == Some(&Pending::Range) =>
            {
                self.in_flight.remove(id);
                self.repo.range = Some(range.clone());
                self.repo.range_error = None;
                self.repo
                    .files
                    .retain(|(group, _), _| *group != Group::Branch);
                // The branch's own commits: those of the range, as `git log base..tip`. The
                // engine has one walk, and History owns it while it is open.
                self.commits_stale = true;
            }
            Event::HistoryLoaded { id, history }
                if self.in_flight.get(id) == Some(&Pending::Commits) =>
            {
                self.in_flight.remove(id);
                self.repo.commits = Some(history.clone());
            }
            Event::HistoryLoaded { id, history }
                if matches!(
                    self.in_flight.get(id),
                    Some(Pending::HistoryFirst | Pending::HistoryPage)
                ) =>
            {
                let first = self.in_flight.remove(id) == Some(Pending::HistoryFirst);
                if let Some(list) = self.repo.history.as_mut() {
                    if first {
                        list.first_page(history.clone());
                    } else {
                        list.next_page(history.clone());
                    }
                }
            }
            Event::StashesListed { stashes, .. } => self.repo.stashes.clone_from(stashes),
            Event::ReviewCommentsListed { threads, .. } => self.review_listed(threads),
            Event::BranchDescriptionRead { branch, text, .. } => {
                self.repo.description = description(branch, text.as_deref());
            }
            Event::RevisionStackLoaded { id, diffs }
                if self.in_flight.get(id) == Some(&Pending::Stack) =>
            {
                self.in_flight.remove(id);
                for diff in diffs {
                    self.file_loaded(Group::Branch, &diff.path.clone(), diff.clone());
                }
            }
            Event::OperationChanged {
                id, state, detail, ..
            } => self.ended(*id, *state, detail.as_deref()),
            Event::Committed { id, oid } if self.in_flight.get(id) == Some(&Pending::Commit) => {
                let short: String = oid.chars().take(7).collect();
                self.notice = Some(format!("Committed {short}."));
            }
            _ if self.apply_picker(event) => return,
            _ if self.apply_screen_read(event) => {}
            _ => return,
        }
        self.rebuild();
        self.dirty = true;
    }

    /// Takes an answer for the file picker, or the rows of Update Workspace; false when `event`
    /// is neither.
    fn apply_picker(&mut self, event: &Event) -> bool {
        match event {
            Event::FilesFound { id, search } => {
                if let Some(picker) = self.picker_mut() {
                    picker.received(*id, search);
                }
                self.dirty = true;
            }
            // The list was read again: the open picker searches the new one.
            Event::FilesIndexed { .. } => {
                if let Some(command) = self.picker_mut().map(|picker| picker.command()) {
                    self.commands.push(command);
                }
            }
            // What Update Workspace did, for the hint line once it ends.
            Event::WorkspaceUpdated { members, .. } => {
                self.update_summary = Some(update_summary(members));
            }
            _ => return false,
        }
        true
    }

    /// Takes an answer to a read of the Diff or File screen; false when `event` is not one.
    fn apply_screen_read(&mut self, event: &Event) -> bool {
        match event {
            Event::CommitDetailLoaded { id, detail }
                if self.in_flight.get(id) == Some(&Pending::CommitDetail) =>
            {
                self.in_flight.remove(id);
                self.repo.commit = Some(detail.clone());
                self.repo
                    .files
                    .retain(|(group, _), _| *group != Group::Commit);
            }
            Event::CommitStackLoaded { id, diffs }
                if self.in_flight.get(id) == Some(&Pending::CommitStack) =>
            {
                self.in_flight.remove(id);
                for diff in diffs {
                    self.file_loaded(Group::Commit, &diff.path.clone(), diff.clone());
                }
            }
            Event::FileRead { id, file } if self.in_flight.get(id) == Some(&Pending::File) => {
                self.in_flight.remove(id);
                let mut read = FileText::from_view(file.clone());
                // The same text read again keeps its colors until the new ones come.
                if let Some(old) = self.repo.file.take()
                    && old.path == read.path
                    && old.lines == read.lines
                {
                    read.colors = old.colors;
                }
                if read.binary && crate::images::is_image(&read.path) {
                    self.read_image((read.path.clone(), gm_schema::ImageAt::Worktree));
                }
                self.repo.file = Some(read);
            }
            Event::ConflictRead { id, read }
                if matches!(self.in_flight.get(id), Some(Pending::ConflictRead(_))) =>
            {
                if let Some(Pending::ConflictRead(reading)) = self.in_flight.remove(id) {
                    self.merge_answer(&reading, read);
                }
            }
            Event::ConflictResolved { id, path }
                if matches!(self.in_flight.get(id), Some(Pending::Resolve(_))) =>
            {
                if let Some(Pending::Resolve(queue)) = self.in_flight.remove(id) {
                    self.merge_resolved(path, event, &queue);
                }
            }
            Event::RecordedResolutionForgotten { id, path }
                if self.in_flight.get(id) == Some(&Pending::Forget) =>
            {
                self.in_flight.remove(id);
                self.merge_forgotten(path, event);
            }
            Event::ImageRead {
                id,
                path,
                at,
                image,
            } if matches!(self.in_flight.get(id), Some(Pending::Image(_))) => {
                self.in_flight.remove(id);
                self.image_read((path.clone(), at.clone()), image);
            }
            Event::BlameLoaded { id, path, lines }
                if self.in_flight.get(id) == Some(&Pending::Blame) =>
            {
                self.in_flight.remove(id);
                let same = self
                    .repo
                    .blame
                    .as_ref()
                    .is_some_and(|(of, old)| of == path && old == lines);
                if !same {
                    // A new text: its old colors would sit on the wrong lines.
                    self.repo.blame_colors.clear();
                    self.color_jobs.extend(blame_color_job(path, lines));
                }
                self.repo.blame = Some((path.clone(), lines.clone()));
            }
            Event::FileHighlighted { id, spans } if self.file_read == Some(*id) => {
                if let Some(file) = self.repo.file.as_mut() {
                    file.colored(spans);
                }
            }
            _ => return false,
        }
        true
    }

    fn file_loaded(&mut self, group: Group, path: &str, diff: gm_schema::FileDiff) {
        self.color_jobs.extend(diff_color_jobs(group, &diff));
        if diff.binary && crate::images::is_image(path) {
            let (before, after) =
                crate::images::pair(&self.repo, group, path, diff.old_path.as_deref());
            for key in [before, after].into_iter().flatten() {
                self.read_image(key);
            }
        }
        self.repo
            .files
            .entry((group, path.to_owned()))
            .or_default()
            .load(diff, group.side());
    }

    /// The end of a remote operation: the hint line says how it ended, and the animation stops
    /// when no other remote operation is in flight.
    fn remote_ended(&mut self, remote: Remote, failed: bool, reason: &str) {
        // Update Workspace says what each member did.
        let summary = self.update_summary.take();
        self.notice = Some(match (failed, summary) {
            (_, Some(summary)) => summary,
            (true, None) => format!("{}: {reason}", remote.failed()),
            (false, None) => remote.done().to_owned(),
        });
        if !self
            .in_flight
            .values()
            .any(|pending| matches!(pending, Pending::Remote(_)))
        {
            self.spinner = None;
        }
    }

    fn ended(&mut self, id: OperationId, state: OperationState, detail: Option<&str>) {
        let failed = matches!(state, OperationState::Failed | OperationState::Cancelled);
        if !failed && state != OperationState::Done {
            return;
        }
        if failed
            && state != OperationState::Cancelled
            && let Some(picker) = self.picker_mut()
        {
            picker.failed(id, detail.unwrap_or("no reason given"));
        }
        // A read on a job of its own reports Done before its answer: keep it until then.
        if !failed
            && matches!(
                self.in_flight.get(&id),
                Some(
                    Pending::Diff(..)
                        | Pending::Range
                        | Pending::Stack
                        | Pending::Commits
                        | Pending::CommitDetail
                        | Pending::CommitStack
                        | Pending::File
                        | Pending::Blame
                        | Pending::HistoryFirst
                        | Pending::HistoryPage
                        | Pending::Image(_)
                )
            )
        {
            return;
        }
        let reason = detail.unwrap_or("no reason given").to_owned();
        match self.in_flight.remove(&id) {
            Some(Pending::Diff(group, path)) => {
                self.repo.files.entry((group, path)).or_default().error = Some(reason);
            }
            Some(Pending::Range) => {
                self.repo.range = None;
                self.repo.range_error = Some(reason);
                self.repo.commits = None;
            }
            // A read superseded by History's walk keeps what Status has, and asks again later.
            Some(Pending::Commits) if state == OperationState::Cancelled => {
                self.commits_stale = true;
            }
            Some(Pending::Commits) => self.repo.commits = None,
            Some(Pending::HistoryFirst | Pending::HistoryPage)
                if state == OperationState::Cancelled => {}
            Some(Pending::HistoryFirst) => self.history_failed(&reason, false),
            Some(Pending::HistoryPage) => self.history_failed(&reason, true),
            Some(Pending::Image(key)) => {
                self.repo
                    .images
                    .insert(key, crate::images::Picture::Failed(reason));
            }
            Some(Pending::CommitDetail | Pending::File | Pending::Blame) => {
                self.notice = Some(reason);
            }
            Some(Pending::CommitStack) => {
                for ((group, _), file) in &mut self.repo.files {
                    if *group == Group::Commit && file.diff.is_none() {
                        file.error = Some(reason.clone());
                    }
                }
            }
            Some(Pending::Stack) => {
                for ((group, _), file) in &mut self.repo.files {
                    if *group == Group::Branch && file.diff.is_none() {
                        file.error = Some(reason.clone());
                    }
                }
            }
            Some(Pending::ConflictRead(reading)) => self.merge_failed(&reading, &reason),
            Some(Pending::Resolve(_)) if failed => {
                self.notice = Some(format!("Apply failed: {reason}"));
            }
            Some(Pending::Forget) if failed => {
                self.notice = Some(format!(
                    "Forgetting the recorded resolution failed: {reason}"
                ));
            }
            Some(Pending::Write(what)) if failed => {
                self.notice = Some(format!("{what} failed: {reason}"));
            }
            Some(Pending::Remote(remote)) => self.remote_ended(remote, failed, &reason),
            Some(Pending::Review { write, thread }) => {
                self.review_written(write, thread, failed.then_some(reason));
            }
            Some(Pending::Commit) => {
                if let Some(Overlay::Text { composer, .. }) = self.overlays.last_mut() {
                    if failed {
                        composer.pending = None;
                        composer.error = Some(reason);
                    } else {
                        self.overlays.pop();
                        self.tree_mut().clear_selection();
                    }
                }
            }
            _ => {}
        }
    }

    fn ask_for_reads(&mut self) {
        self.commands.push(CommandKind::LoadChangeStats);
        // A stash changes the working tree, so its list moves with the status.
        self.commands.push(CommandKind::ListStashes);
        // The review comments are placed in the working tree, and an agent writes them.
        self.commands.push(CommandKind::ListReviewComments);
        // A description is edited outside the companion, in Git's config: read it each time.
        match self.repo.status.branch.head.clone() {
            Some(branch) => self.commands.push(CommandKind::ReadBranchDescription {
                branch,
                member: None,
            }),
            None => self.repo.description = None,
        }
        // The branch's changes move only with HEAD.
        let head = (
            self.repo.status.branch.head.clone(),
            self.repo.status.branch.oid.clone(),
        );
        if self.range_head.as_ref() != Some(&head) {
            self.range_head = Some(head);
            self.commands
                .push(CommandKind::LoadBranchChange { base: None });
        }
    }

    fn ask_diff(&mut self, group: Group, path: &str) {
        if path.ends_with('/') {
            return;
        }
        match group.diff_side() {
            Some(side) => {
                self.asked.push_back((group, path.to_owned()));
                self.commands.push(CommandKind::LoadDiff {
                    path: path.to_owned(),
                    side,
                });
            }
            None if group == Group::Commit => {
                if let Some(commit) = &self.repo.commit {
                    self.commands.push(CommandKind::LoadCommitStack {
                        oid: commit.oid.clone(),
                        files: commit.files.clone(),
                    });
                    for file in &commit.files {
                        self.repo
                            .files
                            .entry((Group::Commit, file.path.clone()))
                            .or_default();
                    }
                }
            }
            // The branch's diff is one read for all its files.
            None => {
                if let Some(range) = &self.repo.range {
                    self.commands.push(CommandKind::LoadRevisionStack {
                        base: range.base.clone(),
                        tip: range.tip.clone(),
                        files: range.files.clone(),
                    });
                    for file in &range.files {
                        self.repo
                            .files
                            .entry((Group::Branch, file.path.clone()))
                            .or_default();
                    }
                }
            }
        }
    }

    /// Lays Status out again from what the repository holds, and reads the diffs of files just
    /// unfolded.
    fn rebuild(&mut self) {
        let mut sections = status::sections(&self.repo, self.shown_layout == Layout::Split);
        crate::review::attach(&self.repo, &mut sections, self.review_view.resolved);
        self.status_tree_mut().set(sections);
        let missing: Vec<(Group, String)> = status::unfolded_files(self.status_tree().toggled())
            .into_iter()
            .filter(|key| !self.repo.files.contains_key(key))
            .collect();
        let asked = !missing.is_empty();
        for (group, path) in missing {
            self.repo.files.entry((group, path.clone())).or_default();
            self.ask_diff(group, &path);
        }
        if asked {
            // The files just asked for show that their diff is being read.
            let mut sections = status::sections(&self.repo, self.shown_layout == Layout::Split);
            crate::review::attach(&self.repo, &mut sections, self.review_view.resolved);
            self.status_tree_mut().set(sections);
        }
        let repo = &self.repo;
        let split = self.shown_layout == Layout::Split;
        let resolved = self.review_view.resolved;
        let mut wanted: Vec<(Group, String)> = Vec::new();
        for screen in self.stack.iter_mut() {
            match screen {
                Screen::Diff { view, kind } => {
                    let mut sections = diff_screen::diff(repo, kind, split);
                    crate::review::attach(repo, &mut sections, resolved);
                    view.tree.set(sections);
                    let group = kind.group();
                    wanted.extend(
                        status::files_of(repo, group)
                            .into_iter()
                            .filter(|(path, ..)| !repo.files.contains_key(&(group, path.clone())))
                            .map(|(path, ..)| (group, path)),
                    );
                }
                Screen::File { view, path, keep } => {
                    let mut sections = diff_screen::file(repo, path);
                    crate::review::attach(repo, &mut sections, resolved);
                    view.tree.set(sections);
                    if let Some(line) =
                        keep.filter(|_| repo.file.as_ref().is_some_and(|f| &f.path == path))
                    {
                        view.tree.move_to_id(&format!("line/{line}"));
                        *keep = None;
                    }
                }
                Screen::Blame { view, path, keep } => {
                    view.tree.set(blame_screens::blame(repo, path));
                    if let Some((_, lines)) = repo.blame.as_ref().filter(|(of, _)| of == path)
                        && let Some(line) = keep.take()
                    {
                        let at = line.min(u32::try_from(lines.len()).unwrap_or(u32::MAX));
                        view.tree.move_to_id(&format!("line/{at}"));
                    }
                }
                Screen::History(view) => view.tree.set(history_screens::history(repo)),
                Screen::Review(view) => view.tree.set(crate::review::screen(repo)),
                Screen::Comment { view, thread } => {
                    view.tree.set(crate::review::comment_screen(repo, *thread));
                }
                Screen::Status(_) | Screen::Keys(_) | Screen::Merge { .. } => {}
            }
        }
        self.settle_history_cursor();
        // A diff screen's files are read once, together.
        if let Some((group, path)) = wanted.into_iter().next() {
            self.ask_diff(group, &path);
            self.rebuild();
        }
    }

    // ---- Keys and clicks ----

    pub fn on_key(&mut self, event: KeyEvent) {
        self.on_key_at(event, Instant::now());
    }

    /// A key at `now` (the prompts' guard reads the time).
    pub fn on_key_at(&mut self, event: KeyEvent, now: Instant) {
        if event.kind == KeyEventKind::Release {
            return;
        }
        let Some(key) = Key::from_event(event) else {
            return;
        };
        self.dirty = true;
        // `Ctrl+C` twice quits; the first press only says how.
        if key == Key::ctrl('c') {
            let armed = self
                .quit_armed
                .is_some_and(|at| now.saturating_duration_since(at) <= QUIT_WINDOW);
            if armed {
                self.quit = true;
            } else {
                self.quit_armed = Some(now);
                self.notice = Some("Press Ctrl+C again to quit.".to_owned());
            }
            return;
        }
        if self.quit_armed.take().is_some() {
            self.notice = None;
        }
        if !self.overlays.is_empty() {
            self.overlay_key(key, now);
            return;
        }
        let mode = self.mode();
        let prefix: Vec<Key> = self
            .input
            .pending(mode)
            .map_or_default(|(keys, _)| keys.to_vec());
        match self.input.feed(mode, key) {
            Outcome::Action(name) => {
                self.run(name, now);
                // A menu for repeating stays open.
                let repeat = self
                    .registry
                    .get(name)
                    .is_some_and(|spec| spec.behavior == Behavior::Repeat);
                // The Merge screen's `] c` acts once: the next key is a command of its own.
                if repeat
                    && !prefix.is_empty()
                    && self.overlays.is_empty()
                    && self.merge().is_none()
                {
                    self.input.keep(&prefix);
                }
            }
            Outcome::Quit => self.quit = true,
            Outcome::Pending(_) | Outcome::Left | Outcome::Type(_) | Outcome::Unbound => {}
        }
    }

    fn overlay_key(&mut self, key: Key, now: Instant) {
        let guard = self.overlays.last().map(Overlay::guard).copied();
        let allowed = |answer| guard.is_none_or(|guard: Guard| guard.accepts(answer, now));
        match self.overlays.last_mut() {
            Some(Overlay::Confirm { .. }) => {
                let answer = match key.code {
                    Code::Char('y' | 'Y') | Code::Enter => Answer::Confirm,
                    Code::Char('n' | 'N' | 'q') | Code::Esc => Answer::Cancel,
                    _ => return,
                };
                if allowed(answer) {
                    self.answer(answer);
                }
            }
            Some(Overlay::Search { text, .. }) => match self.input.feed(Mode::Insert, key) {
                Outcome::Type(c) => text.push(c),
                Outcome::Action("text.backspace") => {
                    text.pop();
                }
                Outcome::Action("text.newline" | "text.send") => {
                    let text = text.clone();
                    self.overlays.pop();
                    self.search = (!text.is_empty()).then_some(text);
                    self.find(true);
                }
                Outcome::Action("text.cancel") if allowed(Answer::Cancel) => {
                    self.overlays.pop();
                }
                _ => {}
            },
            Some(Overlay::Files { picker, .. }) => match self.input.feed(Mode::Insert, key) {
                Outcome::Type(c) => {
                    picker.type_text(c.encode_utf8(&mut [0; 4]));
                    self.commands.push(picker.command());
                }
                Outcome::Action("text.backspace") => {
                    if picker.backspace() {
                        self.commands.push(picker.command());
                    }
                }
                Outcome::Action("pick.down") => picker.move_by(1),
                Outcome::Action("pick.up") => picker.move_by(-1),
                Outcome::Action("text.newline" | "text.send") => self.pick(None),
                Outcome::Action("text.cancel") if allowed(Answer::Cancel) => {
                    self.overlays.pop();
                }
                _ => {}
            },
            Some(Overlay::Commands { list, .. }) => match self.input.feed(Mode::Insert, key) {
                Outcome::Type(c) => list.type_text(c.encode_utf8(&mut [0; 4])),
                Outcome::Action("text.backspace") => list.backspace(),
                Outcome::Action("pick.down") => list.move_by(1),
                Outcome::Action("pick.up") => list.move_by(-1),
                Outcome::Action("text.newline" | "text.send") => self.choose_command(None, now),
                Outcome::Action("text.cancel") => {
                    self.overlays.pop();
                }
                _ => {}
            },
            Some(Overlay::Text { composer, .. }) => match self.input.feed(Mode::Insert, key) {
                Outcome::Type(c) => composer.type_text(c.encode_utf8(&mut [0; 4])),
                Outcome::Action("text.newline") => composer.type_text("\n"),
                Outcome::Action("text.backspace") => composer.backspace(),
                Outcome::Action("text.send") if allowed(Answer::Confirm) => {
                    if let Some(command) = composer.save() {
                        self.commands.push(command);
                    }
                }
                Outcome::Action("text.cancel") if allowed(Answer::Cancel) => {
                    if composer.text.trim().is_empty() {
                        self.overlays.pop();
                    } else {
                        self.overlays.push(Overlay::Confirm {
                            question: "Discard what you wrote?".to_owned(),
                            yes: Yes::DiscardText,
                            guard: Guard::new(now, true),
                        });
                    }
                }
                _ => {}
            },
            None => {}
        }
    }

    /// The answer to the question on screen.
    fn answer(&mut self, answer: Answer) {
        let Some(Overlay::Confirm { yes, .. }) = self.overlays.pop() else {
            return;
        };
        if answer == Answer::Cancel {
            return;
        }
        match yes {
            Yes::Send(commands) => self.commands.extend(commands),
            Yes::DiscardText => {
                if matches!(self.overlays.last(), Some(Overlay::Text { .. })) {
                    self.overlays.pop();
                }
            }
        }
    }

    pub fn on_paste(&mut self, text: &str) {
        match self.overlays.last_mut() {
            Some(Overlay::Text { composer, .. }) => composer.type_text(text),
            Some(Overlay::Search { text: search, .. }) => search.push_str(text),
            Some(Overlay::Files { picker, .. }) => {
                // A path pasted from elsewhere is one line.
                picker.type_text(text.lines().next().unwrap_or_default());
                self.commands.push(picker.command());
            }
            Some(Overlay::Commands { list, .. }) => {
                list.type_text(text.lines().next().unwrap_or_default());
            }
            _ => return,
        }
        self.dirty = true;
    }

    pub fn on_mouse(&mut self, mouse: MouseEvent) {
        self.on_mouse_at(mouse, Instant::now());
    }

    pub fn on_mouse_at(&mut self, mouse: MouseEvent, now: Instant) {
        let at = Position::new(mouse.column, mouse.row);
        let hit = self
            .hits
            .iter()
            .rev()
            .find(|hit| hit.area.contains(at))
            .map(|hit| hit.click.clone());
        match mouse.kind {
            MouseEventKind::Down(MouseButton::Left) => match hit {
                Some(Click::Row(index)) => {
                    self.tree_mut().clear_selection();
                    self.tree_mut().move_to(index);
                    self.drag_from = Some(index);
                    if self
                        .tree()
                        .current()
                        .is_some_and(|s| !s.children.is_empty())
                    {
                        self.run("fold.toggle", now);
                    }
                }
                Some(Click::Key(key)) => {
                    let mode = self.mode();
                    if let Outcome::Action(name) = self.input.feed(mode, key) {
                        self.run(name, now);
                    }
                }
                Some(Click::Trail(depth)) => self.stack.back_to(depth + 1),
                Some(Click::Pick(index)) => self.pick(Some(index)),
                Some(Click::Command(index)) => self.choose_command(Some(index), now),
                Some(Click::Answer(answer)) => {
                    let allowed = self
                        .overlays
                        .last()
                        .map(Overlay::guard)
                        .is_none_or(|guard| guard.accepts(answer, now));
                    if allowed {
                        self.answer(answer);
                    }
                }
                Some(Click::Bar) => self.press_bar(mouse.row),
                Some(Click::CloseBanner) => self.banner = None,
                None => return,
            },
            MouseEventKind::Drag(MouseButton::Left) if self.grab.is_some() => {
                self.drag_bar(mouse.row);
            }
            MouseEventKind::Drag(MouseButton::Left) => {
                let (Some(from), Some(Click::Row(index))) = (self.drag_from, hit) else {
                    return;
                };
                if index != from && self.tree().selection().is_none() {
                    self.tree_mut().move_to(from);
                    self.tree_mut().toggle_selection();
                }
                self.tree_mut().move_to(index);
            }
            MouseEventKind::Up(MouseButton::Left) => {
                self.drag_from = None;
                self.grab = None;
            }
            MouseEventKind::ScrollDown => self.scroll_by(WHEEL_ROWS),
            MouseEventKind::ScrollUp => self.scroll_by(-WHEEL_ROWS),
            _ => return,
        }
        self.dirty = true;
    }

    /// Moves the view, not the cursor, by `by` rows; the draw stops it at the ends and brings
    /// the cursor into it.
    fn scroll_by(&mut self, by: isize) {
        let max = self.bar.map_or(usize::MAX, |(_, bar)| bar.max);
        let screen = self.view_mut();
        screen.scroll = screen.scroll.saturating_add_signed(by).min(max);
        screen.scrolled = true;
    }

    /// A press on the scroll bar at terminal row `row`: on the thumb it grabs it where it was
    /// pressed; elsewhere the thumb jumps under the pointer, centered, and is held there.
    fn press_bar(&mut self, row: u16) {
        let Some((track, bar)) = self.bar else {
            return;
        };
        let at = usize::from(row.saturating_sub(track.y));
        let (top, len) = (bar.thumb_top(), bar.thumb_len());
        self.grab = Some(if (top..top + len).contains(&at) {
            at - top
        } else {
            len / 2
        });
        self.drag_bar(row);
    }

    /// The held thumb follows the pointer at terminal row `row`.
    fn drag_bar(&mut self, row: u16) {
        let (Some((track, bar)), Some(grab)) = (self.bar, self.grab) else {
            return;
        };
        let top = i32::from(row) - i32::from(track.y) - i32::try_from(grab).unwrap_or(0);
        let top = isize::try_from(top).unwrap_or(0);
        let screen = self.view_mut();
        screen.scroll = bar.scroll_for(top);
        screen.scrolled = true;
    }

    // ---- Actions ----

    /// Whether `name` applies to what is under the cursor or selected: the menu lists only
    /// those, and a palette would.
    pub fn applies(&self, name: &str) -> bool {
        if self
            .registry
            .get(name)
            .is_some_and(|spec| !spec.modes.contains(&self.mode()))
        {
            return false;
        }
        // The picker opens over any screen.
        if name == "file.find" {
            return true;
        }
        let spec = self.registry.get(name);
        let moves = name.starts_with("cursor.")
            || matches!(name, "screen.back" | "screen.close")
            || spec.is_some_and(|s| matches!(s.group, "Fold" | "Search" | "Help"));
        let allowed = match self.stack.top() {
            // The Keys screen only moves, folds, searches and goes back.
            Screen::Keys(_) => moves,
            // History moves, searches, opens a commit and switches its scope.
            Screen::History(_) => {
                moves || matches!(name, "open" | "history.scope" | "history.reload")
            }
            Screen::Diff { .. } | Screen::Status(_) => {
                !name.starts_with("merge.") || name == "merge.open"
            }
            Screen::Merge { .. } => {
                moves
                    || name.starts_with("merge.") && name != "merge.open"
                    || matches!(name, "hunk.next" | "hunk.previous" | "view.wrap")
            }
            // The review screens move, fold, search, open and act on comments.
            Screen::Review(_) | Screen::Comment { .. } => {
                moves || name == "open" || name.starts_with("review.")
            }
            Screen::File { .. } if name == "view.wrap" || name.starts_with("review.") => true,
            Screen::File { .. } | Screen::Blame { .. } => {
                moves
                    || name.starts_with("select.")
                    || matches!(
                        name,
                        "open" | "go.branch" | "file.open" | "blame.open" | "history.open"
                    )
            }
        };
        if !allowed {
            return false;
        }
        if !matches!(self.stack.top(), Screen::Status(_)) && moves {
            return true;
        }
        let current = self.tree().current().map(|s| &s.item);
        let group = current
            .and_then(Item::file)
            .map(|(group, _)| group)
            .or(match current {
                Some(Item::Group { group, .. }) => Some(*group),
                _ => None,
            });
        match name {
            "stage" => group.and_then(Group::stages) == Some(true),
            "unstage" => group.and_then(Group::stages) == Some(false),
            "stage.file" => current
                .and_then(Item::file)
                .is_some_and(|(g, _)| g.stages() == Some(true)),
            "commit" => self.repo.status.entries.iter().any(|e| e.staged.is_some()),
            "workspace.update" => self.workspace.is_some(),
            "history.open" => !matches!(self.stack.top(), Screen::History(_)),
            "history.scope" | "history.reload" => matches!(self.stack.top(), Screen::History(_)),
            "remote.pull" => self.repo.status.branch.upstream.is_some(),
            "remote.push" => self.repo.status.branch.head.is_some(),
            "go.branch" => self.repo.range.is_some(),
            "file.open" | "blame.open" => self.current_file().is_some(),
            "view.wrap" => matches!(
                self.stack.top(),
                Screen::File { .. }
                    | Screen::Status(_)
                    | Screen::Diff { .. }
                    | Screen::Merge { .. }
            ),
            "merge.open" => self.merge_target().is_some(),
            _ if name.starts_with("review.") => self.review_applies(name),
            "merge.review" | "merge.forget" => self
                .merge()
                .is_some_and(|m| m.state.recorded_banner().is_some()),
            _ => true,
        }
    }

    /// Opens the command list of `group`, or the first one for `None`, on top of the lists open
    /// already. Its rows are what applies now, under the lists.
    fn open_commands(&mut self, group: Option<&'static str>) {
        let map = self.input.map(Mode::Normal);
        let key = |name: &str| {
            map.and_then(|map| {
                map.keys_of(name)
                    .iter()
                    .map(|keys| crate::nav::keys::show_sequence(keys))
                    .min_by_key(|shown| (shown.chars().count(), shown.clone()))
            })
            .unwrap_or_default()
        };
        let list = CommandList::build(self.registry.all(), group, |name| self.applies(name), key);
        self.overlays.push(Overlay::Commands {
            list,
            guard: Guard::with_wait(Instant::now(), false, Duration::ZERO),
        });
    }

    /// Runs the row at `at` among the rows the list on top shows, or the one under the cursor:
    /// an action closes every list first, then runs as from its key; a group stacks its list.
    fn choose_command(&mut self, at: Option<usize>, now: Instant) {
        let Some(Overlay::Commands { list, .. }) = self.overlays.last() else {
            return;
        };
        let Some(target) = list.chosen(at).map(|row| row.target) else {
            return;
        };
        match target {
            Target::List(group) => self.open_commands(Some(group)),
            Target::Action(name) => {
                self.overlays
                    .retain(|overlay| !matches!(overlay, Overlay::Commands { .. }));
                self.run(name, now);
            }
        }
    }

    /// Runs the action `name` on what is under the cursor or selected.
    pub fn run(&mut self, name: &str, now: Instant) {
        if self.registry.get(name).is_some() && !self.applies(name) {
            self.notice = Some(self.review_refusal(name).unwrap_or_else(|| {
                format!(
                    "{} does not apply here.",
                    self.registry.get(name).map_or(name, |s| s.title)
                )
            }));
            return;
        }
        self.notice = None;
        let half = isize::try_from(self.body_rows / 2).unwrap_or(10).max(1);
        match name {
            "cursor.down" => self.tree_mut().move_by(1),
            "cursor.up" => self.tree_mut().move_by(-1),
            "cursor.page_down" => self.tree_mut().move_by(half),
            "cursor.page_up" => self.tree_mut().move_by(-half),
            "cursor.top" => self.tree_mut().move_to(0),
            "cursor.bottom" => self.tree_mut().move_to(usize::MAX),
            "hunk.next" | "hunk.previous" if self.merge().is_some() => {
                self.merge_jump(name == "hunk.next");
            }
            "hunk.next" => self
                .tree_mut()
                .jump(true, |item| matches!(item, Item::Hunk { .. })),
            "hunk.previous" => self
                .tree_mut()
                .jump(false, |item| matches!(item, Item::Hunk { .. })),
            "select.toggle" => self.tree_mut().toggle_selection(),
            "select.down" => self.tree_mut().extend(1),
            "select.up" => self.tree_mut().extend(-1),
            _ if name.starts_with("review.") => self.review_action(name, now),
            "open" if self.review_open() => {}
            _ if self.run_screen_action(name) => {}
            "fold.toggle" => {
                self.tree_mut().toggle();
                self.rebuild();
            }
            "fold.open" | "fold.close" => {
                self.tree_mut().set_fold(name == "fold.close");
                self.rebuild();
            }
            "fold.open_all" | "fold.close_all" => {
                self.tree_mut().set_all(name == "fold.close_all");
                self.rebuild();
            }
            "screen.back" | "screen.close" => {
                if self.tree().selection().is_some() {
                    self.tree_mut().clear_selection();
                } else if !self.stack.back() {
                    // On the first screen, `q` quits and `Esc` closes the banner.
                    if name == "screen.close" {
                        self.quit = true;
                    } else {
                        self.banner = None;
                    }
                }
            }
            "search.start" => self.overlays.push(Overlay::Search {
                text: String::new(),
                guard: Guard::new(now, false),
            }),
            "search.next" => self.find(true),
            "search.previous" => self.find(false),
            "file.find" => self.open_picker(now),
            "stage" => self.stage(true),
            "unstage" => self.stage(false),
            "stage.file" => {
                if let Some((_, path)) = self.tree().current().and_then(|s| s.item.file()) {
                    let target = StageTarget::File {
                        path: path.to_owned(),
                    };
                    self.commands.push(CommandKind::Stage { target });
                }
            }
            "commit" => self.overlays.push(Overlay::Text {
                composer: Composer::commit(),
                guard: Guard::new(now, true),
            }),
            "remote.fetch" => self.commands.push(CommandKind::Fetch),
            "remote.pull" => self.commands.push(CommandKind::Pull),
            "remote.push" => self.ask_push(now),
            "terminal.suspend" => self.requests.push(Request::Suspend),
            "terminal.redraw" => self.requests.push(Request::Redraw),
            "quit" => self.quit = true,
            _ => {}
        }
    }

    /// The diff rows a selection, or the line at the cursor, covers in one file: the file and
    /// its `gm_view` rows, in order. `None` over several files or on no line. In Split, a
    /// row's two lines are taken, and only those: the rows between are not.
    fn picked_rows(&self) -> Option<(Group, String, Vec<usize>)> {
        let rows = self.tree().rows();
        let (first, last) = self
            .tree()
            .selection()
            .or_else(|| self.tree().cursor_index().map(|at| (at, at)))?;
        let mut file: Option<(Group, String)> = None;
        let mut picked: BTreeSet<usize> = BTreeSet::new();
        for row in &rows[first..=last.min(rows.len().saturating_sub(1))] {
            if let Some((group, path, held)) = row.section.item.diff_rows() {
                if file.as_ref().is_some_and(|(g, p)| *g != group || p != path) {
                    return None;
                }
                file = Some((group, path.to_owned()));
                picked.extend(held);
            }
        }
        let (group, path) = file?;
        (!picked.is_empty()).then(|| (group, path, picked.into_iter().collect()))
    }

    fn stage(&mut self, stage: bool) {
        let make = |target| {
            if stage {
                CommandKind::Stage { target }
            } else {
                CommandKind::Unstage { target }
            }
        };
        if self.tree().selection().is_some() {
            let Some((group, path, picked)) = self.picked_rows() else {
                self.notice = Some("Select lines of one file to stage them.".to_owned());
                return;
            };
            let Some(file) = self.repo.files.get(&(group, path.clone())) else {
                return;
            };
            let Some(diff) = &file.diff else { return };
            let mut per_hunk: Vec<(usize, Vec<u32>)> = Vec::new();
            for row in picked.iter().filter_map(|&row| file.rows.get(row)) {
                let DiffRow::Line {
                    hunk_index,
                    line_index,
                    ..
                } = *row
                else {
                    continue;
                };
                let changed = diff.hunks[hunk_index].lines[line_index].kind != LineKind::Context;
                let Ok(index) = u32::try_from(line_index) else {
                    continue;
                };
                if !changed {
                    continue;
                }
                match per_hunk.last_mut() {
                    Some((hunk, lines)) if *hunk == hunk_index => lines.push(index),
                    _ => per_hunk.push((hunk_index, vec![index])),
                }
            }
            if per_hunk.is_empty() {
                self.notice = Some("The selection has no added or removed line.".to_owned());
                return;
            }
            for (hunk, lines) in per_hunk {
                let target = StageTarget::Lines {
                    path: path.clone(),
                    hunk: diff.hunks[hunk].id.clone(),
                    lines,
                };
                self.commands.push(make(target));
            }
            self.tree_mut().clear_selection();
            return;
        }
        let Some(item) = self.tree().current().map(|s| s.item.clone()) else {
            return;
        };
        // A Split row stages the hunk of its line, as a Unified line does.
        let item = match item.diff_row() {
            Some((group, path, row)) => Item::Line {
                group,
                path: path.to_owned(),
                row,
            },
            None => item,
        };
        let on_line = matches!(item, Item::Line { .. });
        let targets: Vec<StageTarget> = match item {
            Item::Group { group, .. } => status_files(&self.repo, group)
                .into_iter()
                .map(|path| StageTarget::File { path })
                .collect(),
            Item::File { path, .. } => vec![StageTarget::File { path }],
            Item::Hunk { group, path, hunk }
            | Item::Line {
                group,
                path,
                row: hunk,
            } => {
                let file = self.repo.files.get(&(group, path.clone()));
                let hunk = if on_line {
                    match file.and_then(|f| f.rows.get(hunk)) {
                        Some(DiffRow::Line { hunk_index, .. }) => *hunk_index,
                        _ => return,
                    }
                } else {
                    hunk
                };
                match file
                    .and_then(|f| f.diff.as_ref())
                    .and_then(|d| d.hunks.get(hunk))
                {
                    Some(found) => vec![StageTarget::Hunk {
                        path,
                        hunk: found.id.clone(),
                    }],
                    None => return,
                }
            }
            _ => return,
        };
        self.commands.extend(targets.into_iter().map(make));
    }

    /// Opens the file picker and lists the worktree's files; the list is read again, so a file
    /// made since the last read is found.
    fn open_picker(&mut self, now: Instant) {
        let picker = Picker::default();
        self.commands.push(CommandKind::IndexFiles);
        self.commands.push(picker.command());
        self.overlays.push(Overlay::Files {
            picker,
            guard: Guard::new(now, false),
        });
    }

    fn picker_mut(&mut self) -> Option<&mut Picker> {
        self.overlays.iter_mut().find_map(|overlay| match overlay {
            Overlay::Files { picker, .. } => Some(picker),
            _ => None,
        })
    }

    /// Opens the picker's file, the one at `index` or else the one under its cursor, on the
    /// File screen at the query's `:line`, and closes the picker.
    fn pick(&mut self, index: Option<usize>) {
        let Some(picker) = self.picker_mut() else {
            return;
        };
        if let Some(index) = index {
            picker.selected = index;
        }
        let Some((path, line)) = picker.chosen() else {
            return;
        };
        self.overlays
            .retain(|overlay| !matches!(overlay, Overlay::Files { .. }));
        self.tree_mut().clear_selection();
        self.open_file(path, line);
    }

    /// Runs an action that opens or changes a screen; false when `name` is not one.
    fn run_screen_action(&mut self, name: &str) -> bool {
        match name {
            "open" if self.merge_target().is_some() => self.merge_open(),
            _ if name.starts_with("merge.") => self.merge_action(name),
            "open" if self.edit_target().is_some() => {
                if let Some((path, line)) = self.edit_target() {
                    let path = std::path::Path::new(&self.repo.status.root).join(path);
                    self.requests.push(Request::Edit {
                        path: path.to_string_lossy().into_owned(),
                        line,
                    });
                }
            }
            "open" if self.current_commit().is_some() => {
                if let Some(oid) = self.current_commit() {
                    self.open_diff(DiffKind::Commit(oid));
                }
            }
            "go.branch" => self.open_diff(DiffKind::Branch),
            "history.open" => self.open_history(),
            "history.scope" => self.history_switch_scope(),
            "history.reload" => {
                self.history_reload();
                self.rebuild();
            }
            "commands.open" => self.open_commands(None),
            "workspace.update" => {
                if let Some(workspace) = self.workspace.clone() {
                    self.commands
                        .push(CommandKind::UpdateWorkspace { workspace });
                }
            }
            "view.wrap" => {
                let (wrap, notice) = match self.wrap {
                    LineWrap::Wrap => (LineWrap::Cut, "Long lines are cut at the edge."),
                    LineWrap::Cut => (LineWrap::Wrap, "Long lines wrap."),
                };
                self.wrap = wrap;
                self.notice = Some(notice.to_owned());
            }
            "diff.layout" => {
                self.layout = match self.layout {
                    Layout::Unified => Layout::Split,
                    Layout::Split => Layout::Unified,
                };
                self.fit_layout(self.width);
                if self.layout != self.shown_layout {
                    self.notice = Some(split_too_narrow());
                }
            }
            "blame.open" => {
                if let Some((path, line)) = self.current_file() {
                    self.open_blame(path, line);
                }
            }
            "file.open" => {
                if let Some((path, line)) = self.current_file() {
                    self.open_file(path, line);
                }
            }
            "help.keys" => {
                let mut view = View::default();
                view.tree
                    .set(crate::help::sections(&self.registry, &self.input));
                self.stack.open(Screen::Keys(view));
            }
            _ => return false,
        }
        true
    }

    /// The file and line `Enter` opens in the editor: a line of a diff or of the File screen.
    fn edit_target(&self) -> Option<(String, u32)> {
        let item = &self.tree().current()?.item;
        match item.diff_row() {
            // A removed line opens at its old number, near where it was.
            Some((group, path, row)) => {
                let line = line_of(&self.repo, group, path, row)?;
                Some((path.to_owned(), line.new_no.or(line.old_no)?))
            }
            None => self.numbered(item),
        }
    }

    /// The file and the line number in the working tree of a line row: a diff line's new
    /// number, a File line, a Blame line.
    fn numbered(&self, item: &Item) -> Option<(String, u32)> {
        if let Some((group, path, row)) = item.diff_row() {
            return line_of(&self.repo, group, path, row)
                .and_then(|line| line.new_no)
                .map(|n| (path.to_owned(), n));
        }
        match item {
            Item::FileLine { index, .. } => {
                let file = self.repo.file.as_ref()?;
                Some((file.path.clone(), u32::try_from(index + 1).ok()?))
            }
            Item::BlameLine { index } => {
                let (path, lines) = self.repo.blame.as_ref()?;
                Some((path.clone(), lines.get(*index)?.line))
            }
            _ => None,
        }
    }

    /// The full id of the commit at the cursor: of the branch's commits or a Blame run.
    fn current_commit(&self) -> Option<String> {
        match &self.tree().current()?.item {
            Item::Commit { index } => {
                let history = self.repo.commits.as_ref()?;
                Some(history.commits.get(*index)?.oid.clone())
            }
            Item::BlameRun { first, .. } => {
                let (_, lines) = self.repo.blame.as_ref()?;
                lines.get(*first)?.commit.clone()
            }
            Item::HistoryCommit { index } => {
                let list = self.repo.history.as_ref()?;
                Some(list.commits.get(*index)?.oid.clone())
            }
            _ => None,
        }
    }

    /// The file `g f` opens, and the line to show: of the line or the file at the cursor.
    fn current_file(&self) -> Option<(String, Option<u32>)> {
        let item = &self.tree().current()?.item;
        if matches!(item, Item::FileLine { .. } | Item::BlameLine { .. }) {
            let (path, line) = self.edit_target()?;
            return Some((path, Some(line)));
        }
        if let Some((path, ..)) = self
            .repo
            .blame
            .as_ref()
            .filter(|_| matches!(item, Item::BlameRun { .. }))
        {
            return Some((path.clone(), None));
        }
        let (_, path) = item.file()?;
        let line = item
            .diff_row()
            .and_then(|(group, path, row)| line_of(&self.repo, group, path, row))
            .and_then(|l| l.new_no);
        Some((path.to_owned(), line))
    }

    /// Closes the screen at `address` (and those above it) when it is on the stack.
    fn close_screens(&mut self, prefix: &str) {
        if let Some(at) = self
            .stack
            .trail()
            .iter()
            .position(|address| address.starts_with(prefix))
        {
            self.stack.back_to(at);
        }
    }

    // ---- History ----

    /// Whether the History screen is on the stack: read from it when a read is about to
    /// start, not tracked through the ways a screen can leave it.
    fn history_open(&self) -> bool {
        self.stack
            .trail()
            .iter()
            .any(|address| address == "history")
    }

    /// The tree of the History screen, when it is on the stack.
    fn history_tree(&self) -> Option<&Tree<Item>> {
        self.stack.iter_screens().find_map(|screen| match screen {
            Screen::History(view) => Some(&view.tree),
            _ => None,
        })
    }

    /// The commit the cursor is on, in the History screen.
    fn history_cursor_oid(&self) -> Option<String> {
        let list = self.repo.history.as_ref()?;
        match &self.history_tree()?.current()?.item {
            Item::HistoryCommit { index } => list.commits.get(*index).map(|c| c.oid.clone()),
            _ => None,
        }
    }

    /// Opens the History screen on every ref, read from the top.
    pub(crate) fn open_history(&mut self) {
        if !self.history_open() {
            let mut list = HistoryList::new(HistoryScope::AllRefs);
            list.fingerprint = self.branch_fingerprint();
            self.repo.history = Some(list);
        }
        self.stack.open(Screen::History(View::default()));
        self.rebuild();
    }

    fn branch_fingerprint(&self) -> (Option<String>, Option<String>) {
        let branch = &self.repo.status.branch;
        (branch.head.clone(), branch.oid.clone())
    }

    /// Reads the list again from the top, and brings the cursor back to the commit it is on.
    fn history_reload(&mut self) {
        let oid = self.history_cursor_oid();
        if let Some(list) = self.repo.history.as_mut() {
            list.keep = oid.map(|oid| Keep {
                oid,
                rows: list.commits.len(),
            });
            list.walk = Walk::Wanted;
        }
    }

    /// Switches the History screen between every ref and the current branch.
    pub(crate) fn history_switch_scope(&mut self) {
        if let Some(list) = self.repo.history.as_mut() {
            list.scope = list.other_scope();
        }
        self.history_reload();
        self.rebuild();
    }

    /// The refs moved when HEAD or its branch did: the screen reads the list again. A change
    /// of the working tree does not move them.
    fn history_follows_refs(&mut self) {
        let fingerprint = self.branch_fingerprint();
        let moved = self
            .repo
            .history
            .as_ref()
            .is_some_and(|list| list.fingerprint != fingerprint && list.walk != Walk::Wanted);
        if moved && self.history_open() {
            self.history_reload();
        }
    }

    /// A read of the walk failed. A page that cannot continue its walk, because a ref moved,
    /// reads the list again from the top once and shows nothing of it; any other failure, and
    /// a second such failure, shows the error and reads nothing more.
    fn history_failed(&mut self, reason: &str, page: bool) {
        let lost = page
            && reason.contains("is not in the history")
            && self.repo.history.as_ref().is_some_and(|list| !list.retried);
        if lost {
            if let Some(list) = self.repo.history.as_mut() {
                list.retried = true;
            }
            self.history_reload();
            return;
        }
        if let Some(list) = self.repo.history.as_mut() {
            list.walk = Walk::Failed;
            list.error = Some(reason.to_owned());
        }
        self.notice = Some(reason.to_owned());
    }

    /// What the History screen and Status need of the engine's one walk, asked for in the
    /// order that keeps it consistent: History reads from the top when it wants to, pages
    /// forward while a reload looks for its commit, and Status's Commits come back once
    /// History has gone.
    fn reconcile_history(&mut self) {
        if self.history_open() {
            let fingerprint = self.branch_fingerprint();
            let near_end = self.cursor_near_history_end();
            let mut page = false;
            if let Some(list) = self.repo.history.as_mut() {
                match list.walk {
                    Walk::Wanted => {
                        list.walk = Walk::Starting;
                        list.fingerprint = fingerprint;
                        self.commands.push(CommandKind::LoadHistory {
                            scope: list.scope.clone(),
                        });
                    }
                    Walk::Open => page = list.seeking() || (list.more && near_end),
                    _ => {}
                }
            }
            if page {
                self.history_page();
            }
        } else {
            if self.repo.history.take().is_some() {
                self.commits_stale = true;
            }
            if self.commits_stale {
                self.commits_stale = false;
                if let Some(range) = &self.repo.range {
                    self.commands.push(CommandKind::LoadHistory {
                        scope: HistoryScope::Ref {
                            name: format!("{}..{}", range.base, range.tip),
                        },
                    });
                }
            }
        }
    }

    /// The cursor is within a screen of the last row the list shows.
    fn cursor_near_history_end(&self) -> bool {
        let Some(tree) = self.history_tree() else {
            return false;
        };
        let rows = tree.rows().len();
        tree.cursor_index()
            .is_some_and(|at| at + self.body_rows.max(10) >= rows)
    }

    /// Asks for the page after the last commit read, while the walk is open.
    pub(crate) fn history_page(&mut self) {
        let Some(list) = self.repo.history.as_mut() else {
            return;
        };
        if list.walk != Walk::Open || !list.more {
            return;
        }
        let Some(after) = list.last().map(str::to_owned) else {
            return;
        };
        list.walk = Walk::Paging;
        self.commands.push(CommandKind::LoadHistoryPage { after });
    }

    /// Puts the cursor on the commit a reload keeps, once it is read, or drops the wish when
    /// the reading is over without it.
    fn settle_history_cursor(&mut self) {
        let Some(list) = self.repo.history.as_mut() else {
            return;
        };
        let Some(keep) = list.keep.clone() else {
            return;
        };
        // Only a list that has been read again says where the commit is.
        if !matches!(list.walk, Walk::Open | Walk::Failed) {
            return;
        }
        let found = list.index_of(&keep.oid);
        if found.is_none() && list.seeking() {
            return;
        }
        list.keep = None;
        for screen in self.stack.iter_mut() {
            if let Screen::History(view) = screen {
                match found {
                    Some(index) => {
                        view.tree.move_to_id(&format!("commit/{index}"));
                    }
                    None => {
                        view.tree.move_to_id("head");
                    }
                }
            }
        }
    }

    /// Opens a Diff screen; it replaces the one on the stack, whose reads it would supersede.
    pub(crate) fn open_diff(&mut self, kind: DiffKind) {
        self.close_screens("diff/");
        if let DiffKind::Commit(oid) = &kind
            && self.repo.commit.as_ref().is_none_or(|c| &c.oid != oid)
        {
            self.repo.commit = None;
            self.repo
                .files
                .retain(|(group, _), _| *group != Group::Commit);
            self.commands
                .push(CommandKind::LoadCommitDetail { oid: oid.clone() });
        }
        self.stack.open(Screen::Diff {
            view: View::default(),
            kind,
        });
        self.rebuild();
    }

    /// Opens the File screen of `path`, at `line`; it replaces the one on the stack.
    fn open_file(&mut self, path: String, line: Option<u32>) {
        self.close_screens("file/");
        self.read_file(&path);
        self.stack.open(Screen::File {
            view: View::default(),
            path,
            keep: line,
        });
        self.rebuild();
    }

    /// Opens the Blame screen of `path`, at `line`; it replaces the one on the stack.
    fn open_blame(&mut self, path: String, line: Option<u32>) {
        self.close_screens("blame/");
        if self.repo.blame.as_ref().is_none_or(|(of, _)| of != &path) {
            self.repo.blame = None;
        }
        self.commands
            .push(CommandKind::LoadBlame { path: path.clone() });
        self.stack.open(Screen::Blame {
            view: View::default(),
            path,
            keep: line,
        });
        self.rebuild();
    }

    /// Reads `path` and its two diffs, for the File screen's lines and marks.
    fn read_file(&mut self, path: &str) {
        self.commands.push(CommandKind::ReadFile {
            path: path.to_owned(),
        });
        self.ask_diff(Group::Unstaged, path);
        self.ask_diff(Group::Staged, path);
    }

    /// Asks before a push: it is `--force-with-lease`, and a remote cannot take it back.
    fn ask_push(&mut self, now: Instant) {
        let branch = &self.repo.status.branch;
        let Some(head) = &branch.head else {
            return;
        };
        let question = match &branch.upstream {
            Some(upstream) => format!("Push {head} to {upstream}?"),
            None => format!("Push {head}? It has no upstream: the only remote becomes it."),
        };
        self.overlays.push(Overlay::Confirm {
            question,
            yes: Yes::Send(vec![CommandKind::PushWithLease]),
            guard: Guard::new(now, true),
        });
    }

    /// The next (`forward`) or previous row holding the search, from the cursor.
    fn find(&mut self, forward: bool) {
        let Some(search) = self.search.as_ref().map(|s| s.to_lowercase()) else {
            return;
        };
        let rows = self.tree().rows();
        let texts: Vec<String> = rows
            .iter()
            .map(|row| row.section.item.text(&self.repo).to_lowercase())
            .collect();
        let at = self.tree().cursor_index().unwrap_or(0);
        let count = texts.len();
        let found = (1..=count)
            .map(|step| {
                if forward {
                    (at + step) % count
                } else {
                    (at + count - step % count) % count
                }
            })
            .find(|&index| texts[index].contains(&search));
        match found {
            Some(index) => self.tree_mut().move_to(index),
            None => self.notice = Some(format!("Not found: {search}")),
        }
    }

    // ---- What the drawing asks ----

    /// What the menu's title says it acts on.
    pub fn target_title(&self) -> String {
        if let Some(merge) = self.merge() {
            let at = self.tree().cursor_index().unwrap_or(0);
            return match merge.conflict_at(at) {
                Some(index) => format!("Conflict {} · {}", index + 1, merge.state.path()),
                None => merge.state.path().to_owned(),
            };
        }
        if let Some((first, last)) = self.tree().selection() {
            return format!("{} rows selected", last - first + 1);
        }
        if let Some(title) = self
            .tree()
            .current()
            .and_then(|s| self.review_title(&s.item))
        {
            return title;
        }
        match self.tree().current().map(|s| &s.item) {
            Some(Item::Group { group, count }) => format!("{} ({count})", group.title()),
            Some(Item::File { path, .. }) => path.clone(),
            Some(Item::Hunk { path, hunk, .. }) => format!("Hunk {} · {path}", hunk + 1),
            Some(Item::Line { path, .. } | Item::Pair { path, .. }) => format!("Line · {path}"),
            Some(item @ (Item::FileLine { .. } | Item::BlameLine { .. })) => {
                self.numbered(item).map_or_else(
                    || "Status".to_owned(),
                    |(path, n)| format!("Line {n} · {path}"),
                )
            }
            _ => "Status".to_owned(),
        }
    }
}

/// The paths of the files `group` lists.
fn status_files(repo: &Repo, group: Group) -> Vec<String> {
    let rows = status::sections(repo, false);
    rows.into_iter()
        .find(|s| s.id == format!("group/{group:?}"))
        .map_or_default(|s| {
            s.children
                .into_iter()
                .filter_map(|c| match c.item {
                    Item::File { path, .. } => Some(path),
                    _ => None,
                })
                .collect()
        })
}

/// The description read for `branch`, trimmed; `None` when it has none or only spaces.
fn description(branch: &str, text: Option<&str>) -> Option<(String, String)> {
    text.map(str::trim)
        .filter(|text| !text.is_empty())
        .map(|text| (branch.to_owned(), text.to_owned()))
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    use gm_schema::{BranchInfo, Change, DiffLine, FileDiff, Hunk, HunkId, StatusEntry};
    use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

    fn entry(path: &str, staged: Option<Change>, unstaged: Option<Change>) -> StatusEntry {
        StatusEntry {
            path: path.to_owned(),
            orig_path: None,
            staged,
            unstaged,
            untracked: false,
            conflicted: false,
            submodule: None,
        }
    }

    fn app() -> App {
        let mut app = App::new(RepoStatus {
            root: "/repo".to_owned(),
            branch: BranchInfo {
                head: Some("feature".to_owned()),
                oid: Some("a41f9c2aaaa".to_owned()),
                ..BranchInfo::default()
            },
            entries: vec![
                entry("src/lib.rs", None, Some(Change::Modified)),
                entry("README.md", Some(Change::Modified), None),
            ],
        });
        app.take_commands();
        app
    }

    fn diff() -> FileDiff {
        let line = |kind, text: &str, new_no| DiffLine {
            kind,
            old_no: None,
            new_no,
            text: text.to_owned(),
            no_newline: false,
        };
        FileDiff {
            path: "src/lib.rs".to_owned(),
            old_path: None,
            binary: false,
            hunks: vec![Hunk {
                id: HunkId("h1".to_owned()),
                old_start: 3,
                old_lines: 2,
                new_start: 3,
                new_lines: 2,
                header: "fn main() {".to_owned(),
                commit: None,
                lines: vec![
                    line(LineKind::Context, "    let a = 1;", Some(3)),
                    line(LineKind::Removed, "    old();", None),
                    line(LineKind::Added, "    new();", Some(4)),
                ],
            }],
        }
    }

    pub(crate) fn key(app: &mut App, keys: &str, now: Instant) {
        for key in crate::nav::keys::parse_sequence(keys).unwrap() {
            let code = match key.code {
                Code::Char(c) => KeyCode::Char(c),
                Code::Enter => KeyCode::Enter,
                Code::Esc => KeyCode::Esc,
                Code::Tab => KeyCode::Tab,
                Code::Down => KeyCode::Down,
                Code::Backspace => KeyCode::Backspace,
                other => panic!("{other:?}"),
            };
            let mut modifiers = KeyModifiers::NONE;
            if key.ctrl {
                modifiers |= KeyModifiers::CONTROL;
            }
            if key.shift {
                modifiers |= KeyModifiers::SHIFT;
            }
            app.on_key_at(KeyEvent::new(code, modifiers), now);
        }
    }

    fn shown(app: &App) -> Vec<String> {
        app.tree()
            .rows()
            .iter()
            .map(|row| format!("{}{:?}", "  ".repeat(row.depth), row.section.item))
            .map(|text| text.chars().take(60).collect())
            .collect()
    }

    /// Colors every line of `job` as a keyword.
    fn all_keyword(job: &ColorJob) -> Vec<gm_schema::HighlightSpan> {
        vec![gm_schema::HighlightSpan {
            start: 0,
            end: job.text.len(),
            role: gm_schema::SyntaxRole::Keyword,
        }]
    }

    /// Colors `job` with the real highlighter, as the coloring thread does.
    fn highlighted(job: &ColorJob) -> Vec<gm_schema::HighlightSpan> {
        let language = gm_core::syntax::language_for_path(&job.path).unwrap();
        let stop = std::sync::atomic::AtomicBool::new(false);
        gm_core::syntax::highlight(language, &job.text, &stop).unwrap()
    }

    /// The foreground of the first character of `needle` on the drawn screen.
    fn drawn_fg(app: &mut App, needle: &str) -> ratatui::style::Color {
        let mut terminal =
            ratatui::Terminal::new(ratatui::backend::TestBackend::new(100, 30)).unwrap();
        terminal
            .draw(|frame| crate::draw::draw(frame, app))
            .unwrap();
        let buffer = terminal.backend().buffer();
        let (width, height) = (buffer.area.width, buffer.area.height);
        for y in 0..height {
            for x in 0..width {
                let rest: String = (x..width).map(|x| buffer[(x, y)].symbol()).collect();
                if rest.starts_with(needle) {
                    return buffer[(x, y)].fg;
                }
            }
        }
        panic!("{needle} is not on the screen");
    }

    fn keyword_fg() -> ratatui::style::Color {
        crate::draw::role_style(gm_schema::SyntaxRole::Keyword)
            .fg
            .unwrap_or(ratatui::style::Color::Reset)
    }

    fn ended(app: &mut App, id: u64, state: OperationState, detail: Option<&str>) {
        app.apply(&Event::OperationChanged {
            id: OperationId(id),
            state,
            detail: detail.map(str::to_owned),
        });
    }

    #[test]
    fn space_shift_c_commits_what_is_staged_with_the_message_written_in_the_box() {
        let now = Instant::now();
        let later = now + Duration::from_secs(2);
        let mut app = app();
        assert!(app.applies("commit"), "README.md is staged");
        key(&mut app, "<space> c", now);
        assert_eq!(app.mode(), Mode::Insert);
        app.on_paste("fix: keep the cursor");
        // Inside the guard's second, Ctrl+S is dropped.
        key(&mut app, "<c-s>", now);
        assert!(app.take_commands().is_empty());
        key(&mut app, "<c-s>", later);
        let sent = app.take_commands();
        assert_eq!(
            sent,
            [CommandKind::Commit {
                message: "fix: keep the cursor".to_owned(),
                member: None,
            }]
        );
        app.sent(OperationId(40), &sent[0]);
        // A second Ctrl+S while the first is in flight sends nothing.
        key(&mut app, "<c-s>", later);
        assert!(app.take_commands().is_empty());
        app.apply(&Event::Committed {
            id: OperationId(40),
            oid: "b52e0d1ffff".to_owned(),
        });
        ended(&mut app, 40, OperationState::Done, None);
        assert!(app.overlays.is_empty());
        assert_eq!(app.notice.as_deref(), Some("Committed b52e0d1."));
    }

    #[test]
    fn a_refused_commit_keeps_the_box_with_the_reason_and_nothing_staged_offers_no_commit() {
        let later = Instant::now() + Duration::from_secs(2);
        let mut app = app();
        app.run("commit", later);
        key(&mut app, "x", later);
        key(&mut app, "<c-s>", later + Duration::from_secs(2));
        let sent = app.take_commands();
        app.sent(OperationId(41), &sent[0]);
        ended(
            &mut app,
            41,
            OperationState::Failed,
            Some("a hook refused it"),
        );
        match app.overlays.last() {
            Some(Overlay::Text { composer, .. }) => {
                assert_eq!(composer.error.as_deref(), Some("a hook refused it"));
                assert_eq!(composer.pending, None);
                assert_eq!(composer.text, "x");
            }
            other => panic!("{other:?}"),
        }

        let mut clean = App::new(RepoStatus {
            entries: vec![entry("src/lib.rs", None, Some(Change::Modified))],
            ..app.repo.status.clone()
        });
        assert!(!clean.applies("commit"));
        clean.run("commit", later);
        assert!(clean.overlays.is_empty());
    }

    #[test]
    fn fetch_and_pull_go_at_once_and_push_asks_first() {
        let now = Instant::now();
        let later = now + Duration::from_secs(2);
        let mut app = app();
        assert!(!app.applies("remote.pull"), "no upstream");
        app.repo.status.branch.upstream = Some("origin/feature".to_owned());
        assert!(app.applies("remote.pull"));

        key(&mut app, "<space> f", now);
        let sent = app.take_commands();
        assert_eq!(sent, [CommandKind::Fetch]);
        app.sent(OperationId(50), &sent[0]);
        assert_eq!(app.notice.as_deref(), Some("Fetching…"));
        ended(&mut app, 50, OperationState::Executing, None);
        assert_eq!(app.notice.as_deref(), Some("Fetching…"));
        ended(&mut app, 50, OperationState::Done, None);
        assert_eq!(app.notice.as_deref(), Some("Fetched."));

        key(&mut app, "<space> p", now);
        let sent = app.take_commands();
        assert_eq!(sent, [CommandKind::Pull]);
        app.sent(OperationId(51), &sent[0]);
        ended(
            &mut app,
            51,
            OperationState::Failed,
            Some("not possible to fast-forward"),
        );
        assert_eq!(
            app.notice.as_deref(),
            Some("Pull failed: not possible to fast-forward")
        );

        key(&mut app, "<space> P", now);
        assert!(app.take_commands().is_empty());
        match app.overlays.last() {
            Some(Overlay::Confirm { question, .. }) => {
                assert_eq!(question, "Push feature to origin/feature?");
            }
            other => panic!("{other:?}"),
        }
        // An early yes is dropped; a later one pushes.
        key(&mut app, "y", now);
        assert!(app.take_commands().is_empty());
        key(&mut app, "y", later);
        let sent = app.take_commands();
        assert_eq!(sent, [CommandKind::PushWithLease]);
        app.sent(OperationId(52), &sent[0]);
        ended(&mut app, 52, OperationState::Done, None);
        assert_eq!(app.notice.as_deref(), Some("Pushed."));
    }

    #[test]
    fn the_spinner_runs_while_a_remote_operation_is_in_flight_and_redraws_only_when_it_moves() {
        let mut app = app();
        let start = Instant::now();
        app.dirty = false;
        app.tick(start + Duration::from_secs(5));
        assert!(!app.dirty, "an idle companion asks for no draw");

        app.sent(OperationId(60), &CommandKind::Fetch);
        let spinner = app.spinner.expect("a fetch starts the spinner");
        // A second operation, refused while the first runs, keeps the first one's animation.
        app.sent(OperationId(61), &CommandKind::Pull);
        assert_eq!(app.spinner, Some(spinner));
        ended(&mut app, 61, OperationState::Failed, Some("busy"));
        assert!(app.spinner.is_some(), "the fetch still runs");

        app.dirty = false;
        app.tick(spinner.started);
        assert!(!app.dirty, "the frame on screen is the one due");
        app.tick(spinner.started + crate::spinner::INTERVAL);
        assert!(app.dirty, "the next frame is due");
        app.dirty = false;
        app.tick(spinner.started + crate::spinner::INTERVAL);
        assert!(!app.dirty);

        ended(&mut app, 60, OperationState::Done, None);
        assert_eq!(app.spinner, None);
        assert_eq!(app.notice.as_deref(), Some("Fetched."));

        app.sent(OperationId(62), &CommandKind::PushWithLease);
        assert!(app.spinner.is_some());
        ended(&mut app, 62, OperationState::Failed, Some("rejected"));
        assert_eq!(app.spinner, None);
    }

    #[test]
    fn every_file_of_a_diff_is_colored_on_both_sides_and_a_late_answer_is_dropped() {
        let mut app = app();
        app.file_loaded(Group::Commit, "src/lib.rs", diff());
        let mut other = diff();
        other.path = "src/main.rs".to_owned();
        app.file_loaded(Group::Commit, "src/main.rs", other);
        let jobs = app.take_color_jobs();
        assert_eq!(jobs.len(), 4, "two files, each with its new and old side");
        for job in &jobs {
            app.colored(job, &all_keyword(job));
        }
        for path in ["src/lib.rs", "src/main.rs"] {
            let file = &app.repo.files[&(Group::Commit, path.to_owned())];
            let mut keys: Vec<_> = file.colors.keys().copied().collect();
            keys.sort_unstable();
            assert_eq!(keys, [(0, 0), (0, 1), (0, 2)], "{path}");
        }

        // The file changed after its jobs were sent: their answers are dropped.
        let mut newer = diff();
        newer.hunks[0].lines[2].text = "    newer();".to_owned();
        app.file_loaded(Group::Commit, "src/lib.rs", newer);
        for job in jobs.iter().filter(|job| job.path == "src/lib.rs") {
            app.colored(job, &all_keyword(job));
        }
        let file = &app.repo.files[&(Group::Commit, "src/lib.rs".to_owned())];
        assert!(!file.colors.contains_key(&(0, 2)));
    }

    /// Gives every decode job its answer, as the decoding thread would.
    fn decode_all(app: &mut App) {
        for (key, bytes, hash, draw) in app.take_decode_jobs() {
            app.decoded(key, hash, crate::images::decode(&bytes, draw));
        }
    }

    #[test]
    fn an_image_shows_on_the_file_screen_through_placeholders_sent_once() {
        use gm_schema::{ImageAt, ImageBytes};
        let mut app = app();
        app.graphics = Some(crate::kitty::Support { tmux: true });
        app.open_file("img/logo.png".to_owned(), None);
        for (n, kind) in (1..).zip(app.take_commands()) {
            app.sent(OperationId(n), &kind);
        }
        app.apply(&Event::FileRead {
            id: OperationId(1),
            file: gm_schema::FileView {
                path: "img/logo.png".to_owned(),
                size: 0,
                body: gm_schema::FileBody::Binary,
                truncated: false,
            },
        });
        let asked = app.take_commands();
        let read = CommandKind::ReadImage {
            path: "img/logo.png".to_owned(),
            at: ImageAt::Worktree,
        };
        assert_eq!(asked, std::slice::from_ref(&read));
        let png = crate::images::tests::png(40, 20);
        let answer = |id| Event::ImageRead {
            id: OperationId(id),
            path: "img/logo.png".to_owned(),
            at: ImageAt::Worktree,
            image: ImageBytes::Bytes { data: png.clone() },
        };
        app.sent(OperationId(9), &read);
        app.apply(&answer(9));
        decode_all(&mut app);
        let drawn = crate::draw::tests::screen(&mut app);
        assert!(drawn.contains("File · PNG 40×20 · "), "{drawn}");
        // 40x20 pixels in 8x16 cells: 5 columns, 2 rows of placeholders.
        let rows: Vec<&str> = drawn
            .lines()
            .filter(|line| line.contains(crate::kitty::PLACEHOLDER))
            .collect();
        assert_eq!(rows.len(), 2, "{drawn}");
        // Sent once, wrapped for tmux; drawn again, nothing more goes out.
        match app.take_requests().as_slice() {
            [Request::Graphics(text)] => {
                assert!(text.starts_with("\x1bPtmux;\x1b\x1b_Ga=T,U=1,f=100,t=d,i="));
                assert!(text.contains(",c=5,r=2,"), "{text:?}");
            }
            other => panic!("{other:?}"),
        }
        crate::draw::tests::screen(&mut app);
        assert!(app.take_requests().is_empty());
        // The same bytes read again are not decoded again.
        app.sent(OperationId(10), &read);
        app.apply(&answer(10));
        assert!(app.take_decode_jobs().is_empty());
    }

    #[test]
    fn a_changed_image_in_a_diff_shows_its_before_and_after_named_without_kitty() {
        use gm_schema::{ImageAt, ImageBytes};
        let mut app = App::new(RepoStatus {
            root: "/repo".to_owned(),
            branch: BranchInfo::default(),
            entries: vec![entry("img/logo.png", None, Some(Change::Modified))],
        });
        app.take_commands();
        let now = Instant::now();
        app.tree_mut().move_to_id("file/Unstaged/img/logo.png");
        key(&mut app, "<tab>", now);
        let asked = app.take_commands();
        app.sent(OperationId(7), &asked[0]);
        app.apply(&Event::DiffLoaded {
            id: OperationId(7),
            side: gm_schema::DiffSide::Unstaged,
            diff: FileDiff {
                path: "img/logo.png".to_owned(),
                old_path: None,
                binary: true,
                hunks: Vec::new(),
            },
        });
        // The index is the before, the working tree the after.
        let asked = app.take_commands();
        let at: Vec<&ImageAt> = asked
            .iter()
            .filter_map(|kind| match kind {
                CommandKind::ReadImage { at, .. } => Some(at),
                _ => None,
            })
            .collect();
        assert_eq!(at, [&ImageAt::Index, &ImageAt::Worktree]);
        for (n, kind) in (20..).zip(&asked) {
            app.sent(OperationId(n), kind);
        }
        app.apply(&Event::ImageRead {
            id: OperationId(20),
            path: "img/logo.png".to_owned(),
            at: ImageAt::Index,
            image: ImageBytes::Missing,
        });
        app.apply(&Event::ImageRead {
            id: OperationId(21),
            path: "img/logo.png".to_owned(),
            at: ImageAt::Worktree,
            image: ImageBytes::Bytes {
                data: crate::images::tests::png(3, 2),
            },
        });
        decode_all(&mut app);
        let drawn = crate::draw::tests::screen(&mut app);
        let line = drawn
            .lines()
            .find(|line| line.contains("Before ·"))
            .unwrap_or_default();
        assert!(
            line.contains("Before · not there: the image is new"),
            "{drawn}"
        );
        assert!(line.contains("│ After · PNG 3×2 · 94 B"), "{drawn}");
        assert!(!drawn.contains(crate::kitty::PLACEHOLDER));
        assert!(app.take_requests().is_empty());
    }

    /// Unfolds src/lib.rs and gives it its diff.
    fn unfolded(app: &mut App, now: Instant) {
        app.tree_mut().move_to_id("file/Unstaged/src/lib.rs");
        key(app, "<tab>", now);
        let asked = app.take_commands();
        assert_eq!(
            asked,
            [CommandKind::LoadDiff {
                path: "src/lib.rs".to_owned(),
                side: gm_schema::DiffSide::Unstaged
            }]
        );
        app.sent(OperationId(7), &asked[0]);
        app.apply(&Event::DiffLoaded {
            id: OperationId(7),
            side: gm_schema::DiffSide::Unstaged,
            diff: diff(),
        });
        app.take_color_jobs();
    }

    #[test]
    fn a_changed_line_is_tinted_whole_gutter_and_code_in_its_tone() {
        use crate::palette::{Palette, Rgb, Tints};
        let now = Instant::now();
        let mut app = app();
        unfolded(&mut app, now);
        let mut palette = Palette {
            foreground: Some(Rgb(220, 220, 220)),
            background: Some(Rgb(20, 20, 20)),
            ..Palette::default()
        };
        palette.ansi[1] = Some(Rgb(255, 0, 0));
        palette.ansi[2] = Some(Rgb(0, 255, 0));
        palette.ansi[4] = Some(Rgb(0, 0, 255));
        let tints = Tints::from_palette(&palette).unwrap();
        let area = Rect::new(0, 3, 100, 1);
        let rows = app.tree().rows();
        let tinted = |text: &str| {
            let row = rows
                .iter()
                .find(|row| {
                    row.section
                        .item
                        .diff_row()
                        .is_some_and(|(group, path, at)| {
                            line_of(&app.repo, group, path, at).is_some_and(|l| l.text == text)
                        })
                })
                .unwrap();
            crate::draw::row_backgrounds(&tints, &app, row, false, false, area)
        };
        // `old();` was replaced by `new();`: one red span and one blue span, each over the
        // whole row, gutter included.
        assert_eq!(tinted("    old();"), [(area, tints.removed)]);
        assert_eq!(tinted("    new();"), [(area, tints.modified)]);
        assert!(tinted("    let a = 1;").is_empty());
    }

    #[test]
    fn long_diff_lines_on_status_wrap_in_unified_and_split_and_space_d_w_cuts_them() {
        let now = Instant::now();
        let mut app = app();
        app.tree_mut().move_to_id("file/Unstaged/src/lib.rs");
        key(&mut app, "<tab>", now);
        let asked = app.take_commands();
        app.sent(OperationId(7), &asked[0]);
        let mut long = diff();
        long.hunks[0].lines[2].text = format!("    new({}end);", "x".repeat(120));
        app.apply(&Event::DiffLoaded {
            id: OperationId(7),
            side: gm_schema::DiffSide::Unstaged,
            diff: long,
        });
        // Unified at 100 columns: the code has 91 columns, so the added line takes two rows
        // and its bar runs down the second, as on the File screen.
        let drawn = crate::draw::tests::screen(&mut app);
        let lines: Vec<&str> = drawn.lines().collect();
        let at = lines
            .iter()
            .position(|l| l.contains("▎    4      new(xxx"))
            .unwrap_or_else(|| panic!("{drawn}"));
        assert!(lines[at + 1].starts_with(" ▎       xxx"), "{drawn}");
        assert!(lines[at + 1].contains("xend);"), "{drawn}");
        // Split: the new side wraps in its half; the row is as tall as that side.
        key(&mut app, "<space> v s", now);
        let split = crate::draw::tests::screen(&mut app);
        let lines: Vec<&str> = split.lines().collect();
        let at = lines
            .iter()
            .position(|l| l.contains("│▎    4      new(x"))
            .unwrap_or_else(|| panic!("{split}"));
        assert!(lines[at + 1].contains("│▎       xxx"), "{split}");
        assert!(lines.iter().any(|l| l.contains("xend);")), "{split}");
        // Cut: nothing past the edge shows.
        key(&mut app, "<space> v w", now);
        let cut = crate::draw::tests::screen(&mut app);
        assert!(!cut.contains("xend);"), "{cut}");
    }

    #[test]
    fn status_lists_the_branch_and_the_groups_and_a_file_unfolds_into_its_hunks() {
        let now = Instant::now();
        let mut app = app();
        let rows = shown(&app);
        assert!(rows[0].starts_with("Header { label: \"Head:\""), "{rows:?}");
        assert!(
            rows.iter()
                .any(|r| r.starts_with("Group { group: Unstaged, count: 1")),
            "{rows:?}"
        );
        assert!(
            rows.iter()
                .any(|r| r.starts_with("Group { group: Staged, count: 1")),
            "{rows:?}"
        );
        unfolded(&mut app, now);
        let rows = shown(&app);
        assert!(
            rows.iter().any(|r| r.contains("Hunk { group: Unstaged")),
            "{rows:?}"
        );
        assert_eq!(
            rows.iter().filter(|r| r.contains("Line {")).count(),
            3,
            "{rows:?}"
        );
    }

    #[test]
    fn space_s_stages_the_hunk_and_the_menu_stays_for_the_next() {
        let now = Instant::now();
        let mut app = app();
        unfolded(&mut app, now);
        key(&mut app, "<down>", now); // the hunk
        key(&mut app, "<space>", now);
        assert!(app.input.pending(Mode::Normal).is_some(), "the menu shows");
        assert!(app.applies("stage") && !app.applies("unstage"));
        key(&mut app, "s", now);
        assert_eq!(
            app.take_commands(),
            [CommandKind::Stage {
                target: StageTarget::Hunk {
                    path: "src/lib.rs".to_owned(),
                    hunk: HunkId("h1".to_owned())
                }
            }]
        );
        assert!(
            app.input.pending(Mode::Normal).is_some(),
            "stage repeats: the menu stays"
        );
        key(&mut app, "<esc>", now);
        assert!(app.input.pending(Mode::Normal).is_none());
    }

    #[test]
    fn a_selection_stages_its_changed_lines() {
        let now = Instant::now();
        let mut app = app();
        unfolded(&mut app, now);
        key(&mut app, "<down> <down> V j j", now); // context, removed, added
        assert_eq!(app.mode(), Mode::Visual);
        key(&mut app, "<space> s", now);
        assert_eq!(
            app.take_commands(),
            [CommandKind::Stage {
                target: StageTarget::Lines {
                    path: "src/lib.rs".to_owned(),
                    hunk: HunkId("h1".to_owned()),
                    lines: vec![1, 2]
                }
            }]
        );
        assert_eq!(app.mode(), Mode::Normal);
    }

    /// A hunk whose two removed lines are replaced by two added ones: Split pairs the first
    /// removed with the first added, so a pair is not a span of the unified rows.
    fn two_for_two() -> FileDiff {
        let line = |kind, text: &str, old_no, new_no| DiffLine {
            kind,
            old_no,
            new_no,
            text: text.to_owned(),
            no_newline: false,
        };
        FileDiff {
            path: "src/lib.rs".to_owned(),
            old_path: None,
            binary: false,
            hunks: vec![Hunk {
                id: HunkId("h1".to_owned()),
                old_start: 1,
                old_lines: 4,
                new_start: 1,
                new_lines: 4,
                header: String::new(),
                commit: None,
                lines: vec![
                    line(LineKind::Context, "fn a() {", Some(1), Some(1)),
                    line(LineKind::Removed, "    one();", Some(2), None),
                    line(LineKind::Removed, "    two();", Some(3), None),
                    line(LineKind::Added, "    ONE();", None, Some(2)),
                    line(LineKind::Added, "    TWO();", None, Some(3)),
                    line(LineKind::Context, "}", Some(4), Some(4)),
                ],
            }],
        }
    }

    /// An app `width` columns wide in Split, with src/lib.rs unfolded on `two_for_two`.
    fn split_app(width: u16, now: Instant) -> App {
        let mut app = app();
        app.layout = Layout::Split;
        app.fit_layout(width);
        app.tree_mut().move_to_id("file/Unstaged/src/lib.rs");
        key(&mut app, "<tab>", now);
        let asked = app.take_commands();
        app.sent(OperationId(7), &asked[0]);
        app.apply(&Event::DiffLoaded {
            id: OperationId(7),
            side: gm_schema::DiffSide::Unstaged,
            diff: two_for_two(),
        });
        app.take_color_jobs();
        app
    }

    #[test]
    fn selecting_a_split_row_stages_its_two_lines_and_no_others() {
        let now = Instant::now();
        let mut app = split_app(120, now);
        // The file, the hunk, the context pair, then the first changed pair.
        key(&mut app, "<down> <down> <down>", now);
        assert!(
            matches!(
                app.tree().current().map(|s| &s.item),
                Some(Item::Pair {
                    old: Some(_),
                    new: Some(_),
                    ..
                })
            ),
            "{:?}",
            shown(&app)
        );
        key(&mut app, "V <space> s", now);
        assert_eq!(
            app.take_commands(),
            [CommandKind::Stage {
                target: StageTarget::Lines {
                    path: "src/lib.rs".to_owned(),
                    hunk: HunkId("h1".to_owned()),
                    // `one` and `ONE`; `two`, between them in the hunk, is not selected.
                    lines: vec![1, 3]
                }
            }]
        );
    }

    #[test]
    fn switching_the_layout_keeps_the_cursor_on_its_line() {
        let now = Instant::now();
        let mut app = split_app(120, now);
        key(&mut app, "<down> <down> <down> <down>", now); // the pair two / TWO
        key(&mut app, "<space> v s", now);
        assert_eq!(app.layout, Layout::Unified);
        assert!(matches!(
            app.tree().current().map(|s| &s.item),
            Some(Item::Line { row: 5, .. })
        ));
        assert_eq!(app.edit_target(), Some(("src/lib.rs".to_owned(), 3)));
        key(&mut app, "<space> v s", now);
        assert!(matches!(
            app.tree().current().map(|s| &s.item),
            Some(Item::Pair { new: Some(5), .. })
        ));
    }

    #[test]
    fn split_chosen_before_a_diff_is_read_lays_it_out_split() {
        let now = Instant::now();
        let mut app = app();
        app.fit_layout(120);
        key(&mut app, "<space> v s", now);
        assert_eq!(app.layout, Layout::Split);
        app.tree_mut().move_to_id("file/Unstaged/src/lib.rs");
        key(&mut app, "<tab>", now);
        let asked = app.take_commands();
        app.sent(OperationId(7), &asked[0]);
        app.apply(&Event::DiffLoaded {
            id: OperationId(7),
            side: gm_schema::DiffSide::Unstaged,
            diff: two_for_two(),
        });
        app.fit_layout(120);
        assert!(
            shown(&app).iter().any(|row| row.contains("Pair {")),
            "{:?}",
            shown(&app)
        );
    }

    #[test]
    fn a_narrow_terminal_shows_split_as_unified_and_says_why() {
        let now = Instant::now();
        let mut app = split_app(90, now);
        assert!(shown(&app).iter().any(|row| row.contains("Line {")));
        assert!(!shown(&app).iter().any(|row| row.contains("Pair {")));
        // Widening the terminal brings Split back.
        app.fit_layout(120);
        assert!(shown(&app).iter().any(|row| row.contains("Pair {")));
        app.fit_layout(90);
        assert_eq!(app.notice.as_deref(), Some(split_too_narrow().as_str()));
    }

    #[test]
    fn a_split_row_draws_the_old_line_beside_the_new_one() {
        let now = Instant::now();
        let mut app = split_app(120, now);
        let mut terminal =
            ratatui::Terminal::new(ratatui::backend::TestBackend::new(120, 30)).unwrap();
        terminal
            .draw(|frame| crate::draw::draw(frame, &mut app))
            .unwrap();
        let buffer = terminal.backend().buffer();
        let rows: Vec<String> = (0..buffer.area.height)
            .map(|y| {
                (0..buffer.area.width)
                    .map(|x| buffer[(x, y)].symbol())
                    .collect()
            })
            .collect();
        let row = rows
            .iter()
            .find(|row| row.contains("one();"))
            .expect("the pair is drawn");
        assert!(row.contains("ONE();"), "{row}");
        // Both sides in the File screen's gutter: a bar, then the number.
        assert!(row.contains(" ▎    2      one();"), "{row}");
        assert!(row.contains("│▎    2      ONE();"), "{row}");
        let separator = row.find('│').unwrap();
        assert!(row.find("one();").unwrap() < separator);
        assert!(row.find("ONE();").unwrap() > separator);
    }

    #[test]
    fn q_quits_from_status_and_esc_first_clears_a_selection() {
        let now = Instant::now();
        let mut app = app();
        key(&mut app, "V j <esc>", now);
        assert_eq!(app.mode(), Mode::Normal);
        assert!(!app.quit);
        key(&mut app, "q", now);
        assert!(app.quit);
    }

    #[test]
    fn search_finds_a_line_and_n_goes_on() {
        let now = Instant::now();
        let mut app = app();
        unfolded(&mut app, now);
        app.tree_mut().move_to(0);
        key(&mut app, "/ n e w <cr>", now);
        assert!(matches!(
            app.tree().current().map(|s| &s.item),
            Some(Item::Line { row: 3, .. })
        ));
        key(&mut app, "/ R E A D <cr>", now);
        assert!(
            matches!(app.tree().current().map(|s| &s.item), Some(Item::File { path, .. }) if path == "README.md")
        );
    }

    #[test]
    fn status_shows_the_branchs_commits_and_the_stashes() {
        use gm_schema::{CommitSummary, History, RevisionRange, StashEntry};
        let mut app = App::new(app().repo.status.clone());
        let asked = app.take_commands();
        assert!(asked.contains(&CommandKind::ListStashes), "{asked:?}");
        app.sent(
            OperationId(1),
            &CommandKind::LoadBranchChange { base: None },
        );
        app.apply(&Event::RevisionRangeLoaded {
            id: OperationId(1),
            range: RevisionRange {
                from_name: "api".to_owned(),
                base: "b0".to_owned(),
                tip: "t9".to_owned(),
                ..RevisionRange::default()
            },
        });
        let asked = app.take_commands();
        assert_eq!(
            asked,
            [CommandKind::LoadHistory {
                scope: HistoryScope::Ref {
                    name: "b0..t9".to_owned()
                }
            }]
        );
        app.sent(OperationId(2), &asked[0]);
        // The read reports Done before its answer: the answer still lands.
        app.apply(&Event::OperationChanged {
            id: OperationId(2),
            state: OperationState::Done,
            detail: None,
        });
        let commit = |short: &str, subject: &str| CommitSummary {
            oid: short.to_owned(),
            parents: Vec::new(),
            short: short.to_owned(),
            subject: subject.to_owned(),
            refs: Vec::new(),
            author_time: 0,
        };
        app.apply(&Event::HistoryLoaded {
            id: OperationId(2),
            history: History {
                commits: vec![commit("t9", "Add the ui"), commit("t8", "Start")],
                unborn: false,
                more: false,
            },
        });
        app.apply(&Event::StashesListed {
            id: OperationId(3),
            stashes: vec![StashEntry {
                index: 0,
                oid: "s0".to_owned(),
                message: "On feature: try".to_owned(),
                branch: Some("feature".to_owned()),
                time: 0,
            }],
        });
        let rows = shown(&app);
        let texts: Vec<String> = app
            .tree()
            .rows()
            .iter()
            .map(|row| row.section.item.text(&app.repo))
            .collect();
        assert!(
            rows.iter().any(|r| r.starts_with("Commits { count: 2")),
            "{rows:?}"
        );
        assert!(texts.contains(&"t9 Add the ui".to_owned()), "{texts:?}");
        assert!(
            rows.iter().any(|r| r.starts_with("Stashes { count: 1")),
            "{rows:?}"
        );
        assert!(
            texts.contains(&"stash@{0} On feature: try".to_owned()),
            "{texts:?}"
        );
        // `/` finds a commit.
        app.tree_mut().move_to(0);
        key(&mut app, "/ S t a r t <cr>", Instant::now());
        assert!(matches!(
            app.tree().current().map(|s| &s.item),
            Some(Item::Commit { index: 1 })
        ));
    }

    #[test]
    fn status_shows_the_branchs_diff_folded_below_its_commits() {
        use gm_schema::{CommitFile, CommitSummary, History, RevisionRange};
        let now = Instant::now();
        let mut app = app();
        app.sent(
            OperationId(1),
            &CommandKind::LoadBranchChange { base: None },
        );
        let file = |path: &str, change| CommitFile {
            path: path.to_owned(),
            old_path: None,
            change,
            added: 1,
            deleted: 1,
            binary: false,
        };
        app.apply(&Event::RevisionRangeLoaded {
            id: OperationId(1),
            range: RevisionRange {
                from_name: "main".to_owned(),
                base: "b0".to_owned(),
                tip: "t9".to_owned(),
                files: vec![
                    file("src/lib.rs", Change::Modified),
                    file("docs/new.md", Change::Added),
                ],
                ..RevisionRange::default()
            },
        });
        let asked = app.take_commands();
        app.sent(OperationId(2), &asked[0]);
        app.apply(&Event::HistoryLoaded {
            id: OperationId(2),
            history: History {
                commits: vec![CommitSummary {
                    oid: "t9".to_owned(),
                    parents: Vec::new(),
                    short: "t9".to_owned(),
                    subject: "Add the ui".to_owned(),
                    refs: Vec::new(),
                    author_time: 0,
                }],
                unborn: false,
                more: false,
            },
        });
        // Folded at first, right below the commits.
        let rows = shown(&app);
        let commits = rows
            .iter()
            .position(|r| r.starts_with("Commits {"))
            .unwrap();
        assert!(
            rows[commits + 2].starts_with("Group { group: Branch, count: 2"),
            "{rows:?}"
        );
        assert_eq!(rows.len(), commits + 3, "{rows:?}");
        // Tab unfolds it: each file with its status.
        app.tree_mut().move_to(commits + 2);
        key(&mut app, "<tab>", now);
        let rows = shown(&app);
        assert!(
            rows[commits + 3].contains("path: \"src/lib.rs\", letter: 'M'"),
            "{rows:?}"
        );
        assert!(
            rows[commits + 4].contains("path: \"docs/new.md\", letter: 'A'"),
            "{rows:?}"
        );
        // Tab on a file reads the branch's diff and shows the file's changes.
        app.tree_mut().move_to(commits + 3);
        key(&mut app, "<tab>", now);
        let asked = app.take_commands();
        let stack = asked
            .iter()
            .find(|c| matches!(c, CommandKind::LoadRevisionStack { .. }))
            .expect("the branch's diff is read");
        app.sent(OperationId(3), stack);
        app.apply(&Event::RevisionStackLoaded {
            id: OperationId(3),
            diffs: vec![diff()],
        });
        let rows = shown(&app);
        assert!(
            rows[commits + 4].starts_with("    Hunk { group: Branch, path: \"src/lib.rs\""),
            "{rows:?}"
        );
        assert!(
            rows.iter()
                .any(|r| r.starts_with("      Line { group: Branch")),
            "{rows:?}"
        );
        // Nothing of the branch's diff can be staged from Status.
        assert!(!app.applies("stage") && !app.applies("unstage"));
    }

    fn mouse(app: &mut App, kind: MouseEventKind, column: u16, row: u16, now: Instant) {
        app.on_mouse_at(
            MouseEvent {
                kind,
                column,
                row,
                modifiers: KeyModifiers::NONE,
            },
            now,
        );
        crate::draw::tests::screen(app);
    }

    #[test]
    fn the_wheel_scrolls_past_the_cursor_and_carries_it_along() {
        let now = Instant::now();
        let mut app = app();
        key(&mut app, "?", now);
        crate::draw::tests::screen(&mut app);
        assert_eq!(app.tree().cursor_index(), Some(0));
        for _ in 0..5 {
            mouse(&mut app, MouseEventKind::ScrollDown, 10, 5, now);
        }
        // The view went on although the cursor's row left it; the cursor came along onto
        // the first row shown.
        assert_eq!(app.view().scroll, 15);
        assert_eq!(app.tree().cursor_index(), Some(15));
        for _ in 0..2 {
            mouse(&mut app, MouseEventKind::ScrollUp, 10, 5, now);
        }
        assert_eq!(app.view().scroll, 9);
        assert_eq!(
            app.tree().cursor_index(),
            Some(15),
            "still on screen: it stays"
        );
        // A key moves the cursor, and the view follows it again.
        key(&mut app, "G", now);
        crate::draw::tests::screen(&mut app);
        let (_, bar) = app.bar.expect("the keys overflow the screen");
        assert_eq!(app.view().scroll, bar.max);
        for _ in 0..100 {
            mouse(&mut app, MouseEventKind::ScrollDown, 10, 5, now);
        }
        assert_eq!(app.view().scroll, bar.max, "the view stops at the end");
    }

    #[test]
    fn the_scroll_bar_shows_where_the_view_is_and_its_thumb_drags_it() {
        let now = Instant::now();
        let mut app = app();
        key(&mut app, "?", now);
        let drawn = crate::draw::tests::screen(&mut app);
        let (track, bar) = app.bar.expect("the keys overflow the screen");
        // The last column, at the top.
        assert_eq!(track.x, 99);
        let first: Vec<&str> = drawn.lines().collect();
        assert!(first[0].ends_with('█'), "{drawn}");
        assert!(
            !first[usize::from(track.height) - 1].ends_with('█'),
            "{drawn}"
        );
        // A press on the track below the thumb jumps there; the thumb then follows the
        // pointer while the button is held.
        let bottom = track.y + track.height - 1;
        mouse(
            &mut app,
            MouseEventKind::Down(MouseButton::Left),
            99,
            bottom,
            now,
        );
        assert_eq!(app.view().scroll, bar.max);
        let drawn = crate::draw::tests::screen(&mut app);
        let lines: Vec<&str> = drawn.lines().collect();
        assert!(lines[usize::from(bottom)].ends_with('█'), "{drawn}");
        mouse(
            &mut app,
            MouseEventKind::Drag(MouseButton::Left),
            40,
            0,
            now,
        );
        assert_eq!(app.view().scroll, 0);
        mouse(&mut app, MouseEventKind::Up(MouseButton::Left), 40, 0, now);
        // The cursor was carried along and is on screen; a drag over the rows now selects
        // again instead of moving the thumb.
        let cursor = app.tree().cursor_index().unwrap_or_default();
        assert!(cursor < usize::from(track.height), "{cursor}");
        mouse(
            &mut app,
            MouseEventKind::Drag(MouseButton::Left),
            40,
            3,
            now,
        );
        assert_eq!(app.view().scroll, 0);
    }

    #[test]
    fn the_keys_screen_stacks_on_status_scrolls_and_goes_back() {
        let now = Instant::now();
        let mut app = app();
        app.tree_mut().move_to_id("file/Unstaged/src/lib.rs");
        let on_status = app.tree().cursor_index();
        key(&mut app, "?", now);
        assert_eq!(app.stack.trail(), ["status", "keys"]);
        assert!(matches!(
            app.tree().rows().first().map(|r| &r.section.item),
            Some(Item::KeyGroup { title: "Move", .. })
        ));
        // It moves and searches like any screen; Status's actions do not apply on it.
        key(&mut app, "G", now);
        assert_eq!(app.tree().cursor_index(), Some(app.tree().rows().len() - 1));
        key(&mut app, "g g / u n s t a g e <space> w h a t <cr>", now);
        assert!(matches!(
            app.tree().current().map(|s| &s.item),
            Some(Item::Binding { description, .. }) if description.starts_with("Unstage what")
        ));
        assert!(!app.applies("stage") && !app.applies("go.branch"));
        // An answer from the engine still lands on Status underneath.
        app.apply(&Event::ChangeStatsLoaded {
            id: OperationId(5),
            stats: gm_schema::ChangeStats::default(),
        });
        assert_eq!(app.stack.trail(), ["status", "keys"]);
        let groups: Vec<&str> = app
            .tree()
            .rows()
            .iter()
            .filter_map(|r| match r.section.item {
                Item::KeyGroup { title, .. } => Some(title),
                _ => None,
            })
            .collect();
        let mut once = groups.clone();
        once.sort_unstable();
        once.dedup();
        assert_eq!(groups.len(), once.len(), "each group once: {groups:?}");
        key(&mut app, "q", now);
        assert_eq!(app.stack.trail(), ["status"]);
        assert!(!app.quit);
        assert_eq!(
            app.tree().cursor_index(),
            on_status,
            "Status as it was left"
        );
        key(&mut app, "? <esc>", now);
        assert_eq!(app.stack.trail(), ["status"]);
    }

    fn texts(app: &App) -> Vec<String> {
        app.tree()
            .rows()
            .iter()
            .map(|row| row.section.item.text(&app.repo))
            .collect()
    }

    #[test]
    fn the_branch_and_a_commit_open_on_the_diff_screen() {
        let now = Instant::now();
        let mut app = app();
        app.sent(
            OperationId(1),
            &CommandKind::LoadBranchChange { base: None },
        );
        let file = gm_schema::CommitFile {
            path: "src/lib.rs".to_owned(),
            old_path: None,
            change: gm_schema::Change::Modified,
            added: 1,
            deleted: 1,
            binary: false,
        };
        app.apply(&Event::RevisionRangeLoaded {
            id: OperationId(1),
            range: gm_schema::RevisionRange {
                from_name: "main".to_owned(),
                to_name: "feature".to_owned(),
                base: "b0".to_owned(),
                tip: "t9".to_owned(),
                files: vec![file.clone()],
                ..gm_schema::RevisionRange::default()
            },
        });
        app.take_commands();
        key(&mut app, "g d", now);
        assert_eq!(app.stack.trail(), ["status", "diff/branch"]);
        let asked = app.take_commands();
        assert!(
            matches!(asked.as_slice(), [CommandKind::LoadRevisionStack { files, .. }] if files.len() == 1),
            "{asked:?}"
        );
        app.sent(OperationId(2), &asked[0]);
        app.apply(&Event::RevisionStackLoaded {
            id: OperationId(2),
            diffs: vec![diff()],
        });
        let rows = shown(&app);
        assert!(rows[0].contains("feature against main"), "{rows:?}");
        assert!(
            rows.iter().any(|r| r.contains("Hunk { group: Branch")),
            "{rows:?}"
        );
        assert!(!app.applies("stage"), "read-only");
        // A commit replaces the branch's diff on the stack.
        let commit = gm_schema::CommitSummary {
            oid: "c0ffee1234".to_owned(),
            parents: Vec::new(),
            short: "c0ffee1".to_owned(),
            subject: "Tidy".to_owned(),
            refs: Vec::new(),
            author_time: 0,
        };
        app.sent(
            OperationId(3),
            &CommandKind::LoadHistory {
                scope: gm_schema::HistoryScope::Ref {
                    name: "b0..t9".to_owned(),
                },
            },
        );
        app.apply(&Event::HistoryLoaded {
            id: OperationId(3),
            history: gm_schema::History {
                commits: vec![commit],
                unborn: false,
                more: false,
            },
        });
        key(&mut app, "q", now);
        assert!(app.tree_mut().move_to_id("commit/0"));
        key(&mut app, "<cr>", now);
        assert_eq!(app.stack.trail(), ["status", "diff/c0ffee1"]);
        let asked = app.take_commands();
        assert_eq!(
            asked,
            [CommandKind::LoadCommitDetail {
                oid: "c0ffee1234".to_owned()
            }]
        );
        app.sent(OperationId(4), &asked[0]);
        app.apply(&Event::CommitDetailLoaded {
            id: OperationId(4),
            detail: gm_schema::CommitDetail {
                oid: "c0ffee1234".to_owned(),
                short: "c0ffee1".to_owned(),
                subject: "Tidy".to_owned(),
                files: vec![file],
                ..gm_schema::CommitDetail::default()
            },
        });
        let asked = app.take_commands();
        assert!(
            matches!(asked.as_slice(), [CommandKind::LoadCommitStack { oid, .. }] if oid == "c0ffee1234"),
            "{asked:?}"
        );
        assert!(texts(&app)[0].contains("c0ffee1 Tidy"), "{:?}", texts(&app));
    }

    #[test]
    fn g_f_opens_the_file_at_the_line_and_enter_opens_the_editor_there() {
        let now = Instant::now();
        let mut app = app();
        unfolded(&mut app, now);
        key(&mut app, "<down> <down> <down> <down>", now); // the added line 4
        key(&mut app, "g f", now);
        assert_eq!(app.stack.trail(), ["status", "file/src/lib.rs"]);
        let asked = app.take_commands();
        assert!(
            asked.contains(&CommandKind::ReadFile {
                path: "src/lib.rs".to_owned()
            }),
            "{asked:?}"
        );
        let read = asked
            .iter()
            .position(|k| matches!(k, CommandKind::ReadFile { .. }))
            .unwrap();
        app.sent(OperationId(9), &asked[read]);
        let text = (1..=30)
            .map(|n| format!("line {n}"))
            .collect::<Vec<_>>()
            .join("\n");
        app.apply(&Event::FileRead {
            id: OperationId(9),
            file: gm_schema::FileView {
                path: "src/lib.rs".to_owned(),
                size: 0,
                body: gm_schema::FileBody::Text { text },
                truncated: false,
            },
        });
        // The cursor is on line 4; the unstaged diff marks it; every line shows, none folded,
        // and no header: the mode line names the file.
        assert!(matches!(
            app.tree().current().map(|s| &s.item),
            Some(Item::FileLine {
                index: 3,
                mark: crate::status::Mark::Changed {
                    kind: crate::status::LineChange::Modified,
                    staged: false
                }
            })
        ));
        let rows = shown(&app);
        assert_eq!(rows.len(), 30, "{rows:?}");
        assert!(rows.iter().all(|r| r.starts_with("FileLine")), "{rows:?}");
        // The change is a bar before the number, as an editor's sign column shows it.
        let drawn = crate::draw::tests::screen(&mut app);
        assert!(drawn.contains("     3  line 3"), "{drawn}");
        assert!(drawn.contains(" ▎    4  line 4"), "{drawn}");
        assert!(drawn.contains(" status › file/src/lib.rs "), "{drawn}");
        key(&mut app, "<cr>", now);
        assert_eq!(
            app.take_requests(),
            [Request::Edit {
                path: "/repo/src/lib.rs".to_owned(),
                line: 4
            }]
        );
    }

    /// Sends what the app asked, numbering the operations from `first`, and answers its file
    /// read with `lines` lines.
    fn read_file_of(app: &mut App, first: u64, lines: usize) {
        let mut read = None;
        for (n, kind) in (first..).zip(app.take_commands()) {
            app.sent(OperationId(n), &kind);
            if let CommandKind::ReadFile { path } = kind {
                read = Some((n, path));
            }
        }
        let (n, path) = read.expect("the file is read");
        let text = (1..=lines)
            .map(|n| format!("line {n}"))
            .collect::<Vec<_>>()
            .join("\n");
        app.apply(&Event::FileRead {
            id: OperationId(n),
            file: gm_schema::FileView {
                path,
                size: 0,
                body: gm_schema::FileBody::Text { text },
                truncated: false,
            },
        });
    }

    fn found(query: &str, paths: &[&str], line: Option<u32>) -> gm_schema::FileSearch {
        gm_schema::FileSearch {
            query: query.to_owned(),
            hits: paths
                .iter()
                .map(|path| gm_schema::FileHit {
                    path: (*path).to_owned(),
                    ranges: vec![(0, 1)],
                })
                .collect(),
            matched: paths.len(),
            files: 40,
            indexing: false,
            line,
        }
    }

    #[test]
    fn space_o_finds_a_file_and_opens_it_at_the_line_of_the_query() {
        let now = Instant::now();
        let mut app = app();
        key(&mut app, "g o", now);
        assert_eq!(app.mode(), Mode::Insert);
        assert_eq!(
            app.take_commands(),
            [
                CommandKind::IndexFiles,
                CommandKind::SearchFiles {
                    query: String::new()
                }
            ]
        );
        // `q` types: the picker takes every key.
        key(&mut app, "q", now);
        key(&mut app, "<bs> l i b : 4", now);
        let asked = app.take_commands();
        assert_eq!(
            asked.last(),
            Some(&CommandKind::SearchFiles {
                query: "lib:4".to_owned()
            })
        );
        for (n, kind) in (1..).zip(&asked) {
            app.sent(OperationId(n), kind);
        }
        let newest = u64::try_from(asked.len()).unwrap();
        // A late answer to an older query is dropped.
        app.apply(&Event::FilesFound {
            id: OperationId(1),
            search: found("q", &["q.rs"], None),
        });
        let late = crate::draw::tests::screen(&mut app);
        assert!(!late.contains("q.rs"), "{late}");
        app.apply(&Event::FilesFound {
            id: OperationId(newest),
            search: found("lib:4", &["src/lib.rs", "lib/other.rs"], Some(4)),
        });
        let listed = crate::draw::tests::screen(&mut app);
        assert!(listed.contains("Open a file"), "{listed}");
        assert!(listed.contains("› lib:4"), "{listed}");
        assert!(listed.contains("2/40"), "{listed}");
        assert!(listed.contains("lib/other.rs"), "{listed}");
        // The list read again: the picker searches it.
        app.apply(&Event::FilesIndexed {
            id: OperationId(99),
            files: 41,
        });
        assert_eq!(
            app.take_commands(),
            [CommandKind::SearchFiles {
                query: "lib:4".to_owned()
            }]
        );
        key(&mut app, "<down> <down>", now);
        assert_eq!(app.picker_mut().map(|p| p.selected), Some(0));
        key(&mut app, "<cr>", now);
        assert!(app.overlays.is_empty());
        assert_eq!(app.stack.trail(), ["status", "file/src/lib.rs"]);
        read_file_of(&mut app, 200, 30);
        assert!(matches!(
            app.tree().current().map(|s| &s.item),
            Some(Item::FileLine { index: 3, .. })
        ));
        // Over the File screen it opens again; `Esc` closes it and leaves the screen as it was.
        let later = now + Duration::from_secs(2);
        key(&mut app, "g o", later);
        key(&mut app, "<esc>", later + Duration::from_secs(2));
        assert!(app.overlays.is_empty());
        assert_eq!(app.stack.trail(), ["status", "file/src/lib.rs"]);
    }

    #[test]
    fn a_click_on_a_listed_file_opens_it() {
        let now = Instant::now();
        let mut app = app();
        key(&mut app, "g o", now);
        for (n, kind) in (1..).zip(app.take_commands()) {
            app.sent(OperationId(n), &kind);
        }
        app.apply(&Event::FilesFound {
            id: OperationId(2),
            search: found("", &["a.rs", "docs/b.md"], None),
        });
        crate::draw::tests::screen(&mut app);
        let area = app
            .hits
            .iter()
            .find(|hit| hit.click == Click::Pick(1))
            .map(|hit| hit.area)
            .expect("the second file is clickable");
        app.on_mouse_at(
            MouseEvent {
                kind: MouseEventKind::Down(MouseButton::Left),
                column: area.x + 2,
                row: area.y,
                modifiers: KeyModifiers::NONE,
            },
            now,
        );
        assert_eq!(app.stack.trail(), ["status", "file/docs/b.md"]);
    }

    #[test]
    fn a_failed_search_says_why_in_the_picker() {
        let now = Instant::now();
        let mut app = app();
        key(&mut app, "g o", now);
        for (n, kind) in (1..).zip(app.take_commands()) {
            app.sent(OperationId(n), &kind);
        }
        ended(
            &mut app,
            2,
            OperationState::Failed,
            Some("git ls-files failed"),
        );
        let shown = crate::draw::tests::screen(&mut app);
        assert!(shown.contains("git ls-files failed"), "{shown}");
        // `Enter` with nothing listed keeps the picker open.
        key(&mut app, "<cr>", now);
        assert!(matches!(app.overlays.last(), Some(Overlay::Files { .. })));
    }

    #[test]
    fn long_lines_of_the_file_screen_wrap_and_space_d_w_cuts_them() {
        let now = Instant::now();
        let mut app = app();
        app.open_file("src/long.rs".to_owned(), None);
        for (n, kind) in (1..).zip(app.take_commands()) {
            app.sent(OperationId(n), &kind);
        }
        let read = OperationId(1);
        let long = format!("start {} end", "x".repeat(120));
        app.apply(&Event::FileRead {
            id: read,
            file: gm_schema::FileView {
                path: "src/long.rs".to_owned(),
                size: 0,
                body: gm_schema::FileBody::Text {
                    text: format!("short\n{long}\nlast"),
                },
                truncated: false,
            },
        });
        // 100 columns: the selection mark and the 8 of the gutter leave 91 for the code.
        let drawn = crate::draw::tests::screen(&mut app);
        let lines: Vec<&str> = drawn.lines().collect();
        let at = lines
            .iter()
            .position(|l| l.contains("      2  start"))
            .expect("line 2 is drawn");
        assert!(lines[at + 1].starts_with("         xxx"), "{drawn}");
        assert!(lines[at + 1].contains("x end"), "{drawn}");
        assert!(lines[at + 2].contains("      3  last"), "{drawn}");
        // A click on the second part of the line is a click on that line.
        let hit = app
            .hits
            .iter()
            .find(|h| h.click == Click::Row(1))
            .expect("line 2 is clickable");
        assert_eq!(hit.area.height, 2);
        key(&mut app, "<space> v w", now);
        assert_eq!(app.wrap, LineWrap::Cut);
        let cut = crate::draw::tests::screen(&mut app);
        assert!(!cut.contains("x end"), "{cut}");
        assert!(cut.contains("      3  last"), "{cut}");
    }

    fn blame_entry(line: u32, commit: Option<&str>, text: &str) -> gm_schema::BlameEntry {
        gm_schema::BlameEntry {
            line,
            commit: commit.map(str::to_owned),
            author: if commit.is_some() {
                "Ada".to_owned()
            } else {
                String::new()
            },
            author_at: 0,
            subject: if commit.is_some() {
                "Start".to_owned()
            } else {
                String::new()
            },
            text: text.to_owned(),
        }
    }

    #[test]
    fn g_b_blames_the_file_at_the_line_and_its_runs_open_their_commit() {
        let now = Instant::now();
        let mut app = app();
        unfolded(&mut app, now);
        key(&mut app, "<down> <down> <down> <down>", now); // the added line 4
        key(&mut app, "g b", now);
        assert_eq!(app.stack.trail(), ["status", "blame/src/lib.rs"]);
        let asked = app.take_commands();
        assert_eq!(
            asked,
            [CommandKind::LoadBlame {
                path: "src/lib.rs".to_owned()
            }]
        );
        app.sent(OperationId(5), &asked[0]);
        app.apply(&Event::BlameLoaded {
            id: OperationId(5),
            path: "src/lib.rs".to_owned(),
            lines: vec![
                blame_entry(1, Some("c0ffee1234"), "fn main() {"),
                blame_entry(2, Some("c0ffee1234"), "    let a = 1;"),
                blame_entry(3, Some("c0ffee1234"), "    let b = 2;"),
                blame_entry(4, None, "    new();"),
                blame_entry(5, Some("c0ffee1234"), "}"),
            ],
        });
        let runs: Vec<(usize, usize)> = app
            .tree()
            .rows()
            .iter()
            .filter_map(|r| match r.section.item {
                Item::BlameRun { first, last } => Some((first, last)),
                _ => None,
            })
            .collect();
        assert_eq!(runs, [(0, 2), (3, 3), (4, 4)]);
        // The blamed lines are colored on their own, with no File screen read.
        let jobs = app.take_color_jobs();
        let [job] = jobs.as_slice() else {
            panic!("one blame job: {jobs:?}");
        };
        assert_eq!(job.target, ColorTarget::Blame);
        app.colored(job, &highlighted(job));
        assert_eq!(drawn_fg(&mut app, "fn main"), keyword_fg());
        assert!(matches!(
            app.tree().current().map(|s| &s.item),
            Some(Item::BlameLine { index: 3 })
        ));
        key(&mut app, "<cr>", now);
        assert_eq!(
            app.take_requests(),
            [Request::Edit {
                path: "/repo/src/lib.rs".to_owned(),
                line: 4
            }]
        );
        assert!(app.tree_mut().move_to_id("run/1"));
        key(&mut app, "<cr>", now);
        assert_eq!(
            app.stack.trail(),
            ["status", "blame/src/lib.rs", "diff/c0ffee1"]
        );
    }

    // ---- The command list ----

    fn command_rows(app: &App) -> Vec<String> {
        let Some(Overlay::Commands { list, .. }) = app.overlays.last() else {
            return Vec::new();
        };
        list.shown()
            .iter()
            .map(|&i| list.rows[i].description.clone())
            .collect()
    }

    fn lists(app: &App) -> usize {
        app.overlays
            .iter()
            .filter(|overlay| matches!(overlay, Overlay::Commands { .. }))
            .count()
    }

    #[test]
    fn ctrl_k_lists_what_applies_with_its_key_and_typing_narrows_it() {
        let now = Instant::now();
        let mut app = app();
        key(&mut app, "<space> <space>", now);
        assert_eq!(lists(&app), 1);
        let rows = command_rows(&app);
        assert!(
            rows.contains(&"Fetch every remote and prune the branches they deleted".to_owned())
        );
        assert!(
            rows.contains(&"Diffs and long lines…".to_owned()),
            "{rows:?}"
        );
        assert!(
            !rows.iter().any(|row| row.starts_with("Move the cursor")),
            "{rows:?}"
        );
        assert!(
            !rows.iter().any(|row| row.contains("workspace")),
            "not a workspace: {rows:?}"
        );
        let listed = crate::draw::tests::screen(&mut app);
        assert!(listed.contains("Commands"), "{listed}");
        assert!(listed.contains("Space f"), "the key column: {listed}");

        // The first key is taken at once: the list is not a prompt.
        key(&mut app, "f e t c h", now);
        assert_eq!(
            command_rows(&app),
            ["Fetch every remote and prune the branches they deleted"]
        );
        key(&mut app, "<cr>", now);
        assert_eq!(lists(&app), 0, "running a command closes the list");
        assert_eq!(app.take_commands(), [CommandKind::Fetch]);
    }

    #[test]
    fn a_row_with_a_list_of_its_own_stacks_it_and_esc_pops_one_list_at_a_time() {
        let now = Instant::now();
        let mut app = app();
        key(&mut app, "<space> <space>", now);
        key(&mut app, "d i f f s", now);
        key(&mut app, "<cr>", now);
        assert_eq!(lists(&app), 2);
        let rows = command_rows(&app);
        assert!(
            rows.contains(&"Switch the diffs between Unified and Split".to_owned()),
            "{rows:?}"
        );
        let listed = crate::draw::tests::screen(&mut app);
        assert!(
            listed.contains("Commands › Diffs and long lines"),
            "{listed}"
        );

        key(&mut app, "<esc>", now);
        assert_eq!(lists(&app), 1, "back to the first list");
        let Some(Overlay::Commands { list, .. }) = app.overlays.last() else {
            panic!("the first list");
        };
        assert_eq!(list.query, "diffs", "as it was left");
        key(&mut app, "<esc>", now);
        assert_eq!(lists(&app), 0);
        assert!(!app.quit);
    }

    #[test]
    fn ctrl_c_quits_even_with_lists_open() {
        let now = Instant::now();
        let mut app = app();
        key(&mut app, "<space> <space>", now);
        key(&mut app, "d i f f s <cr>", now);
        assert_eq!(lists(&app), 2);
        key(&mut app, "<c-c> <c-c>", now);
        assert!(app.quit, "Ctrl+C twice quits from anywhere");
    }

    #[test]
    fn one_ctrl_c_only_says_how_to_quit_and_another_key_or_a_pause_starts_over() {
        let now = Instant::now();
        let mut app = app();
        key(&mut app, "<c-c>", now);
        assert!(!app.quit);
        assert_eq!(app.notice.as_deref(), Some("Press Ctrl+C again to quit."));
        // Another key between the two starts over.
        key(&mut app, "j", now);
        assert_eq!(app.notice, None);
        key(&mut app, "<c-c>", now);
        assert!(!app.quit, "the j disarmed the first press");
        // Too long a pause starts over too.
        let late = now + QUIT_WINDOW + Duration::from_millis(1);
        key(&mut app, "<c-c>", late);
        assert!(!app.quit, "more than two seconds after the first");
        key(&mut app, "<c-c>", late + Duration::from_millis(500));
        assert!(app.quit);
    }

    #[test]
    fn an_action_of_a_stacked_list_runs_and_closes_every_list() {
        let now = Instant::now();
        let mut app = app();
        key(&mut app, "<space> <space>", now);
        key(&mut app, "<esc>", now);
        assert_eq!(lists(&app), 0);
        key(&mut app, "<space> <space>", now);
        key(&mut app, "d i f f s <cr>", now);
        key(&mut app, "s p l i t <cr>", now);
        assert_eq!(lists(&app), 0);
        assert_eq!(app.layout, Layout::Split);
    }

    #[test]
    fn a_click_on_a_row_runs_it() {
        let now = Instant::now();
        let mut app = app();
        key(&mut app, "<space> <space>", now);
        key(&mut app, "k e y", now);
        crate::draw::tests::screen(&mut app);
        let area = app
            .hits
            .iter()
            .find(|hit| hit.click == Click::Command(0))
            .map(|hit| hit.area)
            .expect("the row is clickable");
        app.on_mouse_at(
            MouseEvent {
                kind: MouseEventKind::Down(MouseButton::Left),
                column: area.x + 2,
                row: area.y,
                modifiers: KeyModifiers::NONE,
            },
            now,
        );
        assert_eq!(lists(&app), 0);
        assert_eq!(app.stack.trail(), ["status", "keys"]);
    }

    #[test]
    fn in_a_workspace_the_list_updates_every_member_and_the_hint_line_says_how_it_ended() {
        let now = Instant::now();
        let mut app = app();
        app.workspace = Some("/repo".to_owned());
        key(&mut app, "<space> <space>", now);
        key(&mut app, "u p d a t e <cr>", now);
        let sent = app.take_commands();
        assert_eq!(
            sent,
            [CommandKind::UpdateWorkspace {
                workspace: "/repo".to_owned()
            }]
        );
        app.sent(OperationId(7), &sent[0]);
        assert_eq!(app.notice.as_deref(), Some("Updating the workspace…"));
        let row = |member: &str, result, reason: Option<&str>| gm_schema::MemberUpdate {
            member: member.to_owned(),
            result,
            from: None,
            to: None,
            reason: reason.map(str::to_owned),
        };
        app.apply(&Event::WorkspaceUpdated {
            id: OperationId(7),
            path: "/repo".to_owned(),
            members: vec![
                row("shared", gm_schema::UpdateResult::Updated, None),
                row("billing", gm_schema::UpdateResult::Skipped, Some("changes")),
            ],
        });
        ended(&mut app, 7, OperationState::Done, Some("Updated"));
        assert_eq!(
            app.notice.as_deref(),
            Some("Updated 1 · up to date 0 · skipped 1: billing has changes")
        );
    }

    // ---- The History screen ----

    fn hc(oid: &str) -> gm_schema::CommitSummary {
        gm_schema::CommitSummary {
            oid: oid.to_owned(),
            parents: Vec::new(),
            short: oid.to_owned(),
            subject: format!("subject {oid}"),
            refs: Vec::new(),
            author_time: 0,
        }
    }

    fn page(oids: &[&str], more: bool) -> gm_schema::History {
        gm_schema::History {
            commits: oids.iter().map(|oid| hc(oid)).collect(),
            unborn: false,
            more,
        }
    }

    fn all_refs() -> CommandKind {
        CommandKind::LoadHistory {
            scope: HistoryScope::AllRefs,
        }
    }

    /// Opens History and answers its first read with `oids`.
    fn history_with(oids: &[&str], more: bool) -> App {
        let now = Instant::now();
        let mut app = app();
        key(&mut app, "g h", now);
        let asked = app.take_commands();
        assert_eq!(asked, [all_refs()]);
        app.sent(OperationId(10), &asked[0]);
        app.apply(&Event::HistoryLoaded {
            id: OperationId(10),
            history: page(oids, more),
        });
        app
    }

    fn history_rows(app: &App) -> Vec<usize> {
        app.tree()
            .rows()
            .iter()
            .filter_map(|row| match row.section.item {
                Item::HistoryCommit { index } => Some(index),
                _ => None,
            })
            .collect()
    }

    fn cursor_oid(app: &App) -> Option<String> {
        app.history_cursor_oid()
    }

    fn failed(app: &mut App, id: u64, detail: &str) {
        app.apply(&Event::OperationChanged {
            id: OperationId(id),
            state: OperationState::Failed,
            detail: Some(detail.to_owned()),
        });
    }

    #[test]
    fn history_opens_on_every_ref_and_reads_once() {
        let mut app = history_with(&["a", "b", "c"], false);
        assert_eq!(app.stack.trail(), ["status", "history"]);
        assert_eq!(history_rows(&app), [0, 1, 2]);
        assert!(app.take_commands().is_empty(), "nothing asked twice");
        assert_eq!(app.repo.history.as_ref().unwrap().layout.len(), 3);
    }

    #[test]
    fn an_unborn_head_shows_a_note_and_no_commits() {
        let now = Instant::now();
        let mut app = app();
        key(&mut app, "g h", now);
        let asked = app.take_commands();
        app.sent(OperationId(10), &asked[0]);
        app.apply(&Event::HistoryLoaded {
            id: OperationId(10),
            history: gm_schema::History {
                commits: Vec::new(),
                unborn: true,
                more: false,
            },
        });
        assert!(history_rows(&app).is_empty());
        assert!(shown(&app).iter().any(|row| row.contains("No commits yet")));
    }

    #[test]
    fn a_page_that_cannot_continue_its_walk_reads_the_list_again_and_keeps_the_cursor() {
        let mut app = history_with(&["a", "b", "c"], true);
        app.tree_mut().move_to_id("commit/2");
        assert_eq!(cursor_oid(&app).as_deref(), Some("c"));
        app.history_page();
        let asked = app.take_commands();
        assert_eq!(
            asked,
            [CommandKind::LoadHistoryPage {
                after: "c".to_owned()
            }]
        );
        app.sent(OperationId(11), &asked[0]);
        failed(&mut app, 11, "commit c is not in the history");
        assert!(app.notice.is_none(), "{:?}", app.notice);
        let asked = app.take_commands();
        assert_eq!(asked, [all_refs()], "from the top, not another page");
        app.sent(OperationId(12), &asked[0]);
        app.apply(&Event::HistoryLoaded {
            id: OperationId(12),
            history: page(&["x", "a", "b", "c"], true),
        });
        assert_eq!(history_rows(&app), [0, 1, 2, 3]);
        assert_eq!(cursor_oid(&app).as_deref(), Some("c"));
    }

    #[test]
    fn a_commit_that_is_gone_puts_the_cursor_on_the_first_row() {
        let mut app = history_with(&["a", "b", "c"], false);
        app.tree_mut().move_to_id("commit/2");
        app.history_reload();
        app.rebuild();
        let asked = app.take_commands();
        app.sent(OperationId(11), &asked[0]);
        app.apply(&Event::HistoryLoaded {
            id: OperationId(11),
            history: page(&["x", "y"], false),
        });
        assert_eq!(cursor_oid(&app), None, "on the header, no commit");
        assert_eq!(app.tree().current().map(|s| s.id.as_str()), Some("head"));
    }

    #[test]
    fn a_reload_pages_forward_until_the_cursor_commit_is_read() {
        let mut app = history_with(&["a", "b", "c", "d"], true);
        app.tree_mut().move_to_id("commit/3");
        app.history_reload();
        app.rebuild();
        let asked = app.take_commands();
        assert_eq!(asked, [all_refs()]);
        app.sent(OperationId(11), &asked[0]);
        app.apply(&Event::HistoryLoaded {
            id: OperationId(11),
            history: page(&["n", "a", "b"], true),
        });
        let asked = app.take_commands();
        assert_eq!(
            asked,
            [CommandKind::LoadHistoryPage {
                after: "b".to_owned()
            }]
        );
        app.sent(OperationId(12), &asked[0]);
        app.apply(&Event::HistoryLoaded {
            id: OperationId(12),
            history: page(&["c", "d"], false),
        });
        assert_eq!(cursor_oid(&app).as_deref(), Some("d"));
        assert!(app.take_commands().is_empty(), "found: no more pages");
    }

    #[test]
    fn git_failing_does_not_loop() {
        let mut app = history_with(&["a", "b"], true);
        app.history_reload();
        app.rebuild();
        let asked = app.take_commands();
        app.sent(OperationId(11), &asked[0]);
        failed(&mut app, 11, "git is broken");
        assert!(app.take_commands().is_empty(), "no retry of a first page");
        assert_eq!(app.notice.as_deref(), Some("git is broken"));
        // A page that is lost twice shows the error the second time.
        let mut app = history_with(&["a", "b"], true);
        for round in 0..2u64 {
            app.history_page();
            let asked = app.take_commands();
            if round == 0 {
                app.sent(OperationId(20), &asked[0]);
                failed(&mut app, 20, "commit b is not in the history");
                let again = app.take_commands();
                assert_eq!(again, [all_refs()]);
                app.sent(OperationId(21), &again[0]);
                app.apply(&Event::HistoryLoaded {
                    id: OperationId(21),
                    history: page(&["a", "b"], true),
                });
                // The reload's cursor wish is met; the failure counter has not been cleared by a
                // page that continued the walk.
            } else {
                app.sent(OperationId(22), &asked[0]);
                failed(&mut app, 22, "commit b is not in the history");
                assert!(app.take_commands().is_empty());
                assert!(app.notice.is_some());
            }
        }
    }

    #[test]
    fn statuss_commits_wait_while_history_is_open_and_come_back_when_it_closes() {
        use gm_schema::RevisionRange;
        let now = Instant::now();
        let mut app = app();
        key(&mut app, "g h", now);
        app.take_commands();
        app.sent(
            OperationId(1),
            &CommandKind::LoadBranchChange { base: None },
        );
        app.apply(&Event::RevisionRangeLoaded {
            id: OperationId(1),
            range: RevisionRange {
                base: "b0".to_owned(),
                tip: "t9".to_owned(),
                ..RevisionRange::default()
            },
        });
        let asked = app.take_commands();
        assert!(
            !asked.iter().any(|c| matches!(
                c,
                CommandKind::LoadHistory {
                    scope: HistoryScope::Ref { .. }
                }
            )),
            "{asked:?}"
        );
        // A click on the trail closes History: Status's read is asked for.
        app.stack.back_to(0);
        let asked = app.take_commands();
        assert_eq!(
            asked,
            [CommandKind::LoadHistory {
                scope: HistoryScope::Ref {
                    name: "b0..t9".to_owned()
                }
            }]
        );
    }

    #[test]
    fn the_two_reads_of_the_walk_are_told_apart_by_their_operation() {
        let now = Instant::now();
        let mut app = app();
        key(&mut app, "g h", now);
        let asked = app.take_commands();
        app.sent(OperationId(10), &asked[0]);
        app.sent(
            OperationId(5),
            &CommandKind::LoadHistory {
                scope: HistoryScope::Ref {
                    name: "b0..t9".to_owned(),
                },
            },
        );
        app.apply(&Event::HistoryLoaded {
            id: OperationId(5),
            history: page(&["s1"], false),
        });
        assert_eq!(app.repo.commits.as_ref().map(|h| h.commits.len()), Some(1));
        assert!(app.repo.history.as_ref().unwrap().commits.is_empty());
        app.apply(&Event::HistoryLoaded {
            id: OperationId(10),
            history: page(&["h1", "h2"], false),
        });
        assert_eq!(app.repo.history.as_ref().unwrap().commits.len(), 2);
        assert_eq!(app.repo.commits.as_ref().map(|h| h.commits.len()), Some(1));
    }

    #[test]
    fn switching_the_scope_reads_the_current_branch_and_says_so() {
        let now = Instant::now();
        let mut app = history_with(&["a", "b"], false);
        key(&mut app, "<space> h s", now);
        let asked = app.take_commands();
        assert_eq!(
            asked,
            [CommandKind::LoadHistory {
                scope: HistoryScope::CurrentBranch
            }]
        );
        assert!(
            shown(&app)[0].contains("current branch"),
            "{:?}",
            shown(&app)
        );
    }

    #[test]
    fn a_file_save_does_not_reload_the_list_but_a_moved_head_does() {
        let mut app = history_with(&["a", "b"], false);
        let same = app.repo.status.clone();
        app.apply(&Event::StatusLoaded {
            id: OperationId(30),
            status: same.clone(),
        });
        assert!(
            !app.take_commands().contains(&all_refs()),
            "the working tree is not the refs"
        );
        let mut moved = same;
        moved.branch.oid = Some("b77".to_owned());
        app.apply(&Event::StatusLoaded {
            id: OperationId(31),
            status: moved,
        });
        assert!(app.take_commands().contains(&all_refs()));
    }

    #[test]
    fn the_cursor_near_the_end_asks_for_one_page_and_never_while_the_walk_is_not_open() {
        let mut app = history_with(&["a", "b", "c"], true);
        app.tree_mut().move_to_id("commit/2");
        let asked = app.take_commands();
        assert_eq!(
            asked,
            [CommandKind::LoadHistoryPage {
                after: "c".to_owned()
            }]
        );
        app.sent(OperationId(11), &asked[0]);
        assert!(app.take_commands().is_empty(), "one page at a time");
        app.apply(&Event::HistoryLoaded {
            id: OperationId(11),
            history: page(&["d"], false),
        });
        assert!(app.take_commands().is_empty(), "nothing follows");
        // While the list waits to be read again, no page is asked for.
        let mut app = history_with(&["a", "b", "c"], true);
        app.history_reload();
        let asked = app.take_commands();
        assert_eq!(asked, [all_refs()]);
        assert!(
            app.take_commands().is_empty(),
            "the first page is in flight"
        );
    }

    #[test]
    fn enter_opens_the_commit_and_back_returns_to_it() {
        let now = Instant::now();
        let mut app = history_with(&["a1b2c3d4", "b1b2c3d4", "c1b2c3d4"], false);
        app.tree_mut().move_to_id("commit/2");
        key(&mut app, "<cr>", now);
        assert_eq!(app.stack.trail(), ["status", "history", "diff/c1b2c3d"]);
        key(&mut app, "q", now);
        assert_eq!(app.stack.trail(), ["status", "history"]);
        assert_eq!(cursor_oid(&app).as_deref(), Some("c1b2c3d4"));
    }

    #[test]
    fn history_is_offered_from_status_and_its_scope_only_on_history() {
        let now = Instant::now();
        let mut app = app();
        assert!(app.applies("history.open"));
        assert!(!app.applies("history.scope"));
        key(&mut app, "?", now);
        assert!(!app.applies("history.open"), "the Keys screen only moves");
        key(&mut app, "q", now);
        key(&mut app, "g h", now);
        assert!(app.applies("history.scope"));
        assert!(!app.applies("history.open"), "already there");
    }

    #[test]
    fn a_search_finds_a_commit_by_its_subject_its_hash_and_its_refs() {
        let mut app = history_with(&["a1b2c3d", "b1b2c3d"], false);
        if let Some(list) = app.repo.history.as_mut() {
            list.commits[1].refs = vec![gm_schema::RefLabel {
                name: "origin/release".to_owned(),
                kind: gm_schema::RefKind::Branch,
            }];
        }
        let text = Item::HistoryCommit { index: 1 }.text(&app.repo);
        for wanted in ["b1b2c3d", "subject b1b2c3d", "origin/release"] {
            assert!(text.contains(wanted), "{text}");
        }
    }

    #[test]
    fn the_reload_key_reads_the_list_again_and_keeps_the_cursor() {
        let now = Instant::now();
        let mut app = history_with(&["a", "b", "c"], false);
        app.tree_mut().move_to_id("commit/1");
        key(&mut app, "<space> h r", now);
        let asked = app.take_commands();
        assert_eq!(asked, [all_refs()]);
        app.sent(OperationId(11), &asked[0]);
        app.apply(&Event::HistoryLoaded {
            id: OperationId(11),
            history: page(&["n", "a", "b", "c"], false),
        });
        assert_eq!(cursor_oid(&app).as_deref(), Some("b"));
    }
}

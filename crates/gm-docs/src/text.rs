//! Markdown to text for a terminal or a pager: paragraphs wrapped to a width, tables laid out in
//! columns, code blocks indented, and links that name the manual page they point to.
//!
//! Without color the output is plain text that reads well in `less`, `grep` or a file. With
//! color, emphasis is drawn with ANSI escapes (`less -R` shows them).

use std::collections::HashMap;

use pulldown_cmark::{Event, HeadingLevel, Options, Parser, Tag, TagEnd};
use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};

use crate::{Page, Slugger};

/// The Markdown extensions the pages use: the same set the website parses with.
pub fn options() -> Options {
    Options::ENABLE_TABLES | Options::ENABLE_STRIKETHROUGH
}

/// How the text is drawn.
#[derive(Clone, Copy, Debug)]
pub struct Format {
    /// Columns per line. Code blocks and words longer than a line may go past it.
    pub width: usize,
    /// Draw emphasis, code and headings with ANSI escapes.
    pub color: bool,
}

/// The heading text of every anchor, by page id then heading id, so a link to
/// `page.md#heading` can name the heading.
pub type Headings = HashMap<String, HashMap<String, String>>;

/// Collects the headings of `pages` with the ids the website gives them.
pub fn headings(pages: &[Page]) -> Headings {
    let mut all = Headings::new();
    for page in pages {
        let mut slugger = Slugger::default();
        let mut ids = HashMap::new();
        let mut text: Option<String> = None;
        for event in Parser::new_ext(&page.body, options()) {
            match event {
                Event::Start(Tag::Heading { .. }) => text = Some(String::new()),
                Event::Text(t) | Event::Code(t) => {
                    if let Some(text) = &mut text {
                        text.push_str(&t);
                    }
                }
                Event::SoftBreak | Event::HardBreak => {
                    if let Some(text) = &mut text {
                        text.push(' ');
                    }
                }
                Event::End(TagEnd::Heading(_)) => {
                    if let Some(text) = text.take() {
                        let text = text.trim().to_owned();
                        ids.insert(slugger.slug(&text), text);
                    }
                }
                _ => {}
            }
        }
        all.insert(page.id().to_owned(), ids);
    }
    all
}

/// The display width of `text` in a terminal.
pub fn width(text: &str) -> usize {
    UnicodeWidthStr::width(text)
}

/// Text in one style, wrapped in its ANSI escapes when `color` is on.
pub fn paint(text: &str, style: Style, color: bool) -> String {
    match style.sgr() {
        Some(codes) if color => format!("\x1b[{codes}m{text}\x1b[0m"),
        _ => text.to_owned(),
    }
}

/// The emphasis of a run of text.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Style {
    pub bold: bool,
    pub emphasis: bool,
    pub code: bool,
}

impl Style {
    pub const BOLD: Self = Self {
        bold: true,
        emphasis: false,
        code: false,
    };

    fn sgr(self) -> Option<String> {
        let mut codes = Vec::new();
        if self.bold {
            codes.push("1");
        }
        if self.emphasis {
            codes.push("3");
        }
        if self.code {
            codes.push("36");
        }
        (!codes.is_empty()).then(|| codes.join(";"))
    }
}

/// Renders the body of `page` as text.
pub fn render(page: &Page, headings: &Headings, format: Format) -> String {
    render_markdown(&page.body, page.id(), headings, format)
}

/// Renders Markdown that is not a page, such as a note of the manual's own.
pub fn markdown(text: &str, format: Format) -> String {
    render_markdown(text, "", &Headings::new(), format)
}

fn render_markdown(body: &str, page_id: &str, headings: &Headings, format: Format) -> String {
    let mut renderer = Renderer {
        format,
        page_id,
        page_dir: page_id.rsplit_once('/').map_or("", |(dir, _)| dir),
        headings,
        out: String::new(),
        containers: Vec::new(),
        lists: Vec::new(),
        inline: Vec::new(),
        pending_blank: false,
        bold: 0,
        emphasis: 0,
        links: Vec::new(),
        code: None,
        table: None,
        in_table_head: false,
    };
    for event in Parser::new_ext(body, options()) {
        renderer.event(event);
    }
    renderer.flush_inline();
    renderer.out
}

#[derive(Clone, Debug)]
enum Token {
    Text(String, Style),
    Break,
}

/// A block that prefixes each of its lines: a list item or a blockquote.
struct Container {
    first: String,
    rest: String,
    first_pending: bool,
    item: bool,
}

#[derive(Default)]
struct Table {
    head: Vec<Vec<Token>>,
    rows: Vec<Vec<Vec<Token>>>,
    row: Vec<Vec<Token>>,
}

struct Renderer<'a> {
    format: Format,
    page_id: &'a str,
    page_dir: &'a str,
    headings: &'a Headings,
    out: String,
    containers: Vec<Container>,
    /// The next number of each open list, `None` for a bulleted list.
    lists: Vec<Option<u64>>,
    inline: Vec<Token>,
    pending_blank: bool,
    bold: usize,
    emphasis: usize,
    /// Open links: where they point and where their text starts in `inline`.
    links: Vec<(String, usize)>,
    code: Option<String>,
    table: Option<Table>,
    in_table_head: bool,
}

impl Renderer<'_> {
    fn style(&self) -> Style {
        Style {
            bold: self.bold > 0 || self.in_table_head,
            emphasis: self.emphasis > 0,
            code: false,
        }
    }

    fn push(&mut self, text: &str, style: Style) {
        self.inline.push(Token::Text(text.to_owned(), style));
    }

    fn text(&mut self, text: &str) {
        if let Some(code) = &mut self.code {
            code.push_str(text);
        } else {
            let style = self.style();
            self.push(text, style);
        }
    }

    fn event(&mut self, event: Event<'_>) {
        match event {
            Event::Start(tag) => self.start(tag),
            Event::End(tag) => self.end(tag),
            Event::Text(text) => self.text(&text),
            Event::Code(code) => {
                let style = Style {
                    code: true,
                    ..self.style()
                };
                if self.format.color {
                    self.push(&code, style);
                } else {
                    self.push(&format!("`{code}`"), style);
                }
            }
            Event::InlineHtml(html) | Event::InlineMath(html) | Event::DisplayMath(html) => {
                self.text(&html);
            }
            Event::Html(html) => {
                for line in html.lines() {
                    self.line(line);
                }
            }
            Event::SoftBreak => self.text(" "),
            Event::HardBreak => self.inline.push(Token::Break),
            Event::Rule => {
                self.start_block();
                let rule = "─".repeat(self.available());
                self.line(&rule);
                self.pending_blank = true;
            }
            Event::TaskListMarker(done) => self.text(if done { "[x] " } else { "[ ] " }),
            Event::FootnoteReference(label) => self.text(&format!("[{label}]")),
        }
    }

    fn start(&mut self, tag: Tag<'_>) {
        match tag {
            Tag::Paragraph | Tag::Heading { .. } | Tag::HtmlBlock | Tag::FootnoteDefinition(_) => {
                self.start_block();
            }
            Tag::CodeBlock(_) => {
                self.start_block();
                self.code = Some(String::new());
            }
            Tag::BlockQuote(_) => {
                self.start_block();
                self.containers.push(Container {
                    first: "│ ".to_owned(),
                    rest: "│ ".to_owned(),
                    first_pending: true,
                    item: false,
                });
            }
            Tag::List(start) => {
                self.start_block();
                self.lists.push(start);
            }
            Tag::Item => {
                self.start_block();
                let marker = match self.lists.last_mut() {
                    Some(Some(number)) => {
                        let marker = format!("{number}. ");
                        *number += 1;
                        marker
                    }
                    _ => "• ".to_owned(),
                };
                let rest = " ".repeat(width(&marker));
                self.containers.push(Container {
                    first: marker,
                    rest,
                    first_pending: true,
                    item: true,
                });
            }
            Tag::Table(_) => {
                self.start_block();
                self.table = Some(Table::default());
            }
            Tag::TableHead => self.in_table_head = true,
            Tag::TableRow | Tag::TableCell => self.inline.clear(),
            Tag::Emphasis => self.emphasis += 1,
            Tag::Strong => self.bold += 1,
            Tag::Link { dest_url, .. } => {
                self.links.push((dest_url.to_string(), self.inline.len()));
            }
            Tag::Image { .. } => self.text("[image: "),
            _ => {}
        }
    }

    fn end(&mut self, tag: TagEnd) {
        match tag {
            TagEnd::Paragraph | TagEnd::HtmlBlock | TagEnd::FootnoteDefinition => {
                self.flush_inline();
                self.pending_blank = true;
            }
            TagEnd::Heading(level) => self.heading(level),
            TagEnd::CodeBlock => {
                let code = self.code.take().unwrap_or_default();
                let style = Style {
                    code: true,
                    ..Style::default()
                };
                for line in code.trim_end_matches('\n').lines() {
                    let line = line.replace('\t', "    ");
                    let painted = paint(&line, style, self.format.color);
                    self.line(&format!("    {painted}"));
                }
                self.pending_blank = true;
            }
            TagEnd::BlockQuote(_) => {
                self.flush_inline();
                self.containers.pop();
                self.pending_blank = true;
            }
            TagEnd::List(_) => {
                self.flush_inline();
                self.lists.pop();
                // A list nested in an item runs on with the item; the outer list decides the gap.
                self.pending_blank = !self.containers.last().is_some_and(|c| c.item);
            }
            TagEnd::Item => {
                self.flush_inline();
                self.containers.pop();
            }
            TagEnd::Table => {
                if let Some(table) = self.table.take() {
                    self.table(&table);
                }
                self.pending_blank = true;
            }
            TagEnd::TableHead => {
                self.in_table_head = false;
                if let Some(table) = &mut self.table {
                    table.head = std::mem::take(&mut table.row);
                }
            }
            TagEnd::TableRow => {
                if let Some(table) = &mut self.table {
                    let row = std::mem::take(&mut table.row);
                    table.rows.push(row);
                }
            }
            TagEnd::TableCell => {
                let cell = std::mem::take(&mut self.inline);
                if let Some(table) = &mut self.table {
                    table.row.push(cell);
                }
            }
            TagEnd::Emphasis => self.emphasis = self.emphasis.saturating_sub(1),
            TagEnd::Strong => self.bold = self.bold.saturating_sub(1),
            TagEnd::Link => {
                if let Some((dest, at)) = self.links.pop() {
                    let label: String = self.inline[at.min(self.inline.len())..]
                        .iter()
                        .map(|token| match token {
                            Token::Text(text, _) => text.trim_matches('`'),
                            Token::Break => " ",
                        })
                        .collect();
                    if let Some(note) = self.link_note(&dest, &label) {
                        self.push(&format!(" {note}"), Style::default());
                    }
                }
            }
            TagEnd::Image => self.text("]"),
            _ => {}
        }
    }

    /// What follows a link's text so a reader of the manual can follow it: the manual page and
    /// heading it points to, or the address of a web link.
    fn link_note(&self, dest: &str, label: &str) -> Option<String> {
        if dest.contains("://") || dest.starts_with("mailto:") {
            return (label.trim() != dest).then(|| format!("<{dest}>"));
        }
        let (path, anchor) = match dest.split_once('#') {
            Some((path, anchor)) => (path, Some(anchor)),
            None => (dest, None),
        };
        if path.is_empty() {
            let heading = self.heading_text(self.page_id, anchor?)?;
            return (!heading.eq_ignore_ascii_case(label.trim()))
                .then(|| format!("(see \"{heading}\")"));
        }
        let target = join(self.page_dir, path);
        let Some(id) = target.strip_suffix(".md") else {
            return Some(format!("({target})"));
        };
        Some(match anchor {
            None => format!("(see {id})"),
            Some(anchor) => match self.heading_text(id, anchor) {
                Some(heading) => format!("(see {id}, \"{heading}\")"),
                None => format!("(see {id}#{anchor})"),
            },
        })
    }

    fn heading_text(&self, page: &str, anchor: &str) -> Option<&str> {
        self.headings.get(page)?.get(anchor).map(String::as_str)
    }

    /// Columns left for text after the prefixes of the open lists and quotes.
    fn available(&self) -> usize {
        let used: usize = self.containers.iter().map(|c| width(&c.rest)).sum();
        self.format.width.saturating_sub(used).max(20)
    }

    /// Writes the inline text gathered so far as wrapped lines.
    fn flush_inline(&mut self) {
        if self.inline.is_empty() {
            return;
        }
        let tokens = std::mem::take(&mut self.inline);
        let blank = tokens.iter().all(|t| match t {
            Token::Text(text, _) => text.trim().is_empty(),
            Token::Break => false,
        });
        if blank {
            return;
        }
        for line in wrap(&tokens, self.available(), self.format.color) {
            self.line(&line.text);
        }
    }

    /// Ends the text before a new block and leaves the blank line between blocks, except at the
    /// start of a list item or a quote, where the block begins on the marker's line.
    fn start_block(&mut self) {
        self.flush_inline();
        let at_start = self.containers.last().is_some_and(|c| c.first_pending);
        if self.pending_blank && !at_start && !self.out.is_empty() {
            self.line("");
        }
        self.pending_blank = false;
    }

    fn line(&mut self, content: &str) {
        let mut line = String::new();
        for container in &mut self.containers {
            if container.first_pending {
                line.push_str(&container.first);
            } else {
                line.push_str(&container.rest);
            }
        }
        if !content.is_empty() {
            for container in &mut self.containers {
                container.first_pending = false;
            }
        }
        line.push_str(content);
        self.out.push_str(line.trim_end());
        self.out.push('\n');
    }

    fn heading(&mut self, level: HeadingLevel) {
        let tokens: Vec<Token> = std::mem::take(&mut self.inline)
            .into_iter()
            .map(|token| match token {
                Token::Text(text, style) => Token::Text(
                    text,
                    Style {
                        bold: true,
                        ..style
                    },
                ),
                Token::Break => Token::Break,
            })
            .collect();
        let lines = wrap(&tokens, self.available(), self.format.color);
        let widest = lines.iter().map(|l| l.width).max().unwrap_or(0);
        for line in &lines {
            self.line(&line.text);
        }
        let underline = match level {
            HeadingLevel::H1 | HeadingLevel::H2 => Some('='),
            HeadingLevel::H3 => Some('-'),
            _ => None,
        };
        if let Some(c) = underline {
            self.line(&c.to_string().repeat(widest));
        }
        self.pending_blank = true;
    }

    fn table(&mut self, table: &Table) {
        const GAP: usize = 2;
        let color = self.format.color;
        let columns = std::iter::once(&table.head)
            .chain(&table.rows)
            .map(Vec::len)
            .max()
            .unwrap_or(0);
        if columns == 0 {
            return;
        }
        let mut natural = vec![0; columns];
        for row in std::iter::once(&table.head).chain(&table.rows) {
            for (column, cell) in row.iter().enumerate() {
                let one_line = wrap(cell, usize::MAX, color);
                let cell_width = one_line.iter().map(|l| l.width).max().unwrap_or(0);
                natural[column] = natural[column].max(cell_width);
            }
        }
        let room = self.available().saturating_sub(GAP * (columns - 1));
        let widths = fit(&natural, room);
        let row_lines = |row: &[Vec<Token>]| -> Vec<String> {
            let cells: Vec<Vec<Line>> = (0..columns)
                .map(|column| {
                    row.get(column)
                        .map_or_else(Vec::new, |cell| wrap(cell, widths[column], color))
                })
                .collect();
            let height = cells.iter().map(Vec::len).max().unwrap_or(0).max(1);
            (0..height)
                .map(|at| {
                    let mut text = String::new();
                    for (column, cell) in cells.iter().enumerate() {
                        if column > 0 {
                            text.push_str(&" ".repeat(GAP));
                        }
                        let (piece, used) =
                            cell.get(at).map_or(("", 0), |l| (l.text.as_str(), l.width));
                        text.push_str(piece);
                        if column + 1 < columns {
                            text.push_str(&" ".repeat(widths[column].saturating_sub(used)));
                        }
                    }
                    text
                })
                .collect()
        };
        if !table.head.is_empty() {
            for line in row_lines(&table.head) {
                self.line(&line);
            }
            let rule: Vec<String> = widths.iter().map(|w| "─".repeat(*w)).collect();
            self.line(&rule.join(&" ".repeat(GAP)));
        }
        let bodies: Vec<Vec<String>> = table.rows.iter().map(|row| row_lines(row)).collect();
        // Rows that wrap onto several lines are told apart by a blank line between them.
        let spaced = bodies.iter().any(|lines| lines.len() > 1);
        for (at, lines) in bodies.iter().enumerate() {
            if spaced && at > 0 {
                self.line("");
            }
            for line in lines {
                self.line(line);
            }
        }
    }
}

/// `path` relative to the directory `dir` of `docs/`, with `.` and `..` resolved.
fn join(dir: &str, path: &str) -> String {
    let mut parts: Vec<&str> = dir.split('/').filter(|p| !p.is_empty()).collect();
    for part in path.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            other => parts.push(other),
        }
    }
    parts.join("/")
}

/// Column widths that fit `room`: a column narrower than its fair share keeps its natural
/// width, and the wider ones split what is left.
fn fit(natural: &[usize], room: usize) -> Vec<usize> {
    const NARROWEST: usize = 6;
    if natural.iter().sum::<usize>() <= room {
        return natural.to_vec();
    }
    let mut widths = vec![0; natural.len()];
    let mut open: Vec<usize> = (0..natural.len()).collect();
    let mut left = room;
    while !open.is_empty() {
        let share = left / open.len();
        let (fits, wide): (Vec<usize>, Vec<usize>) =
            open.iter().partition(|&&c| natural[c] <= share);
        if fits.is_empty() {
            let extra = left % open.len();
            for (at, column) in open.iter().enumerate() {
                widths[*column] = (share + usize::from(at < extra)).max(NARROWEST);
            }
            break;
        }
        for column in fits {
            widths[column] = natural[column];
            left -= natural[column];
        }
        open = wide;
    }
    widths
}

/// One wrapped line and its display width (escapes do not count).
#[derive(Debug)]
struct Line {
    text: String,
    width: usize,
}

/// Breaks inline text into lines of at most `limit` columns, at spaces. A word longer than a
/// line is cut.
fn wrap(tokens: &[Token], limit: usize, color: bool) -> Vec<Line> {
    enum Word {
        Pieces(Vec<(String, Style)>),
        Break,
    }
    let mut words: Vec<Word> = Vec::new();
    let mut current: Vec<(String, Style)> = Vec::new();
    for token in tokens {
        match token {
            Token::Text(text, style) => {
                for (at, part) in text.split([' ', '\n']).enumerate() {
                    if at > 0 && !current.is_empty() {
                        words.push(Word::Pieces(std::mem::take(&mut current)));
                    }
                    if !part.is_empty() {
                        current.push((part.to_owned(), *style));
                    }
                }
            }
            Token::Break => {
                if !current.is_empty() {
                    words.push(Word::Pieces(std::mem::take(&mut current)));
                }
                words.push(Word::Break);
            }
        }
    }
    if !current.is_empty() {
        words.push(Word::Pieces(current));
    }

    let limit = limit.max(1);
    let mut lines = Vec::new();
    let mut line = Line {
        text: String::new(),
        width: 0,
    };
    for word in words {
        let pieces = match word {
            Word::Break => {
                lines.push(std::mem::replace(
                    &mut line,
                    Line {
                        text: String::new(),
                        width: 0,
                    },
                ));
                continue;
            }
            Word::Pieces(pieces) => pieces,
        };
        let word_width: usize = pieces.iter().map(|(text, _)| width(text)).sum();
        if line.width > 0 && line.width + 1 + word_width <= limit {
            line.text.push(' ');
            line.width += 1;
        } else if line.width > 0 {
            lines.push(std::mem::replace(
                &mut line,
                Line {
                    text: String::new(),
                    width: 0,
                },
            ));
        }
        if word_width <= limit {
            for (text, style) in &pieces {
                line.text.push_str(&paint(text, *style, color));
            }
            line.width += word_width;
            continue;
        }
        // Longer than a line: cut it at the character that would pass the limit.
        for (text, style) in &pieces {
            let mut run = String::new();
            for c in text.chars() {
                let w = UnicodeWidthChar::width(c).unwrap_or(0);
                if line.width + w > limit && line.width > 0 {
                    line.text.push_str(&paint(&run, *style, color));
                    run.clear();
                    lines.push(std::mem::replace(
                        &mut line,
                        Line {
                            text: String::new(),
                            width: 0,
                        },
                    ));
                }
                run.push(c);
                line.width += w;
            }
            line.text.push_str(&paint(&run, *style, color));
        }
    }
    if line.width > 0 || lines.is_empty() {
        lines.push(line);
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    fn page(rel: &str, body: &str) -> Page {
        Page::parse(
            rel,
            &format!("---\ntitle: T\ndescription: d\norder: 1\n---\n{body}"),
        )
        .unwrap()
    }

    fn plain(body: &str, width: usize) -> String {
        let page = page("guide/one.md", body);
        let others = [
            page.clone(),
            self::page("reference/cli.md", "## Open a repository\n\nx\n"),
        ];
        render(
            &page,
            &headings(&others),
            Format {
                width,
                color: false,
            },
        )
    }

    #[test]
    fn paragraphs_wrap_to_the_width() {
        let text = plain("one two three four five six seven eight nine ten\n", 20);
        assert_eq!(text, "one two three four\nfive six seven eight\nnine ten\n");
        assert!(text.lines().all(|l| width(l) <= 20));
    }

    #[test]
    fn headings_are_underlined_and_blocks_are_spaced() {
        let text = plain("## Branches\n\nFirst.\n\n### Create one\n\nSecond.\n", 80);
        assert_eq!(
            text,
            "Branches\n========\n\nFirst.\n\nCreate one\n----------\n\nSecond.\n"
        );
    }

    #[test]
    fn inline_code_keeps_its_backticks_without_color() {
        assert_eq!(
            plain("Press `Ctrl+K` and **Stage**.\n", 80),
            "Press `Ctrl+K` and Stage.\n"
        );
    }

    #[test]
    fn color_draws_emphasis_with_escapes() {
        let page = page("a.md", "Press `Ctrl+K` and **Stage**.\n");
        let text = render(
            &page,
            &Headings::new(),
            Format {
                width: 80,
                color: true,
            },
        );
        assert_eq!(
            text,
            "Press \x1b[36mCtrl+K\x1b[0m and \x1b[1mStage\x1b[0m.\n"
        );
    }

    #[test]
    fn lists_hang_their_lines_under_the_marker() {
        let text = plain(
            "- alpha beta gamma delta epsilon\n- two\n  - nested\n\n1. first\n2. second\n",
            24,
        );
        assert_eq!(
            text,
            "• alpha beta gamma delta\n  epsilon\n• two\n  • nested\n\n1. first\n2. second\n"
        );
    }

    #[test]
    fn quotes_and_code_blocks_are_set_off() {
        let text = plain(
            "> **Note.** Read this.\n\n```sh\ngitmaster manual | less\n```\n",
            80,
        );
        assert_eq!(text, "│ Note. Read this.\n\n    gitmaster manual | less\n");
    }

    #[test]
    fn links_name_the_page_and_heading_they_point_to() {
        let text = plain(
            "See [Stacks](stacks.md), [the CLI](../reference/cli.md#open-a-repository), [x](../reference/cli.md#gone), [Below](#below), [here](#below), [site](https://example.com) and <https://example.com>.\n\n## Below\n",
            200,
        );
        let first = text.lines().next().unwrap();
        assert_eq!(
            first,
            "See Stacks (see guide/stacks), the CLI (see reference/cli, \"Open a repository\"), x (see reference/cli#gone), Below, here (see \"Below\"), site <https://example.com> and https://example.com."
        );
    }

    #[test]
    fn tables_fit_the_width_and_wrap_their_cells() {
        let text = plain(
            "| Key | Meaning |\n|---|---|\n| `a` | short |\n| `b` | a much longer explanation that has to wrap |\n",
            30,
        );
        assert_eq!(
            text,
            "Key  Meaning\n───  ─────────────────────────\n`a`  short\n\n`b`  a much longer explanation\n     that has to wrap\n"
        );
        let narrow = plain("| A | B |\n|---|---|\n| one | two |\n", 80);
        assert_eq!(narrow, "A    B\n───  ───\none  two\n");
    }

    #[test]
    fn a_word_longer_than_the_line_is_cut() {
        let text = plain("abcdefghijklmnopqrstuvwxyz0123456789\n", 20);
        assert_eq!(text, "abcdefghijklmnopqrst\nuvwxyz0123456789\n");
    }

    #[test]
    fn columns_share_the_room_fairly() {
        assert_eq!(fit(&[3, 10], 40), [3, 10]);
        assert_eq!(fit(&[3, 100, 100], 43), [3, 20, 20]);
        assert_eq!(fit(&[50, 50], 9), [6, 6]);
    }

    #[test]
    fn relative_paths_resolve_against_the_page() {
        assert_eq!(join("guide", "../reference/cli.md"), "reference/cli.md");
        assert_eq!(join("", "guide/./a.md"), "guide/a.md");
    }
}

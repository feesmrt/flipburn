//! The text in the board terminal: cursor, selection, undo, wrapping and
//! scrolling. No engine; `game` does the drawing.
//!
//! Positions are counted in characters (`char`), not bytes, so no umlaut is
//! ever cut in half. Long lines are wrapped instead of scrolled sideways: the
//! comments of the template stay fully readable even in a narrow window. Rows
//! are screen lines after wrapping, lines are lines of the text.

use crate::colors::{Shade, colors};
use crate::source_text::SourceText;

/// Typing and pasting accept no more characters than this.
pub const MAX_CHARS: usize = 100_000;
const INDENT: usize = 4;
const UNDO_LIMIT: usize = 500;

/// A cursor movement.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Motion {
    /// One character back.
    Left,
    /// One character forward.
    Right,
    /// To the start of the word before.
    WordLeft,
    /// To the end of the next word.
    WordRight,
    /// One row up.
    Up,
    /// One row down.
    Down,
    /// One view height up.
    PageUp,
    /// One view height down.
    PageDown,
    /// First to the indentation, then all the way to the start.
    Home,
    /// To the end of the line.
    LineEnd,
    /// To the start of the text.
    TextStart,
    /// To the end of the text.
    TextEnd,
}

/// How much a deletion takes with it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Extent {
    /// One character, or one indentation level within the indentation.
    Char,
    /// Up to the word boundary.
    Word,
    /// Up to the end of the line in that direction.
    Line,
}

/// What a step of the undo history can be extended with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Typing,
    Backspace,
    Delete,
    Single,
}

#[derive(Clone, Debug)]
struct Step {
    at: usize,
    removed: Vec<char>,
    inserted: Vec<char>,
    /// Cursor and anchor before and after.
    before: (usize, usize),
    after: (usize, usize),
    kind: Kind,
}

/// A screen line: the piece `start..end` of the text, indented by `indent`
/// columns.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Row {
    /// Line number from 0.
    pub line: usize,
    /// First character of the piece, as a position in the whole text.
    pub start: usize,
    /// Position after the last character of the piece.
    pub end: usize,
    /// Columns in front of it, for the continuation rows of a wrapped line.
    pub indent: usize,
    /// Whether this is the first row of its line.
    pub is_first: bool,
    /// Whether this is the last row of its line.
    pub is_last: bool,
}

#[derive(Clone, Debug)]
struct Mark {
    /// The version of the text the error line belongs to.
    source: Vec<char>,
    line: usize,
    /// Start of the line in the current text; `None`: it was changed there.
    offset: Option<usize>,
}

/// The text editor of the terminal.
#[derive(Clone, Debug)]
pub struct Editor {
    text: Vec<char>,
    cursor: usize,
    anchor: usize,
    undo_stack: Vec<Step>,
    redo_stack: Vec<Step>,
    /// The last step may still grow.
    group_open: bool,
    /// The column to aim for when moving up and down.
    column: Option<usize>,
    width: usize,
    height: usize,
    top_row: usize,
    rows: Vec<Row>,
    colors: Vec<Shade>,
    error_mark: Option<Mark>,
    version: u64,
    /// At the next setting of the view size the cursor goes to the lower third.
    centered: bool,
}

/// Makes pasted text harmless: only `\n` as line ending, no tabs (four spaces
/// instead) and no control characters.
pub fn sanitize(text: &str) -> Vec<char> {
    let mut out = Vec::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\r' => {
                if chars.peek() != Some(&'\n') {
                    out.push('\n');
                }
            }
            '\n' => out.push('\n'),
            '\t' => out.extend([' '; INDENT]),
            // Non-breaking space: looks the same, Rust does not accept it.
            '\u{a0}' => out.push(' '),
            '\u{feff}' | '\u{f700}'..='\u{f8ff}' => {}
            c if c.is_control() => {}
            c => out.push(c),
        }
    }
    out
}

fn word_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// Splits a line into rows of at most `width` columns, as (start, end, indent).
fn wrap_line(line: &[char], width: usize) -> Vec<(usize, usize, usize)> {
    let width = width.max(8);
    let hang = line.iter().take_while(|&&c| c == ' ').count().min(width / 2);
    let mut out = Vec::new();
    let mut start = 0;
    loop {
        let indent = if start == 0 { 0 } else { hang };
        let space = width - indent;
        if line.len() - start <= space {
            out.push((start, line.len(), indent));
            return out;
        }
        // Preferably break after a space.
        let end = (start + space / 2 + 1..=start + space)
            .rev()
            .find(|&k| line[k - 1] == ' ')
            .unwrap_or(start + space);
        out.push((start, end, indent));
        start = end;
    }
}

impl Editor {
    /// An editor with this text, [`sanitize`]d, cursor at the start.
    pub fn new(text: &str) -> Self {
        let mut editor = Self {
            text: sanitize(text),
            cursor: 0,
            anchor: 0,
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            group_open: false,
            column: None,
            width: 80,
            height: 20,
            top_row: 0,
            rows: Vec::new(),
            colors: Vec::new(),
            error_mark: None,
            version: 0,
            centered: false,
        };
        editor.wrap_rows();
        editor
    }

    /// The whole text.
    pub fn text(&self) -> String {
        self.text.iter().collect()
    }

    /// The whole text as characters.
    pub fn chars(&self) -> &[char] {
        &self.text
    }

    /// One color per character.
    pub fn colors(&self) -> &[Shade] {
        &self.colors
    }

    /// Counts every change of the text and of the wrapping.
    pub fn version(&self) -> u64 {
        self.version
    }

    /// Cursor position in characters.
    pub fn cursor(&self) -> usize {
        self.cursor
    }

    /// The selected range.
    pub fn selection(&self) -> Option<(usize, usize)> {
        (self.cursor != self.anchor)
            .then(|| (self.cursor.min(self.anchor), self.cursor.max(self.anchor)))
    }

    /// The wrapped rows of the whole text.
    pub fn rows(&self) -> &[Row] {
        &self.rows
    }

    /// Topmost visible row.
    pub fn top_row(&self) -> usize {
        self.top_row
    }

    /// Number of lines of the text.
    pub fn line_count(&self) -> usize {
        self.rows.last().map_or(1, |r| r.line + 1)
    }

    /// Row and column of a text position.
    pub fn row_column(&self, position: usize) -> (usize, usize) {
        let i = self.rows.partition_point(|r| r.start <= position).saturating_sub(1);
        let r = self.rows[i];
        (i, r.indent + position.saturating_sub(r.start).min(r.end - r.start))
    }

    /// Text position for row and column, also outside the text.
    pub fn position_at(&self, row: usize, column: usize) -> usize {
        let Some(r) = self.rows.get(row) else { return self.text.len() };
        // The end of a wrapped row already belongs to the next one.
        let limit = if r.is_last { r.end } else { r.end.saturating_sub(1).max(r.start) };
        (r.start + column.saturating_sub(r.indent)).min(limit)
    }

    /// Size of the visible area in columns and rows.
    pub fn set_view_size(&mut self, width: usize, height: usize) {
        if (width, height.max(1)) != (self.width, self.height) || self.centered {
            self.width = width;
            self.height = height.max(1);
            self.wrap_rows();
            if std::mem::take(&mut self.centered) {
                self.top_row = 0;
                self.scroll_to_row(self.row_column(self.cursor).0);
            }
            self.scroll_to_cursor();
        }
    }

    /// Scrolls if necessary so that the row is visible with some lead.
    fn scroll_to_row(&mut self, row: usize) {
        if !(self.top_row..self.top_row + self.height).contains(&row) {
            self.top_row = row.saturating_sub(self.height * 2 / 3);
            self.scroll_by(0);
        }
    }

    /// Brings a line (from 0) into view without moving the cursor.
    pub fn scroll_to_line(&mut self, line: usize) {
        let row = self.rows.partition_point(|r| r.line < line);
        self.scroll_to_row(row.min(self.rows.len() - 1));
    }

    /// On the first reading of a file: into the function to be written.
    pub fn go_to_task_function(&mut self) {
        self.go_to_function("align");
        self.go_to_function("thrust");
    }

    /// Brings the function `name` into view and puts the cursor at the end of
    /// the last line of its body. If it is already inside, it stays.
    pub fn go_to_function(&mut self, name: &str) {
        let src = SourceText::new(&self.text());
        let s = &src.tokens;
        let Some(found) = (1..s.len()).find(|&i| s[i - 1].is("fn") && s[i].is(name)) else {
            return;
        };
        let Some(open) = (found..s.len()).find(|&i| s[i].is("{")) else { return };
        let (head, close) = (s[open].line - 1, s.get(src.closing_brace(open)).map(|k| k.line - 1));
        let lengths: Vec<usize> = self.text.split(|&c| c == '\n').map(<[char]>::len).collect();
        let start = |z: usize| lengths[..z].iter().map(|l| l + 1).sum::<usize>();
        // Without a closing brace, right after the opening one.
        let close = close.unwrap_or(head + 1).min(lengths.len());
        let last_line = close.saturating_sub(1).max(head);
        let body = start(head + 1)..start(last_line) + lengths[last_line] + 1;
        if !body.contains(&self.cursor) {
            self.place_cursor(start(last_line) + lengths[last_line], false);
        }
        self.centered = true;
    }

    /// With the mouse wheel: the cursor stays where it is.
    pub fn scroll_by(&mut self, rows: isize) {
        let max_top = self.rows.len().saturating_sub(self.height);
        self.top_row = self.top_row.saturating_add_signed(rows).min(max_top);
    }

    fn scroll_to_cursor(&mut self) {
        let (row, _) = self.row_column(self.cursor);
        self.top_row = self.top_row.min(row).max((row + 1).saturating_sub(self.height));
        self.top_row = self.top_row.min(self.rows.len().saturating_sub(self.height));
    }

    fn wrap_rows(&mut self) {
        self.rows.clear();
        let mut offset = 0;
        for (line, content) in self.text.split(|&c| c == '\n').enumerate() {
            let tokens = wrap_line(content, self.width);
            let is_last = tokens.len() - 1;
            for (i, (start, end, indent)) in tokens.into_iter().enumerate() {
                self.rows.push(Row {
                    line,
                    start: offset + start,
                    end: offset + end,
                    indent,
                    is_first: i == 0,
                    is_last: i == is_last,
                });
            }
            offset += content.len() + 1;
        }
        self.colors = colors(&self.text);
        self.version += 1;
    }

    fn line_start(&self, position: usize) -> usize {
        self.text[..position].iter().rposition(|&c| c == '\n').map_or(0, |i| i + 1)
    }

    fn line_end(&self, position: usize) -> usize {
        self.text[position..]
            .iter()
            .position(|&c| c == '\n')
            .map_or(self.text.len(), |i| position + i)
    }

    /// Spaces at the start of the line that begins at `start`.
    fn indent_at(&self, start: usize) -> usize {
        self.text[start..].iter().take_while(|&&c| c == ' ').count()
    }

    fn word_left(&self, mut i: usize) -> usize {
        while i > 0 && !word_char(self.text[i - 1]) {
            i -= 1;
        }
        while i > 0 && word_char(self.text[i - 1]) {
            i -= 1;
        }
        i
    }

    fn word_right(&self, mut i: usize) -> usize {
        let n = self.text.len();
        while i < n && !word_char(self.text[i]) {
            i += 1;
        }
        while i < n && word_char(self.text[i]) {
            i += 1;
        }
        i
    }

    fn place_cursor(&mut self, cursor: usize, select: bool) {
        self.cursor = cursor.min(self.text.len());
        if !select {
            self.anchor = self.cursor;
        }
        self.group_open = false;
    }

    /// Moves the cursor; with `select` the selection is extended.
    pub fn move_cursor(&mut self, motion: Motion, select: bool) {
        use Motion::*;
        let vertical = matches!(motion, Up | Down | PageUp | PageDown);
        let c = self.cursor;
        let target = match (motion, self.selection()) {
            (Left, Some((start, _))) if !select => start,
            (Right, Some((_, end))) if !select => end,
            (Left, _) => c.saturating_sub(1),
            (Right, _) => c + 1,
            (WordLeft, _) => self.word_left(c),
            (WordRight, _) => self.word_right(c),
            (Home, _) => {
                let start = self.line_start(c);
                let text = start + self.indent_at(start);
                if c == text { start } else { text }
            }
            (LineEnd, _) => self.line_end(c),
            (TextStart, _) => 0,
            (TextEnd, _) => self.text.len(),
            (Up | Down | PageUp | PageDown, _) => {
                let (row, column) = self.row_column(c);
                let column = *self.column.get_or_insert(column);
                let page = self.height.saturating_sub(1).max(1) as isize;
                let delta = match motion {
                    Up => -1,
                    Down => 1,
                    PageUp => -page,
                    _ => page,
                };
                if matches!(motion, PageUp | PageDown) {
                    self.scroll_by(delta);
                }
                match row.checked_add_signed(delta) {
                    None => 0,
                    Some(r) if r >= self.rows.len() => self.text.len(),
                    Some(r) => self.position_at(r, column),
                }
            }
        };
        if !vertical {
            self.column = None;
        }
        self.place_cursor(target, select);
        self.scroll_to_cursor();
    }

    /// Mouse click on a row (from 0 in the whole text) and column.
    pub fn click(&mut self, row: usize, column: usize, select: bool) {
        let target = self.position_at(row, column);
        self.column = None;
        self.place_cursor(target, select);
        self.scroll_to_cursor();
    }

    /// Double click: the word or the single character under the mouse.
    pub fn select_word(&mut self, row: usize, column: usize) {
        let i = self.position_at(row, column);
        let fits = |k: usize| self.text.get(k).is_some_and(|&c| word_char(c));
        let (mut start, mut end) = (i, i);
        if fits(i) || i > 0 && fits(i - 1) {
            while start > 0 && fits(start - 1) {
                start -= 1;
            }
            while fits(end) {
                end += 1;
            }
        } else if self.text.get(i).is_some_and(|&c| c != '\n') {
            end += 1;
        }
        (self.anchor, self.cursor, self.group_open) = (start, end, false);
    }

    /// Selects the whole text.
    pub fn select_all(&mut self) {
        (self.anchor, self.cursor, self.group_open) = (0, self.text.len(), false);
    }

    /// Every change goes through here.
    fn splice(&mut self, at: usize, count: usize, inserted: &[char]) -> Vec<char> {
        let offset = self.error_mark.as_ref().and_then(|m| m.offset);
        // Where the marked line starts afterwards, if it remains untouched.
        let after = offset.and_then(|offset| {
            let marked_end = self.line_end(offset);
            if at > marked_end || at == marked_end && count == 0 && inserted.first() == Some(&'\n')
            {
                Some(offset)
            } else {
                (at + count <= offset).then(|| offset - count + inserted.len())
            }
        });
        let removed = self.text.splice(at..at + count, inserted.iter().copied()).collect();
        if let Some(m) = &mut self.error_mark {
            // The line must still start on its own.
            m.offset = after.filter(|&b| b == 0 || self.text.get(b - 1) == Some(&'\n'));
        }
        removed
    }

    /// Replaces `start..end`, then sets cursor and anchor.
    fn edit(
        &mut self,
        start: usize,
        end: usize,
        inserted: &[char],
        after: (usize, usize),
        kind: Kind,
    ) {
        if start == end && inserted.is_empty() {
            return;
        }
        let before = (self.cursor, self.anchor);
        let removed = self.splice(start, end - start, inserted);
        (self.cursor, self.anchor) = after;
        self.redo_stack.clear();
        self.column = None;
        let appended = self.group_open
            && self.undo_stack.last_mut().is_some_and(|s| {
                if s.kind != kind || s.after != before {
                    return false;
                }
                match kind {
                    // A new word is a new step.
                    Kind::Typing
                        if removed.is_empty()
                            && s.at + s.inserted.len() == start
                            && !(s.inserted.last() == Some(&' ') && inserted != [' ']) =>
                    {
                        s.inserted.extend_from_slice(inserted);
                    }
                    Kind::Backspace if start + removed.len() == s.at => {
                        s.at = start;
                        s.removed.splice(0..0, removed.iter().copied());
                    }
                    Kind::Delete if start == s.at => s.removed.extend_from_slice(&removed),
                    _ => return false,
                }
                s.after = after;
                true
            });
        if !appended {
            self.undo_stack.push(Step {
                at: start,
                removed,
                inserted: inserted.to_vec(),
                before,
                after,
                kind,
            });
            if self.undo_stack.len() > UNDO_LIMIT {
                self.undo_stack.remove(0);
            }
        }
        self.group_open = kind != Kind::Single;
        self.wrap_rows();
        self.scroll_to_cursor();
    }

    /// Replaces the selection (or nothing) and stands behind it afterwards.
    fn insert(&mut self, inserted: &[char], kind: Kind) {
        let (start, end) = self.selection().unwrap_or((self.cursor, self.cursor));
        let room = MAX_CHARS.saturating_sub(self.text.len() - (end - start));
        let inserted = &inserted[..inserted.len().min(room)];
        let target = start + inserted.len();
        self.edit(start, end, inserted, (target, target), kind);
    }

    /// Typed characters.
    pub fn type_text(&mut self, text: &str) {
        let inserted = sanitize(text);
        if inserted.is_empty() {
            return;
        }
        if inserted == ['}'] && self.selection().is_none() && self.outdent_before_brace() {
            return;
        }
        let kind = if inserted.len() == 1 && inserted[0] != '\n' && self.selection().is_none() {
            Kind::Typing
        } else {
            Kind::Single
        };
        self.insert(&inserted, kind);
    }

    /// A `}` at the start of a line moves to the level of its `{`.
    fn outdent_before_brace(&mut self) -> bool {
        let start = self.line_start(self.cursor);
        if self.text[start..self.cursor].iter().any(|&c| c != ' ') {
            return false;
        }
        let mut depth = 0;
        let group_open = (0..start).rev().find(|&i| {
            if matches!(self.colors[i], Shade::Comment | Shade::StringLit) {
                return false;
            }
            match self.text[i] {
                '}' => depth += 1,
                '{' if depth == 0 => return true,
                '{' => depth -= 1,
                _ => {}
            }
            false
        });
        let Some(group_open) = group_open else { return false };
        let expected = self.indent_at(self.line_start(group_open));
        if expected >= self.cursor - start {
            return false;
        }
        let target = start + expected + 1;
        self.edit(start + expected, self.cursor, &['}'], (target, target), Kind::Single);
        true
    }

    /// New line, indented as far as the previous one, one level more after `{`.
    pub fn newline(&mut self) {
        let (start, end) = self.selection().unwrap_or((self.cursor, self.cursor));
        let line_start = self.line_start(start);
        let before = &self.text[line_start..start];
        let base = before.iter().take_while(|&&c| c == ' ').count();
        let opens = before.iter().rev().find(|&&c| c != ' ') == Some(&'{');
        // Spaces behind the cursor are absorbed into the indentation.
        let rest = end + self.text[end..].iter().take_while(|&&c| c == ' ').count();
        let closes = self.text.get(rest) == Some(&'}');
        let depth = if opens {
            base + INDENT
        } else if closes {
            base.saturating_sub(INDENT)
        } else {
            base
        };
        let mut inserted = vec!['\n'];
        inserted.extend(std::iter::repeat_n(' ', depth));
        let target = start + inserted.len();
        if opens && closes {
            inserted.push('\n');
            inserted.extend(std::iter::repeat_n(' ', base));
        }
        if self.text.len() + inserted.len() <= MAX_CHARS {
            self.edit(start, rest, &inserted, (target, target), Kind::Single);
        }
    }

    /// Backspace: removes the selection or `extent_of` before the cursor.
    pub fn delete_backward(&mut self, extent_of: Extent) {
        if let Some((start, end)) = self.selection() {
            return self.edit(start, end, &[], (start, start), Kind::Single);
        }
        let c = self.cursor;
        let line_start = self.line_start(c);
        let start = match extent_of {
            Extent::Char => {
                let column = c - line_start;
                // Within the indentation, a whole level.
                if column > 0 && self.text[line_start..c].iter().all(|&z| z == ' ') {
                    line_start + (column - 1) / INDENT * INDENT
                } else {
                    c.saturating_sub(1)
                }
            }
            Extent::Word => self.word_left(c),
            Extent::Line if c > line_start => line_start,
            Extent::Line => c.saturating_sub(1),
        };
        let kind = if extent_of == Extent::Char { Kind::Backspace } else { Kind::Single };
        self.edit(start, c, &[], (start, start), kind);
    }

    /// Delete key: removes the selection or `extent_of` after the cursor.
    pub fn delete_forward(&mut self, extent_of: Extent) {
        if let Some((start, end)) = self.selection() {
            return self.edit(start, end, &[], (start, start), Kind::Single);
        }
        let c = self.cursor;
        let end = match extent_of {
            Extent::Char => (c + 1).min(self.text.len()),
            Extent::Word => self.word_right(c),
            Extent::Line => self.line_end(c).max((c + 1).min(self.text.len())),
        };
        let kind = if extent_of == Extent::Char { Kind::Delete } else { Kind::Single };
        self.edit(c, end, &[], (c, c), kind);
    }

    /// Start and end of the lines the selection touches.
    fn block(&self) -> (usize, usize) {
        let (start, mut end) = self.selection().unwrap_or((self.cursor, self.cursor));
        // Dragging up to the start of a line no longer means that line.
        if end > start && self.text[end - 1] == '\n' {
            end -= 1;
        }
        (self.line_start(start), self.line_end(end))
    }

    /// Changes every line of the selection; `change` returns for a line the
    /// position, how much is removed there and what is added.
    fn map_lines(&mut self, change: impl Fn(&[char]) -> (usize, usize, &'static str)) {
        let (start, end) = self.block();
        let mut inserted: Vec<char> = Vec::new();
        let (mut cursor, mut anchor) = (self.cursor, self.anchor);
        let (mut old, mut new_pos) = (start, start);
        for (i, line) in self.text[start..end].split(|&c| c == '\n').enumerate() {
            if i > 0 {
                inserted.push('\n');
                old += 1;
                new_pos += 1;
            }
            let (at, removed, added) = change(line);
            let added_len = added.chars().count();
            inserted.extend_from_slice(&line[..at]);
            inserted.extend(added.chars());
            inserted.extend_from_slice(&line[at + removed..]);
            // Cursor and anchor move with their text.
            for (position, previous) in [(&mut cursor, self.cursor), (&mut anchor, self.anchor)] {
                if (old..=old + line.len()).contains(&previous) {
                    let column = previous - old;
                    let column = if column < at {
                        column
                    } else {
                        column.saturating_sub(removed).max(at) + added_len
                    };
                    *position = new_pos + column;
                }
            }
            old += line.len();
            new_pos += line.len() - removed + added_len;
        }
        // Positions behind the block shift by the change in length.
        for (position, previous) in [(&mut cursor, self.cursor), (&mut anchor, self.anchor)] {
            if previous > end {
                *position = previous - (end - start) + inserted.len();
            }
        }
        if inserted[..] != self.text[start..end]
            && self.text.len() - (end - start) + inserted.len() <= MAX_CHARS
        {
            self.edit(start, end, &inserted, (cursor, anchor), Kind::Single);
        }
    }

    /// Tab: four spaces; with a selection its lines are indented.
    pub fn indent(&mut self) {
        if self.selection().is_none() {
            self.insert(&[' '; INDENT], Kind::Single);
        } else {
            self.map_lines(|z| (0, 0, if z.is_empty() { "" } else { "    " }));
        }
    }

    /// Removes one indentation level from the lines of the selection.
    pub fn outdent(&mut self) {
        self.map_lines(|z| (0, z.iter().take(INDENT).take_while(|&&c| c == ' ').count(), ""));
    }

    /// Turns the lines into comments or removes the `//` again.
    pub fn toggle_comment(&mut self) {
        let (start, end) = self.block();
        let lengths = || self.text[start..end].split(|&c| c == '\n');
        let indent = |z: &[char]| z.iter().take_while(|&&c| c == ' ').count();
        let full = |z: &&[char]| indent(z) < z.len();
        let commented_out = lengths().any(|z| full(&z))
            && lengths().filter(full).all(|z| z[indent(z)..].starts_with(&['/', '/']));
        let hang = lengths().filter(full).map(indent).min().unwrap_or(0);
        if commented_out {
            self.map_lines(|z| {
                let n = indent(z);
                if !z[n..].starts_with(&['/', '/']) {
                    return (0, 0, "");
                }
                (n, 2 + usize::from(z.get(n + 2) == Some(&' ')), "")
            });
        } else {
            self.map_lines(|z| if indent(z) < z.len() { (hang, 0, "// ") } else { (0, 0, "") });
        }
    }

    /// The selected text, without a selection the whole line.
    pub fn copy(&self) -> String {
        let (start, end) = self.selection().unwrap_or_else(|| {
            let end = self.line_end(self.cursor);
            (self.line_start(self.cursor), (end + 1).min(self.text.len()))
        });
        self.text[start..end].iter().collect()
    }

    /// Like [`Editor::copy`], and removes what was copied.
    pub fn cut(&mut self) -> String {
        let text = self.copy();
        if self.selection().is_none() {
            let start = self.line_start(self.cursor);
            let next_line = (self.line_end(self.cursor) + 1).min(self.text.len());
            self.edit(start, next_line, &[], (start, start), Kind::Single);
        } else {
            self.delete_backward(Extent::Char);
        }
        text
    }

    /// Inserts from the clipboard. `false`: the text was too long and was
    /// shortened.
    pub fn paste(&mut self, text: &str) -> bool {
        let inserted = sanitize(text);
        let (start, end) = self.selection().unwrap_or((self.cursor, self.cursor));
        let fits = self.text.len() - (end - start) + inserted.len() <= MAX_CHARS;
        if !inserted.is_empty() {
            self.insert(&inserted, Kind::Single);
        }
        fits
    }

    /// Sets the whole text anew as one step; the cursor stays in its line and
    /// column as far as possible.
    pub fn replace_all(&mut self, text: &str) {
        let inserted = sanitize(text);
        let prefix = self.text.iter().zip(&inserted).take_while(|(a, b)| a == b).count();
        let suffix = self.text[prefix..]
            .iter()
            .rev()
            .zip(inserted[prefix..].iter().rev())
            .take_while(|(a, b)| a == b)
            .count();
        let (old_end, new_end) = (self.text.len() - suffix, inserted.len() - suffix);
        let start = self.line_start(self.cursor);
        let line = self.text[..start].iter().filter(|&&c| c == '\n').count();
        let column = self.cursor - start;
        let offset: usize = inserted.split(|&c| c == '\n').take(line).map(|z| z.len() + 1).sum();
        let offset = offset.min(inserted.len());
        let length = inserted[offset..].iter().take_while(|&&c| c != '\n').count();
        let target = offset + column.min(length);
        self.edit(prefix, old_end, &inserted[prefix..new_end], (target, target), Kind::Single);
    }

    /// Takes back the last step.
    pub fn undo(&mut self) {
        let Some(s) = self.undo_stack.pop() else { return };
        self.splice(s.at, s.inserted.len(), &s.removed);
        (self.cursor, self.anchor) = s.before;
        self.redo_stack.push(s);
        self.after_step();
    }

    /// Repeats the last step taken back.
    pub fn redo(&mut self) {
        let Some(s) = self.redo_stack.pop() else { return };
        self.splice(s.at, s.removed.len(), &s.inserted);
        (self.cursor, self.anchor) = s.after;
        self.undo_stack.push(s);
        self.after_step();
    }

    fn after_step(&mut self) {
        self.group_open = false;
        self.column = None;
        self.wrap_rows();
        self.scroll_to_cursor();
    }

    /// Remembers the error line (from 0) of the version `source`; `None` clears
    /// it.
    pub fn set_error_line(&mut self, problem: Option<(&str, usize)>) {
        let Some((source, line)) = problem else {
            self.error_mark = None;
            return;
        };
        let source = sanitize(source);
        let same = source == self.text;
        let known = self.error_mark.as_ref().is_some_and(|m| m.line == line && m.source == source);
        // If the text already differs, the line may be somewhere else.
        if known && !same {
            return;
        }
        let offset = same
            .then(|| source.split(|&c| c == '\n').take(line).map(|z| z.len() + 1).sum::<usize>())
            .filter(|&b| b <= self.text.len());
        self.error_mark = Some(Mark { source, line, offset });
    }

    /// Line (from 0) where the error is now, if that is certain.
    pub fn error_line(&self) -> Option<usize> {
        let m = self.error_mark.as_ref()?;
        if m.source == self.text {
            return Some(m.line);
        }
        m.offset.map(|b| self.text[..b].iter().filter(|&&c| c == '\n').count())
    }
}

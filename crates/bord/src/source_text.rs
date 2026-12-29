//! The player code in pieces: tokens without comments, a string or character
//! literal as a single token, each with line and column, plus functions and
//! blocks. Works with half-finished code too.

use crate::colors::{Shade, colors};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    Word,
    Number,
    /// A whole string or a character in quotes.
    Literal,
    Symbol,
}

#[derive(Debug)]
pub(crate) struct Token {
    pub text: String,
    pub kind: Kind,
    /// From 1, as in `rustc`.
    pub line: usize,
    pub column: usize,
}

impl Token {
    pub fn is(&self, text: &str) -> bool {
        self.kind != Kind::Literal && self.text == text
    }

    /// Touches the next piece without a space.
    pub fn adjoins(&self, nearest: &Token) -> bool {
        self.line == nearest.line && self.column + self.text.chars().count() == nearest.column
    }
}

#[derive(Debug)]
pub(crate) struct Function {
    pub name: String,
    pub params: Vec<String>,
    /// Position of `fn`.
    pub keyword: usize,
    /// Positions of `{` and `}` of the body; without an end: the number of
    /// tokens.
    pub open: usize,
    pub close: usize,
}

pub(crate) struct SourceText {
    lines: Vec<Vec<char>>,
    pub tokens: Vec<Token>,
    functions: Vec<Function>,
}

const PAIRS: [&str; 12] = ["==", "!=", "<=", ">=", "&&", "||", "->", "=>", "::", "+=", "-=", "//"];

fn word_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

fn tokenize(source: &str) -> Vec<Token> {
    let t: Vec<char> = source.chars().collect();
    let color = colors(&t);
    let (mut line, mut column, mut i) = (1, 1, 0);
    let mut out = Vec::new();
    while i < t.len() {
        let c = t[i];
        let run_of_shade = |f: Shade| (i..t.len()).find(|&k| color[k] != f).unwrap_or(t.len());
        let (end, kind) = if color[i] == Shade::Comment {
            (run_of_shade(Shade::Comment), None)
        } else if color[i] == Shade::StringLit {
            (run_of_shade(Shade::StringLit), Some(Kind::Literal))
        } else if c.is_whitespace() {
            (i + 1, None)
        } else if word_char(c) {
            let digit = c.is_ascii_digit();
            let mut k = i;
            while k < t.len()
                && (word_char(t[k])
                    || digit && t[k] == '.' && t.get(k + 1).is_some_and(char::is_ascii_digit))
            {
                k += 1;
            }
            (k, Some(if digit { Kind::Number } else { Kind::Word }))
        } else {
            let pair: String = t[i..(i + 2).min(t.len())].iter().collect();
            (i + if PAIRS.contains(&pair.as_str()) { 2 } else { 1 }, Some(Kind::Symbol))
        };
        if let Some(kind) = kind {
            out.push(Token { text: t[i..end].iter().collect(), kind, line, column });
        }
        for &c in &t[i..end] {
            if c == '\n' {
                (line, column) = (line + 1, 1);
            } else {
                column += 1;
            }
        }
        i = end;
    }
    out
}

impl SourceText {
    pub fn new(source: &str) -> Self {
        let mut src = Self {
            lines: source.lines().map(|l| l.chars().collect()).collect(),
            tokens: tokenize(source),
            functions: Vec::new(),
        };
        src.functions = (0..src.tokens.len()).filter_map(|i| src.function_at(i)).collect();
        src
    }

    fn function_at(&self, keyword: usize) -> Option<Function> {
        let s = &self.tokens;
        if !s[keyword].is("fn") {
            return None;
        }
        let name = s.get(keyword + 1)?.text.clone();
        let open = (keyword..s.len()).find(|&i| s[i].is("{"))?;
        let params = (keyword..open)
            .filter(|&i| s[i].kind == Kind::Word && s.get(i + 1).is_some_and(|n| n.is(":")))
            .map(|i| s[i].text.clone())
            .collect();
        Some(Function { name, params, keyword, open, close: self.closing_brace(open) })
    }

    /// The `}` for the `{` at this position.
    pub fn closing_brace(&self, open: usize) -> usize {
        let mut depth = 0;
        for (i, s) in self.tokens.iter().enumerate().skip(open) {
            if s.is("{") {
                depth += 1;
            } else if s.is("}") {
                depth -= 1;
                if depth == 0 {
                    return i;
                }
            }
        }
        self.tokens.len()
    }

    /// First token at or after this place.
    pub fn index_at(&self, line: usize, column: usize) -> usize {
        self.tokens.partition_point(|s| (s.line, s.column) < (line, column))
    }

    /// The tokens of this line.
    pub fn line_range(&self, line: usize) -> std::ops::Range<usize> {
        self.index_at(line, 0)..self.index_at(line + 1, 0)
    }

    /// The function in or after whose head this line lies.
    pub fn function(&self, line: usize) -> Option<&Function> {
        self.functions.iter().rev().find(|f| self.tokens[f.keyword].line <= line)
    }

    /// Parameters and names created with `let`.
    pub fn names(&self, f: &Function) -> Vec<String> {
        let mut names = f.params.clone();
        names.extend(self.locals(f));
        names
    }

    pub fn locals(&self, f: &Function) -> Vec<String> {
        (f.open..f.close)
            .filter(|&i| self.tokens[i].is("let"))
            .filter_map(|i| {
                let n = self.tokens.get(i + 1)?;
                if n.is("mut") { self.tokens.get(i + 2) } else { Some(n) }
            })
            .map(|s| s.text.clone())
            .collect()
    }

    /// Start of the statement the token belongs to: behind `;`, `{` or `}`.
    pub fn statement_start(&self, position: usize) -> usize {
        self.tokens[..position]
            .iter()
            .rposition(|s| s.is(";") || s.is("{") || s.is("}"))
            .map_or(0, |i| i + 1)
    }

    /// The `{` of all blocks around this position, outermost first.
    pub fn enclosing_blocks(&self, position: usize) -> Vec<usize> {
        let mut open_task = Vec::new();
        for (i, s) in self.tokens.iter().enumerate().take(position) {
            if s.is("{") {
                open_task.push(i);
            } else if s.is("}") {
                open_task.pop();
            }
        }
        open_task
    }

    /// The code from token `from` up to before `to`, as written; one line only.
    pub fn slice(&self, from: usize, to: usize) -> String {
        let span = self.tokens.get(from..to).unwrap_or(&[]);
        let (Some(first), Some(last_token)) = (span.first(), span.last()) else {
            return String::new();
        };
        let Some(line) = self.lines.get(first.line - 1) else { return String::new() };
        let end = if last_token.line == first.line {
            last_token.column - 1 + last_token.text.chars().count()
        } else {
            line.len()
        };
        line.iter().take(end).skip(first.column - 1).collect()
    }
}

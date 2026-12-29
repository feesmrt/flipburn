//! A small tokenizer only for the colors in the terminal. It works with
//! half-finished code too: whatever is left open counts to the end.

/// Color class of a character.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shade {
    /// Everything else.
    Normal,
    /// Rust keyword.
    Keyword,
    /// Number literal.
    Number,
    /// String or character literal.
    StringLit,
    /// Line or block comment.
    Comment,
    /// Macro name with its `!`.
    Macro,
    /// Type name: capitalised or a built-in type.
    Type,
    /// Lifetime.
    Lifetime,
}

const KEYWORDS: [&str; 40] = [
    "as", "async", "await", "break", "const", "continue", "crate", "dyn", "else", "enum", "extern",
    "false", "fn", "for", "gen", "if", "impl", "in", "let", "loop", "match", "mod", "move", "mut",
    "pub", "ref", "return", "self", "Self", "static", "struct", "super", "trait", "true", "type",
    "union", "unsafe", "use", "where", "while",
];
const TYPE_NAMES: [&str; 17] = [
    "bool", "char", "str", "f32", "f64", "i8", "i16", "i32", "i64", "i128", "isize", "u8", "u16",
    "u32", "u64", "u128", "usize",
];

fn is_ident_start(c: char) -> bool {
    c.is_alphabetic() || c == '_'
}

fn is_ident_continue(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// One color per character.
pub fn colors(text: &[char]) -> Vec<Shade> {
    let mut out = vec![Shade::Normal; text.len()];
    let mut i = 0;
    while i < text.len() {
        let (end, color) = next_span(text, i);
        let end = end.clamp(i + 1, text.len());
        out[i..end].fill(color);
        i = end;
    }
    out
}

/// End and color of the piece that starts at `i`.
fn next_span(t: &[char], i: usize) -> (usize, Shade) {
    let at = |k: usize| t.get(k).copied().unwrap_or('\0');
    let c = at(i);
    match c {
        '/' if at(i + 1) == '/' => {
            let end = (i..t.len()).find(|&k| t[k] == '\n').unwrap_or(t.len());
            (end, Shade::Comment)
        }
        '/' if at(i + 1) == '*' => (comment_end(t, i), Shade::Comment),
        '"' => (string_end(t, i + 1), Shade::StringLit),
        '\'' => {
            if at(i + 1) == '\\' {
                // Character with an escape, at most in the same line.
                let mut k = i + 3;
                while k < t.len() && t[k] != '\'' && t[k] != '\n' {
                    k += 1;
                }
                (k + usize::from(at(k) == '\''), Shade::StringLit)
            } else if at(i + 2) == '\'' && at(i + 1) != '\'' && at(i + 1) != '\n' {
                (i + 3, Shade::StringLit)
            } else if is_ident_start(at(i + 1)) {
                let end = word_end(t, i + 1);
                (end, Shade::Lifetime)
            } else {
                (i + 1, Shade::Normal)
            }
        }
        _ if c.is_ascii_digit() => (number_end(t, i), Shade::Number),
        _ if is_ident_start(c) => {
            // Prefixes of strings: b"", r"", br#""#, c"".
            let mut k = i + usize::from(matches!(c, 'b' | 'c'));
            let raw = at(k) == 'r';
            k += usize::from(raw);
            if raw {
                let hashes = (k..t.len()).take_while(|&k| t[k] == '#').count();
                if at(k + hashes) == '"' {
                    return (raw_end(t, k + hashes + 1, hashes), Shade::StringLit);
                }
                if c == 'r' && hashes == 1 && is_ident_start(at(i + 2)) {
                    return (word_end(t, i + 2), Shade::Normal);
                }
            } else if k > i && at(k) == '"' {
                return (string_end(t, k + 1), Shade::StringLit);
            }
            let end = word_end(t, i);
            let name: String = t[i..end].iter().collect();
            let color = if KEYWORDS.contains(&name.as_str()) {
                Shade::Keyword
            } else if at(end) == '!' && at(end + 1) != '=' {
                return (end + 1, Shade::Macro);
            } else if c.is_uppercase() || TYPE_NAMES.contains(&name.as_str()) {
                Shade::Type
            } else {
                Shade::Normal
            };
            (end, color)
        }
        _ => (i + 1, Shade::Normal),
    }
}

fn word_end(t: &[char], mut k: usize) -> usize {
    while k < t.len() && is_ident_continue(t[k]) {
        k += 1;
    }
    k
}

/// Comments may be nested in Rust.
fn comment_end(t: &[char], i: usize) -> usize {
    let (mut k, mut depth) = (i + 2, 1);
    while k + 1 < t.len() {
        match (t[k], t[k + 1]) {
            ('*', '/') => {
                k += 2;
                depth -= 1;
                if depth == 0 {
                    return k;
                }
            }
            ('/', '*') => {
                k += 2;
                depth += 1;
            }
            _ => k += 1,
        }
    }
    t.len()
}

fn string_end(t: &[char], mut k: usize) -> usize {
    while k < t.len() {
        match t[k] {
            '\\' => k += 2,
            '"' => return k + 1,
            _ => k += 1,
        }
    }
    t.len()
}

fn raw_end(t: &[char], mut k: usize, hashes: usize) -> usize {
    while k < t.len() {
        if t[k] == '"' && t[k + 1..].iter().take(hashes).filter(|&&c| c == '#').count() == hashes {
            return k + 1 + hashes;
        }
        k += 1;
    }
    t.len()
}

fn number_end(t: &[char], i: usize) -> usize {
    let at = |k: usize| t.get(k).copied().unwrap_or('\0');
    let mut k = word_end(t, i);
    // Only `1.5` and `1.`, not `1..2` and `1.max(2)`.
    if at(k) == '.' && at(k + 1) != '.' && !is_ident_start(at(k + 1)) {
        k = word_end(t, k + 1);
    }
    if matches!(at(k.wrapping_sub(1)), 'e' | 'E') && matches!(at(k), '+' | '-') && at(i + 1) != 'x'
    {
        k = word_end(t, k + 1);
    }
    k
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The colored pieces without the ordinary ones.
    fn parts_of(text: &str) -> Vec<(String, Shade)> {
        let chars: Vec<char> = text.chars().collect();
        let mut out: Vec<(String, Shade)> = Vec::new();
        let mut previous = Shade::Normal;
        for (&c, f) in chars.iter().zip(colors(&chars)) {
            if f != Shade::Normal {
                match out.last_mut() {
                    Some(last) if previous == f => last.0.push(c),
                    _ => out.push((c.to_string(), f)),
                }
            }
            previous = f;
        }
        out
    }

    fn one_of(text: &str) -> (String, Shade) {
        let parts_of = parts_of(text);
        assert_eq!(parts_of.len(), 1, "{text}: {parts_of:?}");
        parts_of[0].clone()
    }

    #[test]
    fn knows_the_usual_spans() {
        use Shade::*;
        assert_eq!(
            parts_of("pub fn a(s: &Sensors) -> f64 { let x = 1.5e-3; }"),
            [
                ("pub", Keyword),
                ("fn", Keyword),
                ("Sensors", Type),
                ("f64", Type),
                ("let", Keyword),
                ("1.5e-3", Number),
            ]
            .map(|(t, f)| (t.to_string(), f))
        );
        assert_eq!(one_of("report!(x)"), ("report!".into(), Macro));
        assert_eq!(parts_of("a != b"), []);
        assert_eq!(parts_of("x1.max(y)"), []);
        assert_eq!(parts_of("1..2").len(), 2);
    }

    #[test]
    fn strings_comments_and_lifetimes() {
        use Shade::*;
        assert_eq!(one_of("/* a /* b */ c */ x"), ("/* a /* b */ c */".into(), Comment));
        assert_eq!(one_of("// let\nx"), ("// let".into(), Comment));
        assert_eq!(one_of("\"ä \\\" \n let\" x").1, StringLit);
        assert_eq!(one_of("r#\"a \" b\"# x"), ("r#\"a \" b\"#".into(), StringLit));
        assert_eq!(one_of("b\"ab\" x").1, StringLit);
        assert_eq!(one_of("'ä' x"), ("'ä'".into(), StringLit));
        assert_eq!(one_of("'\\'' x"), ("'\\''".into(), StringLit));
        assert_eq!(one_of("&'a x"), ("'a".into(), Lifetime));
    }

    #[test]
    fn never_fails_on_broken_code() {
        let code = "fn a() { \"\\ 'x' r##\" /* /* */ b'\\u{ 1e+ 0x 'é r#b\n#ü!";
        let chars: Vec<char> = code.chars().collect();
        for from in 0..chars.len() {
            for to in from..=chars.len() {
                assert_eq!(colors(&chars[from..to]).len(), to - from);
            }
        }
    }
}

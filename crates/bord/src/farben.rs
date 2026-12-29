//! Kleiner Zerleger nur für die Farben im Terminal. Er arbeitet auch mit
//! halbfertigem Code: Was offen bleibt, gilt bis zum Ende.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Farbe {
    Normal,
    Schluessel,
    Zahl,
    Zeichenkette,
    Kommentar,
    Makro,
    Typ,
    Lebenszeit,
}

const SCHLUESSEL: [&str; 40] = [
    "as", "async", "await", "break", "const", "continue", "crate", "dyn", "else", "enum", "extern",
    "false", "fn", "for", "gen", "if", "impl", "in", "let", "loop", "match", "mod", "move", "mut",
    "pub", "ref", "return", "self", "Self", "static", "struct", "super", "trait", "true", "type",
    "union", "unsafe", "use", "where", "while",
];
const TYPEN: [&str; 17] = [
    "bool", "char", "str", "f32", "f64", "i8", "i16", "i32", "i64", "i128", "isize", "u8", "u16",
    "u32", "u64", "u128", "usize",
];

fn start(c: char) -> bool {
    c.is_alphabetic() || c == '_'
}

fn weiter(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// Eine Farbe je Zeichen.
pub fn farben(text: &[char]) -> Vec<Farbe> {
    let mut out = vec![Farbe::Normal; text.len()];
    let mut i = 0;
    while i < text.len() {
        let (ende, farbe) = stueck(text, i);
        let ende = ende.clamp(i + 1, text.len());
        out[i..ende].fill(farbe);
        i = ende;
    }
    out
}

/// Ende und Farbe des Stücks, das bei `i` beginnt.
fn stueck(t: &[char], i: usize) -> (usize, Farbe) {
    let at = |k: usize| t.get(k).copied().unwrap_or('\0');
    let c = at(i);
    match c {
        '/' if at(i + 1) == '/' => {
            let ende = (i..t.len()).find(|&k| t[k] == '\n').unwrap_or(t.len());
            (ende, Farbe::Kommentar)
        }
        '/' if at(i + 1) == '*' => (block(t, i), Farbe::Kommentar),
        '"' => (zeichenkette(t, i + 1), Farbe::Zeichenkette),
        '\'' => {
            if at(i + 1) == '\\' {
                // Zeichen mit Fluchtfolge, höchstens in derselben Zeile.
                let mut k = i + 3;
                while k < t.len() && t[k] != '\'' && t[k] != '\n' {
                    k += 1;
                }
                (k + usize::from(at(k) == '\''), Farbe::Zeichenkette)
            } else if at(i + 2) == '\'' && at(i + 1) != '\'' && at(i + 1) != '\n' {
                (i + 3, Farbe::Zeichenkette)
            } else if start(at(i + 1)) {
                let ende = wort(t, i + 1);
                (ende, Farbe::Lebenszeit)
            } else {
                (i + 1, Farbe::Normal)
            }
        }
        _ if c.is_ascii_digit() => (zahl(t, i), Farbe::Zahl),
        _ if start(c) => {
            // Vorsilben von Zeichenketten: b"", r"", br#""#, c"".
            let mut k = i + usize::from(matches!(c, 'b' | 'c'));
            let roh = at(k) == 'r';
            k += usize::from(roh);
            if roh {
                let gitter = (k..t.len()).take_while(|&k| t[k] == '#').count();
                if at(k + gitter) == '"' {
                    return (roh_ende(t, k + gitter + 1, gitter), Farbe::Zeichenkette);
                }
                if c == 'r' && gitter == 1 && start(at(i + 2)) {
                    return (wort(t, i + 2), Farbe::Normal);
                }
            } else if k > i && at(k) == '"' {
                return (zeichenkette(t, k + 1), Farbe::Zeichenkette);
            }
            let ende = wort(t, i);
            let name: String = t[i..ende].iter().collect();
            let farbe = if SCHLUESSEL.contains(&name.as_str()) {
                Farbe::Schluessel
            } else if at(ende) == '!' && at(ende + 1) != '=' {
                return (ende + 1, Farbe::Makro);
            } else if c.is_uppercase() || TYPEN.contains(&name.as_str()) {
                Farbe::Typ
            } else {
                Farbe::Normal
            };
            (ende, farbe)
        }
        _ => (i + 1, Farbe::Normal),
    }
}

fn wort(t: &[char], mut k: usize) -> usize {
    while k < t.len() && weiter(t[k]) {
        k += 1;
    }
    k
}

/// Kommentare dürfen in Rust geschachtelt sein.
fn block(t: &[char], i: usize) -> usize {
    let (mut k, mut tiefe) = (i + 2, 1);
    while k + 1 < t.len() {
        match (t[k], t[k + 1]) {
            ('*', '/') => {
                k += 2;
                tiefe -= 1;
                if tiefe == 0 {
                    return k;
                }
            }
            ('/', '*') => {
                k += 2;
                tiefe += 1;
            }
            _ => k += 1,
        }
    }
    t.len()
}

fn zeichenkette(t: &[char], mut k: usize) -> usize {
    while k < t.len() {
        match t[k] {
            '\\' => k += 2,
            '"' => return k + 1,
            _ => k += 1,
        }
    }
    t.len()
}

fn roh_ende(t: &[char], mut k: usize, gitter: usize) -> usize {
    while k < t.len() {
        if t[k] == '"' && t[k + 1..].iter().take(gitter).filter(|&&c| c == '#').count() == gitter {
            return k + 1 + gitter;
        }
        k += 1;
    }
    t.len()
}

fn zahl(t: &[char], i: usize) -> usize {
    let at = |k: usize| t.get(k).copied().unwrap_or('\0');
    let mut k = wort(t, i);
    // Nur `1.5` und `1.`, nicht `1..2` und `1.max(2)`.
    if at(k) == '.' && at(k + 1) != '.' && !start(at(k + 1)) {
        k = wort(t, k + 1);
    }
    if matches!(at(k.wrapping_sub(1)), 'e' | 'E') && matches!(at(k), '+' | '-') && at(i + 1) != 'x'
    {
        k = wort(t, k + 1);
    }
    k
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Die eingefärbten Stücke ohne das Gewöhnliche.
    fn teile(text: &str) -> Vec<(String, Farbe)> {
        let chars: Vec<char> = text.chars().collect();
        let mut out: Vec<(String, Farbe)> = Vec::new();
        let mut zuletzt = Farbe::Normal;
        for (&c, f) in chars.iter().zip(farben(&chars)) {
            if f != Farbe::Normal {
                match out.last_mut() {
                    Some(last) if zuletzt == f => last.0.push(c),
                    _ => out.push((c.to_string(), f)),
                }
            }
            zuletzt = f;
        }
        out
    }

    fn eines(text: &str) -> (String, Farbe) {
        let teile = teile(text);
        assert_eq!(teile.len(), 1, "{text}: {teile:?}");
        teile[0].clone()
    }

    #[test]
    fn knows_the_usual_pieces() {
        use Farbe::*;
        assert_eq!(
            teile("pub fn a(s: &Sensoren) -> f64 { let x = 1.5e-3; }"),
            [
                ("pub", Schluessel),
                ("fn", Schluessel),
                ("Sensoren", Typ),
                ("f64", Typ),
                ("let", Schluessel),
                ("1.5e-3", Zahl),
            ]
            .map(|(t, f)| (t.to_string(), f))
        );
        assert_eq!(eines("melde!(x)"), ("melde!".into(), Makro));
        assert_eq!(teile("a != b"), []);
        assert_eq!(teile("x1.max(y)"), []);
        assert_eq!(teile("1..2").len(), 2);
    }

    #[test]
    fn strings_comments_and_lifetimes() {
        use Farbe::*;
        assert_eq!(eines("/* a /* b */ c */ x"), ("/* a /* b */ c */".into(), Kommentar));
        assert_eq!(eines("// let\nx"), ("// let".into(), Kommentar));
        assert_eq!(eines("\"ä \\\" \n let\" x").1, Zeichenkette);
        assert_eq!(eines("r#\"a \" b\"# x"), ("r#\"a \" b\"#".into(), Zeichenkette));
        assert_eq!(eines("b\"ab\" x").1, Zeichenkette);
        assert_eq!(eines("'ä' x"), ("'ä'".into(), Zeichenkette));
        assert_eq!(eines("'\\'' x"), ("'\\''".into(), Zeichenkette));
        assert_eq!(eines("&'a x"), ("'a".into(), Lebenszeit));
    }

    #[test]
    fn never_fails_on_broken_code() {
        let code = "fn a() { \"\\ 'x' r##\" /* /* */ b'\\u{ 1e+ 0x 'é r#b\n#ü!";
        let chars: Vec<char> = code.chars().collect();
        for from in 0..chars.len() {
            for to in from..=chars.len() {
                assert_eq!(farben(&chars[from..to]).len(), to - from);
            }
        }
    }
}

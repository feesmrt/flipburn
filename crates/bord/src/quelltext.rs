//! Der Spielercode in Stücken: ohne Kommentare und Textinhalte, mit Zeile und
//! Spalte, dazu Funktionen und Blöcke. Auch mit halbfertigem Code.

use crate::farben::{Farbe, farben};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Art {
    Wort,
    Zahl,
    /// Ein ganzer Text oder ein Zeichen in Anführungszeichen.
    Text,
    Zeichen,
}

#[derive(Debug)]
pub(crate) struct Stueck {
    pub text: String,
    pub art: Art,
    /// Ab 1, wie bei `rustc`.
    pub zeile: usize,
    pub spalte: usize,
}

impl Stueck {
    pub fn ist(&self, text: &str) -> bool {
        self.art != Art::Text && self.text == text
    }

    /// Stößt ohne Leerzeichen an das nächste Stück.
    pub fn klebt_an(&self, naechstes: &Stueck) -> bool {
        self.zeile == naechstes.zeile && self.spalte + self.text.chars().count() == naechstes.spalte
    }
}

#[derive(Debug)]
pub(crate) struct Funktion {
    pub name: String,
    pub parameter: Vec<String>,
    /// Stelle von `fn`.
    pub kopf: usize,
    /// Stellen von `{` und `}` des Rumpfs; ohne Ende: Anzahl der Stücke.
    pub auf: usize,
    pub zu: usize,
}

pub(crate) struct Quelltext {
    zeilen: Vec<Vec<char>>,
    pub stuecke: Vec<Stueck>,
    funktionen: Vec<Funktion>,
}

const PAARE: [&str; 12] = ["==", "!=", "<=", ">=", "&&", "||", "->", "=>", "::", "+=", "-=", "//"];

fn wortzeichen(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

fn zerlege(quelle: &str) -> Vec<Stueck> {
    let t: Vec<char> = quelle.chars().collect();
    let farbe = farben(&t);
    let (mut zeile, mut spalte, mut i) = (1, 1, 0);
    let mut out = Vec::new();
    while i < t.len() {
        let c = t[i];
        let gleiche = |f: Farbe| (i..t.len()).find(|&k| farbe[k] != f).unwrap_or(t.len());
        let (ende, art) = if farbe[i] == Farbe::Kommentar {
            (gleiche(Farbe::Kommentar), None)
        } else if farbe[i] == Farbe::Zeichenkette {
            (gleiche(Farbe::Zeichenkette), Some(Art::Text))
        } else if c.is_whitespace() {
            (i + 1, None)
        } else if wortzeichen(c) {
            let ziffer = c.is_ascii_digit();
            let mut k = i;
            while k < t.len()
                && (wortzeichen(t[k])
                    || ziffer && t[k] == '.' && t.get(k + 1).is_some_and(char::is_ascii_digit))
            {
                k += 1;
            }
            (k, Some(if ziffer { Art::Zahl } else { Art::Wort }))
        } else {
            let paar: String = t[i..(i + 2).min(t.len())].iter().collect();
            (i + if PAARE.contains(&paar.as_str()) { 2 } else { 1 }, Some(Art::Zeichen))
        };
        if let Some(art) = art {
            out.push(Stueck { text: t[i..ende].iter().collect(), art, zeile, spalte });
        }
        for &c in &t[i..ende] {
            if c == '\n' {
                (zeile, spalte) = (zeile + 1, 1);
            } else {
                spalte += 1;
            }
        }
        i = ende;
    }
    out
}

impl Quelltext {
    pub fn neu(quelle: &str) -> Self {
        let mut q = Self {
            zeilen: quelle.lines().map(|l| l.chars().collect()).collect(),
            stuecke: zerlege(quelle),
            funktionen: Vec::new(),
        };
        q.funktionen = (0..q.stuecke.len()).filter_map(|i| q.funktion_ab(i)).collect();
        q
    }

    fn funktion_ab(&self, kopf: usize) -> Option<Funktion> {
        let s = &self.stuecke;
        if !s[kopf].ist("fn") {
            return None;
        }
        let name = s.get(kopf + 1)?.text.clone();
        let auf = (kopf..s.len()).find(|&i| s[i].ist("{"))?;
        let parameter = (kopf..auf)
            .filter(|&i| s[i].art == Art::Wort && s.get(i + 1).is_some_and(|n| n.ist(":")))
            .map(|i| s[i].text.clone())
            .collect();
        Some(Funktion { name, parameter, kopf, auf, zu: self.ende(auf) })
    }

    /// Die `}` zur `{` an dieser Stelle.
    pub fn ende(&self, auf: usize) -> usize {
        let mut tiefe = 0;
        for (i, s) in self.stuecke.iter().enumerate().skip(auf) {
            if s.ist("{") {
                tiefe += 1;
            } else if s.ist("}") {
                tiefe -= 1;
                if tiefe == 0 {
                    return i;
                }
            }
        }
        self.stuecke.len()
    }

    /// Erstes Stück an oder hinter dieser Stelle.
    pub fn stelle(&self, zeile: usize, spalte: usize) -> usize {
        self.stuecke.partition_point(|s| (s.zeile, s.spalte) < (zeile, spalte))
    }

    /// Die Stücke dieser Zeile.
    pub fn in_zeile(&self, zeile: usize) -> std::ops::Range<usize> {
        self.stelle(zeile, 0)..self.stelle(zeile + 1, 0)
    }

    /// Die Funktion, in der oder nach deren Kopf diese Zeile liegt.
    pub fn funktion(&self, zeile: usize) -> Option<&Funktion> {
        self.funktionen.iter().rev().find(|f| self.stuecke[f.kopf].zeile <= zeile)
    }

    /// Parameter und mit `let` angelegte Namen.
    pub fn namen(&self, f: &Funktion) -> Vec<String> {
        let mut namen = f.parameter.clone();
        namen.extend(self.lokale(f));
        namen
    }

    pub fn lokale(&self, f: &Funktion) -> Vec<String> {
        (f.auf..f.zu)
            .filter(|&i| self.stuecke[i].ist("let"))
            .filter_map(|i| {
                let n = self.stuecke.get(i + 1)?;
                if n.ist("mut") { self.stuecke.get(i + 2) } else { Some(n) }
            })
            .map(|s| s.text.clone())
            .collect()
    }

    /// Beginn der Anweisung, zu der das Stück gehört: hinter `;`, `{` oder `}`.
    pub fn anfang(&self, stelle: usize) -> usize {
        self.stuecke[..stelle]
            .iter()
            .rposition(|s| s.ist(";") || s.ist("{") || s.ist("}"))
            .map_or(0, |i| i + 1)
    }

    /// Die `{` aller Blöcke um diese Stelle, außen zuerst.
    pub fn bloecke(&self, stelle: usize) -> Vec<usize> {
        let mut offen = Vec::new();
        for (i, s) in self.stuecke.iter().enumerate().take(stelle) {
            if s.ist("{") {
                offen.push(i);
            } else if s.ist("}") {
                offen.pop();
            }
        }
        offen
    }

    /// Der Code von Stück `von` bis vor `bis`, wie er dasteht; nur eine Zeile.
    pub fn code(&self, von: usize, bis: usize) -> String {
        let teil = self.stuecke.get(von..bis).unwrap_or(&[]);
        let (Some(a), Some(z)) = (teil.first(), teil.last()) else { return String::new() };
        let Some(zeile) = self.zeilen.get(a.zeile - 1) else { return String::new() };
        let ende =
            if z.zeile == a.zeile { z.spalte - 1 + z.text.chars().count() } else { zeile.len() };
        zeile.iter().take(ende).skip(a.spalte - 1).collect()
    }
}

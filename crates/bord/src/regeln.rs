//! Typische Einsteigerfehler, an Fehlercode und Quelltext erkannt, wo die
//! Meldung von `rustc` in die Irre führt oder nichts erklärt.

use crate::{
    System, Thema,
    quelltext::{Art, Funktion, Quelltext, Stueck},
};

/// Was `rustc` gemeldet hat.
pub(crate) struct Fund<'a> {
    pub code: &'a str,
    pub label: &'a str,
    pub message: &'a str,
    /// Der markierte Text.
    pub name: &'a str,
    /// Stück an der markierten Stelle.
    pub stelle: usize,
}

pub(crate) struct Regel {
    pub titel: String,
    pub erklaerung: String,
    pub thema: Thema,
    /// Falls eine andere Zeile gemeint ist als die von `rustc`.
    pub zeile: Option<u32>,
}

fn regel(titel: impl Into<String>, thema: Thema, erklaerung: impl Into<String>) -> Regel {
    Regel { titel: titel.into(), erklaerung: erklaerung.into(), thema, zeile: None }
}

const WORTE_OHNE_WERT: [&str; 6] = ["if", "else", "let", "mut", "return", "while"];

/// Kann am Ende eines Werts stehen.
fn wert_ende(s: &Stueck) -> bool {
    match s.art {
        Art::Zahl | Art::Text => true,
        Art::Wort => !WORTE_OHNE_WERT.contains(&s.text.as_str()),
        Art::Zeichen => s.text == ")",
    }
}

/// Kann einen neuen Wert beginnen.
fn wert_anfang(s: &Stueck) -> bool {
    s.art != Art::Zeichen
}

struct Lage<'a> {
    q: &'a Quelltext,
    fund: &'a Fund<'a>,
    funktion: &'a Funktion,
    /// Zeile der Meldung.
    zeile: usize,
}

impl<'a> Lage<'a> {
    fn s(&self, i: usize) -> Option<&'a Stueck> {
        self.q.stuecke.get(i)
    }

    fn ist(&self, i: usize, text: &str) -> bool {
        self.s(i).is_some_and(|s| s.ist(text))
    }

    fn davor(&self, i: usize) -> Option<&'a Stueck> {
        self.s(i.checked_sub(1)?)
    }

    fn hier(&self) -> std::ops::Range<usize> {
        self.q.in_zeile(self.zeile)
    }

    fn rumpf(&self) -> std::ops::Range<usize> {
        self.funktion.auf + 1..self.funktion.zu
    }

    /// `rustc` hat den Code nicht einmal lesen können.
    fn unlesbar(&self) -> bool {
        self.fund.code.is_empty()
    }

    fn code_ist(&self, codes: &[&str]) -> bool {
        codes.contains(&self.fund.code)
    }
}

/// Die erste passende Regel.
pub(crate) fn regel_fuer(q: &Quelltext, fund: &Fund, system: System) -> Option<Regel> {
    let zeile = q.stuecke.get(fund.stelle).or(q.stuecke.last())?.zeile;
    let funktion = q.funktion(zeile)?;
    let l = &Lage { q, fund, funktion, zeile };
    let regeln: [fn(&Lage) -> Option<Regel>; 14] = [
        dezimalkomma,
        fremde_zeichen,
        fragezeichen,
        doppelpunkt,
        fremde_woerter,
        vertauscht,
        einzeln,
        kette,
        klammern_fehlen,
        aufruf,
        gleich,
        schleife,
        if_mit_wert,
        rechnen_mit_bool,
    ];
    regeln.iter().find_map(|r| r(l)).or_else(|| leer(l, system)).or_else(|| letzte_zeile(l))
}

/// `2,0` statt `2.0`, aber nicht die Kommas eines Aufrufs.
fn dezimalkomma(l: &Lage) -> Option<Regel> {
    if !l.unlesbar() {
        return None;
    }
    let mut klammern = Vec::new();
    for i in l.hier() {
        let s = l.s(i)?;
        if s.ist("(") || s.ist("[") {
            let aufruf = l.davor(i).is_some_and(|d| {
                d.ist("!") || d.art == Art::Wort && !["if", "return"].contains(&d.text.as_str())
            });
            klammern.push(aufruf || s.ist("["));
        } else if s.ist(")") || s.ist("]") {
            klammern.pop();
        }
        let (Some(a), Some(b)) = (l.davor(i), l.s(i + 1)) else { continue };
        if s.ist(",")
            && a.art == Art::Zahl
            && b.art == Art::Zahl
            && a.klebt_an(s)
            && s.klebt_an(b)
            && klammern.last() != Some(&true)
        {
            let (a, b) = (&a.text, &b.text);
            return Some(regel(
                "Komma statt Punkt",
                Thema::Kommazahl,
                format!("Rust schreibt Kommazahlen mit Punkt: {a}.{b} statt {a},{b}."),
            ));
        }
    }
    None
}

fn teilen() -> Regel {
    regel(
        "Zum Teilen nimmt man /",
        Thema::Rechnen,
        "In Rust teilt man mit dem Schrägstrich /. Ein Doppelpunkt oder das Zeichen aus der Schule \
         geht nicht.",
    )
}

fn fremde_zeichen(l: &Lage) -> Option<Regel> {
    if !l.unlesbar() {
        return None;
    }
    l.hier().find_map(|i| match l.s(i)?.text.as_str() {
        "÷" => Some(teilen()),
        "×" => Some(regel(
            "Zum Malnehmen nimmt man *",
            Thema::Rechnen,
            "In Rust nimmt man mit dem Stern * mal.",
        )),
        _ => None,
    })
}

/// `frage ? a : b` aus anderen Sprachen.
fn fragezeichen(l: &Lage) -> Option<Regel> {
    let beides = l.hier().any(|i| l.ist(i, "?")) && l.hier().any(|i| l.ist(i, ":"));
    (l.unlesbar() && beides).then(|| {
        regel(
            "Dafür nimmt man if und else",
            Thema::IfElse,
            "Die Schreibweise mit ? und : gibt es in Rust nicht. Schreibe: if frage { 1.0 } else \
             { 0.0 }",
        )
    })
}

/// `a : b` im Rumpf. `rustc` markiert dabei den ganzen Block.
fn doppelpunkt(l: &Lage) -> Option<Regel> {
    if !l.unlesbar() {
        return None;
    }
    let i = l.rumpf().find(|&i| {
        let wert = |s: &Stueck| wert_ende(s) || s.ist("(");
        let grosser_block = l.q.bloecke(i).last().is_some_and(|&auf| {
            l.davor(auf).is_some_and(|d| d.text.starts_with(char::is_uppercase))
        });
        l.ist(i, ":")
            && l.davor(i).is_some_and(wert_ende)
            && l.s(i + 1).is_some_and(wert)
            && !(l.q.anfang(i)..i).any(|k| l.ist(k, "let"))
            && !grosser_block
    })?;
    // Hinter if oder else soll der Doppelpunkt einen Block beginnen.
    let block = (l.q.anfang(i)..i).any(|k| l.ist(k, "if") || l.ist(k, "else"));
    let r = if block { um_die_werte() } else { teilen() };
    Some(Regel { zeile: Some(l.s(i)?.zeile as u32), ..r })
}

/// Wörter aus anderen Sprachen oder aus dem Deutschen.
fn fremde_woerter(l: &Lage) -> Option<Regel> {
    if !l.unlesbar() {
        return None;
    }
    l.hier().find_map(|i| {
        let s = l.s(i)?;
        let nach_wert = l.davor(i).is_some_and(wert_ende);
        let vor_wert = l.s(i + 1).is_some_and(|n| wert_anfang(n) || n.ist("("));
        let wort = s.text.as_str();
        let zeichen = match wort {
            "elif" => {
                return Some(regel(
                    "„elif“ heißt in Rust else if",
                    Thema::ElseIf,
                    "Für eine weitere Frage schreibt man in Rust zwei Wörter: else if.",
                ));
            }
            "then" if nach_wert => {
                return Some(regel(
                    "In Rust gibt es kein then",
                    Thema::IfElse,
                    "Nach der Frage kommt gleich der Block in { }, auch nach else: if frage { } \
                     else { }",
                ));
            }
            "and" | "und" if nach_wert && vor_wert => "&&",
            "or" | "oder" if nach_wert && vor_wert => "||",
            "not" | "nicht" if !nach_wert && vor_wert => "!",
            _ => return None,
        };
        Some(regel(
            format!("„{wort}“ heißt in Rust {zeichen}"),
            Thema::UndOder,
            format!("Rust benutzt dafür Zeichen. Schreibe {zeichen} statt {wort}."),
        ))
    })
}

fn vertauscht(l: &Lage) -> Option<Regel> {
    if !l.unlesbar() {
        return None;
    }
    let richtig = l.hier().find_map(|i| {
        let s = l.s(i)?;
        if s.ist("=") && l.s(i + 1).is_some_and(|n| n.ist("<") && s.klebt_an(n)) {
            Some("<=")
        } else if s.ist("=>") && !l.rumpf().any(|k| l.ist(k, "match")) {
            Some(">=")
        } else {
            None
        }
    })?;
    Some(regel(
        "Die Zeichen sind vertauscht",
        Thema::Vergleich,
        format!("Erst kommt das Spitzzeichen, dann das =. Schreibe {richtig}"),
    ))
}

/// `&` statt `&&`, `|` statt `||`.
fn einzeln(l: &Lage) -> Option<Regel> {
    if !l.code_ist(&["", "E0277", "E0369"]) {
        return None;
    }
    let zeichen = l.hier().find_map(|i| {
        let zwischen_werten = l.davor(i).is_some_and(wert_ende)
            && l.s(i + 1).is_some_and(|n| wert_anfang(n) || n.ist("!") || n.ist("("));
        match l.s(i)?.text.as_str() {
            "&" if zwischen_werten => Some("&&"),
            "|" if zwischen_werten => Some("||"),
            _ => None,
        }
    })?;
    let wort = if zeichen == "&&" { "und" } else { "oder" };
    Some(regel(
        format!("Hier braucht es {zeichen}"),
        Thema::UndOder,
        format!(
            "Zwei Fragen verbindet man mit doppeltem Zeichen: {zeichen} heißt {wort}. Ein \
             einzelnes bedeutet etwas anderes."
        ),
    ))
}

/// `a < b < c`
fn kette(l: &Lage) -> Option<Regel> {
    if !l.unlesbar() {
        return None;
    }
    let mut erster: Option<usize> = None;
    for i in l.hier() {
        match l.s(i)?.text.as_str() {
            "&&" | "||" | "{" | "}" | "(" | ")" | ";" | "," | "=" => erster = None,
            "<" | ">" | "<=" | ">=" | "==" | "!=" => {
                let Some(a) = erster else {
                    erster = Some(i);
                    continue;
                };
                let links = (l.q.anfang(a)..a)
                    .rev()
                    .take_while(|&k| !["if", "&&", "||", "(", "="].iter().any(|t| l.ist(k, t)))
                    .last()
                    .unwrap_or(a);
                let rechts = (i + 1..l.hier().end)
                    .find(|&k| ["{", "&&", "||", ")", ";"].iter().any(|t| l.ist(k, t)))
                    .unwrap_or(l.hier().end);
                let (x, op1) = (l.q.code(links, a), &l.s(a)?.text);
                let (m, op2) = (l.q.code(a + 1, i), &l.s(i)?.text);
                let y = l.q.code(i + 1, rechts);
                return Some(regel(
                    "Nur ein Vergleich auf einmal",
                    Thema::UndOder,
                    format!(
                        "Rust kann nicht drei Werte auf einmal vergleichen. Stelle zwei Fragen \
                         und verbinde sie mit &&: {x} {op1} {m} && {m} {op2} {y}"
                    ),
                ));
            }
            _ => {}
        }
    }
    None
}

/// `if a < b true else false`
fn klammern_fehlen(l: &Lage) -> Option<Regel> {
    if !l.unlesbar() {
        return None;
    }
    let ende = l.hier().end;
    let fehlt = l.rumpf().take_while(|&i| i < ende).any(|i| {
        if l.ist(i, "else") {
            return l.s(i + 1).is_some_and(|n| !n.ist("{") && !n.ist("if"));
        }
        l.ist(i, "if")
            && (i + 2..ende).take_while(|&k| !l.ist(k, "{")).any(|k| {
                let (Some(a), Some(b)) = (l.davor(k), l.s(k)) else { return false };
                b.zeile == l.zeile && wert_ende(a) && wert_anfang(b) && !a.ist("as") && !b.ist("as")
            })
    });
    fehlt.then(um_die_werte)
}

fn um_die_werte() -> Regel {
    regel(
        "Um die Werte gehören { }",
        Thema::IfElse,
        "Nach if und nach else steht immer ein Block in { }, auch bei nur einem Wert: if frage \
         { 1.0 } else { 0.0 }",
    )
}

/// `println(..)`, `melde(..)`, `min(a, b)`.
fn aufruf(l: &Lage) -> Option<Regel> {
    let name = l.fund.name;
    if !l.code_ist(&["E0423", "E0425"]) || !l.ist(l.fund.stelle + 1, "(") {
        return None;
    }
    match name {
        "melde" | "println" | "print" | "eprintln" => Some(regel(
            "Nachrichten schreibt man mit melde!",
            Thema::Melde,
            "Eine Nachricht ins Spiel schreibst du mit melde!, mit Ausrufezeichen. Zum Beispiel: \
             melde!(\"Hallo\");",
        )),
        "min" | "max" | "abs" | "clamp" => Some(regel(
            format!("{name} steht hinter der Zahl"),
            Thema::Rechnen,
            "In Rust hängt man so etwas mit Punkt an die Zahl: preis.min(9.0) ist die kleinere \
             der beiden, preis.max(1.0) die größere.",
        )),
        _ => None,
    }
}

/// Ein einzelnes `=`, das nicht zu `let` gehört.
fn gleich(l: &Lage) -> Option<Regel> {
    if !l.code_ist(&["", "E0067", "E0070", "E0308", "E0384", "E0423", "E0425"]) {
        return None;
    }
    let i = l.hier().find(|&i| l.ist(i, "="))?;
    let von = l.q.anfang(i);
    let ende = l.hier().end;
    if let Some(wenn) = (von..i).find(|&k| l.ist(k, "if") || l.ist(k, "while")) {
        let bis = (i + 1..ende)
            .find(|&k| l.ist(k, "{") || l.ist(k, "&&") || l.ist(k, "||"))
            .unwrap_or(ende);
        let besser = format!("{} == {}", l.q.code(wenn + 1, i), l.q.code(i + 1, bis));
        return Some(regel(
            "Zum Vergleichen braucht es ==",
            Thema::Vergleich,
            format!(
                "Ein einzelnes = legt einen Wert ab, == fragt, ob zwei Werte gleich sind. \
                 Schreibe: {besser}"
            ),
        ));
    }
    if i != von + 1 || l.davor(von).is_some_and(|s| s.ist("let")) {
        return None;
    }
    let links = l.s(von)?;
    let name = &links.text;
    let bis = (i + 1..ende).find(|&k| l.ist(k, ";") || l.ist(k, "}")).unwrap_or(ende);
    let wert = l.q.code(i + 1, bis);
    if l.funktion.parameter.contains(name) {
        return (l.fund.code == "E0384").then(|| {
            regel(
                format!("{name} lässt sich nicht ändern"),
                Thema::Mut,
                format!(
                    "Was in der Klammer der Funktion steht, bleibt fest. Lege dir einen eigenen \
                     Wert an, den du ändern darfst: let mut x = {name};"
                ),
            )
        });
    }
    if l.q.lokale(l.funktion).contains(name) {
        return None;
    }
    let zuletzt = (bis..l.funktion.zu).all(|k| l.ist(k, ";"));
    let fester_wert = links.art != Art::Wort || name == "true" || name == "false";
    if zuletzt || fester_wert || *name == l.funktion.name {
        Some(regel(
            "Die Antwort braucht kein =",
            Thema::Antwort,
            format!(
                "Ein = legt einen Wert ab, es antwortet nicht. Schreibe nur den Wert in die letzte \
                 Zeile: {wert}"
            ),
        ))
    } else if l.fund.code == "E0425" {
        Some(regel(
            "Beim neuen Namen fehlt let",
            Thema::Variable,
            format!("Einen neuen Namen legst du mit let an: let {name} = {wert};"),
        ))
    } else {
        None
    }
}

fn schleife(l: &Lage) -> Option<Regel> {
    if !l.code_ist(&["E0308", "E0317"]) {
        return None;
    }
    let ist_schleife = |i: usize| ["while", "for", "loop"].iter().any(|w| l.ist(i, w));
    let innen = l.q.bloecke(l.fund.stelle).into_iter().any(|a| ist_schleife(l.q.anfang(a)));
    (innen || l.hier().any(ist_schleife)).then(|| {
        regel(
            "Eine Schleife passt hier nicht",
            Thema::IfElse,
            "Das Schiff fragt dein Programm von selbst immer wieder. Du brauchst nur eine Antwort \
             für jetzt: Nimm if und else statt einer Schleife.",
        )
    })
}

/// Ein Wert in einem `if`, hinter dem noch etwas kommt.
fn if_mit_wert(l: &Lage) -> Option<Regel> {
    if l.fund.code != "E0308" || !l.fund.label.starts_with("expected `()`") {
        return None;
    }
    let auf = *l.q.bloecke(l.fund.stelle).last()?;
    let kopf = l.q.anfang(auf);
    if !l.ist(kopf, "if") && !l.ist(kopf, "else") {
        return None;
    }
    // Hinter die ganze Kette aus if und else.
    let mut nach = l.q.ende(auf) + 1;
    while l.ist(nach, "else") {
        let block = (nach..l.funktion.zu).find(|&k| l.ist(k, "{"))?;
        nach = l.q.ende(block) + 1;
    }
    Some(if l.ist(nach, "if") {
        regel(
            "Die if gehören zusammen",
            Thema::ElseIf,
            "Jedes if steht hier für sich, darum gehen die Werte verloren. Verbinde sie zu einer \
             Kette: Schreibe else if vor das zweite und am Ende else mit dem Wert für den Rest.",
        )
    } else {
        regel(
            "Der Wert im if geht verloren",
            Thema::IfElse,
            "Nach diesem if kommt noch etwas, darum zählt sein Wert nicht als Antwort. Schreibe \
             den Rest in einen else Block oder setze return vor den Wert.",
        )
    })
}

fn rechnen_mit_bool(l: &Lage) -> Option<Regel> {
    let bool_wert = l.fund.message.contains("`bool`") || l.fund.label.contains("`bool`");
    let gerechnet = l.hier().any(|i| ["+", "-", "*", "/"].iter().any(|o| l.ist(i, o)));
    (l.code_ist(&["E0277", "E0369", "E0600"]) && bool_wert && gerechnet).then(|| {
        regel(
            "Mit true und false rechnet man nicht",
            Thema::IfElse,
            "true und false sind keine Zahlen. Frage mit if, was gilt, und gib dann eine Zahl \
             zurück: if es_regnet { 1.0 } else { 0.0 }",
        )
    })
}

fn leer(l: &Lage, system: System) -> Option<Regel> {
    if l.fund.code != "E0308" || !l.rumpf().is_empty() {
        return None;
    }
    let ja_nein = system
        .kapitel()
        .funktionen
        .iter()
        .any(|f| f.name == l.funktion.name && f.antwort == crate::systeme::Art::Wahr);
    let wert = if ja_nein { "false" } else { "0.0" };
    Some(regel(
        "Die Funktion ist leer",
        Thema::Antwort,
        format!("Zwischen {{ und }} fehlt die Antwort. Schreibe zum Beispiel {wert} hinein."),
    ))
}

/// Die Funktion endet mit `let …;` und antwortet deshalb nicht.
fn letzte_zeile(l: &Lage) -> Option<Regel> {
    let kopf = l.s(l.funktion.kopf)?.zeile;
    if l.fund.code != "E0308" || !l.fund.label.ends_with("found `()`") || l.zeile != kopf {
        return None;
    }
    let ende = l.funktion.zu.checked_sub(1)?;
    if !l.ist(ende, ";") || !l.ist(l.q.anfang(ende), "let") {
        return None;
    }
    let name = l.q.lokale(l.funktion).pop()?;
    Some(regel(
        "Die letzte Zeile fehlt",
        Thema::Antwort,
        format!(
            "Mit let merkst du dir den Wert nur. Schreibe darunter noch den Namen ohne Semikolon, \
             dann ist er die Antwort: {name}"
        ),
    ))
}

/// Ein fehlendes „;“, wo in Wahrheit zwei Antworten untereinander stehen.
pub(crate) fn zwei_antworten(q: &Quelltext, zeile: usize) -> Option<Regel> {
    let hier = q.in_zeile(zeile);
    let letztes = hier.end.checked_sub(1).filter(|i| hier.contains(i))?;
    let von = q.anfang(letztes);
    let naechstes = q.stuecke.get(hier.end)?;
    let anweisung = q.stuecke.get(von..hier.end)?;
    let macro_aufruf = anweisung.windows(2).any(|p| p[1].ist("!") && p[0].art == Art::Wort);
    let mehr = anweisung.iter().any(|s| ["let", "return", "="].iter().any(|t| s.ist(t)));
    (wert_anfang(naechstes) && !macro_aufruf && !mehr).then(|| {
        regel(
            "Zwei Antworten untereinander",
            Thema::Antwort,
            "Eine Funktion antwortet nur mit der letzten Zeile, hier stehen aber zwei Werte \
             untereinander. Lösche eine der beiden Zeilen.",
        )
    })
}

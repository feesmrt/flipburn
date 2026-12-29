//! Das Gespräch mit dem Bordcomputer: Fragen beantworten aus dem festen
//! Lexikon. Er sagt, welche Bausteine man braucht, nie die Lösung.
//!
//! Für die Zeichenschicht: [`Gespraech`] hält Verlauf und Eingabezeile,
//! [`Gespraech::zeilen`] liefert den Verlauf fertig umbrochen.

use crate::{
    Aufgabe, Fehler, Sitzung, System, Thema,
    editor::saeubern,
    kniffe::kniff,
    tafel::{code_umbruch, umbruch},
};
use std::collections::VecDeque;

/// Höchstens so viele Zeichen nimmt die Eingabezeile.
pub const EINGABE: usize = 200;
/// Höchstens so viele Beiträge je System.
pub const VERLAUF: usize = 50;
/// So viele Bausteine werden höchstens vorgeschlagen.
const VORSCHLAEGE: usize = 5;

#[derive(Clone, Copy, Debug)]
pub struct Kontext<'a> {
    pub system: System,
    /// Die offene Aufgabe, ab 0; `None`: alles geschafft.
    pub aufgabe: Option<usize>,
    pub fehler: Option<&'a Fehler>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Absatz {
    Text(String),
    /// Auch mehrzeilig.
    Code(String),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Antwort {
    pub absaetze: Vec<Absatz>,
    /// Anklickbare Vorschläge.
    pub themen: Vec<Thema>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rolle {
    Spieler,
    Bordcomputer,
    Code,
}

/// Eine Bildschirmzeile des Verlaufs; leer zwischen zwei Beiträgen.
#[derive(Clone, Debug, PartialEq)]
pub struct Gespraechszeile {
    pub text: String,
    pub rolle: Rolle,
}

fn satz(text: impl Into<String>) -> Absatz {
    Absatz::Text(text.into())
}

impl Kontext<'_> {
    fn offen(&self) -> Option<&'static Aufgabe> {
        self.system.kapitel().aufgaben.get(self.aufgabe?)
    }

    /// Die Bausteine der Aufgabe, sonst die des Kapitels.
    fn themen(&self) -> Vec<Thema> {
        if let Some(aufgabe) = self.offen() {
            return aufgabe.braucht.to_vec();
        }
        let alle = self.system.kapitel().aufgaben.iter().flat_map(|a| a.braucht);
        let mut themen = Vec::new();
        for &t in alle {
            if !themen.contains(&t) {
                themen.push(t);
            }
        }
        themen.truncate(VORSCHLAEGE);
        themen
    }
}

/// Fragen rund ums Bedienen und zu Wörtern, die kein Baustein sind.
const FESTE: [(&[&str], &str); 5] = [
    (
        &[
            "wie speichere ich",
            "wie speichern",
            "programm speichern",
            "code speichern",
            "wie starte ich",
        ],
        "Mit Cmd+S (Windows und Linux: Strg+S) oder dem Knopf „Speichern und starten“. Dein \
         Programm läuft dann sofort.",
    ),
    (
        &["wo muss ich", "wo schreibe ich", "wohin", "hinschreiben"],
        "In das Feld mit dem Code, zwischen { und } der Funktion, um die es in der Aufgabe geht. \
         Den Wert, der dort schon steht, ersetzt du.",
    ),
    (
        &["&", "referenz"],
        "s und t bündeln die Messwerte, die das Schiff dir gibt. Mit einem Punkt holst du einen \
         heraus. Das & davor heißt: Du darfst sie ansehen. Lass es einfach stehen.",
    ),
    (
        &["schleife", "schleifen", "while", "loop", "wiederholen"],
        "Eine Schleife wiederholt etwas. Hier brauchst du keine: Das Schiff fragt dein Programm \
         von selbst immer wieder.",
    ),
    (
        &["was ist rust", "was ist programmieren"],
        "Rust ist die Programmiersprache, in der du dem Schiff sagst, was es tun soll. Du \
         schreibst kleine Funktionen, das Schiff ruft sie auf.",
    ),
];

/// Die Antwort auf eine freie Frage.
pub fn antworte(frage: &str, kontext: &Kontext) -> Antwort {
    let frage: String = frage.chars().take(EINGABE).collect();
    let worte = worte(&frage);
    let kommt_vor = |wendungen: &[&str]| wendungen.iter().any(|w| treffer(&worte, w).is_some());
    if worte.is_empty() {
        return Antwort {
            absaetze: vec![satz(
                "Frag mich etwas, zum Beispiel: Was brauche ich? Oder: Was ist eine Variable?",
            )],
            themen: kontext.themen(),
        };
    }
    if kommt_vor(&[
        "lösung",
        "lösungen",
        "vorsagen",
        "verrate",
        "verraten",
        "sag mir den code",
        "gib mir den code",
        "was muss ich schreiben",
        "was soll ich schreiben",
        "schreib das für mich",
        "mach das für mich",
    ]) {
        return Antwort {
            absaetze: vec![satz(
                "Die Lösung verrate ich nicht. Drücke „Tipp“: Es gibt drei je Aufgabe, und der \
                 letzte zeigt fast alles. Die Bausteine erkläre ich dir gern.",
            )],
            themen: kontext.themen(),
        };
    }
    if kommt_vor(&["kürzer", "kürzen", "kniff", "kniffe", "trick", "tricks", "eleganter"]) {
        return letzter_kniff(kontext);
    }
    if kommt_vor(&["mache ich falsch", "falsch gemacht", "was ist falsch"]) {
        return zum_fehler(kontext);
    }

    // „was ist s“, aber nicht „was ist s.winkel“.
    let nur_s = worte.last().is_some_and(|w| w == "s" || w == "t");
    if let Some((_, text)) =
        FESTE.iter().find(|(wendungen, _)| kommt_vor(wendungen) || nur_s && wendungen[0] == "&")
    {
        return Antwort { absaetze: vec![satz(*text)], themen: kontext.themen() };
    }

    let mut funde: Vec<(usize, Thema)> = Thema::ALLE
        .into_iter()
        .filter_map(|t| {
            let punkte = t.eintrag().woerter.iter().filter_map(|w| treffer(&worte, w)).max()?;
            Some((punkte, t))
        })
        .collect();
    // Stabil: Bei Gleichstand gilt die Reihenfolge des Lexikons.
    funde.sort_by_key(|f| std::cmp::Reverse(f.0));
    if let Some(&(_, thema)) = funde.first() {
        let mut antwort = erklaerung(thema);
        let weitere = funde.iter().skip(1).map(|f| f.1).chain(kontext.themen());
        for t in weitere {
            if t != thema && !antwort.themen.contains(&t) && antwort.themen.len() < VORSCHLAEGE {
                antwort.themen.push(t);
            }
        }
        return antwort;
    }
    if kommt_vor(&[
        "fehler",
        "fehlermeldung",
        "warum geht",
        "geht nicht",
        "funktioniert nicht",
        "klappt nicht",
        "macht nichts",
        "rot",
    ]) {
        return zum_fehler(kontext);
    }
    if kommt_vor(&[
        "brauche",
        "brauch",
        "benötige",
        "hilfe",
        "hilf",
        "weiter",
        "anfangen",
        "anfange",
        "fange",
        "was muss ich",
        "was soll ich",
        "was tun",
        "wie geht",
        "wie löse ich",
        "verstehe",
        "weiß nicht",
        "kapiere",
        "helfen",
        "zu tun",
        "wie funktioniert",
    ]) {
        return bausteine(kontext);
    }
    let gruss = ["hallo", "hi", "hey", "moin", "danke"];
    if worte.len() <= 3 && worte.iter().any(|w| gruss.contains(&w.as_str())) {
        return Antwort {
            absaetze: vec![satz("Gern an Bord. Frag mich, was du für die Aufgabe brauchst.")],
            themen: kontext.themen(),
        };
    }
    let absaetze = vec![
        satz("Das weiß ich leider nicht. Ich kenne nur die Bausteine für deine Programme."),
        satz("Klick auf einen der grünen Knöpfe oder frag mit anderen Worten."),
    ];
    Antwort { absaetze, themen: kontext.themen() }
}

fn erklaerung(thema: Thema) -> Antwort {
    let e = thema.eintrag();
    Antwort {
        absaetze: vec![
            satz(e.titel),
            satz(e.text),
            satz("Ein Beispiel:"),
            Absatz::Code(e.beispiel.into()),
        ],
        themen: Vec::new(),
    }
}

fn bausteine(kontext: &Kontext) -> Antwort {
    let themen = kontext.themen();
    let absaetze = match kontext.offen() {
        // Der Ansatz zuerst: Die Bausteine stehen auch auf den Knöpfen.
        Some(a) => {
            let mut absaetze =
                vec![satz(a.ansatz), satz(format!("Für „{}“ brauchst du:", a.titel))];
            absaetze.extend(themen.iter().map(|t| satz(format!("- {}", t.eintrag().titel))));
            absaetze.push(satz("Klick auf einen Baustein, dann erkläre ich ihn."));
            absaetze
        }
        None => vec![satz(
            "In diesem Kapitel ist alles geschafft. Du kannst mich trotzdem nach jedem Baustein \
             fragen.",
        )],
    };
    Antwort { absaetze, themen }
}

fn zum_kniff(system: System, nummer: usize) -> Vec<Absatz> {
    let Some(k) = kniff(system, nummer) else { return Vec::new() };
    let aufgabe = system.kapitel().aufgaben[nummer].titel;
    vec![
        satz(format!("Kniff zu „{aufgabe}“: {}", k.titel)),
        satz(k.text),
        satz("So geht es auch:"),
        Absatz::Code(k.nachher.into()),
        satz("statt:"),
        Absatz::Code(k.vorher.into()),
    ]
}

/// Nach einem Kniff gefragt: der zur zuletzt geschafften Aufgabe.
fn letzter_kniff(kontext: &Kontext) -> Antwort {
    let geschafft = match kontext.aufgabe {
        None => kontext.system.kapitel().aufgaben.len(),
        Some(n) => n,
    };
    let absaetze = match geschafft.checked_sub(1) {
        Some(n) if kniff(kontext.system, n).is_some() => zum_kniff(kontext.system, n),
        _ => vec![satz(
            "Löse erst die Aufgabe, egal wie lang dein Code wird. Danach zeige ich dir, wie es \
             kürzer geht.",
        )],
    };
    Antwort { absaetze, themen: kontext.themen() }
}

fn zum_fehler(kontext: &Kontext) -> Antwort {
    let Some(f) = kontext.fehler else {
        return Antwort {
            absaetze: vec![satz(
                "Gerade sehe ich keinen Fehler. Läuft dein Programm, tut aber das Falsche, dann \
                 vergleiche auf der Tafel, was herauskommt und was herauskommen soll.",
            )],
            themen: kontext.themen(),
        };
    };
    let titel = match f.line {
        Some(zeile) => format!("Zeile {zeile}: {}", f.title),
        None => f.title.clone(),
    };
    let mut absaetze = vec![satz(titel)];
    if let Some(code) = &f.source {
        absaetze.push(Absatz::Code(code.clone()));
    }
    absaetze.push(satz(f.explanation.clone()));
    let themen = f.thema.map_or_else(|| kontext.themen(), |t| vec![t]);
    Antwort { absaetze, themen }
}

/// Klein, Umlaute ausgeschrieben, in Wörter und Zeichen zerlegt.
fn worte(text: &str) -> Vec<String> {
    let klein = text
        .to_lowercase()
        .replace('ä', "ae")
        .replace('ö', "oe")
        .replace('ü', "ue")
        .replace('ß', "ss");
    let t: Vec<char> = klein.chars().collect();
    let mut out = Vec::new();
    let mut wort = String::new();
    let mut i = 0;
    while i < t.len() {
        let c = t[i];
        if c.is_alphanumeric() || c == '_' {
            wort.push(c);
            i += 1;
            continue;
        }
        if !wort.is_empty() {
            out.push(std::mem::take(&mut wort));
        }
        let paar: String = t[i..(i + 2).min(t.len())].iter().collect();
        if ["==", "!=", "<=", ">=", "&&", "||", "//", "->"].contains(&paar.as_str()) {
            out.push(paar);
            i += 2;
            continue;
        }
        // „!“ und „-“ zählen nicht als Satzzeichen oder Bindestrich.
        let frei = i == 0 || t[i - 1].is_whitespace();
        if ";{}()<>=+*/&".contains(c) || "!-".contains(c) && frei {
            out.push(c.to_string());
        }
        i += 1;
    }
    if !wort.is_empty() {
        out.push(wort);
    }
    out
}

/// Alltagswörter, die nur knapp neben einem Suchwort liegen.
const ALLTAG: [&str; 7] = ["komme", "kommt", "keiner", "werte", "machen", "leite", "schreiben"];

/// Punkte, wenn die Wendung in der Frage steht: je genauer, desto mehr.
fn treffer(worte: &[String], wendung: &str) -> Option<usize> {
    let gesucht = self::worte(wendung);
    let laenge: usize = gesucht.iter().map(|w| w.chars().count()).sum();
    if gesucht.is_empty() || gesucht.len() > worte.len() {
        return None;
    }
    worte
        .windows(gesucht.len())
        .filter_map(|fenster| {
            let mut fehler = 0;
            for (ist, soll) in fenster.iter().zip(&gesucht) {
                let erlaubt = match soll.chars().count() {
                    8.. => 2,
                    5.. => 1,
                    _ => 0,
                };
                let n = abstand(ist, soll);
                if n > erlaubt || n > 0 && ALLTAG.contains(&ist.as_str()) {
                    return None;
                }
                fehler += n;
            }
            Some((laenge * 10 + gesucht.len()).saturating_sub(fehler * 5))
        })
        .max()
}

/// Tippfehler zwischen zwei Wörtern; vertauschte Nachbarn zählen einfach.
fn abstand(a: &str, b: &str) -> usize {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    if a.len().abs_diff(b.len()) > 2 {
        return usize::MAX;
    }
    let mut d = vec![vec![0; b.len() + 1]; a.len() + 1];
    for i in 0..=a.len() {
        for j in 0..=b.len() {
            d[i][j] = if i == 0 || j == 0 {
                i + j
            } else {
                let ersetzt = d[i - 1][j - 1] + usize::from(a[i - 1] != b[j - 1]);
                let mut n = ersetzt.min(d[i - 1][j] + 1).min(d[i][j - 1] + 1);
                if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                    n = n.min(d[i - 2][j - 2] + 1);
                }
                n
            };
        }
    }
    d[a.len()][b.len()]
}

#[derive(Clone, Debug)]
struct Beitrag {
    vom_spieler: bool,
    absaetze: Vec<Absatz>,
}

#[derive(Clone, Debug, Default)]
struct Verlauf {
    beitraege: VecDeque<Beitrag>,
    vorschlaege: Vec<Thema>,
    /// Der zuletzt gezeigte Kniff.
    kniff: Option<usize>,
}

impl Verlauf {
    fn dazu(&mut self, beitrag: Beitrag) {
        self.beitraege.push_back(beitrag);
        while self.beitraege.len() > VERLAUF {
            self.beitraege.pop_front();
        }
    }
}

/// Ein Verlauf je System und eine Eingabezeile.
#[derive(Clone, Debug, Default)]
pub struct Gespraech {
    verlaeufe: [Verlauf; System::ANZAHL],
    eingabe: Vec<char>,
    cursor: usize,
}

impl Gespraech {
    pub fn eingabe(&self) -> String {
        self.eingabe.iter().collect()
    }

    /// In Zeichen, nicht Bytes.
    pub fn cursor(&self) -> usize {
        self.cursor
    }

    /// Tippen und Einfügen; Zeilenenden werden Leerzeichen.
    pub fn tippe(&mut self, text: &str) {
        let platz = EINGABE - self.eingabe.len();
        let neu: Vec<char> = saeubern(text)
            .into_iter()
            .take(platz)
            .map(|c| if c == '\n' { ' ' } else { c })
            .collect();
        let dazu = neu.len();
        self.eingabe.splice(self.cursor..self.cursor, neu);
        self.cursor += dazu;
    }

    pub fn loesche_zurueck(&mut self) {
        if self.cursor > 0 {
            self.cursor -= 1;
            self.eingabe.remove(self.cursor);
        }
    }

    pub fn entferne(&mut self) {
        if self.cursor < self.eingabe.len() {
            self.eingabe.remove(self.cursor);
        }
    }

    pub fn links(&mut self) {
        self.cursor = self.cursor.saturating_sub(1);
    }

    pub fn rechts(&mut self) {
        self.cursor = (self.cursor + 1).min(self.eingabe.len());
    }

    pub fn anfang(&mut self) {
        self.cursor = 0;
    }

    pub fn ende(&mut self) {
        self.cursor = self.eingabe.len();
    }

    pub fn leeren(&mut self) {
        self.eingabe.clear();
        self.cursor = 0;
    }

    /// Fragt, was in der Eingabezeile steht, und leert sie. Nur Leerzeichen:
    /// nichts passiert.
    pub fn absenden(&mut self, kontext: &Kontext) {
        let frage = self.eingabe();
        if !frage.trim().is_empty() {
            self.leeren();
            self.frage(&frage, kontext);
        }
    }

    pub fn frage(&mut self, frage: &str, kontext: &Kontext) {
        let frage: String = saeubern(frage.trim())
            .into_iter()
            .take(EINGABE)
            .map(|c| if c == '\n' { ' ' } else { c })
            .collect();
        let antwort = antworte(&frage, kontext);
        self.merke(kontext.system, frage, antwort);
    }

    /// Ein angeklickter Baustein.
    pub fn erklaere(&mut self, thema: Thema, kontext: &Kontext) {
        let mut antwort = erklaerung(thema);
        antwort.themen = kontext.themen().into_iter().filter(|&t| t != thema).collect();
        self.merke(kontext.system, format!("Erklär mir: {}", thema.eintrag().titel), antwort);
    }

    pub fn was_brauche_ich(&mut self, kontext: &Kontext) {
        self.merke(kontext.system, "Was brauche ich?".into(), bausteine(kontext));
    }

    pub fn erklaere_fehler(&mut self, kontext: &Kontext) {
        self.merke(kontext.system, "Erklär den Fehler".into(), zum_fehler(kontext));
    }

    /// Deckt wie die Tafel den nächsten Tipp auf und zeigt ihn hier.
    pub fn tipp(&mut self, sitzung: &mut Sitzung, system: System) {
        sitzung.tipp(system);
        let aufgedeckt = sitzung.aufgedeckt(system).and_then(|(n, gezeigt)| {
            let aufgabe = &system.kapitel().aufgaben[n];
            Some((gezeigt, *aufgabe.tipps.get(gezeigt.checked_sub(1)?)?))
        });
        let absaetze = match aufgedeckt {
            // Der letzte Tipp ist (fast) Code und steht auch so da.
            Some((3, text)) => match text.split_once("durch: ") {
                Some((davor, code)) => {
                    vec![satz(format!("Tipp 3: {davor}durch:")), Absatz::Code(code.into())]
                }
                None => vec![satz("Tipp 3:"), Absatz::Code(text.into())],
            },
            Some((nummer, text)) => vec![satz(format!("Tipp {nummer}: {text}"))],
            None => vec![satz("Hier ist schon alles geschafft, du brauchst keinen Tipp.")],
        };
        let themen = self.verlaeufe[system.nummer()].vorschlaege.clone();
        self.merke(system, "Tipp".into(), Antwort { absaetze, themen });
    }

    /// Gerade geschafft: Der Kniff dazu erscheint ungefragt.
    pub fn geschafft(&mut self, system: System, nummer: usize) {
        let mut absaetze = zum_kniff(system, nummer);
        if absaetze.is_empty() {
            return;
        }
        absaetze.insert(0, satz("Geschafft!"));
        let verlauf = &mut self.verlaeufe[system.nummer()];
        verlauf.kniff = Some(nummer);
        verlauf.vorschlaege.clear();
        verlauf.dazu(Beitrag { vom_spieler: false, absaetze });
    }

    /// Kniffe zu Geschafftem: der neueste zuerst, bei jedem Aufruf ein älterer.
    pub fn kniff(&mut self, sitzung: &Sitzung, kontext: &Kontext) {
        let system = kontext.system;
        let fertig = |n: &usize| sitzung.geschafft_in(system, *n);
        let anzahl = system.kapitel().aufgaben.len();
        let zuletzt = self.verlaeufe[system.nummer()].kniff.unwrap_or(0);
        let naechster = (0..zuletzt).rev().find(fertig).or_else(|| (0..anzahl).rev().find(fertig));
        let antwort = match naechster {
            Some(n) => Antwort { absaetze: zum_kniff(system, n), themen: Vec::new() },
            None => letzter_kniff(&Kontext { aufgabe: Some(0), ..*kontext }),
        };
        self.verlaeufe[system.nummer()].kniff = naechster;
        self.merke(system, "Geht es kürzer?".into(), antwort);
    }

    fn merke(&mut self, system: System, frage: String, antwort: Antwort) {
        let verlauf = &mut self.verlaeufe[system.nummer()];
        verlauf.dazu(Beitrag { vom_spieler: true, absaetze: vec![satz(frage)] });
        verlauf.dazu(Beitrag { vom_spieler: false, absaetze: antwort.absaetze });
        verlauf.vorschlaege = antwort.themen;
    }

    /// Die Vorschläge der letzten Antwort.
    pub fn vorschlaege(&self, system: System) -> &[Thema] {
        &self.verlaeufe[system.nummer()].vorschlaege
    }

    /// Der Verlauf, umbrochen für `spalten` Zeichen (mindestens 10).
    pub fn zeilen(&self, system: System, spalten: usize) -> Vec<Gespraechszeile> {
        let spalten = spalten.max(10);
        let mut out = Vec::new();
        for beitrag in &self.verlaeufe[system.nummer()].beitraege {
            let rolle = if beitrag.vom_spieler { Rolle::Spieler } else { Rolle::Bordcomputer };
            if !out.is_empty() {
                out.push(Gespraechszeile { text: String::new(), rolle });
            }
            for absatz in &beitrag.absaetze {
                match absatz {
                    Absatz::Text(text) => out.extend(
                        umbruch(text, spalten)
                            .into_iter()
                            .map(|text| Gespraechszeile { text, rolle }),
                    ),
                    Absatz::Code(code) => out.extend(
                        code.lines()
                            .flat_map(|l| code_umbruch(l, spalten))
                            .map(|text| Gespraechszeile { text, rolle: Rolle::Code }),
                    ),
                }
            }
        }
        out
    }
}

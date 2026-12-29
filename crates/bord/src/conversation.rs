//! Das Gespräch mit dem Bordcomputer: Fragen beantworten aus dem festen
//! Lexikon. Er sagt, welche Bausteine man braucht, nie die Lösung.
//!
//! Für die Zeichenschicht: [`Conversation`] hält Verlauf und Eingabezeile,
//! [`Conversation::lines_of`] liefert den Verlauf fertig umbrochen.

use crate::{
    Problem, Session, System, Task, Topic,
    board::{wrap_code, wrap_words},
    editor::sanitize,
    tricks::trick,
};
use std::collections::VecDeque;

/// Höchstens so viele Zeichen nimmt die Eingabezeile.
pub const INPUT: usize = 200;
/// Höchstens so viele Beiträge je System.
pub const HISTORY: usize = 50;
/// So viele Bausteine werden höchstens vorgeschlagen.
const SUGGESTIONS: usize = 5;

#[derive(Clone, Copy, Debug)]
pub struct Context<'a> {
    pub system: System,
    /// Die offene Aufgabe, ab 0; `None`: alles geschafft.
    pub task: Option<usize>,
    pub problem: Option<&'a Problem>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Paragraph {
    Text(String),
    /// Auch mehrzeilig.
    Code(String),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Answer {
    pub paragraphs: Vec<Paragraph>,
    /// Anklickbare Vorschläge.
    pub topics: Vec<Topic>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    Player,
    BoardComputer,
    Code,
}

/// Eine Bildschirmzeile des Verlaufs; leer zwischen zwei Beiträgen.
#[derive(Clone, Debug, PartialEq)]
pub struct ChatLine {
    pub text: String,
    pub role: Role,
}

fn text_paragraph(text: impl Into<String>) -> Paragraph {
    Paragraph::Text(text.into())
}

impl Context<'_> {
    fn open_task(&self) -> Option<&'static Task> {
        self.system.chapter().tasks.get(self.task?)
    }

    /// Die Bausteine der Aufgabe, sonst die des Kapitels.
    fn topics(&self) -> Vec<Topic> {
        if let Some(task) = self.open_task() {
            return task.needs.to_vec();
        }
        let all = self.system.chapter().tasks.iter().flat_map(|a| a.needs);
        let mut topics = Vec::new();
        for &t in all {
            if !topics.contains(&t) {
                topics.push(t);
            }
        }
        topics.truncate(SUGGESTIONS);
        topics
    }
}

/// Fragen rund ums Bedienen und zu Wörtern, die kein Baustein sind.
const CANNED: [(&[&str], &str); 5] = [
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
        "s und e bündeln die Messwerte, die das Schiff dir gibt. Mit einem Punkt holst du einen \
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
pub fn answer(question: &str, context: &Context) -> Answer {
    let question: String = question.chars().take(INPUT).collect();
    let words = words(&question);
    let mentions = |phrases: &[&str]| phrases.iter().any(|w| match_score(&words, w).is_some());
    if words.is_empty() {
        return Answer {
            paragraphs: vec![text_paragraph(
                "Frag mich etwas, zum Beispiel: Was brauche ich? Oder: Was ist eine Variable?",
            )],
            topics: context.topics(),
        };
    }
    if mentions(&[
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
        return Answer {
            paragraphs: vec![text_paragraph(
                "Die Lösung verrate ich nicht. Drücke „Tipp“: Es gibt drei je Aufgabe, und der \
                 letzte zeigt fast alles. Die Bausteine erkläre ich dir gern.",
            )],
            topics: context.topics(),
        };
    }
    if mentions(&["kürzer", "kürzen", "kniff", "kniffe", "trick", "tricks", "eleganter"]) {
        return trick_answer(context);
    }
    if mentions(&["mache ich falsch", "falsch gemacht", "was ist falsch"]) {
        return problem_answer(context);
    }

    // „was ist s“, aber nicht „was ist s.angle“.
    let only_s = words.last().is_some_and(|w| w == "s" || w == "e");
    // Im Scanner gibt es weder s und e noch das Verbot der Schleife: Dort
    // antwortet das Lexikon.
    let applies = |first_item: &str| {
        context.system != System::Scanner || first_item != "&" && first_item != "schleife"
    };
    if let Some((_, text)) = CANNED
        .iter()
        .filter(|(phrases, _)| applies(phrases[0]))
        .find(|(phrases, _)| mentions(phrases) || only_s && phrases[0] == "&")
    {
        return Answer { paragraphs: vec![text_paragraph(*text)], topics: context.topics() };
    }

    let mut hits: Vec<(usize, Topic)> = Topic::ALL
        .into_iter()
        .filter_map(|t| {
            let points = t.entry().words.iter().filter_map(|w| match_score(&words, w)).max()?;
            Some((points, t))
        })
        .collect();
    // Stabil: Bei Gleichstand gilt die Reihenfolge des Lexikons.
    hits.sort_by_key(|f| std::cmp::Reverse(f.0));
    if let Some(&(_, topic)) = hits.first() {
        let mut reply = topic_answer(topic);
        let others_of = hits.iter().skip(1).map(|f| f.1).chain(context.topics());
        for t in others_of {
            if t != topic && !reply.topics.contains(&t) && reply.topics.len() < SUGGESTIONS {
                reply.topics.push(t);
            }
        }
        return reply;
    }
    if mentions(&[
        "fehler",
        "fehlermeldung",
        "warum geht",
        "geht nicht",
        "funktioniert nicht",
        "klappt nicht",
        "macht nichts",
        "rot",
    ]) {
        return problem_answer(context);
    }
    if mentions(&[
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
        return building_blocks(context);
    }
    let greeting = ["hallo", "hi", "hey", "moin", "danke"];
    if words.len() <= 3 && words.iter().any(|w| greeting.contains(&w.as_str())) {
        return Answer {
            paragraphs: vec![text_paragraph(
                "Gern an Bord. Frag mich, was du für die Aufgabe brauchst.",
            )],
            topics: context.topics(),
        };
    }
    let paragraphs = vec![
        text_paragraph(
            "Das weiß ich leider nicht. Ich kenne nur die Bausteine für deine Programme.",
        ),
        text_paragraph("Klick auf einen der grünen Knöpfe oder frag mit anderen Worten."),
    ];
    Answer { paragraphs, topics: context.topics() }
}

fn topic_answer(topic: Topic) -> Answer {
    let e = topic.entry();
    Answer {
        paragraphs: vec![
            text_paragraph(e.title),
            text_paragraph(e.text),
            text_paragraph("Ein Beispiel:"),
            Paragraph::Code(e.example.into()),
        ],
        topics: Vec::new(),
    }
}

fn building_blocks(context: &Context) -> Answer {
    let topics = context.topics();
    let paragraphs = match context.open_task() {
        // Der Ansatz zuerst: Die Bausteine stehen auch auf den Knöpfen.
        Some(a) => {
            let mut paragraphs = vec![
                text_paragraph(a.approach_hint),
                text_paragraph(format!("Für „{}“ brauchst du:", a.title)),
            ];
            paragraphs
                .extend(topics.iter().map(|t| text_paragraph(format!("- {}", t.entry().title))));
            paragraphs.push(text_paragraph("Klick auf einen Baustein, dann erkläre ich ihn."));
            paragraphs
        }
        None => vec![text_paragraph(
            "In diesem Kapitel ist alles geschafft. Du kannst mich trotzdem nach jedem Baustein \
             fragen.",
        )],
    };
    Answer { paragraphs, topics }
}

fn trick_paragraphs(system: System, number: usize) -> Vec<Paragraph> {
    let Some(k) = trick(system, number) else { return Vec::new() };
    let task = system.chapter().tasks[number].title;
    vec![
        text_paragraph(format!("Kniff zu „{task}“: {}", k.title)),
        text_paragraph(k.text),
        text_paragraph("So geht es auch:"),
        Paragraph::Code(k.after_code.into()),
        text_paragraph("statt:"),
        Paragraph::Code(k.before_code.into()),
    ]
}

/// Nach einem Kniff gefragt: der zur zuletzt geschafften Aufgabe.
fn trick_answer(context: &Context) -> Answer {
    let solved = match context.task {
        None => context.system.chapter().tasks.len(),
        Some(n) => n,
    };
    let paragraphs = match solved.checked_sub(1) {
        Some(n) if trick(context.system, n).is_some() => trick_paragraphs(context.system, n),
        _ => vec![text_paragraph(
            "Löse erst die Aufgabe, egal wie lang dein Code wird. Danach zeige ich dir, wie es \
             kürzer geht.",
        )],
    };
    Answer { paragraphs, topics: context.topics() }
}

fn problem_answer(context: &Context) -> Answer {
    let Some(f) = context.problem else {
        return Answer {
            paragraphs: vec![text_paragraph(
                "Gerade sehe ich keinen Fehler. Läuft dein Programm, tut aber das Falsche, dann \
                 vergleiche auf der Tafel, was herauskommt und was herauskommen soll.",
            )],
            topics: context.topics(),
        };
    };
    let title = match f.line {
        Some(line_no) => format!("Zeile {line_no}: {}", f.title),
        None => f.title.clone(),
    };
    let mut paragraphs = vec![text_paragraph(title)];
    if let Some(code) = &f.source {
        paragraphs.push(Paragraph::Code(code.clone()));
    }
    paragraphs.push(text_paragraph(f.explanation.clone()));
    let topics = f.topic.map_or_else(|| context.topics(), |t| vec![t]);
    Answer { paragraphs, topics }
}

/// Klein, Umlaute ausgeschrieben, in Wörter und Zeichen zerlegt.
fn words(text: &str) -> Vec<String> {
    let small = text
        .to_lowercase()
        .replace('ä', "ae")
        .replace('ö', "oe")
        .replace('ü', "ue")
        .replace('ß', "ss");
    let t: Vec<char> = small.chars().collect();
    let mut out = Vec::new();
    let mut word = String::new();
    let mut i = 0;
    while i < t.len() {
        let c = t[i];
        if c.is_alphanumeric() || c == '_' {
            word.push(c);
            i += 1;
            continue;
        }
        if !word.is_empty() {
            out.push(std::mem::take(&mut word));
        }
        let pair: String = t[i..(i + 2).min(t.len())].iter().collect();
        if ["==", "!=", "<=", ">=", "&&", "||", "//", "->"].contains(&pair.as_str()) {
            out.push(pair);
            i += 2;
            continue;
        }
        // „!“ und „-“ zählen nicht als Satzzeichen oder Bindestrich.
        let standalone = i == 0 || t[i - 1].is_whitespace();
        if ";{}()<>=+*/&".contains(c) || "!-".contains(c) && standalone {
            out.push(c.to_string());
        }
        i += 1;
    }
    if !word.is_empty() {
        out.push(word);
    }
    out
}

/// Alltagswörter, die nur knapp neben einem Suchwort liegen.
const EVERYDAY_WORDS: [&str; 7] =
    ["komme", "kommt", "keiner", "werte", "machen", "leite", "schreiben"];

/// Punkte, wenn die Wendung in der Frage steht: je genauer, desto mehr.
fn match_score(words: &[String], phrase: &str) -> Option<usize> {
    let wanted = self::words(phrase);
    let length: usize = wanted.iter().map(|w| w.chars().count()).sum();
    if wanted.is_empty() || wanted.len() > words.len() {
        return None;
    }
    words
        .windows(wanted.len())
        .filter_map(|window| {
            let mut problem = 0;
            for (is, expected) in window.iter().zip(&wanted) {
                let allowed = match expected.chars().count() {
                    8.. => 2,
                    5.. => 1,
                    _ => 0,
                };
                let n = distance(is, expected);
                if n > allowed || n > 0 && EVERYDAY_WORDS.contains(&is.as_str()) {
                    return None;
                }
                problem += n;
            }
            Some((length * 10 + wanted.len()).saturating_sub(problem * 5))
        })
        .max()
}

/// Tippfehler zwischen zwei Wörtern; vertauschte Nachbarn zählen einfach.
fn distance(a: &str, b: &str) -> usize {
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
                let replaced = d[i - 1][j - 1] + usize::from(a[i - 1] != b[j - 1]);
                let mut n = replaced.min(d[i - 1][j] + 1).min(d[i][j - 1] + 1);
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
struct Entry {
    from_player: bool,
    paragraphs: Vec<Paragraph>,
}

#[derive(Clone, Debug, Default)]
struct History {
    entries: VecDeque<Entry>,
    suggestions: Vec<Topic>,
    /// Der zuletzt gezeigte Kniff.
    trick: Option<usize>,
}

impl History {
    fn push(&mut self, entry: Entry) {
        self.entries.push_back(entry);
        while self.entries.len() > HISTORY {
            self.entries.pop_front();
        }
    }
}

/// Ein Verlauf je System und eine Eingabezeile.
#[derive(Clone, Debug, Default)]
pub struct Conversation {
    histories: [History; System::COUNT],
    input: Vec<char>,
    cursor: usize,
}

impl Conversation {
    pub fn input(&self) -> String {
        self.input.iter().collect()
    }

    /// In Zeichen, nicht Bytes.
    pub fn cursor(&self) -> usize {
        self.cursor
    }

    /// Tippen und Einfügen; Zeilenenden werden Leerzeichen.
    pub fn type_text(&mut self, text: &str) {
        let space = INPUT - self.input.len();
        let chars_in: Vec<char> = sanitize(text)
            .into_iter()
            .take(space)
            .map(|c| if c == '\n' { ' ' } else { c })
            .collect();
        let count = chars_in.len();
        self.input.splice(self.cursor..self.cursor, chars_in);
        self.cursor += count;
    }

    pub fn delete_backward(&mut self) {
        if self.cursor > 0 {
            self.cursor -= 1;
            self.input.remove(self.cursor);
        }
    }

    pub fn delete_forward(&mut self) {
        if self.cursor < self.input.len() {
            self.input.remove(self.cursor);
        }
    }

    pub fn left(&mut self) {
        self.cursor = self.cursor.saturating_sub(1);
    }

    pub fn right(&mut self) {
        self.cursor = (self.cursor + 1).min(self.input.len());
    }

    pub fn home(&mut self) {
        self.cursor = 0;
    }

    pub fn end(&mut self) {
        self.cursor = self.input.len();
    }

    pub fn clear(&mut self) {
        self.input.clear();
        self.cursor = 0;
    }

    /// Fragt, was in der Eingabezeile steht, und leert sie. Nur Leerzeichen:
    /// nichts passiert.
    pub fn submit(&mut self, context: &Context) {
        let question = self.input();
        if !question.trim().is_empty() {
            self.clear();
            self.ask(&question, context);
        }
    }

    pub fn ask(&mut self, question: &str, context: &Context) {
        let question: String = sanitize(question.trim())
            .into_iter()
            .take(INPUT)
            .map(|c| if c == '\n' { ' ' } else { c })
            .collect();
        let reply = answer(&question, context);
        self.remember(context.system, question, reply);
    }

    /// Ein angeklickter Baustein.
    pub fn explain(&mut self, topic: Topic, context: &Context) {
        let mut reply = topic_answer(topic);
        reply.topics = context.topics().into_iter().filter(|&t| t != topic).collect();
        self.remember(context.system, format!("Erklär mir: {}", topic.entry().title), reply);
    }

    pub fn ask_what_is_needed(&mut self, context: &Context) {
        self.remember(context.system, "Was brauche ich?".into(), building_blocks(context));
    }

    pub fn explain_problem(&mut self, context: &Context) {
        self.remember(context.system, "Erklär den Fehler".into(), problem_answer(context));
    }

    /// Deckt wie die Tafel den nächsten Tipp auf und zeigt ihn hier.
    pub fn tip(&mut self, session: &mut Session, system: System) {
        session.reveal_tip(system);
        let revealed = session.tip_state(system).and_then(|(n, shown_task)| {
            let task = &system.chapter().tasks[n];
            Some((shown_task, *task.tips.get(shown_task.checked_sub(1)?)?))
        });
        let paragraphs = match revealed {
            // Der letzte Tipp ist (fast) Code und steht auch so da.
            Some((3, text)) => match text.split_once("durch: ") {
                Some((before, code)) => {
                    vec![
                        text_paragraph(format!("Tipp 3: {before}durch:")),
                        Paragraph::Code(code.into()),
                    ]
                }
                None => vec![text_paragraph("Tipp 3:"), Paragraph::Code(text.into())],
            },
            Some((number, text)) => vec![text_paragraph(format!("Tipp {number}: {text}"))],
            None => {
                vec![text_paragraph("Hier ist schon alles geschafft, du brauchst keinen Tipp.")]
            }
        };
        let topics = self.histories[system.number()].suggestions.clone();
        self.remember(system, "Tipp".into(), Answer { paragraphs, topics });
    }

    /// Gerade geschafft: Der Kniff dazu erscheint ungefragt.
    pub fn announce_solved(&mut self, system: System, number: usize) {
        let mut paragraphs = trick_paragraphs(system, number);
        if paragraphs.is_empty() {
            return;
        }
        paragraphs.insert(0, text_paragraph("Geschafft!"));
        let history = &mut self.histories[system.number()];
        history.trick = Some(number);
        history.suggestions.clear();
        history.push(Entry { from_player: false, paragraphs });
    }

    /// Kniffe zu Geschafftem: der neueste zuerst, bei jedem Aufruf ein älterer.
    pub fn trick(&mut self, session: &Session, context: &Context) {
        let system = context.system;
        let done = |n: &usize| session.is_solved(system, *n);
        let count = system.chapter().tasks.len();
        let last_told = self.histories[system.number()].trick.unwrap_or(0);
        let previous = (0..last_told).rev().find(done).or_else(|| (0..count).rev().find(done));
        let reply = match previous {
            Some(n) => Answer { paragraphs: trick_paragraphs(system, n), topics: Vec::new() },
            None => trick_answer(&Context { task: Some(0), ..*context }),
        };
        self.histories[system.number()].trick = previous;
        self.remember(system, "Geht es kürzer?".into(), reply);
    }

    fn remember(&mut self, system: System, question: String, reply: Answer) {
        let history = &mut self.histories[system.number()];
        history.push(Entry { from_player: true, paragraphs: vec![text_paragraph(question)] });
        history.push(Entry { from_player: false, paragraphs: reply.paragraphs });
        history.suggestions = reply.topics;
    }

    /// Die Vorschläge der letzten Antwort.
    pub fn suggestions(&self, system: System) -> &[Topic] {
        &self.histories[system.number()].suggestions
    }

    /// Der Verlauf, umbrochen für `column_count` Zeichen (mindestens 10).
    pub fn lines(&self, system: System, column_count: usize) -> Vec<ChatLine> {
        let column_count = column_count.max(10);
        let mut out = Vec::new();
        for entry in &self.histories[system.number()].entries {
            let role = if entry.from_player { Role::Player } else { Role::BoardComputer };
            if !out.is_empty() {
                out.push(ChatLine { text: String::new(), role });
            }
            for paragraph in &entry.paragraphs {
                match paragraph {
                    Paragraph::Text(text) => out.extend(
                        wrap_words(text, column_count)
                            .into_iter()
                            .map(|text| ChatLine { text, role }),
                    ),
                    Paragraph::Code(code) => out.extend(
                        code.lines()
                            .flat_map(|l| wrap_code(l, column_count))
                            .map(|text| ChatLine { text, role: Role::Code }),
                    ),
                }
            }
        }
        out
    }
}

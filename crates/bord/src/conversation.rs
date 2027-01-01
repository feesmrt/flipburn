//! The conversation with the board computer: answering questions from the fixed
//! lexicon, without a language model. It says which building blocks are needed,
//! never the solution.
//!
//! [`answer`] sorts a question by phrases, in this order: request for the
//! solution, for a shorter way, "what am I doing wrong", canned answers,
//! lexicon topics, trouble, call for help, greeting. Matching tolerates typos.
//! For the drawing layer, [`Conversation`] keeps the histories and the input
//! line, and [`Conversation::lines`] returns a history ready wrapped.

use crate::project::Which;
use crate::{
    Phrases, Problem, Session, System, Task, Topic,
    board::{wrap_code, wrap_words},
    editor::sanitize,
    tasks::CODE_LEAD,
    tricks::trick,
};
use lang::{Lang, Text, t};
use std::collections::VecDeque;

/// The input line takes at most this many characters.
pub const INPUT: usize = 200;
/// At most this many entries per system (question and answer count separately).
pub const HISTORY: usize = 50;
/// At most this many building blocks are suggested.
const SUGGESTIONS: usize = 5;

/// What the question is asked about.
#[derive(Clone, Copy, Debug)]
pub struct Context<'a> {
    /// The system whose chapter is shown.
    pub system: System,
    /// The open task, from 0; `None`: all done.
    pub task: Option<usize>,
    /// The current compiler or runtime problem, if there is one.
    pub problem: Option<&'a Problem>,
}

/// A piece of an answer.
#[derive(Clone, Debug, PartialEq)]
pub enum Paragraph {
    /// Running text, wrapped at word boundaries.
    Text(String),
    /// Code, possibly several lines; indentation is kept.
    Code(String),
}

/// An answer of the board computer.
#[derive(Clone, Debug, PartialEq)]
pub struct Answer {
    /// The content, top to bottom.
    pub paragraphs: Vec<Paragraph>,
    /// Clickable suggestions.
    pub topics: Vec<Topic>,
}

/// Who a line of the history belongs to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    /// What the player asked.
    Player,
    /// Text of the board computer.
    BoardComputer,
    /// Code within an answer.
    Code,
}

/// One screen line of the history; empty between two entries.
#[derive(Clone, Debug, PartialEq)]
pub struct ChatLine {
    /// Already wrapped to the requested width.
    pub text: String,
    /// Decides the look of the line.
    pub role: Role,
}

fn text_paragraph(text: impl Into<String>) -> Paragraph {
    Paragraph::Text(text.into())
}

impl Context<'_> {
    fn open_task(&self) -> Option<&'static Task> {
        self.system.chapter().tasks.get(self.task?)
    }

    /// The building blocks of the task, otherwise those of the chapter.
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

/// Questions about using the terminal and about words that are not a building
/// block. Each is recognised by its first German phrase further below.
const CANNED: [(Phrases, Text); 7] = [
    (
        Phrases {
            de: &[
                "wie speichere ich",
                "wie speichern",
                "programm speichern",
                "code speichern",
                "wie starte ich",
            ],
            en: &[
                "how do i save",
                "how can i save",
                "how to save",
                "save my program",
                "save the program",
                "save my code",
                "save the code",
                "how do i run",
                "how can i run",
                "how do i test",
                "how do i start my program",
                "how do i start the program",
            ],
        },
        Text::new(
            "Mit Cmd+S (Windows und Linux: Strg+S) oder dem Knopf „Speichern und starten“. Dein \
             Programm läuft dann sofort.",
            "Press Cmd+S (Windows and Linux: Ctrl+S) or the \"Save and run\" button. Your \
             program then runs right away.",
        ),
    ),
    (
        Phrases {
            de: &["wo muss ich", "wo schreibe ich", "wohin", "hinschreiben"],
            en: &[
                "where do i write",
                "where do i put",
                "where do i type",
                "where do i have to",
                "where should i write",
                "where should i put",
                "where to write",
                "where does it go",
                "where does the code go",
            ],
        },
        Text::new(
            "In das Feld mit dem Code, zwischen { und } der Funktion, um die es in der Aufgabe \
             geht. Den Wert, der dort schon steht, ersetzt du.",
            "In the box with the code, between { and } of the function the task is about. \
             Replace the value that is already there.",
        ),
    ),
    (
        Phrases {
            de: &["vorhalt", "vorhalten", "vorhaltepunkt", "warum treffe ich nicht"],
            en: &["aim ahead", "lead the target", "leading", "why do i miss"],
        },
        Text::new(
            "Das Geschoss braucht Zeit. Der Brocken fliegt in der Zeit weiter. Du zielst also \
             nicht dorthin, wo er ist, sondern wo er sein wird: jetziger Ort plus velocity mal \
             Flugzeit.",
            "The round takes time. The rock moves on in that time. So you do not aim at where it \
             is but at where it will be: its place now plus velocity times the time of flight.",
        ),
    ),
    (
        Phrases {
            de: &["was ist miss", "was bedeutet miss", "was heißt miss"],
            en: &["what is miss", "what does miss mean"],
        },
        Text::new(
            "miss sagt, wie nah der Brocken am Schiff vorbeikommt, in Metern. Es ist eine Option: \
             None heißt, dass er nie näher kommt als jetzt. Dann fliegt er weg.",
            "miss says how close the rock will pass the ship, in meters. It is an Option: None \
             means that it never gets closer than now. Then it is flying away.",
        ),
    ),
    (
        Phrases { de: &["&", "referenz"], en: &["&", "reference", "ampersand"] },
        Text::new(
            "s und e bündeln die Messwerte, die das Schiff dir gibt. Mit einem Punkt holst du \
             einen heraus. Das & davor heißt: Du darfst sie ansehen. Lass es einfach stehen.",
            "s and e bundle the readings the ship gives you. With a dot you take one out. The & \
             in front means: you may look at them. Just leave it there.",
        ),
    ),
    (
        Phrases {
            de: &["schleife", "schleifen", "while", "loop", "wiederholen"],
            en: &["loop", "loops", "while loop", "repeat"],
        },
        Text::new(
            "Eine Schleife wiederholt etwas. Hier brauchst du keine: Das Schiff fragt dein \
             Programm von selbst immer wieder.",
            "A loop repeats something. You do not need one here: the ship asks your program \
             again and again by itself.",
        ),
    ),
    (
        Phrases {
            de: &["was ist rust", "was ist programmieren"],
            en: &["what is rust", "what is programming", "what is coding"],
        },
        Text::new(
            "Rust ist die Programmiersprache, in der du dem Schiff sagst, was es tun soll. Du \
             schreibst kleine Funktionen, das Schiff ruft sie auf.",
            "Rust is the programming language you use to tell the ship what to do. You write \
             small functions, and the ship calls them.",
        ),
    ),
];

const SOLUTION: Phrases = Phrases {
    de: &[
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
    ],
    en: &[
        "solution",
        "solutions",
        "spoil",
        "give me the code",
        "give me the answer",
        "show me the code",
        "show me the answer",
        "tell me the code",
        "tell me the answer",
        "what do i have to write",
        "what do i have to type",
        "what should i write",
        "what should i type",
        "what do i write",
        "what do i type",
        "write it for me",
        "write the code for me",
        "do it for me",
        "solve it for me",
    ],
};

const SHORTER: Phrases = Phrases {
    de: &["kürzer", "kürzen", "kniff", "kniffe", "trick", "tricks", "eleganter"],
    en: &["shorter", "shorten", "trick", "tricks", "neater", "elegant", "more elegant"],
};

const DOING_WRONG: Phrases = Phrases {
    de: &["mache ich falsch", "falsch gemacht", "was ist falsch"],
    en: &["doing wrong", "did i do wrong", "what is wrong", "went wrong", "my mistake"],
};

const TROUBLE: Phrases = Phrases {
    de: &[
        "fehler",
        "fehlermeldung",
        "warum geht",
        "geht nicht",
        "funktioniert nicht",
        "klappt nicht",
        "macht nichts",
        "rot",
    ],
    en: &[
        "error",
        "errors",
        "error message",
        "mistake",
        "problem",
        "does not work",
        "not work",
        "not working",
        "does it not work",
        "nothing happens",
        "does nothing",
        "why does it not",
        "why does not",
        "does not it work",
        "wrong",
        "broken",
        "crashed",
        "red",
    ],
};

const NEEDS_HELP: Phrases = Phrases {
    de: &[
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
    ],
    en: &[
        "need",
        "needed",
        "help",
        "stuck",
        "start",
        "begin",
        "how do i do",
        "how do i solve",
        "how do i make",
        "have to do",
        "explain",
        "how to solve",
        "what should i do",
        "what do i do",
        "what can i do",
        "what to do",
        "what am i supposed to do",
        "do not understand",
        "do not get",
        "do not know",
        "confused",
        "i am lost",
        "no idea",
        "what now",
        "what next",
        "next step",
        "how does this work",
        "how does it work",
    ],
};

const GREETINGS: Phrases = Phrases {
    de: &["hallo", "hi", "hey", "moin", "danke"],
    en: &["hello", "hi", "hey", "howdy", "thanks", "thank"],
};

/// The answer to a free question, in the selected language. Only the first
/// [`INPUT`] characters count.
pub fn answer(question: &str, context: &Context) -> Answer {
    let question: String = question.chars().take(INPUT).collect();
    let words = words(&question);
    let mentions =
        |phrases: Phrases| phrases.get().iter().any(|w| match_score(&words, w).is_some());
    if words.is_empty() {
        return Answer {
            paragraphs: vec![text_paragraph(t!(
                "Frag mich etwas, zum Beispiel: Was brauche ich? Oder: Was ist eine Variable?",
                "Ask me something, for example: What do I need? Or: What is a variable?"
            ))],
            topics: context.topics(),
        };
    }
    if mentions(SOLUTION) {
        return Answer {
            paragraphs: vec![text_paragraph(t!(
                "Die Lösung verrate ich nicht. Drücke „Tipp“: Es gibt drei je Aufgabe, und der \
                 letzte zeigt fast alles. Die Bausteine erkläre ich dir gern.",
                "I will not give away the solution. Press \"Hint\": there are three per task, \
                 and the last one shows almost everything. I am happy to explain the building \
                 blocks."
            ))],
            topics: context.topics(),
        };
    }
    if mentions(SHORTER) {
        return trick_answer(context);
    }
    if mentions(DOING_WRONG) {
        return problem_answer(context);
    }

    // "what is s" (or e), but not "what is s.angle".
    let only_s = words.last().is_some_and(|w| w == "s" || w == "e");
    // The scanner has neither s and e nor the ban on loops: there the lexicon
    // answers. And "how do i save a value" means the variable.
    let stores_value = lang::current() == Lang::English
        && words.iter().any(|w| ["value", "number", "result"].contains(&w.as_str()));
    // Lead and miss only mean something where there are rocks.
    let lists = matches!(
        context.system,
        System::Scanner | System::Defence | System::Solar | System::Tractor
    );
    let applies = |first_item: &str| {
        (!lists || first_item != "&" && first_item != "schleife")
            && (context.system == System::Defence
                || first_item != "vorhalt" && first_item != "was ist miss")
            && !(stores_value && first_item == "wie speichere ich")
    };
    if let Some((_, text)) = CANNED
        .iter()
        .filter(|(phrases, _)| applies(phrases.de[0]))
        .find(|(phrases, _)| mentions(*phrases) || only_s && phrases.de[0] == "&")
    {
        return Answer { paragraphs: vec![text_paragraph(text.get())], topics: context.topics() };
    }

    let mut hits: Vec<(usize, Topic)> = Topic::ALL
        .into_iter()
        .filter_map(|t| {
            let points =
                t.entry().words.get().iter().filter_map(|w| match_score(&words, w)).max()?;
            Some((points, t))
        })
        .collect();
    // Stable sort: on a tie the order of the lexicon counts.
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
    if mentions(TROUBLE) {
        return problem_answer(context);
    }
    if mentions(NEEDS_HELP) {
        return building_blocks(context);
    }
    if words.len() <= 3 && words.iter().any(|w| GREETINGS.get().contains(&w.as_str())) {
        return Answer {
            paragraphs: vec![text_paragraph(t!(
                "Gern an Bord. Frag mich, was du für die Aufgabe brauchst.",
                "Glad to have you on board. Ask me what you need for the task."
            ))],
            topics: context.topics(),
        };
    }
    let paragraphs = vec![
        text_paragraph(t!(
            "Das weiß ich leider nicht. Ich kenne nur die Bausteine für deine Programme.",
            "Sorry, I do not know that. I only know the building blocks for your programs."
        )),
        text_paragraph(t!(
            "Klick auf einen der grünen Knöpfe oder frag mit anderen Worten.",
            "Click one of the green buttons or ask in other words."
        )),
    ];
    Answer { paragraphs, topics: context.topics() }
}

fn topic_answer(topic: Topic) -> Answer {
    let e = topic.entry();
    Answer {
        paragraphs: vec![
            text_paragraph(e.title.get()),
            text_paragraph(e.text.get()),
            text_paragraph(t!("Ein Beispiel:", "An example:")),
            Paragraph::Code(e.example.get().into()),
        ],
        topics: Vec::new(),
    }
}

fn building_blocks(context: &Context) -> Answer {
    let topics = context.topics();
    let paragraphs = match context.open_task() {
        // The approach first: the building blocks are on the buttons as well.
        Some(a) => {
            let mut paragraphs = vec![
                text_paragraph(a.approach_hint.get()),
                text_paragraph(t!(
                    format!("Für „{}“ brauchst du:", a.title),
                    format!("For \"{}\" you need:", a.title)
                )),
            ];
            paragraphs
                .extend(topics.iter().map(|t| text_paragraph(format!("- {}", t.entry().title))));
            paragraphs.push(text_paragraph(t!(
                "Klick auf einen Baustein, dann erkläre ich ihn.",
                "Click a building block and I will explain it."
            )));
            paragraphs
        }
        None => vec![text_paragraph(t!(
            "In diesem Kapitel ist alles geschafft. Du kannst mich trotzdem nach jedem Baustein \
             fragen.",
            "Everything in this chapter is done. You can still ask me about any building block."
        ))],
    };
    Answer { paragraphs, topics }
}

fn trick_paragraphs(system: System, number: usize) -> Vec<Paragraph> {
    let Some(k) = trick(system, number) else { return Vec::new() };
    let task = system.chapter().tasks[number].title;
    vec![
        text_paragraph(t!(
            format!("Kniff zu „{task}“: {}", k.title),
            format!("Neat trick for \"{task}\": {}", k.title)
        )),
        text_paragraph(k.text.get()),
        text_paragraph(t!("So geht es auch:", "You can also do it like this:")),
        Paragraph::Code(k.after_code.into()),
        text_paragraph(t!("statt:", "instead of:")),
        Paragraph::Code(k.before_code.into()),
    ]
}

/// Asked for a neat trick: the one for the task solved last.
fn trick_answer(context: &Context) -> Answer {
    let solved = match context.task {
        None => context.system.chapter().tasks.len(),
        Some(n) => n,
    };
    let paragraphs = match solved.checked_sub(1) {
        Some(n) if trick(context.system, n).is_some() => trick_paragraphs(context.system, n),
        _ => vec![text_paragraph(t!(
            "Löse erst die Aufgabe, egal wie lang dein Code wird. Danach zeige ich dir, wie es \
             kürzer geht.",
            "Solve the task first, no matter how long your code gets. Then I will show you how to \
             make it shorter."
        ))],
    };
    Answer { paragraphs, topics: context.topics() }
}

fn problem_answer(context: &Context) -> Answer {
    let Some(f) = context.problem else {
        return Answer {
            paragraphs: vec![text_paragraph(t!(
                "Gerade sehe ich keinen Fehler. Läuft dein Programm, tut aber das Falsche, dann \
                 vergleiche auf der Tafel, was herauskommt und was herauskommen soll.",
                "I do not see an error right now. If your program runs but does the wrong thing, \
                 compare on the board what comes out and what should come out."
            ))],
            topics: context.topics(),
        };
    };
    let title = match f.line {
        Some(line_no) => {
            t!(format!("Zeile {line_no}: {}", f.title), format!("Line {line_no}: {}", f.title))
        }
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

/// English contractions written out, also when typed without the apostrophe.
const CONTRACTIONS: [(&str, &str); 22] = [
    ("doesnt", "does not"),
    ("doesn", "does not"),
    ("dont", "do not"),
    ("don", "do not"),
    ("didnt", "did not"),
    ("didn", "did not"),
    ("isnt", "is not"),
    ("isn", "is not"),
    ("cant", "can not"),
    ("can't", "can not"),
    ("won't", "will not"),
    ("wont", "will not"),
    ("whats", "what is"),
    ("what's", "what is"),
    ("wheres", "where is"),
    ("where's", "where is"),
    ("hows", "how is"),
    ("how's", "how is"),
    ("it's", "it is"),
    ("that's", "that is"),
    ("im", "i am"),
    ("i'm", "i am"),
];

fn expand(text: &str) -> String {
    let text = text.replace('’', "'");
    text.split_whitespace()
        .map(|word| {
            // Punctuation at the end stays.
            let core = word.trim_end_matches(['?', '!', '.', ',']);
            let rest = &word[core.len()..];
            if let Some((_, long)) = CONTRACTIONS.iter().find(|c| c.0 == core) {
                format!("{long}{rest}")
            } else if let Some(stem) = core.strip_suffix("n't") {
                format!("{stem} not{rest}")
            } else {
                word.to_string()
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// Lower case, umlauts written out, split into words and symbols.
fn words(text: &str) -> Vec<String> {
    let mut small = text.to_lowercase();
    if lang::current() == Lang::English {
        small = expand(&small);
    }
    let small = small.replace('ä', "ae").replace('ö', "oe").replace('ü', "ue").replace('ß', "ss");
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
        // "!" and "-" do not count as punctuation or hyphen when they stand
        // alone.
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

/// Everyday words that are only just off a search word, so a typo match would
/// be wrong.
const EVERYDAY_WORDS: Phrases = Phrases {
    de: &["komme", "kommt", "keiner", "werte", "machen", "leite", "schreiben"],
    en: &[
        "point", "there", "where", "three", "right", "write", "while", "would", "start", "math",
        "watch", "catch",
    ],
};

/// In English a plural s hardly counts: "loops" is "loop".
fn plural(is: &str, expected: &str) -> bool {
    lang::current() == Lang::English
        && expected.len() >= 3
        && (is.strip_suffix('s') == Some(expected) || expected.strip_suffix('s') == Some(is))
}

/// Points if the phrase occurs in the question: the more exact, the more.
/// Words of 5 or more letters allow one typo, of 8 or more two.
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
                let n = if n > 0 && plural(is, expected) { 0 } else { n };
                if n > allowed || n > 0 && EVERYDAY_WORDS.get().contains(&is.as_str()) {
                    return None;
                }
                problem += n;
            }
            Some((length * 10 + wanted.len()).saturating_sub(problem * 5))
        })
        .max()
}

/// Typos between two words (edit distance, swapped neighbours count once);
/// `usize::MAX` if the lengths differ by more than 2.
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
    /// The neat trick shown last.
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

/// A history, wrapped for `column_count` characters (at least 10).
fn wrapped(history: &History, column_count: usize) -> Vec<ChatLine> {
    let column_count = column_count.max(10);
    let mut out = Vec::new();
    for entry in &history.entries {
        let role = if entry.from_player { Role::Player } else { Role::BoardComputer };
        if !out.is_empty() {
            out.push(ChatLine { text: String::new(), role });
        }
        for paragraph in &entry.paragraphs {
            match paragraph {
                Paragraph::Text(text) => out.extend(
                    wrap_words(text, column_count).into_iter().map(|text| ChatLine { text, role }),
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

/// The building blocks the projects offer.
pub const PROJECT_TOPICS: [Topic; 5] =
    [Topic::Enum, Topic::Match, Topic::Struct, Topic::Method, Topic::Optional];

/// What the captain is told and may order.
const CAPTAIN_SHIP: Phrases = Phrases {
    de: &[
        "ship",
        "schiff",
        "order",
        "kapitän",
        "flyto",
        "dock",
        "undock",
        "buy",
        "sell",
        "refuel",
        "wait",
        "cargo",
        "price",
        "preis",
        "last",
        "kaufen",
        "verkaufen",
        "fliegen",
    ],
    en: &[
        "ship", "order", "captain", "flyto", "dock", "undock", "buy", "sell", "refuel", "wait",
        "cargo", "price", "last", "fly",
    ],
};

/// What the autopilot is told and may order.
const AUTOPILOT_SHIP: Phrases = Phrases {
    de: &[
        "ship",
        "schiff",
        "order",
        "autopilot",
        "burn",
        "coast",
        "arrived",
        "schub",
        "wenden",
        "bremsen",
        "seconds",
        "obstacle",
        "abstand",
        "tempo",
        "schwerkraft",
    ],
    en: &[
        "ship",
        "order",
        "autopilot",
        "burn",
        "coast",
        "arrived",
        "thrust",
        "turn",
        "brake",
        "seconds",
        "obstacle",
        "distance",
        "speed",
        "gravity",
    ],
};

/// The answer to a free question about the project `which`.
fn project_answer(question: &str, problem: Option<&Problem>, which: Which) -> Answer {
    let captain = which == Which::Captain;
    let words = words(question);
    let mentions =
        |phrases: Phrases| phrases.get().iter().any(|w| match_score(&words, w).is_some());
    let topics = PROJECT_TOPICS.to_vec();
    let text = |text: &str| Answer {
        paragraphs: vec![text_paragraph(text)],
        topics: PROJECT_TOPICS.to_vec(),
    };
    if problem.is_some() && (mentions(DOING_WRONG) || mentions(TROUBLE)) {
        let context = Context { system: System::Tractor, task: None, problem };
        return Answer { topics, ..problem_answer(&context) };
    }
    const SHIP: Phrases = Phrases {
        de: &["ship", "schiff", "order", "steer", "push", "turn"],
        en: &["ship", "order", "steer", "push", "turn"],
    };
    // A question about a word of the language goes to the lexicon.
    let hit = Topic::ALL
        .into_iter()
        .filter_map(|t| {
            let points =
                t.entry().words.get().iter().filter_map(|w| match_score(&words, w)).max()?;
            Some((points, t))
        })
        .max_by_key(|f| (f.0, std::cmp::Reverse(f.1 as usize)));
    if which == Which::Autopilot && mentions(AUTOPILOT_SHIP) {
        return text(t!(
            "ship sagt, wo das Ziel ist (pos, velocity, distance, speed; pos zeigt vom Ziel zum \
             Schiff), was das Schiff kann (max_g, turn_seconds, delta_v) und was im Weg ist \
             (obstacle). Du antwortest mit Order::Burn { along, g, seconds }, Order::Coast \
             { seconds } oder Order::Arrived. Alles steht unter Dein Autopilot im Buch.",
            "ship says where the destination is (pos, velocity, distance, speed; pos points from \
             the destination to the ship), what the ship can do (max_g, turn_seconds, delta_v) \
             and what is in the way (obstacle). You answer with Order::Burn { along, g, \
             seconds }, Order::Coast { seconds } or Order::Arrived. It is all in the book under \
             Your autopilot."
        ));
    }
    if captain && mentions(CAPTAIN_SHIP) {
        return text(t!(
            "ship sagt, wo du bist (docked, near), was du hast (money, hold, cargo(gut), fuel), \
             die Preise (price(gut), seen(ort, gut)) und was aus der letzten Order wurde (last). \
             Du antwortest mit einem Ziel: Order::Wait, FlyTo(ort), Dock, Undock, Buy(gut, t), \
             Sell(gut, t) oder Refuel. Alles steht unter Handelskapitän im Buch.",
            "ship says where you are (docked, near), what you have (money, hold, cargo(good), \
             fuel), the prices (price(good), seen(place, good)) and what became of your last \
             order (last). You answer with a goal: Order::Wait, FlyTo(place), Dock, Undock, \
             Buy(good, t), Sell(good, t) or Refuel. It is all in the book under Trade captain."
        ));
    }
    if which == Which::Docking && mentions(SHIP) {
        return text(t!(
            "ship sagt dir, wo die Luke ist (pos, velocity, von 0 = am Port aus) und wie weit das \
             Schiff noch drehen muss (turn, rates, angle). Du antwortest mit Order::Nothing oder \
             Order::Steer { turn, push, thrust }. Alle Werte stehen unter Projekte im Buch.",
            "ship tells you where the hatch is (pos, velocity, from 0 = at the port) and how far \
             the ship still has to turn (turn, rates, angle). You answer with Order::Nothing or \
             Order::Steer { turn, push, thrust }. All values are in the book under Projects."
        ));
    }
    if let Some((_, topic)) = hit {
        return Answer { topics, ..topic_answer(topic) };
    }
    if captain {
        return text(t!(
            "Für deinen Kapitän stehen die Aufgaben und Tipps unter dem Code. Frag mich nach \
             enum, match, struct, self oder nach ship und Order.",
            "The tasks and hints for your captain are below the code. Ask me about enum, match, \
             struct, self, or about ship and Order."
        ));
    }
    if which == Which::Autopilot {
        return text(t!(
            "Für deinen Autopiloten stehen die Aufgaben und Tipps unter dem Code. Frag mich \
             nach enum, match, struct, self oder nach ship und Order.",
            "The tasks and hints for your autopilot are below the code. Ask me about enum, \
             match, struct, self, or about ship and Order."
        ));
    }
    text(t!(
        "Für dein Andockprogramm stehen die Aufgaben und Tipps unter dem Code. Frag mich nach \
         enum, match, struct, self oder nach ship und Order.",
        "The tasks and hints for your docking program are below the code. Ask me about enum, \
         match, struct, self, or about ship and Order."
    ))
}

/// One history per system and one input line.
#[derive(Clone, Debug, Default)]
pub struct Conversation {
    histories: [History; System::COUNT],
    /// Those of the projects, by [`Which::index`].
    projects: [History; 3],
    /// The project shown.
    project: Which,
    input: Vec<char>,
    cursor: usize,
}

impl Conversation {
    /// The text in the input line.
    pub fn input(&self) -> String {
        self.input.iter().collect()
    }

    /// Cursor position in characters, not bytes.
    pub fn cursor(&self) -> usize {
        self.cursor
    }

    /// Typing and pasting; line breaks become spaces.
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

    /// Deletes the character before the cursor.
    pub fn delete_backward(&mut self) {
        if self.cursor > 0 {
            self.cursor -= 1;
            self.input.remove(self.cursor);
        }
    }

    /// Deletes the character after the cursor.
    pub fn delete_forward(&mut self) {
        if self.cursor < self.input.len() {
            self.input.remove(self.cursor);
        }
    }

    /// Moves the cursor one character left.
    pub fn left(&mut self) {
        self.cursor = self.cursor.saturating_sub(1);
    }

    /// Moves the cursor one character right.
    pub fn right(&mut self) {
        self.cursor = (self.cursor + 1).min(self.input.len());
    }

    /// Moves the cursor to the start of the input line.
    pub fn home(&mut self) {
        self.cursor = 0;
    }

    /// Moves the cursor to the end of the input line.
    pub fn end(&mut self) {
        self.cursor = self.input.len();
    }

    /// Empties the input line.
    pub fn clear(&mut self) {
        self.input.clear();
        self.cursor = 0;
    }

    /// Asks what is in the input line and empties it. Only spaces: nothing
    /// happens.
    pub fn submit(&mut self, context: &Context) {
        let question = self.input();
        if !question.trim().is_empty() {
            self.clear();
            self.ask(&question, context);
        }
    }

    /// Asks a question and records it with the answer in the history of the
    /// context's system.
    pub fn ask(&mut self, question: &str, context: &Context) {
        let question: String = sanitize(question.trim())
            .into_iter()
            .take(INPUT)
            .map(|c| if c == '\n' { ' ' } else { c })
            .collect();
        let reply = answer(&question, context);
        self.remember(context.system, question, reply);
    }

    /// A clicked building block.
    pub fn explain(&mut self, topic: Topic, context: &Context) {
        let mut reply = topic_answer(topic);
        reply.topics = context.topics().into_iter().filter(|&t| t != topic).collect();
        let title = topic.entry().title;
        let question = t!(format!("Erklär mir: {title}"), format!("Explain: {title}"));
        self.remember(context.system, question, reply);
    }

    /// The button "What do I need?".
    pub fn ask_what_is_needed(&mut self, context: &Context) {
        let question = t!("Was brauche ich?", "What do I need?").into();
        self.remember(context.system, question, building_blocks(context));
    }

    /// The button that explains the current error.
    pub fn explain_problem(&mut self, context: &Context) {
        let question = t!("Erklär den Fehler", "Explain the error").into();
        self.remember(context.system, question, problem_answer(context));
    }

    /// Reveals the next hint like the board does and shows it here.
    pub fn tip(&mut self, session: &mut Session, system: System) {
        session.reveal_tip(system);
        let revealed = session.tip_state(system).and_then(|(n, shown_task)| {
            let task = &system.chapter().tasks[n];
            Some((shown_task, task.tips.get(shown_task.checked_sub(1)?)?.get()))
        });
        let paragraphs = match revealed {
            // The last hint is (almost) code and is shown that way.
            Some((3, text)) => match text.split_once(CODE_LEAD.get()) {
                Some((before, code)) => {
                    let lead = CODE_LEAD.get().trim_end();
                    let intro =
                        t!(format!("Tipp 3: {before}{lead}"), format!("Hint 3: {before}{lead}"));
                    vec![text_paragraph(intro), Paragraph::Code(code.into())]
                }
                None => {
                    vec![text_paragraph(t!("Tipp 3:", "Hint 3:")), Paragraph::Code(text.into())]
                }
            },
            Some((number, text)) => vec![text_paragraph(t!(
                format!("Tipp {number}: {text}"),
                format!("Hint {number}: {text}")
            ))],
            None => {
                vec![text_paragraph(t!(
                    "Hier ist schon alles geschafft, du brauchst keinen Tipp.",
                    "Everything here is already done, you do not need a hint."
                ))]
            }
        };
        let topics = self.histories[system.number()].suggestions.clone();
        self.remember(system, t!("Tipp", "Hint").into(), Answer { paragraphs, topics });
    }

    /// Just solved: the neat trick for it appears unasked.
    pub fn announce_solved(&mut self, system: System, number: usize) {
        let mut paragraphs = trick_paragraphs(system, number);
        if paragraphs.is_empty() {
            return;
        }
        paragraphs.insert(0, text_paragraph(t!("Geschafft!", "Solved!")));
        let history = &mut self.histories[system.number()];
        history.trick = Some(number);
        history.suggestions.clear();
        history.push(Entry { from_player: false, paragraphs });
    }

    /// Neat tricks for solved tasks: the newest first, an older one on every
    /// further call.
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
        self.remember(system, t!("Geht es kürzer?", "Can this be shorter?").into(), reply);
    }

    fn remember(&mut self, system: System, question: String, reply: Answer) {
        let history = &mut self.histories[system.number()];
        history.push(Entry { from_player: true, paragraphs: vec![text_paragraph(question)] });
        history.push(Entry { from_player: false, paragraphs: reply.paragraphs });
        history.suggestions = reply.topics;
    }

    /// Which project is asked about from now on; each keeps its own history.
    pub fn about(&mut self, project: Which) {
        self.project = project;
    }

    /// Asks about a project: the building blocks from the lexicon, what the ship says
    /// to the program, or the current problem.
    pub fn ask_project(&mut self, question: &str, problem: Option<&Problem>) {
        let question: String = sanitize(question.trim())
            .into_iter()
            .take(INPUT)
            .map(|c| if c == '\n' { ' ' } else { c })
            .collect();
        let reply = project_answer(&question, problem, self.project);
        self.remember_project(question, reply);
    }

    /// [`Conversation::ask_project`] with what is in the input line.
    pub fn submit_project(&mut self, problem: Option<&Problem>) {
        let question = self.input();
        if !question.trim().is_empty() {
            self.clear();
            self.ask_project(&question, problem);
        }
    }

    /// A clicked building block in the project.
    pub fn explain_in_project(&mut self, topic: Topic) {
        let mut reply = topic_answer(topic);
        reply.topics = PROJECT_TOPICS.into_iter().filter(|&t| t != topic).collect();
        let title = topic.entry().title;
        let question = t!(format!("Erklär mir: {title}"), format!("Explain: {title}"));
        self.remember_project(question, reply);
    }

    /// The button that explains the current error of the project.
    pub fn explain_project_problem(&mut self, problem: &Problem) {
        let question = t!("Erklär den Fehler", "Explain the error").into();
        let context = Context { system: System::Tractor, task: None, problem: Some(problem) };
        let mut reply = problem_answer(&context);
        reply.topics = PROJECT_TOPICS.to_vec();
        self.remember_project(question, reply);
    }

    fn remember_project(&mut self, question: String, reply: Answer) {
        let history = &mut self.projects[self.project.index()];
        history.push(Entry { from_player: true, paragraphs: vec![text_paragraph(question)] });
        history.push(Entry { from_player: false, paragraphs: reply.paragraphs });
        history.suggestions = reply.topics;
    }

    /// The history of the project, wrapped like [`Conversation::lines`].
    pub fn project_lines(&self, column_count: usize) -> Vec<ChatLine> {
        wrapped(&self.projects[self.project.index()], column_count)
    }

    /// The suggestions of the latest answer.
    pub fn suggestions(&self, system: System) -> &[Topic] {
        &self.histories[system.number()].suggestions
    }

    /// The history, wrapped for `column_count` characters (at least 10).
    pub fn lines(&self, system: System, column_count: usize) -> Vec<ChatLine> {
        wrapped(&self.histories[system.number()], column_count)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The tables of this module really differ between the two languages.
    #[test]
    fn canned_answers_are_translated() {
        for (phrases, reply) in CANNED {
            assert!(!phrases.de.is_empty() && !phrases.en.is_empty());
            assert_ne!(reply.de, reply.en);
            assert!(reply.en.is_ascii(), "{}", reply.en);
        }
    }

    #[test]
    fn contractions_are_written_out() {
        assert_eq!(expand("why doesn't it work?"), "why does not it work?");
        assert_eq!(expand("what’s wrong"), "what is wrong");
        assert_eq!(expand("i dont get it"), "i do not get it");
    }
}

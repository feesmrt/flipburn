//! The tasks for the player and how they are checked.
//!
//! A task is data ([`Task`]): text, hints, the building blocks it needs and
//! either fixed test values (function, arguments, expected answer), a flight to
//! be flown, or both. Test values are run by `board.rs`; the flight checks of
//! attitude control ([`Check`]) and manual control are here.
//!
//! The checks are fed one reading per control step, not per frame, so the result
//! does not depend on frame rate or time warp. Times are seconds of flight,
//! angles degrees.

use lang::Text;

use crate::Topic::{
    self, AndOr, Arithmetic, Bool, Brackets, Comparison, Debugging, ElseIf, Enum, Fields, Float,
    IfElse, Index, List, Loops, Match, Method, Mut, MutBorrow, Optional, OwnFunction, ReturnValue,
    Semicolon, Sign, Struct, Variable,
};

/// Stands in the last hint in front of the code.
pub(crate) const CODE_LEAD: Text = Text::new("durch: ", "with: ");

/// One task of a chapter.
pub struct Task {
    /// The function one writes on for it.
    pub function: &'static str,
    /// Short heading.
    pub title: Text,
    /// What the player is asked to do.
    pub instruction: Text,
    /// Revealed one at a time, the last one shows almost the solution.
    pub tips: [Text; 3],
    /// Fixed test values, checked right after loading.
    pub(crate) cases: &'static [Case],
    /// Solved only once it also works in flight.
    pub needs_flight: bool,
    /// The building blocks needed for it.
    pub needs: &'static [Topic],
    /// A nudge to think, without code.
    pub approach_hint: Text,
}

/// What a function should answer for certain values.
pub(crate) enum Expect {
    /// Equal to this number within 0.01, `bool` as 0.0 or 1.0.
    Equals(f64),
    /// Below 0.
    Negative,
    /// Above 0.
    Positive,
    /// The object with this index in the list, `None`: none.
    Object(Option<usize>),
    /// A point ahead of the rock, where a round meets it.
    Aim,
    /// The power of an array in W, with this share of the Sun hidden.
    Watts(f64),
    /// A speed for every motor that brings these arrays (turn, Sun) there.
    Motors,
}

/// A rock of a fixed test: where it is, how it flies, how close it passes and when.
#[derive(Clone, Copy, Debug)]
pub(crate) struct TestRock {
    pub position: [f64; 3],
    pub velocity: [f64; 3],
    pub miss: Option<f64>,
    pub time: f64,
}

/// A rock that only matters by its miss and time.
const fn passing(miss: Option<f64>, time: f64) -> TestRock {
    TestRock { position: [2000.0, 0.0, 0.0], velocity: [-100.0, 0.0, 0.0], miss, time }
}

/// A rock to aim at.
const fn flying(position: [f64; 3], velocity: [f64; 3]) -> TestRock {
    TestRock { position, velocity, miss: Some(10.0), time: 10.0 }
}

/// A fixed test list: name and distance in millions of km.
pub(crate) type TestList = &'static [(Text, f64)];

/// A piece of a fixed test: distance, speed, mass and price per tonne.
pub(crate) type TestPiece = [f64; 4];

/// One call: index of the function in the system and its values.
pub(crate) struct Case {
    pub function: usize,
    pub args: [f64; 3],
    /// The list for the scanner, otherwise empty.
    pub list: TestList,
    /// The rocks for the defence, otherwise empty.
    pub rocks: &'static [TestRock],
    /// The arrays to turn: where each points and where the Sun is, otherwise empty.
    pub arrays: &'static [(f64, f64)],
    /// The pieces for the tractor beam, otherwise empty. The arguments are then free and load of
    /// the hold, or distance and note of the memory.
    pub pieces: &'static [TestPiece],
    pub expected: Expect,
}

const fn case(function: usize, a: f64, b: f64, expected: Expect) -> Case {
    Case { function, args: [a, b, 0.0], list: &[], rocks: &[], arrays: &[], pieces: &[], expected }
}

const fn case3(function: usize, a: f64, b: f64, c: f64, expected: Expect) -> Case {
    Case { function, args: [a, b, c], list: &[], rocks: &[], arrays: &[], pieces: &[], expected }
}

const fn list_case(function: usize, list: TestList, expected: Expect) -> Case {
    Case { function, args: [0.0; 3], list, rocks: &[], arrays: &[], pieces: &[], expected }
}

const fn rock_case(function: usize, rocks: &'static [TestRock], expected: Expect) -> Case {
    Case { function, args: [0.0; 3], list: &[], rocks, arrays: &[], pieces: &[], expected }
}

/// Arrays for the motors of chapter 7.
const fn turn_case(arrays: &'static [(f64, f64)]) -> Case {
    Case {
        function: 2,
        args: [0.0; 3],
        list: &[],
        rocks: &[],
        arrays,
        pieces: &[],
        expected: Motors,
    }
}

use Expect::{Aim, Equals, Motors, Negative, Object, Positive, Watts};

/// Tasks of chapter 1.
pub(crate) const EMERGENCY_POWER: [Task; 3] = [
    Task {
        function: "main_switch",
        title: Text::new("Hauptschalter", "Main switch"),
        instruction: Text::new(
            "Das Schiff ist dunkel. Drücke den Punkt (.), ändere in main_switch (Hauptschalter) das false \
                  zu true und speichere mit Cmd+S (Windows und Linux: Strg+S).",
            "The ship is dark. Press the period key (.), change false to true in main_switch, \
            and save with Cmd+S (Windows and Linux: Ctrl+S).",
        ),
        tips: [
            Text::new(
                "Zwischen { und } steht die Antwort der Funktion. Gerade antwortet sie false: Der \
             Schalter ist aus.",
                "The answer of the function goes between { and }. Right now it answers false: the \
                switch is off.",
            ),
            Text::new(
                "Für an und aus kennt Rust die beiden Wörter true und false, klein geschrieben.",
                "For on and off, Rust has the two words true and false, written in lowercase.",
            ),
            Text::new("Ersetze die Zeile false durch: true", "Replace the line false with: true"),
        ],
        cases: &[case(0, 0.0, 0.0, Equals(1.0))],
        needs_flight: false,
        needs: &[ReturnValue, Bool],
        approach_hint: Text::new(
            "Was soll der Schalter antworten, damit Strom fließt: ja oder nein?",
            "What should the switch answer so that power flows: yes or no?",
        ),
    },
    Task {
        function: "time_left",
        title: Text::new("Restzeit", "Time left"),
        instruction: Text::new(
            "time_left (Restzeit) soll ausrechnen, wie viele Stunden die Batterie reicht: charge (Ladung) ist, \
                  was drin ist, consumption (Verbrauch), was je Stunde weggeht.",
            "time_left should work out how many hours the battery will last: charge is what is \
            in it, consumption is what gets used every hour.",
        ),
        tips: [
            Text::new(
                "Beispiel: Sind 12 in der Batterie und 3 gehen je Stunde weg, reicht sie 4 Stunden.",
                "Example: if there are 12 in the battery and 3 get used every hour, it lasts 4 hours.",
            ),
            Text::new(
                "Das ist Teilen. In Rust teilt man mit dem Schrägstrich /.",
                "That is division. In Rust you divide with the slash /.",
            ),
            Text::new("charge / consumption", "charge / consumption"),
        ],
        cases: &[
            case(1, 12.0, 3.0, Equals(4.0)),
            case(1, 10.0, 4.0, Equals(2.5)),
            case(1, 3.0, 2.0, Equals(1.5)),
        ],
        needs_flight: false,
        needs: &[ReturnValue, Arithmetic],
        approach_hint: Text::new(
            "Wie würdest du es im Kopf rechnen, wenn 12 da sind und je Stunde 3 weggehen? \
                 Genau diese Rechnung schreibst du mit den beiden Namen.",
            "How would you work it out in your head with 12 in the battery and 3 used every \
            hour? Write exactly that calculation with the two names.",
        ),
    },
    Task {
        function: "warning",
        title: Text::new("Warnung", "Warning"),
        instruction: Text::new(
            "warning (Warnung) soll true antworten, wenn hours (Stunden, die die \
                  Batterie noch reicht) unter 2 liegt, sonst false.",
            "warning should answer true when hours (how long the battery still lasts) is below \
            2, and false otherwise.",
        ),
        tips: [
            Text::new(
                "Du vergleichst hours mit einer Zahl. Rust will hier eine Kommazahl: 2.0 statt 2.",
                "You compare hours with a number. Rust wants a decimal number here: 2.0 instead of 2.",
            ),
            Text::new(
                "Kleiner als schreibt man <. Ein Vergleich ist selbst schon true oder false, du \
             brauchst nicht einmal ein if.",
                "Less than is written <. A comparison is already true or false by itself, you do not \
                even need an if.",
            ),
            Text::new("hours < 2.0", "hours < 2.0"),
        ],
        cases: &[
            case(2, 0.5, 0.0, Equals(1.0)),
            case(2, 1.9, 0.0, Equals(1.0)),
            case(2, 2.1, 0.0, Equals(0.0)),
            case(2, 8.0, 0.0, Equals(0.0)),
        ],
        needs_flight: false,
        needs: &[Comparison, Float, Bool],
        approach_hint: Text::new(
            "Die Warnung ist eine Ja-Nein-Frage über hours. Wie würdest du sie in \
                 Worten stellen?",
            "The warning is a yes-or-no question about hours. How would you ask it in words?",
        ),
    },
];

/// Tasks of chapter 2.
pub(crate) const MANUAL_CONTROL: [Task; 3] = [
    Task {
        function: "turn",
        title: Text::new("Drehen", "Turning"),
        instruction: Text::new(
            "turn (drehen) soll 1.0 antworten, wenn nur left (links) gedrückt ist, -1.0, wenn nur right (rechts), \
                  und 0.0, wenn keine oder beide gedrückt sind. Danach: Esc, dann A oder D.",
            "turn should answer 1.0 when only left is pressed, -1.0 when only right is pressed, \
            and 0.0 when neither or both are pressed. Then: Esc, then A or D.",
        ),
        tips: [
            Text::new(
                "Mit if, else if und else unterscheidest du drei Fälle.",
                "With if, else if, and else you can tell three cases apart.",
            ),
            Text::new(
                "Am einfachsten zuerst der Fall für 0.0: Er gilt, wenn left == right ist, also \
             beide gedrückt oder beide nicht.",
                "The easiest one first is the case for 0.0: it applies when left == right, so both \
                are pressed or both are not.",
            ),
            Text::new(
                "if left == right { 0.0 } else if left { 1.0 } else { -1.0 }",
                "if left == right { 0.0 } else if left { 1.0 } else { -1.0 }",
            ),
        ],
        cases: &[
            case(0, 1.0, 0.0, Equals(1.0)),
            case(0, 0.0, 1.0, Equals(-1.0)),
            case(0, 0.0, 0.0, Equals(0.0)),
            case(0, 1.0, 1.0, Equals(0.0)),
        ],
        needs_flight: false,
        needs: &[IfElse, ElseIf, Comparison, AndOr, Float],
        approach_hint: Text::new(
            "Schreib dir die vier Möglichkeiten auf: nichts, nur links, nur rechts, \
                 beide. Welche davon bekommen dieselbe Antwort?",
            "Write down the four options: nothing, only left, only right, both. Which of them \
            get the same answer?",
        ),
    },
    Task {
        function: "hold",
        title: Text::new("Anhalten mit H", "Stop with H"),
        instruction: Text::new(
            "hold (halten) soll gegen die Drehung steuern, die turn_rate (Drehrate) nennt, und bei 0.0 nichts tun. Dann zeig es im \
                  Flug: Terminal mit Esc schließen, A etwa eine Sekunde drücken, dann H.",
            "hold should push against the spin that turn_rate reports, and do nothing at 0.0. \
            Then show it in flight: close the terminal with Esc, press A for about one second, \
            then H.",
        ),
        tips: [
            Text::new(
                "Das Vorzeichen von turn_rate sagt die Richtung. Deine Antwort braucht das andere \
             Vorzeichen.",
                "The sign of turn_rate tells you the direction. Your answer needs the opposite sign.",
            ),
            Text::new(
                "Du kannst mit if vergleichen (turn_rate > 0.0) oder einfach turn_rate mit einem Minus \
             davor zurückgeben.",
                "You can compare with if (turn_rate > 0.0), or simply return turn_rate with a minus \
                in front.",
            ),
            Text::new("-turn_rate", "-turn_rate"),
        ],
        cases: &[
            case(1, 5.0, 0.0, Negative),
            case(1, -5.0, 0.0, Positive),
            case(1, 0.5, 0.0, Negative),
            case(1, -0.5, 0.0, Positive),
            case(1, 0.0, 0.0, Equals(0.0)),
        ],
        needs_flight: true,
        needs: &[Sign, IfElse, Comparison],
        approach_hint: Text::new(
            "Das Schiff dreht sich in eine Richtung. In welche müssen die Düsen dann drücken?",
            "The ship is spinning one way. Which way do the thrusters have to push then?",
        ),
    },
    Task {
        function: "throttle",
        title: Text::new("Schubhebel", "Thrust lever"),
        instruction: Text::new(
            "throttle (Schubhebel) soll lever (den Hebel) begrenzen: unter 0.0 gibt es 0.0, über 1.0 gibt es \
                  1.0, dazwischen genau den Wert des Hebels. V und C kannst du nach Esc schon \
                  ausprobieren.",
            "throttle should limit lever: below 0.0 it gives 0.0, above 1.0 it gives 1.0, and in \
            between exactly the value of the lever. You can already try V and C after Esc.",
        ),
        tips: [
            Text::new(
                "Wieder drei Fälle: zu klein, zu groß und passend.",
                "Three cases again: too small, too big, and just right.",
            ),
            Text::new(
                "Der erste Fall: if lever < 0.0 { 0.0 }. Danach kommt else if für zu groß und else \
             für den Rest.",
                "The first case: if lever < 0.0 { 0.0 }. After that comes else if for too big, and \
                else for the rest.",
            ),
            Text::new(
                "if lever < 0.0 { 0.0 } else if lever > 1.0 { 1.0 } else { lever }",
                "if lever < 0.0 { 0.0 } else if lever > 1.0 { 1.0 } else { lever }",
            ),
        ],
        cases: &[
            case(2, -0.5, 0.0, Equals(0.0)),
            case(2, 0.0, 0.0, Equals(0.0)),
            case(2, 0.3, 0.0, Equals(0.3)),
            case(2, 0.8, 0.0, Equals(0.8)),
            case(2, 1.0, 0.0, Equals(1.0)),
            case(2, 1.5, 0.0, Equals(1.0)),
        ],
        needs_flight: false,
        needs: &[IfElse, ElseIf, Comparison, Float],
        approach_hint: Text::new(
            "Es gibt drei Lagen für den Hebel. Was soll in jeder davon herauskommen?",
            "There are three situations for the lever. What should come out in each one?",
        ),
    },
];

/// Tasks of chapter 3, attitude control.
pub const ATTITUDE: [Task; 3] = [
    Task {
        function: "align",
        title: Text::new("Lebenszeichen", "Signs of life"),
        instruction: Text::new(
            "Bring die Nase in Bewegung, auf das Ziel zu. Ändere dazu, was deine Funktion \
                  zurückgibt, speichere und klicke unten eine Richtung an, etwa PROGRAD (ohne \
                  Terminal: Tasten 5 bis 9).",
            "Get the nose moving toward the target. To do that, change what your function \
            returns, save, and click a direction below, for example PROGRADE (without the \
            terminal: keys 5 to 9).",
        ),
        tips: [
            Text::new(
                "Die letzte Zeile der Funktion ist die Kraft deiner Düsen. Bei 0.0 sind sie aus.",
                "The last line of the function is the force of your thrusters. At 0.0 they are off.",
            ),
            Text::new(
                "Probiere eine Zahl zwischen 0.0 und 1.0. Rust will eine Kommazahl, also mit Punkt: \
             1.0 statt 1.",
                "Try a number between 0.0 and 1.0. Rust wants a decimal number, so with a point: 1.0 \
                instead of 1.",
            ),
            Text::new("Ersetze die Zeile 0.0 durch: 0.3", "Replace the line 0.0 with: 0.3"),
        ],
        cases: &[],
        needs_flight: true,
        needs: &[ReturnValue, Float],
        approach_hint: Text::new(
            "Welche Zahl steht gerade in der letzten Zeile, und was tun die Düsen bei \
                 dieser Zahl?",
            "What number is in the last line right now, and what do the thrusters do with that \
            number?",
        ),
    },
    Task {
        function: "shortest_way",
        title: Text::new("Sabotage im Kompass", "Sabotaged compass"),
        instruction: Text::new(
            "Jemand hat shortest_way (kürzester Weg) verändert: Zwei Stellen sind falsch. Geh Zeile für \
                  Zeile mit einem Beispiel durch, etwa 270: Was kommt heraus, was sollte es?",
            "Someone changed shortest_way: two places are wrong. Go line \
                     by line with an example like 270: what comes out, and what should?",
        ),
        tips: [
            Text::new(
                "Nimm auch 170: Der Weg ist kurz genug, es sollte 170 bleiben. Welcher Block läuft \
             bei dir, und was macht er daraus?",
                "Try 170 too: that is short enough and should stay 170. Which \
                 block runs, and what does it do to it?",
            ),
            Text::new(
                "Erst ab der Hälfte des Kreises ist der andere Weg kürzer. Und wer eine ganze Runde \
             zurückdreht, zieht 360 ab.",
                "The other way is only shorter past half a circle. To go back a \
                 full turn, subtract 360.",
            ),
            Text::new(
                "Ersetze den Inhalt durch: if degrees > 180.0 {\n    degrees - 360.0\n} else {\n    \
             degrees\n}",
                "Replace the body with: if degrees > 180.0 {\n    degrees - 360.0\n} else {\n    \
                degrees\n}",
            ),
        ],
        cases: &[
            case(1, 270.0, 0.0, Equals(-90.0)),
            case(1, 350.0, 0.0, Equals(-10.0)),
            case(1, 170.0, 0.0, Equals(170.0)),
            case(1, 180.0, 0.0, Equals(180.0)),
            case(1, 90.0, 0.0, Equals(90.0)),
            case(1, 0.0, 0.0, Equals(0.0)),
        ],
        needs_flight: false,
        needs: &[Debugging, IfElse, Comparison, Arithmetic, Float],
        approach_hint: Text::new(
            "Spiel Computer: Setz eine Zahl für degrees ein und lies Zeile für Zeile. Passt \
                 das Ergebnis zu dem, was der Kompass meint?",
            "Play computer: put a number in for degrees and read line by line. Does the result \
            match what the compass means?",
        ),
    },
    Task {
        function: "align",
        title: Text::new("Anhalten", "Holding still"),
        instruction: Text::new(
            "Dreh zum Ziel und bleib dort stehen: 5 Sekunden lang höchstens 2° daneben \
                  und höchstens 0,5° je Sekunde Drehung. Wähle dafür eine Richtung, die nicht \
                  schon vor der Nase liegt.",
            "Turn to the target and stay there: for 5 seconds, at most 2° off and at most 0.5° \
            of rotation per second. Pick a direction that is not already right in front of the \
            nose.",
        ),
        tips: [
            Text::new(
                "Im Weltraum bremst nichts von selbst. Wer schwungvoll ankommt, fliegt vorbei: Du \
             musst rechtzeitig gegen die Drehung steuern, also mit s.turn_rate rechnen.",
                "Nothing brakes by itself in space. If you arrive too fast, you fly past: you have \
                to push against the spin in time, so use s.turn_rate in your math.",
            ),
            Text::new(
                "Rechne zwei Teile zusammen: Einer zieht zum Ziel (aus s.angle), einer bremst (aus \
             s.turn_rate, mit Minus). Mit let force = ...; merkst du dir das Ergebnis.",
                "Add up two parts: one pulls toward the target (from s.angle), one brakes (from \
                s.turn_rate, with a minus). Use let force = ...; to remember the result.",
            ),
            Text::new(
                "let force = s.angle * 0.1 - s.turn_rate * 0.5;\nforce",
                "let force = s.angle * 0.1 - s.turn_rate * 0.5;\nforce",
            ),
        ],
        cases: &[],
        needs_flight: true,
        needs: &[Fields, Arithmetic, Variable, Semicolon, Float],
        approach_hint: Text::new(
            "Beim Einparken lenkst du zum Ziel und bremst vorher ab. Welcher Messwert \
                 sagt, wohin, und welcher, wie schnell?",
            "When parking, you steer to the target and brake early. Which reading says where, \
            and which says how fast?",
        ),
    },
];

/// Tasks of chapter 4.
pub(crate) const ENGINE: [Task; 3] = [
    Task {
        function: "thrust",
        title: Text::new("Zündung", "Ignition"),
        instruction: Text::new(
            "Gib in thrust (Schub) Schub, speichere, schließe mit Esc und drücke Komma (,) oder unten \
                  den Knopf ZÜNDEN. Geschafft ab 5 m/s; X bricht ab.",
            "Give some thrust in thrust, save, close with Esc, and press the comma key (,) or \
            the Ignite button below. Reach 5 m/s to pass. X stops the burn.",
        ),
        tips: [
            Text::new(
                "Die letzte Zeile ist die Antwort: So viel Schub will dein Programm. Bei 0.0 ist das \
             Triebwerk aus.",
                "The last line is the answer: that is how much thrust your program wants. At 0.0 the \
                engine is off.",
            ),
            Text::new(
                "1.0 ist voller Schub, 0.5 halber. Rust will eine Kommazahl, mit Punkt.",
                "1.0 is full thrust, 0.5 is half. Rust wants a decimal number, with a point.",
            ),
            Text::new("Ersetze die Zeile 0.0 durch: 1.0", "Replace the line 0.0 with: 1.0"),
        ],
        cases: &[],
        needs_flight: true,
        needs: &[ReturnValue, Float],
        approach_hint: Text::new(
            "Die Antwort ist der Schub. Wie viel soll es sein?",
            "The answer is the thrust. How much should it be?",
        ),
    },
    Task {
        function: "mean",
        title: Text::new("Sabotage im Fühler", "Sabotaged sensor"),
        instruction: Text::new(
            "Jemand hat mean (Mittelwert) verändert: Zwei Stellen sind falsch. Geh die Zeile mit \
                  Beispielen durch, etwa 10, 20, 30: Was kommt heraus, was sollte es?",
            "Someone changed mean: two places are wrong. Go through the line with examples, such \
            as 10, 20, 30: what comes out, and what should come out?",
        ),
        tips: [
            Text::new(
                "Der Mittelwert von 10, 20 und 30 ist 20. Rechne die Zeile so, wie Rust sie \
             rechnet: Punkt vor Strich.",
                "The mean of 10, 20, and 30 is 20. Work out the line the way Rust does: multiply and \
                divide come before plus and minus.",
            ),
            Text::new(
                "Kommt jeder der drei Fühler genau einmal vor? Und was wird durch 3 geteilt, alles \
             oder nur ein Teil? Was in ( ) steht, wird zuerst gerechnet.",
                "Does each of the three sensors appear exactly once? And what gets divided by 3, all \
                of it or only one part? Whatever is in ( ) is calculated first.",
            ),
            Text::new(
                "Ersetze die Zeile durch: (a + b + c) / 3.0",
                "Replace the line with: (a + b + c) / 3.0",
            ),
        ],
        cases: &[
            case3(1, 10.0, 20.0, 30.0, Equals(20.0)),
            case3(1, 30.0, 20.0, 10.0, Equals(20.0)),
            case3(1, 6.0, 6.0, 9.0, Equals(7.0)),
        ],
        needs_flight: false,
        needs: &[Debugging, Arithmetic, Brackets, Float],
        approach_hint: Text::new(
            "Wie rechnest du im Kopf den Durchschnitt von drei Zahlen? Vergleich deine \
                 Schritte mit dem, was in der Zeile steht.",
            "How do you work out the average of three numbers in your head? Compare your steps \
            with what the line does.",
        ),
    },
    Task {
        function: "thrust",
        title: Text::new("Nicht überhitzen", "Do not overheat"),
        instruction: Text::new(
            "Das Ziel ist weit, voller Schub überhitzt. Komm ohne Schutzabschaltung an und \
                  gib am Ziel wieder 0.0 (Komma zündet).",
            "The goal is far away, and full thrust overheats. Get there without an emergency \
            shutdown, and return 0.0 again at the goal (comma ignites).",
        ),
        tips: [
            Text::new(
                "Ist e.temperature hoch, nimm Schub zurück, etwa 0.7. Ab e.goal gibst du 0.0: \
             Vergleiche dazu e.speed mit e.goal.",
                "If e.temperature is high, ease off the thrust, for example to 0.7. From e.goal on, \
                you return 0.0: compare e.speed with e.goal for that.",
            ),
            Text::new(
                "Mit && (und) prüfst du zwei Dinge: noch nicht am Ziel und noch kühl. „Noch kühl?“ \
             passt in eine eigene kleine Funktion.",
                "With && (and) you check two things: not at the goal yet, and still cool. The \
                question \"still cool?\" fits into a small function of its own.",
            ),
            Text::new(
                "Ersetze den Inhalt durch: fn cool(e: &Engine) -> bool { e.temperature < 900.0 }\n\
             if e.speed < e.goal && cool(e) { 1.0 }\n\
             else if e.speed < e.goal { 0.6 }\n\
             else { 0.0 }",
                "Replace the body with: fn cool(e: &Engine) -> bool { e.temperature < 900.0 }\nif \
                e.speed < e.goal && cool(e) { 1.0 }\nelse if e.speed < e.goal { 0.6 }\nelse { 0.0 }",
            ),
        ],
        cases: &[],
        needs_flight: true,
        needs: &[Fields, IfElse, ElseIf, AndOr, OwnFunction, Comparison, Float],
        approach_hint: Text::new(
            "Voller Schub heizt stark, weniger Schub heizt weniger. Bei welcher \
                 Temperatur willst du zurücknehmen?",
            "Full thrust heats a lot, less thrust heats less. At what temperature do you want to \
            ease off?",
        ),
    },
];

const EARTH: Text = Text::new("Erde", "Earth");
const MOON: Text = Text::new("Mond", "Moon");
const MARS: Text = Text::new("Mars", "Mars");
const VENUS: Text = Text::new("Venus", "Venus");
const COMET: Text = Text::new("Komet", "Comet");
const SATURN: Text = Text::new("Saturn", "Saturn");
const PROBE: Text = Text::new("Sonde", "Probe");
const A: Text = Text::new("A", "A");
const B: Text = Text::new("B", "B");
const C: Text = Text::new("C", "C");
const THREE_BODIES: TestList = &[(EARTH, 0.04), (MOON, 0.35), (MARS, 78.0)];
const REVERSED: TestList = &[(MARS, 78.0), (MOON, 0.35), (EARTH, 0.04)];
const NEAREST_IN_MIDDLE: TestList = &[(VENUS, 40.0), (COMET, 2.5), (SATURN, 1280.0)];
const SINGLE: TestList = &[(MOON, 0.35)];
const ON_THE_LIMIT: TestList = &[(PROBE, 1.0)];
const FIVE: TestList = &[(EARTH, 0.5), (A, 0.1), (B, 3.0), (MOON, 0.9), (C, 9.0)];

/// Tasks of chapter 5.
pub(crate) const SCANNER: [Task; 3] = [
    Task {
        function: "count",
        title: Text::new("Wie viele?", "How many?"),
        instruction: Text::new(
            "count (Anzahl) soll sagen, wie viele Objekte in der Liste stehen. Eine Liste weiß \
                  selbst, wie lang sie ist.",
            "count should say how many objects are in the list. A list knows its own length.",
        ),
        tips: [
            Text::new(
                "Du fragst die Liste selbst: erst ihr Name, dann ein Punkt, dann die Frage.",
                "You ask the list itself: first its name, then a dot, then the question.",
            ),
            Text::new(
                "Länge heißt auf Englisch length, in Rust kurz len. Dahinter gehören ( ).",
                "In Rust, length is called len for short. It is followed by ( ).",
            ),
            Text::new(
                "Ersetze die Zeile 0 durch: objects.len()",
                "Replace the line 0 with: objects.len()",
            ),
        ],
        cases: &[
            list_case(0, THREE_BODIES, Equals(3.0)),
            list_case(0, SINGLE, Equals(1.0)),
            list_case(0, &[], Equals(0.0)),
            list_case(0, FIVE, Equals(5.0)),
        ],
        needs_flight: false,
        needs: &[List, ReturnValue],
        approach_hint: Text::new(
            "Du musst nicht selbst zählen. Was kann man eine Liste direkt fragen?",
            "You do not have to count yourself. What can you ask a list directly?",
        ),
    },
    Task {
        function: "nearby",
        title: Text::new("In der Nähe", "Close by"),
        instruction: Text::new(
            "nearby (in der Nähe) zählt die Objekte mit distance (Abstand) unter 1.0 \
                  Millionen Kilometern. Geh die Liste mit for durch.",
            "nearby counts the objects whose distance is below 1.0 million kilometers. Go \
            through the list with for.",
        ),
        tips: [
            Text::new(
                "Du brauchst einen Zähler (counter), der bei 0 beginnt: let mut counter = 0; Am Ende ist er \
             die Antwort.",
                "You need a counter that starts at 0: let mut counter = 0; At the end it is the \
                answer.",
            ),
            Text::new(
                "for object in objects { } geht die Liste durch. Darin fragst du mit if nach \
             object.distance. counter += 1; zählt eins dazu.",
                "for object in objects { } goes through the list. Inside, you use if to ask about \
                object.distance. counter += 1; adds one.",
            ),
            Text::new(
                "Ersetze die Zeile 0 durch: let mut counter = 0;\nfor object in objects {\n    if \
             object.distance < 1.0 {\n        counter += 1;\n    }\n}\ncounter",
                "Replace the line 0 with: let mut counter = 0;\nfor object in objects {\n    if \
                object.distance < 1.0 {\n        counter += 1;\n    }\n}\ncounter",
            ),
        ],
        cases: &[
            list_case(1, THREE_BODIES, Equals(2.0)),
            list_case(1, ON_THE_LIMIT, Equals(0.0)),
            list_case(1, SINGLE, Equals(1.0)),
            list_case(1, &[], Equals(0.0)),
            list_case(1, FIVE, Equals(3.0)),
        ],
        needs_flight: false,
        needs: &[List, Loops, Variable, Mut, IfElse, Fields, Comparison, Float],
        approach_hint: Text::new(
            "Stell dir vor, du gehst einen Zettel Zeile für Zeile durch und machst Striche. \
                 Wann machst du einen Strich?",
            "Imagine going through a note line by line and making tally marks. When do you make \
            a mark?",
        ),
    },
    Task {
        function: "nearest",
        title: Text::new("Das nächste", "The nearest one"),
        instruction: Text::new(
            "nearest liefert das nächste object als Some(object), sonst None.",
            "nearest gives the closest as Some(object), else None.",
        ),
        tips: [
            Text::new(
                "Merk dir das bisher nächste Objekt und seinen Abstand. Kommt ein näheres, tausch \
             beides aus.",
                "Remember the closest object so far and its distance. When a closer one shows up, \
                swap both.",
            ),
            Text::new(
                "Vor der Schleife: let mut closest = None; (das nächste) und let mut smallest = \
             f64::INFINITY; (mehr als jeder Abstand).",
                "Before the loop: let mut closest = None; (the nearest one) and let mut smallest = \
                f64::INFINITY; (more than any distance).",
            ),
            Text::new(
                "Ersetze die Zeile None durch: let mut closest = None;\nlet mut smallest = \
             f64::INFINITY;\nfor object in objects {\n    if object.distance < smallest {\n        \
             smallest = object.distance; closest = Some(object);\n    }\n}\nclosest",
                "Replace the line None with: let mut closest = None;\nlet mut smallest = \
                f64::INFINITY;\nfor object in objects {\n    if object.distance < smallest {\n        \
                smallest = object.distance; closest = Some(object);\n    }\n}\nclosest",
            ),
        ],
        cases: &[
            list_case(2, THREE_BODIES, Object(Some(0))),
            list_case(2, REVERSED, Object(Some(2))),
            list_case(2, NEAREST_IN_MIDDLE, Object(Some(1))),
            list_case(2, SINGLE, Object(Some(0))),
            list_case(2, &[], Object(None)),
        ],
        needs_flight: false,
        needs: &[List, Loops, Optional, Variable, Mut, IfElse, Fields, Comparison],
        approach_hint: Text::new(
            "Du suchst den kleinsten Wert auf einem Zettel, den du nur einmal lesen darfst. \
                 Was musst du dir dabei merken?",
            "You are looking for the smallest value on a note you may read only once. What do \
            you have to remember on the way?",
        ),
    },
];

const NEAR: &[TestRock] = &[passing(Some(10.0), 20.0)];
const CLOSE: &[TestRock] = &[passing(Some(45.0), 20.0)];
const BESIDE: &[TestRock] = &[passing(Some(80.0), 20.0)];
const FAR_OFF: &[TestRock] = &[passing(Some(600.0), 20.0)];
const LEAVING: &[TestRock] = &[passing(None, 0.0)];
const MIXED: &[TestRock] = &[
    passing(Some(300.0), 5.0),
    passing(Some(10.0), 40.0),
    passing(Some(5.0), 20.0),
    passing(Some(20.0), 30.0),
];
const SOONEST_FIRST: &[TestRock] = &[passing(Some(10.0), 8.0), passing(Some(10.0), 25.0)];
const SOONEST_LAST: &[TestRock] =
    &[passing(Some(10.0), 30.0), passing(Some(10.0), 20.0), passing(Some(10.0), 10.0)];
const NONE_COMING: &[TestRock] = &[passing(Some(400.0), 3.0), passing(None, 0.0)];
const ONE_LEAVING: &[TestRock] = &[passing(None, 0.0), passing(Some(20.0), 12.0)];
const SIDEWAYS: &[TestRock] = &[flying([3000.0, 0.0, 0.0], [0.0, 150.0, 0.0])];
const DOWNWARDS: &[TestRock] = &[flying([0.0, -3000.0, 0.0], [0.0, 0.0, -100.0])];
const APPROACHING: &[TestRock] = &[flying([600.0, 800.0, 0.0], [-30.0, 0.0, 60.0])];
const STILL: &[TestRock] = &[flying([0.0, 0.0, 1500.0], [0.0, 0.0, 0.0])];

/// Tasks of chapter 6.
pub(crate) const DEFENCE: [Task; 3] = [
    Task {
        function: "on_course",
        title: Text::new("Auf Kurs?", "On course?"),
        instruction: Text::new(
            "on_course (auf Kurs) soll true antworten, wenn der Brocken näher als 50 m am Schiff \
                  vorbeikommt. Ist miss None, kommt er nie näher: dann false.",
            "on_course should answer true when the rock passes the ship closer than 50 m. If miss \
            is None, it never gets closer: then false.",
        ),
        tips: [
            Text::new(
                "miss ist keine Zahl, sondern eine Schachtel (Option). Mit einer Zahl vergleichen \
             kannst du erst, was darin liegt.",
                "miss is not a number but a box (Option). You can only compare what is inside it \
             with a number.",
            ),
            Text::new(
                "match r.miss { } öffnet die Schachtel. Darin stehen zwei Zeilen: eine für \
             Some(m), die mit m vergleicht, und eine für None.",
                "match r.miss { } opens the box. It has two lines inside: one for Some(m), which \
             compares with m, and one for None.",
            ),
            Text::new(
                "Ersetze die Zeile false durch: match r.miss {\n    Some(m) => m < 50.0,\n    None \
             => false,\n}",
                "Replace the line false with: match r.miss {\n    Some(m) => m < 50.0,\n    None \
             => false,\n}",
            ),
        ],
        cases: &[
            rock_case(0, NEAR, Equals(1.0)),
            rock_case(0, CLOSE, Equals(1.0)),
            rock_case(0, BESIDE, Equals(0.0)),
            rock_case(0, FAR_OFF, Equals(0.0)),
            rock_case(0, LEAVING, Equals(0.0)),
        ],
        needs_flight: false,
        needs: &[Match, Optional, Comparison, Fields, Float],
        approach_hint: Text::new(
            "Der Scanner sagt nicht immer, wie knapp es wird. Was soll gelten, wenn die \
                 Schachtel leer ist, und was, wenn eine Zahl darin liegt?",
            "The scanner does not always say how close it gets. What should count when the box \
            is empty, and what when there is a number inside?",
        ),
    },
    Task {
        function: "most_urgent",
        title: Text::new("Sabotage an der Zielwahl", "Sabotaged targeting"),
        instruction: Text::new(
            "most_urgent (am dringendsten) wurde verfälscht: Zwei Stellen sind falsch. Gesucht ist \
                  der Platz des Brockens auf Kurs, der zuerst da ist, oder None.",
            "most_urgent has been sabotaged: two places are wrong. Wanted is the place of the rock \
            on course that gets here first, or None.",
        ),
        tips: [
            Text::new(
                "Spiel Computer mit zwei Brocken, beide auf Kurs, time 30 und 10. Was steht am \
             Ende in best?",
                "Play computer with two rocks, both on course, time 30 and 10. What is in best at \
             the end?",
            ),
            Text::new(
                "Sieh dir zwei Stellen an: Womit beginnt die Suche nach dem Kleinsten, und müssen \
             beide Bedingungen zugleich gelten? Gib report!(\"{}\", index) aus, wenn du sehen \
             willst, was passiert.",
                "Look at two places: what does the search for the smallest start with, and must \
             both conditions hold at once? Use report!(\"{}\", index) to see what happens.",
            ),
            Text::new(
                "soonest beginnt bei f64::INFINITY, und statt || (oder) muss && (und) stehen. \
             Ersetze die beiden Zeilen durch: let mut soonest = f64::INFINITY;\nif on_course(r) \
             && r.time < soonest {",
                "soonest starts at f64::INFINITY, and && (and) has to stand in place of || (or). \
             Replace the two lines with: let mut soonest = f64::INFINITY;\nif on_course(r) \
             && r.time < soonest {",
            ),
        ],
        cases: &[
            rock_case(1, MIXED, Object(Some(2))),
            rock_case(1, SOONEST_FIRST, Object(Some(0))),
            rock_case(1, SOONEST_LAST, Object(Some(2))),
            rock_case(1, ONE_LEAVING, Object(Some(1))),
            rock_case(1, NONE_COMING, Object(None)),
            rock_case(1, &[], Object(None)),
        ],
        needs_flight: false,
        needs: &[Debugging, Index, Loops, AndOr, Comparison, IfElse, Variable, Mut, Optional],
        approach_hint: Text::new(
            "Geh die Schleife mit zwei Brocken durch. Wann darf best sich ändern, und wann \
                 nicht?",
            "Walk through the loop with two rocks. When is best allowed to change, and when not?",
        ),
    },
    Task {
        function: "aim",
        title: Text::new("Vorhalten", "Aim ahead"),
        instruction: Text::new(
            "aim (zielen) soll den Punkt liefern, an dem der Brocken ist, wenn das Geschoss \
                  ankommt. Rechne t aus und ergänze x, y und z. Danach die Probe: Shift+B.",
            "aim should give the point where the rock will be when the round arrives. Work out t \
            and complete x, y and z. Then the trial: Shift+B.",
        ),
        tips: [
            Text::new(
                "Erst die Flugzeit: Wie lange braucht ein Geschoss mit SHOT_SPEED für die \
             Entfernung r.distance?",
                "First the time of flight: how long does a round with SHOT_SPEED need for the \
             distance r.distance?",
            ),
            Text::new(
                "let t = r.distance / SHOT_SPEED; Dann jede Zeile: wo er jetzt ist, plus wie er \
             fliegt mal t.",
                "let t = r.distance / SHOT_SPEED; Then every line: where it is now, plus how it \
             flies times t.",
            ),
            Text::new(
                "Mach es bei y und z genauso wie bei x. Ersetze die Zeilen von let t und x durch: \
             let t = r.distance / SHOT_SPEED;\nx: r.position.x + r.velocity.x * t,",
                "Do y and z just like x. Replace the lines of let t and x with: let t = \
             r.distance / SHOT_SPEED;\nx: r.position.x + r.velocity.x * t,",
            ),
        ],
        cases: &[
            rock_case(2, SIDEWAYS, Aim),
            rock_case(2, DOWNWARDS, Aim),
            rock_case(2, APPROACHING, Aim),
            rock_case(2, STILL, Aim),
        ],
        needs_flight: true,
        needs: &[Struct, Fields, Arithmetic, Variable, Float],
        approach_hint: Text::new(
            "Ein Ball, der an dir vorbeirollt: Du wirfst nicht dorthin, wo er ist. Wohin \
                 dann, und wovon hängt das ab?",
            "A ball rolling past: you do not throw to where it is. Where then, and what does it \
            depend on?",
        ),
    },
];

/// The functions of chapter 7 are checked by `solar.rs` of this crate with these values.
pub(crate) const SOLAR: [Task; 3] = [
    Task {
        function: "may_open",
        title: Text::new("Auf oder zu?", "Open or fold?"),
        instruction: Text::new(
            "may_open (darf offen sein) sagt, ob die Solarzellen draußen sein sollen: true im \
                  freien Flug und bei sanftem Schub (g höchstens 0.05), sonst false. Nimm match.",
            "may_open says whether the solar arrays should be out: true while cruising and \
            with gentle thrust (g at most 0.05), false otherwise. Use match.",
        ),
        tips: [
            Text::new(
                "match s { } fragt, welcher Fall s gerade ist.",
                "match s { } asks which case s is.",
            ),
            Text::new(
                "Eine Zeile je Fall: Situation::Cruise => true, und Situation::Thrust(g) => mit \
             einem Vergleich.",
                "One line per case: Situation::Cruise => true, and Situation::Thrust(g) => with \
             a comparison.",
            ),
            Text::new(
                "Ersetze die Zeile false durch: match s {\n    Situation::Cruise => true,\n    \
             Situation::Thrust(g) => g <= 0.05,\n    _ => false,\n}",
                "Replace the line false with: match s {\n    Situation::Cruise => true,\n    \
             Situation::Thrust(g) => g <= 0.05,\n    _ => false,\n}",
            ),
        ],
        cases: &[
            case(0, 0.0, 0.0, Equals(1.0)),
            case(0, 2.0, 0.0, Equals(0.0)),
            case(0, 3.0, 0.0, Equals(0.0)),
            case(0, 1.0, 0.3, Equals(0.0)),
            case(0, 1.0, 1.0, Equals(0.0)),
            case(0, 1.0, 0.01, Equals(1.0)),
            case(0, 1.0, 0.05, Equals(1.0)),
        ],
        needs_flight: false,
        needs: &[Enum, Match, Comparison, Bool, Float],
        approach_hint: Text::new(
            "Geh die vier Fälle einzeln durch: Wo stören ausgefahrene Flügel aus Glas? Nur bei \
                 einem hängt die Antwort von einer Zahl ab.",
            "Go through the four cases one by one: where would big glass panels be in the way? \
            Only in one does the answer depend on a number.",
        ),
    },
    Task {
        function: "power",
        title: Text::new("Wie viel Strom?", "How much power?"),
        instruction: Text::new(
            "power (Leistung) rechnet aus, wie viel Watt ein Feld liefert: CELL_POWER mal Fläche \
                  mal cos vom Winkel, durch den Abstand hoch 2. Im Schatten weniger, von hinten 0.",
            "power works out how many watts one array gives: CELL_POWER times area times cos \
            of the angle, divided by the distance squared. Less in shadow, 0 from behind.",
        ),
        tips: [
            Text::new(
                "Rechne Schritt für Schritt und merk dir Zwischenwerte mit let. Die Werte holst du \
             mit dem Punkt: self.area, self.angle, sun.distance, sun.shadow.",
                "Work step by step and keep values in between with let. You get the values with a \
             dot: self.area, self.angle, sun.distance, sun.shadow.",
            ),
            Text::new(
                "Der Anteil, den der Winkel übrig lässt: self.angle.to_radians().cos().max(0.0). \
             Im Schatten bleibt 1.0 - sun.shadow übrig.",
                "The share the angle leaves: self.angle.to_radians().cos().max(0.0). Of the \
             sunlight, 1.0 - sun.shadow is left.",
            ),
            Text::new(
                "Ersetze die Zeile 0.0 durch: let facing = self.angle.to_radians().cos().max(0.0);\n\
             let square = sun.distance * sun.distance;\n\
             CELL_POWER * self.area * facing / square * (1.0 - sun.shadow)",
                "Replace the line 0.0 with: let facing = self.angle.to_radians().cos().max(0.0);\n\
             let square = sun.distance * sun.distance;\n\
             CELL_POWER * self.area * facing / square * (1.0 - sun.shadow)",
            ),
        ],
        cases: &[
            case3(1, 233.0, 0.0, 1.0, Watts(0.0)),
            case3(1, 200.0, 60.0, 1.0, Watts(0.0)),
            case3(1, 233.0, 30.0, 2.0, Watts(0.0)),
            case3(1, 233.0, 120.0, 1.0, Watts(0.0)),
            case3(1, 100.0, 45.0, 1.5, Watts(0.5)),
            case3(1, 233.0, 0.0, 1.0, Watts(1.0)),
        ],
        needs_flight: false,
        needs: &[Method, Fields, Arithmetic, Variable, Float],
        approach_hint: Text::new(
            "Vier Dinge verändern den Strom: die Fläche, wie schräg das Licht fällt, wie weit die \
                 Sonne ist und wie viel davon verdeckt ist. Was tut jedes?",
            "Four things change the power: the area, how slanted the light falls, how far the Sun \
            is and how much of it is hidden. What does each one do?",
        ),
    },
    Task {
        function: "steer",
        title: Text::new("Zur Sonne drehen", "Turn to the Sun"),
        instruction: Text::new(
            "steer (steuern) setzt für jedes Feld array.motor: zur Sonne hin, auf dem kurzen Weg, \
                  höchstens MOTOR_MAX, und 0.0, wenn es schon passt. Danach die Übung: Taste T.",
            "steer sets array.motor for every array: toward the Sun, the short way, at most \
            MOTOR_MAX, and 0.0 when it already fits. Then the exercise: the T key.",
        ),
        tips: [
            Text::new(
                "Erst für ein Feld: Wie weit ist es von turn bis sun? Ist dieser Weg positiv, dreht \
             der Motor positiv. Dann mit for für alle.",
                "First for one array: how far is it from turn to sun? If that way is positive, the \
             motor turns positive. Then for all with for.",
            ),
            Text::new(
                "for array in arrays { } geht alle durch. Darin: let way = shortest(array.sun - \
             array.turn); und dann array.motor = ..., mit way.clamp(-MOTOR_MAX, MOTOR_MAX).",
                "for array in arrays { } goes through them all. Inside: let way = \
             shortest(array.sun - array.turn); then array.motor = ..., with \
             way.clamp(-MOTOR_MAX, MOTOR_MAX).",
            ),
            Text::new(
                "Ersetze die Kommentarzeile durch: for array in arrays {\n    let way = \
             shortest(array.sun - array.turn);\n    array.motor = way.clamp(-MOTOR_MAX, \
             MOTOR_MAX);\n}",
                "Replace the comment line with: for array in arrays {\n    let way = \
             shortest(array.sun - array.turn);\n    array.motor = way.clamp(-MOTOR_MAX, \
             MOTOR_MAX);\n}",
            ),
        ],
        cases: &[
            turn_case(&[(0.0, 90.0), (0.0, -90.0), (10.0, 10.0)]),
            turn_case(&[(0.0, 120.0), (0.0, -60.0), (-90.0, 0.0)]),
            turn_case(&[(170.0, -170.0), (-170.0, 170.0)]),
            turn_case(&[(40.0, 41.0), (-40.0, -41.0)]),
        ],
        needs_flight: true,
        needs: &[MutBorrow, Loops, Fields, OwnFunction, Arithmetic, Sign, Variable],
        approach_hint: Text::new(
            "Jedes Feld steht bei turn und will zu sun. In welche Richtung, und wie schnell, \
                 wenn es fast da ist?",
            "Every array is at turn and wants to get to sun. Which way, and how fast when it is \
            nearly there?",
        ),
    },
];

/// A call of the tractor beam's functions: pieces and two numbers.
const fn piece_case(
    function: usize,
    pieces: &'static [TestPiece],
    a: f64,
    b: f64,
    expected: Expect,
) -> Case {
    Case { function, args: [a, b, 0.0], list: &[], rocks: &[], arrays: &[], pieces, expected }
}

const NEAR_AND_SLOW: &[TestPiece] = &[[200.0, 0.5, 1.0, 90.0], [80.0, 0.5, 1.0, 90.0]];
const NEAREST_TOO_FAST: &[TestPiece] =
    &[[50.0, 6.0, 1.0, 90.0], [300.0, 0.5, 1.0, 90.0], [120.0, 1.5, 1.0, 40.0]];
const ALL_TOO_FAST: &[TestPiece] = &[[60.0, 4.0, 1.0, 90.0], [90.0, 12.0, 1.0, 90.0]];
const NO_PIECES: &[TestPiece] = &[];
const LAST_NEAREST: &[TestPiece] =
    &[[390.0, 0.2, 1.0, 90.0], [250.0, 0.2, 1.0, 90.0], [20.0, 0.2, 1.0, 90.0]];
const FAR_AT_REST: &[TestPiece] = &[[300.0, 0.0, 1.0, 90.0]];
const CLOSE_AND_FAST: &[TestPiece] = &[[10.0, 8.0, 1.0, 90.0]];
const ICE: &[TestPiece] = &[[100.0, 0.5, 1.0, 40.0]];
const ORE: &[TestPiece] = &[[100.0, 0.5, 1.0, 90.0]];
const HEAVY_ORE: &[TestPiece] = &[[100.0, 0.5, 2.0, 90.0]];

/// Tasks of chapter 8.
pub(crate) const TRACTOR: [Task; 3] = [
    Task {
        function: "choose",
        title: Text::new("Das nächste Stück", "The nearest piece"),
        instruction: Text::new(
            "choose (wählen) nennt den Platz des nächsten Stücks, das langsam genug ist (speed \
             unter SLOW), sonst None.",
            "choose names the place of the nearest piece that is slow enough (speed below SLOW), \
             otherwise None.",
        ),
        tips: [
            Text::new(
                "Merk dir den besten Platz: let mut best = None; und prüfe jedes Stück.",
                "Keep the best place: let mut best = None; and check every piece.",
            ),
            Text::new(
                "Merk dir auch die kleinste Entfernung, am Anfang RANGE.",
                "Keep the smallest distance too, RANGE to begin with.",
            ),
            Text::new(
                "Ersetze die Zeile None durch: let mut best = None;\nlet mut near = RANGE;\nfor (i, p) \
                 in pieces.iter().enumerate() {\n    if p.speed < SLOW && p.distance \
                 < near {\n        (best, near) = (Some(i), p.distance);\n    }\n}\nbest",
                "Replace the line None with: let mut best = None;\nlet mut near = RANGE;\nfor (i, p) in \
                 pieces.iter().enumerate() {\n    if p.speed < SLOW && p.distance < \
                 near {\n        (best, near) = (Some(i), p.distance);\n    }\n}\nbest",
            ),
        ],
        cases: &[
            piece_case(0, NEAR_AND_SLOW, 0.0, 0.0, Object(Some(1))),
            piece_case(0, NEAREST_TOO_FAST, 0.0, 0.0, Object(Some(2))),
            piece_case(0, ALL_TOO_FAST, 0.0, 0.0, Object(None)),
            piece_case(0, NO_PIECES, 0.0, 0.0, Object(None)),
            piece_case(0, LAST_NEAREST, 0.0, 0.0, Object(Some(2))),
        ],
        needs_flight: false,
        needs: &[List, Loops, Index, Optional, Struct, IfElse, Comparison, AndOr, Mut, Variable],
        approach_hint: Text::new(
            "Geh die Liste Stück für Stück durch. Was musst du dir merken, um am Ende das nächste \
             nennen zu können?",
            "Go through the list piece by piece. What do you have to keep in mind to name the \
             nearest at the end?",
        ),
    },
    Task {
        function: "pull",
        title: Text::new("Rechtzeitig bremsen", "Brake in time"),
        instruction: Text::new(
            "pull (ziehen) sagt, wie stark der Strahl zieht, -1.0 bis 1.0. Das Stück soll \
             ankommen, ohne abzuprallen. Danach die Probe: Shift+B.",
            "pull says how hard the beam pulls, -1.0 to 1.0. The piece should arrive without \
             bouncing off. Then the trial: Shift+B.",
        ),
        tips: [
            Text::new(
                "Weit weg darf es schnell sein, nah muss es langsam sein. Rechne eine \
                 Wunschgeschwindigkeit aus der Entfernung und vergleiche sie mit der echten.",
                "Far away it may be fast, close by it has to be slow. Work out a wanted speed from \
                 the distance and compare it with the real one.",
            ),
            Text::new(
                "let closing = (memory.distance - p.distance) / STEP; dann memory.distance = \
                 p.distance; Gewünscht zum Beispiel: (p.distance / 8.0).clamp(1.0, 12.0).",
                "let closing = (memory.distance - p.distance) / STEP; then memory.distance = \
                 p.distance; wanted, for example: (p.distance / 8.0).clamp(1.0, 12.0).",
            ),
            Text::new(
                "Ersetze die Zeile 1.0 durch: let closing = (memory.distance - p.distance) / \
                 STEP;\nmemory.distance = p.distance;\nlet wanted = (p.distance / 8.0).clamp(1.0, \
                 12.0);\n(wanted - closing).clamp(-1.0, 1.0)",
                "Replace the line 1.0 with: let closing = (memory.distance - p.distance) / \
                 STEP;\nmemory.distance = p.distance;\nlet wanted = (p.distance / 8.0).clamp(1.0, \
                 12.0);\n(wanted - closing).clamp(-1.0, 1.0)",
            ),
        ],
        cases: &[
            piece_case(1, FAR_AT_REST, 300.0, 0.0, Positive),
            piece_case(1, CLOSE_AND_FAST, 11.0, 0.0, Negative),
        ],
        needs_flight: true,
        needs: &[MutBorrow, Variable, Arithmetic, Fields, Sign, Float],
        approach_hint: Text::new(
            "Volle Kraft die ganze Zeit endet mit einem Knall. Wie schnell darf es bei 100 m \
             sein, wie schnell bei 5 m?",
            "Full force all the way ends with a bang. How fast may it be at 100 m, how fast at \
             5 m?",
        ),
    },
    Task {
        function: "worth_it",
        title: Text::new("Lohnt sich das?", "Is it worth it?"),
        instruction: Text::new(
            "worth_it (lohnt sich) wählt bei fast vollem Frachtraum die falschen Stücke. Zwei \
             Stellen sind falsch: Finde sie.",
            "worth_it picks the wrong pieces when the hold is nearly full. Two places are wrong: \
             find them.",
        ),
        tips: [
            Text::new(
                "Rechne ein Beispiel von Hand: 5 t frei, 55 t an Bord, ein Stück Eis. Ist \
                 nearly_full true? Was kommt heraus?",
                "Work an example by hand: 5 t free, 55 t on board, a piece of ice. Is nearly_full \
                 true? What comes out?",
            ),
            Text::new(
                "Fast voll heißt: wenig frei, nicht wenig an Bord. Und lohnt sich ein Stück eher, \
                 wenn es viel oder wenig wert ist?",
                "Nearly full means little room, not little on board. And is a piece more worth it \
                 when it is worth much or little?",
            ),
            Text::new(
                "Ersetze die letzten zwei Zeilen durch: let nearly_full = hold.free < 10.0;\n\
                 !nearly_full || p.value() >= 80.0 * p.mass",
                "Replace the last two lines with: let nearly_full = hold.free < 10.0;\n\
                 !nearly_full || p.value() >= 80.0 * p.mass",
            ),
        ],
        cases: &[
            piece_case(2, ICE, 40.0, 20.0, Equals(1.0)),
            piece_case(2, ORE, 5.0, 55.0, Equals(1.0)),
            piece_case(2, ICE, 5.0, 55.0, Equals(0.0)),
            piece_case(2, ICE, 55.0, 5.0, Equals(1.0)),
            piece_case(2, HEAVY_ORE, 1.5, 58.5, Equals(0.0)),
        ],
        needs_flight: false,
        needs: &[
            Debugging, IfElse, Bool, Comparison, AndOr, Method, Fields, Variable, Arithmetic, Float,
        ],
        approach_hint: Text::new(
            "Lies jede Zeile als Satz und prüfe, ob er zur Beschreibung oben passt.",
            "Read every line as a sentence and check whether it fits the description above.",
        ),
    },
];

/// Turn rate toward the target from which the nose noticeably moves, in °/s.
const SIGN_OF_LIFE: f64 = 1.0;
/// "Holding still": at most this far off the target, in degrees.
const HOLD_ANGLE: f64 = 2.0;
/// "Holding still": at most this turn rate, in °/s.
const HOLD_RATE: f64 = 0.5;
/// "Holding still": for this long, in s.
const HOLD_TIME: f64 = 5.0;
/// Before the calm series the target must have been this far off (degrees) or
/// the ship must have turned this fast (°/s), otherwise there was nothing to
/// stop.
const APPROACH: f64 = 5.0;
const APPROACH_RATE: f64 = 1.0;
/// Larger gaps between readings interrupt the series, in s.
const MAX_SAMPLE_GAP: f64 = 1.5;

/// Progress of the three attitude tasks and the state of their flight checks.
#[derive(Clone, Debug, Default)]
pub struct Check {
    solved: [bool; 3],
    approached: bool,
    /// Start and latest reading of the calm series.
    calm_since: Option<(f64, f64)>,
}

impl Check {
    /// Continue with the saved progress.
    pub fn resume(solved: [bool; 3]) -> Self {
        Self { solved, ..Self::default() }
    }

    /// Which of the three tasks are solved.
    pub fn progress(&self) -> [bool; 3] {
        self.solved
    }

    /// For the task with fixed test values.
    pub(crate) fn solve(&mut self, number: usize) {
        self.solved[number] = true;
    }

    /// One reading: flight time in s, angle in °, turn rate in °/s, and whether
    /// the aiming aid is on. Without the aid any attempt under way is dropped.
    pub fn feed(&mut self, time_at: f64, angle: f64, turn_rate: f64, assist_on: bool) {
        if !assist_on {
            self.approached = false;
            self.calm_since = None;
            return;
        }
        // Positive: the nose is turning toward the target.
        let closing_rate = turn_rate * angle.signum();
        // Close to 180° both directions are equally good.
        let sideways = (1.0..175.0).contains(&angle.abs());
        if sideways && closing_rate >= SIGN_OF_LIFE {
            self.solved[0] = true;
        }
        // Holding still comes only after the debugging task (task 2).
        if !self.solved[1] {
            self.approached = false;
            self.calm_since = None;
            return;
        }

        self.approached |= angle.abs() >= APPROACH || turn_rate.abs() >= APPROACH_RATE;
        let quiet = self.approached && angle.abs() <= HOLD_ANGLE && turn_rate.abs() <= HOLD_RATE;
        self.calm_since = quiet.then(|| match self.calm_since {
            Some((started, last_time))
                if (0.0..=MAX_SAMPLE_GAP).contains(&(time_at - last_time)) =>
            {
                (started, time_at)
            }
            _ => (time_at, time_at),
        });
        if self.calm_since.is_some_and(|(started, _)| time_at - started >= HOLD_TIME) {
            self.solved[2] = true;
        }
    }

    /// On a new program or restart: attempts under way expire, solved tasks
    /// stay.
    pub fn new_attempt(&mut self) {
        *self = Self { solved: self.solved, ..Self::default() };
    }

    /// Whether task `number` (from 0) is solved.
    pub fn is_solved(&self, number: usize) -> bool {
        self.solved.get(number).copied().unwrap_or(false)
    }

    /// The first open task.
    pub fn next_task(&self) -> Option<usize> {
        self.solved.iter().position(|&g| !g)
    }
}

/// Turn rate from which there is something to stop, and below which it is at
/// rest, in °/s.
const BRAKE_FROM: f64 = 1.0;
const BRAKE_CALM: f64 = 0.1;
/// How long it has to stay at rest, in s of flight time.
const BRAKE_TIME: f64 = 2.0;

/// The flight for the task "Stop with H": a rotation comes to rest with H.
#[derive(Clone, Debug, Default)]
pub(crate) struct BrakeCheck {
    turned: bool,
    /// Start and latest reading of the calm phase.
    calm_since: Option<(f64, f64)>,
}

impl BrakeCheck {
    /// Flight time in s, turn rate about all axes in °/s, whether H is on and
    /// whether a turn key is held. `true` once the trial has succeeded.
    pub fn feed(&mut self, time_at: f64, rotation: f64, hold: bool, key_down: bool) -> bool {
        if !hold {
            *self = Self::default();
            return false;
        }
        self.turned |= rotation >= BRAKE_FROM;
        let quiet = self.turned && !key_down && rotation <= BRAKE_CALM;
        self.calm_since = quiet.then(|| match self.calm_since {
            Some((started, last_time))
                if (0.0..=MAX_SAMPLE_GAP).contains(&(time_at - last_time)) =>
            {
                (started, time_at)
            }
            _ => (time_at, time_at),
        });
        self.calm_since.is_some_and(|(started, _)| time_at - started >= BRAKE_TIME)
    }
}

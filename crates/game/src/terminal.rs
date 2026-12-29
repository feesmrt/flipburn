//! Das Bordterminal: Der Code wird im Spiel geschrieben. Text, Cursor und Datei
//! liegen in `bord`, die Übersetzung der Tasten in `keymap`, die Aufteilung in
//! `mission::layout`; hier wird nur verbunden und gezeichnet.
//!
//! Solange es offen ist, gehört die Tastatur dem Text: `input` liest die
//! Tastendrücke selbst und leert danach `ButtonInput`, so dass kein anderes
//! System sie sieht.
//!
//! Neben dem Terminal liegt das Gespräch mit dem Bordcomputer (`chat`). Getippt
//! wird immer nur in eines von beiden; Cmd+E bzw. Strg+E wechselt.
//!
//! Nur fürs Bild (`FLIPBURN_SCREENSHOT` mit eigenem `FLIPBURN_PROGRAMME`):
//! `FLIPBURN_TERMINAL=1`, `auswahl`, `konflikt` oder `vorlage`. Dazu
//! `FLIPBURN_FRAGE="Text"`: stellt diese Frage, `brauche` und `fehler` drücken
//! die Knöpfe, `kniff` ebenso, `tippen:Text` lässt den Text in der Zeile stehen.

pub mod chat;

use crate::{
    ScreenState,
    instruments::{AMBER, Covered, DIM, GROUND, ICE, Occupied, RED, TEAL},
    keymap::{Eingabe, Mods, uebersetze},
    outage::{self, Outage, State},
    ship_view::ShipCamera,
    ui::UiRoot,
};
use bevy::{
    clipboard::Clipboard,
    input::{
        ButtonState, InputSystems,
        keyboard::{Key, KeyboardFocusLost, KeyboardInput},
        mouse::{AccumulatedMouseScroll, MouseScrollUnit},
    },
    prelude::*,
    text::FontSize,
    window::Ime,
};
use bord::{Anzeige, Farbe, Satz, System, Thema, Ton, Zustand};
use mission::{
    layout::{self, Layout, Readouts},
    screen::{Rect, ViewKind},
};
use std::collections::HashSet;

/// So viele Codezeilen, Spalten der Auswahl und Textzeilen gibt es höchstens.
const ROWS: usize = 64;
const INFO: usize = 120;
const DOPPELKLICK: f64 = 0.4;
/// Periode des Cursorblinkens in s.
const BLINKEN: f64 = 1.06;

/// Wo gerade was steht, für Maus und Rad.
#[derive(Clone, Debug)]
pub struct Plan {
    pub desk: layout::Desk,
    /// Linker Rand des Codes, Zeichenbreite und Zeilenhöhe.
    pub text_x: f64,
    pub cw: f64,
    pub lh: f64,
    /// Das Gesprächsfeld, wenn es zu sehen ist.
    pub chat: Option<Rect>,
    /// Dafür war neben der Linse kein Platz: Es liegt über dem Code.
    pub overlay: bool,
}

impl Plan {
    /// Reihe (ab dem oberen Rand, auch negativ) und Spalte unter der Maus.
    fn zelle(&self, at: Vec2) -> (isize, usize) {
        let reihe = (f64::from(at.y) - self.desk.editor.min[1]) / self.lh;
        let spalte = ((f64::from(at.x) - self.text_x) / self.cw).round().max(0.0);
        (reihe.floor() as isize, spalte as usize)
    }
}

fn inside(r: Rect, at: Vec2) -> bool {
    [at.x, at.y]
        .into_iter()
        .enumerate()
        .all(|(i, v)| f64::from(v) >= r.min[i] && f64::from(v) < r.min[i] + r.size[i])
}

/// Zustand des Terminals außerhalb von Text und Datei.
#[derive(Resource, Default)]
pub struct Terminal {
    pub open: bool,
    /// Gedrückte Tasten, unabhängig davon, wer sie bekommt.
    held: HashSet<KeyCode>,
    /// Beim Schließen noch gedrückt: Sie zählen erst nach dem Loslassen.
    stuck: HashSet<KeyCode>,
    /// Die Taste, die geöffnet hat; ihre Wiederholungen schreiben nichts.
    opener: Option<KeyCode>,
    alt_graph: bool,
    /// Angefangene Tottaste (macOS).
    preedit: String,
    /// „Vorlage wiederherstellen“ wartet auf eine Antwort.
    frage: bool,
    /// Meldung an den Spieler, etwa ein Fehler beim Speichern.
    meldung: Option<String>,
    pub plan: Option<Plan>,
    /// Rollen im Feld unter dem Code, in Zeilen.
    info_scroll: usize,
    /// Zuletzt gezeigter Fehler und Zahl der Tipps, für das Mitrollen.
    info_stand: (Option<String>, Option<(usize, usize)>),
    ziehen: bool,
    /// Zeit und Zelle des letzten Klicks.
    klick: Option<(f64, isize, usize)>,
    /// Zeit der letzten Eingabe; der Cursor blinkt erst danach.
    bewegt: f64,
    /// Was das Mausrad noch nicht zu einer Zeile ergeben hat.
    rad: f64,
    /// Verlauf und Eingabezeile des Bordcomputers.
    pub talk: bord::Gespraech,
    /// Die Tastatur gehört der Frage, nicht dem Code.
    pub fragen: bool,
    /// Erster gezeigter Eintrag im Verlauf, und ob er zur neuen Antwort soll.
    chat_scroll: usize,
    chat_jump: bool,
    /// Erstes gezeigtes Zeichen der Eingabezeile.
    chat_ab: usize,
}

impl Terminal {
    /// Nach einem Wechsel des Reiters gilt nichts Angefangenes mehr.
    fn switched(&mut self) {
        (self.frage, self.meldung, self.klick, self.ziehen) = (false, None, None, false);
        (self.info_scroll, self.info_stand) = (0, (None, None));
        self.focus(false);
        (self.chat_scroll, self.chat_jump) = (0, true);
    }

    /// Code oder Frage.
    pub fn focus(&mut self, fragen: bool) {
        self.fragen = fragen;
        self.ziehen = false;
        self.preedit.clear();
    }

    pub fn show(&mut self) {
        self.open = true;
        self.frage = false;
        self.focus(false);
        self.chat_jump = true;
    }

    pub fn close(&mut self) {
        self.open = false;
        self.frage = false;
        self.focus(false);
        self.stuck = self.held.iter().copied().filter(|&k| !is_modifier(k)).collect();
    }

    fn mods(&self) -> Mods {
        let held = |a, b| self.held.contains(&a) || self.held.contains(&b);
        Mods {
            shift: held(KeyCode::ShiftLeft, KeyCode::ShiftRight),
            ctrl: held(KeyCode::ControlLeft, KeyCode::ControlRight),
            alt: self.held.contains(&KeyCode::AltLeft)
                || self.held.contains(&KeyCode::AltRight) && !self.alt_graph,
            alt_graph: self.alt_graph,
            cmd: held(KeyCode::SuperLeft, KeyCode::SuperRight),
        }
    }
}

fn is_modifier(key: KeyCode) -> bool {
    use KeyCode as K;
    matches!(
        key,
        K::ShiftLeft
            | K::ShiftRight
            | K::ControlLeft
            | K::ControlRight
            | K::AltLeft
            | K::AltRight
            | K::SuperLeft
            | K::SuperRight
    )
}

/// Führt einen Editorbefehl oder Knopf aus.
pub fn apply(
    command: Eingabe,
    terminal: &mut Terminal,
    state: &mut State,
    clipboard: Option<&mut Clipboard>,
) {
    use Eingabe as E;
    if terminal.frage {
        // Die Rückfrage wartet; nur Esc bricht sie ab.
        if command == E::Schliessen {
            terminal.frage = false;
        }
        return;
    }
    if command == E::Wechseln {
        terminal.focus(!terminal.fragen);
        return;
    }
    // Was in die Frage geht, erreicht den Code nie.
    if terminal.fragen && command != E::Speichern {
        chat::command(command, terminal, state, clipboard);
        return;
    }
    let station = state.tab_mut();
    let editor = &mut station.datei.editor;
    match command {
        E::Text(text) => editor.tippe(&text),
        E::NeueZeile => editor.neue_zeile(),
        E::Einruecken => editor.einruecken(),
        E::Ausruecken => editor.ausruecken(),
        E::Zurueck(umfang) => editor.loesche_zurueck(umfang),
        E::Entfernen(umfang) => editor.entferne(umfang),
        E::Bewege(wohin, waehlen) => editor.bewege(wohin, waehlen),
        E::Alles => editor.alles(),
        E::Kopieren | E::Ausschneiden => {
            let Some(clipboard) = clipboard else { return };
            // Erst ablegen, dann entfernen: sonst wäre der Text weg.
            match clipboard.set_text(editor.kopiere()) {
                Ok(()) if command == E::Ausschneiden => {
                    editor.schneide_aus();
                }
                Ok(()) => {}
                Err(e) => terminal.meldung = Some(format!("Zwischenablage geht nicht: {e}")),
            }
        }
        E::Einfuegen => {
            let Some(clipboard) = clipboard else { return };
            // Ohne Text in der Zwischenablage passiert nichts.
            if let Some(Ok(text)) = clipboard.fetch_text().poll_result()
                && !editor.fuege_ein(&text)
            {
                terminal.meldung = Some("Der eingefügte Text war zu lang und ist gekürzt.".into());
            }
        }
        E::Rueckgaengig => editor.rueckgaengig(),
        E::Wiederholen => editor.wiederholen(),
        E::Kommentar => editor.kommentar(),
        E::Speichern => match station.datei.speichern() {
            Ok(text) => {
                terminal.meldung = None;
                if let Ok(computer) = &mut station.computer {
                    computer.gespeichert(&text);
                }
            }
            Err(meldung) => terminal.meldung = Some(meldung),
        },
        E::Schliessen => terminal.close(),
        E::Wechseln => {}
    }
}

/// Liest Tastatur und Mausrad und sperrt sie für alle anderen.
#[allow(clippy::too_many_arguments)]
pub fn input(
    time: Res<Time<Real>>,
    mut keyboard: MessageReader<KeyboardInput>,
    mut ime: MessageReader<Ime>,
    mut lost: MessageReader<KeyboardFocusLost>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    mut logical: ResMut<ButtonInput<Key>>,
    mut scroll: Option<ResMut<AccumulatedMouseScroll>>,
    mut window: Option<Single<&mut Window>>,
    mut clipboard: Option<ResMut<Clipboard>>,
    mut terminal: ResMut<Terminal>,
    mut outage: ResMut<Outage>,
    mut screen: ResMut<ScreenState>,
) {
    let terminal = &mut *terminal;
    let state = outage.state();
    let mac = cfg!(target_os = "macos");
    let was_open = terminal.open;
    let now = time.elapsed_secs_f64();
    let mut released = Vec::new();

    for event in keyboard.read() {
        let code = event.key_code;
        if event.state == ButtonState::Released {
            terminal.held.remove(&code);
            released.push(code);
            if code == KeyCode::AltRight {
                terminal.alt_graph = false;
            }
            if terminal.opener == Some(code) {
                terminal.opener = None;
            }
            continue;
        }
        terminal.held.insert(code);
        if event.logical_key == Key::AltGraph {
            terminal.alt_graph = true;
        }
        let mods = terminal.mods();
        if !terminal.open {
            let point = code == KeyCode::Period
                || matches!(&event.logical_key, Key::Character(c) if c == ".");
            if point && !event.repeat && !mods.ctrl && !mods.cmd {
                terminal.show();
                terminal.opener = Some(code);
                terminal.bewegt = now;
                screen.0.view = ViewKind::Ship;
                screen.0.help = false;
            }
            continue;
        }
        if terminal.opener == Some(code) && event.repeat {
            continue;
        }
        if let Some(command) = uebersetze(event, mods, mac) {
            terminal.bewegt = now;
            terminal.preedit.clear();
            apply(command, terminal, state, clipboard.as_deref_mut());
        }
    }
    // Zusammengesetzte Zeichen aus Tottasten.
    for event in ime.read() {
        match event {
            Ime::Commit { value, .. } if terminal.open => {
                terminal.preedit.clear();
                terminal.bewegt = now;
                apply(Eingabe::Text(value.clone()), terminal, state, None);
            }
            Ime::Preedit { value, .. } => terminal.preedit.clone_from(value),
            _ => {}
        }
    }
    if lost.read().count() > 0 {
        terminal.held.clear();
        terminal.stuck.clear();
        terminal.alt_graph = false;
        terminal.opener = None;
        terminal.preedit.clear();
    }

    let cursor = window.as_ref().and_then(|w| w.cursor_position());
    let over = |r: Rect| cursor.is_some_and(|at| inside(r, at));
    if terminal.open
        && let (Some(scroll), Some(plan)) = (scroll.as_mut(), terminal.plan.as_ref())
        && (over(plan.desk.panel) || plan.chat.is_some_and(over))
    {
        let pixels = matches!(scroll.unit, MouseScrollUnit::Pixel);
        let lines = f64::from(scroll.delta.y) * if pixels { 1.0 / plan.lh } else { 3.0 };
        terminal.rad -= lines;
        let ganz = terminal.rad.trunc();
        terminal.rad -= ganz;
        if plan.chat.is_some_and(over) {
            terminal.chat_scroll = terminal.chat_scroll.saturating_add_signed(ganz as isize);
        } else if over(plan.desk.info) {
            terminal.info_scroll = terminal.info_scroll.saturating_add_signed(ganz as isize);
        } else {
            state.tab_mut().datei.editor.rollen(ganz as isize);
        }
        scroll.delta = Vec2::ZERO;
    }

    // macOS setzt Tottasten nur mit eingeschalteter Texteingabe zusammen.
    if let Some(window) = window.as_mut() {
        let wanted = mac && terminal.open;
        if window.ime_enabled != wanted {
            window.ime_enabled = wanted;
        }
    }

    if terminal.open || was_open {
        // Umschalt bleibt außerhalb des Felds gültig: für „RADIAL IN“ per Klick.
        let outside = terminal.open
            && terminal
                .plan
                .as_ref()
                .is_some_and(|p| !over(p.desk.panel) && !p.chat.is_some_and(over));
        keys.reset_all();
        logical.reset_all();
        for key in [KeyCode::ShiftLeft, KeyCode::ShiftRight] {
            if outside && terminal.held.contains(&key) {
                keys.press(key);
                keys.clear_just_pressed(key);
            }
        }
    } else {
        for &key in &terminal.stuck {
            keys.reset(key);
        }
    }
    for key in released {
        terminal.stuck.remove(&key);
    }
}

#[derive(Component, Clone, Copy, PartialEq, Debug)]
pub enum Knob {
    Speichern,
    Tipp,
    Vorlage,
    Extern,
    Schliessen,
    /// Der Reiter eines freien Systems.
    Reiter(System),
    /// Die beiden Antworten auf eine Rückfrage.
    Ja,
    Nein,
    /// Ein Baustein im Gesprächsfeld.
    Thema(Thema),
    Brauche,
    Erklaere,
    FrageTipp,
    Kniff,
    /// Im kleinen Fenster: zwischen Code und Gespräch.
    Umschalten,
}

impl Knob {
    fn im_gespraech(self) -> bool {
        matches!(
            self,
            Self::Thema(_) | Self::Brauche | Self::Erklaere | Self::FrageTipp | Self::Kniff
        )
    }
}

const FOOT: [Knob; 5] =
    [Knob::Speichern, Knob::Tipp, Knob::Vorlage, Knob::Extern, Knob::Schliessen];

fn label(knob: Knob, state: &State, mac: bool, fragen: bool) -> String {
    let datei = &state.tab().datei;
    let frage = datei.konflikt();
    match knob {
        Knob::Speichern if mac => "Speichern und starten (Cmd+S)".into(),
        Knob::Speichern => "Speichern und starten (Strg+S)".into(),
        Knob::Thema(thema) => thema.eintrag().titel.into(),
        Knob::Brauche => "Was brauche ich?".into(),
        Knob::Erklaere => "Erklär den Fehler".into(),
        Knob::Kniff => "Geht es kürzer?".into(),
        Knob::Umschalten if fragen => "Zum Code".into(),
        Knob::Umschalten => "Fragen".into(),
        Knob::Tipp | Knob::FrageTipp => {
            let next = state.session.naechster_tipp(state.active);
            next.map_or("Keine Tipps".into(), |n| format!("Tipp {n}"))
        }
        Knob::Reiter(system) => {
            let dirty = if state.station(system).datei.ungespeichert() { " *" } else { "" };
            format!("{}{dirty}", system.kapitel().name)
        }
        Knob::Vorlage => "Vorlage".into(),
        Knob::Extern => "Extern öffnen".into(),
        Knob::Schliessen => "Schließen (Esc)".into(),
        Knob::Ja if frage => "Meinen Stand behalten".into(),
        Knob::Nein if frage => "Neuen Stand laden".into(),
        Knob::Ja => "Ja, Vorlage".into(),
        Knob::Nein => "Abbrechen".into(),
    }
}

/// Knöpfe und Maus im Text.
#[allow(clippy::too_many_arguments)]
pub fn pointer(
    time: Res<Time<Real>>,
    buttons: Res<ButtonInput<MouseButton>>,
    window: Option<Single<&Window>>,
    knobs: Query<(&Interaction, &Knob), Changed<Interaction>>,
    mut clipboard: Option<ResMut<Clipboard>>,
    mut terminal: ResMut<Terminal>,
    mut outage: ResMut<Outage>,
) {
    let terminal = &mut *terminal;
    let state = outage.state();
    if !terminal.open {
        return;
    }
    let now = time.elapsed_secs_f64();
    let clicked = knobs.iter().find(|(i, _)| **i == Interaction::Pressed).map(|(_, &k)| k);
    if let Some(knob) = clicked {
        terminal.bewegt = now;
        let command = match knob {
            Knob::Speichern => Some(Eingabe::Speichern),
            Knob::Schliessen => {
                // Der Knopf schließt, auch wenn gerade gefragt wird.
                terminal.focus(false);
                Some(Eingabe::Schliessen)
            }
            Knob::Tipp => {
                state.session.tipp(state.active);
                // Der Tipp steht unter dem Gespräch.
                if terminal.plan.as_ref().is_some_and(|p| p.overlay) {
                    terminal.focus(false);
                }
                None
            }
            Knob::Umschalten => Some(Eingabe::Wechseln),
            Knob::Thema(_) | Knob::Brauche | Knob::Erklaere | Knob::FrageTipp | Knob::Kniff => {
                // Die Rückfrage hat Vorrang.
                if !terminal.frage {
                    chat::click(knob, terminal, state);
                }
                None
            }
            Knob::Reiter(system) => {
                if system != state.active && state.session.frei(system) {
                    state.active = system;
                    terminal.switched();
                }
                None
            }
            Knob::Vorlage => {
                terminal.frage = !state.tab().datei.konflikt();
                None
            }
            Knob::Extern => {
                if state.tab().datei.ungespeichert() {
                    terminal.meldung = Some(
                        "Außen siehst du den gespeicherten Stand. Das Ungespeicherte steht nur \
                         hier."
                            .into(),
                    );
                }
                state.open(state.active);
                None
            }
            Knob::Ja if state.tab().datei.konflikt() => {
                state.tab_mut().datei.behalten();
                terminal.meldung = None;
                None
            }
            Knob::Nein if state.tab().datei.konflikt() => {
                state.tab_mut().datei.laden();
                terminal.meldung = None;
                None
            }
            Knob::Ja => {
                state.tab_mut().datei.vorlage();
                terminal.frage = false;
                None
            }
            Knob::Nein => {
                terminal.frage = false;
                None
            }
        };
        if let Some(command) = command {
            apply(command, terminal, state, clipboard.as_deref_mut());
        }
        return;
    }

    let Some(plan) = terminal.plan.clone() else { return };
    let cursor = window.and_then(|w| w.cursor_position());
    if !buttons.pressed(MouseButton::Left) {
        terminal.ziehen = false;
    }
    let Some(at) = cursor else { return };
    if buttons.just_pressed(MouseButton::Left) && !terminal.frage {
        if plan.chat.is_some_and(|r| inside(r, at)) {
            terminal.focus(true);
            terminal.bewegt = now;
            return;
        }
        if inside(plan.desk.editor, at) {
            terminal.focus(false);
        }
    }
    if plan.chat.is_some_and(|r| inside(r, at)) && !terminal.ziehen {
        return;
    }
    let (reihe, spalte) = plan.zelle(at);
    let editor = &mut state.tab_mut().datei.editor;
    let absolut = editor.oben().saturating_add_signed(reihe);
    if buttons.just_pressed(MouseButton::Left) && inside(plan.desk.editor, at) && !terminal.frage {
        let doppelt = terminal.klick.is_some_and(|(t, r, s)| {
            now - t < DOPPELKLICK && r == reihe && s.abs_diff(spalte) <= 1
        });
        if doppelt {
            editor.wort_waehlen(absolut, spalte);
            terminal.klick = None;
        } else {
            let waehlen = terminal.held.contains(&KeyCode::ShiftLeft)
                || terminal.held.contains(&KeyCode::ShiftRight);
            editor.klick(absolut, spalte, waehlen);
            terminal.klick = Some((now, reihe, spalte));
            terminal.ziehen = true;
        }
        terminal.bewegt = now;
    } else if terminal.ziehen && terminal.klick.is_none_or(|(_, r, s)| (r, s) != (reihe, spalte)) {
        // Über den Rand gezogen rollt der Text mit.
        editor.klick(absolut, spalte, true);
        terminal.klick = None;
        terminal.bewegt = now;
    }
}

/// Die Fehlerzeile nachführen und den Fehler so liefern, wie er jetzt stimmt.
pub fn mark(state: &mut State) -> Option<Zustand> {
    let station = state.tab_mut();
    let computer = station.computer.as_ref().ok()?;
    let mut zustand = computer.zustand();
    let editor = &mut station.datei.editor;
    let (Zustand::Fehler(f) | Zustand::Abgestuerzt(f)) = &mut zustand else {
        editor.markiere(None);
        return Some(zustand);
    };
    let quelle = computer.quelle();
    editor.markiere(f.line.zip(quelle).map(|(line, q)| (q, (line as usize).saturating_sub(1))));
    if let Some(line) = f.line {
        match editor.fehlerzeile() {
            Some(z) => f.line = Some(z as u32 + 1),
            // Lieber keine Zeile als eine falsche.
            None => {
                f.title = format!("{} (gespeichert in Zeile {line})", f.title);
                f.line = None;
            }
        }
    }
    Some(zustand)
}

fn farbe(f: Farbe) -> Color {
    match f {
        Farbe::Normal => ICE,
        Farbe::Schluessel => Color::srgb(1.0, 0.62, 0.45),
        Farbe::Zahl => Color::srgb(0.95, 0.82, 0.45),
        Farbe::Zeichenkette => Color::srgb(0.62, 0.90, 0.55),
        Farbe::Kommentar => Color::srgb(0.50, 0.62, 0.70),
        Farbe::Makro => Color::srgb(0.80, 0.68, 1.0),
        Farbe::Typ => TEAL,
        Farbe::Lebenszeit => Color::srgb(1.0, 0.55, 0.75),
    }
}

#[derive(Component)]
pub struct Panel;
#[derive(Component, Clone, Copy, PartialEq)]
pub enum Area {
    Editor,
    Info,
}
#[derive(Component)]
pub struct Head;
#[derive(Component)]
pub struct Status;
#[derive(Component)]
pub struct Gutter(usize);
/// Eine Codezeile und was gerade in ihr steht.
#[derive(Component, Default)]
pub struct Code {
    row: usize,
    shown: (Vec<(String, Farbe)>, f64),
}
#[derive(Component, Clone, Copy, PartialEq)]
pub enum Highlight {
    Line,
    Error(usize),
    Selection(usize),
    Cursor,
}
#[derive(Component)]
pub struct InfoLine(usize);
#[derive(Component)]
pub struct More;
#[derive(Component)]
pub struct Question;
#[derive(Component)]
pub struct KnobText(Knob);

fn absolute() -> Node {
    Node { position_type: PositionType::Absolute, ..default() }
}

fn text() -> impl Bundle {
    (Text::new(""), TextFont::default(), TextColor(ICE), TextLayout::no_wrap(), absolute())
}

pub fn setup(mut commands: Commands) {
    let node = Node { display: Display::None, overflow: Overflow::clip(), ..absolute() };
    let panel = commands
        .spawn((node, BackgroundColor(GROUND.with_alpha(0.96)), BorderColor::all(Color::NONE)))
        .insert((Panel, Interaction::default(), GlobalZIndex(10), UiRoot))
        .id();
    commands.spawn((text(), Head, ChildOf(panel)));
    commands.spawn((text(), Status, ChildOf(panel)));
    let area = |commands: &mut Commands, area| {
        let node = Node { overflow: Overflow::clip(), ..absolute() };
        commands.spawn((node, BackgroundColor(Color::NONE), area, ChildOf(panel))).id()
    };
    let editor = area(&mut commands, Area::Editor);
    // Zuerst die Hinterlegungen, darüber der Text.
    let highlights = [Highlight::Line]
        .into_iter()
        .chain((0..ROWS).map(Highlight::Error))
        .chain((0..ROWS).map(Highlight::Selection));
    for highlight in highlights {
        commands.spawn((absolute(), BackgroundColor(Color::NONE), highlight, ChildOf(editor)));
    }
    for row in 0..ROWS {
        commands.spawn((text(), Gutter(row), ChildOf(editor)));
        commands.spawn((text(), Code { row, ..default() }, ChildOf(editor)));
    }
    commands.spawn((absolute(), BackgroundColor(Color::NONE), Highlight::Cursor, ChildOf(editor)));

    let info = area(&mut commands, Area::Info);
    for i in 0..INFO {
        commands.spawn((text(), BackgroundColor(Color::NONE), InfoLine(i), ChildOf(info)));
    }
    commands.spawn((text(), BackgroundColor(GROUND), More, ChildOf(info)));
    commands.spawn((text(), BackgroundColor(GROUND), Question, ChildOf(info)));

    let tabs = System::ALLE.map(Knob::Reiter);
    let others = [Knob::Ja, Knob::Nein, Knob::Umschalten];
    for knob in FOOT.into_iter().chain(others).chain(tabs) {
        spawn_knob(&mut commands, knob, panel);
    }
}

fn spawn_knob(commands: &mut Commands, knob: Knob, parent: Entity) {
    let node = Node {
        border: UiRect::all(Val::Px(1.0)),
        justify_content: JustifyContent::Center,
        align_items: AlignItems::Center,
        overflow: Overflow::clip(),
        ..absolute()
    };
    let button = commands
        .spawn((Button, node, BackgroundColor(Color::NONE), BorderColor::all(Color::NONE)))
        .insert((knob, ChildOf(parent)))
        .id();
    let node = Node::default();
    commands.spawn((text(), KnobText(knob), ChildOf(button))).insert(node);
}

fn px(v: f64) -> Val {
    Val::Px(v as f32)
}

/// Nur bei Änderung neu setzen: Jeder neue Wert kostet ein Layout.
fn place(node: &mut Mut<Node>, shown: bool, r: Rect) {
    let mut new = (**node).clone();
    new.display = if shown { Display::Flex } else { Display::None };
    if shown {
        (new.left, new.top) = (px(r.min[0]), px(r.min[1]));
        (new.width, new.height) = (px(r.size[0]), px(r.size[1]));
    }
    node.set_if_neq(new);
}

fn at(node: &mut Mut<Node>, shown: bool, x: f64, y: f64) {
    let mut new = (**node).clone();
    new.display = if shown { Display::Flex } else { Display::None };
    (new.left, new.top) = (px(x), px(y));
    node.set_if_neq(new);
}

fn write(
    text: &mut Mut<Text>,
    font: &mut Mut<TextFont>,
    tint: &mut Mut<TextColor>,
    wanted: &str,
    size: f64,
    color: Color,
) {
    if text.0 != wanted {
        text.0 = wanted.into();
    }
    let size = FontSize::Px(size as f32);
    if font.font_size != size {
        font.font_size = size;
    }
    tint.set_if_neq(TextColor(color));
}

fn tone(ton: Ton) -> (Color, Color) {
    let back = match ton {
        Ton::Code => Color::srgba(0.0, 0.0, 0.0, 0.55),
        Ton::Banner => TEAL,
        _ => Color::NONE,
    };
    (outage::color(ton), back)
}

/// Alles, was unter dem Code steht.
fn info_lines(
    terminal: &Terminal,
    state: &State,
    zustand: Option<&Zustand>,
    werte: Option<(f64, f64)>,
    width: f64,
    size: f64,
) -> Satz {
    let computer = state.tab().computer.as_ref();
    let message = computer.ok().and_then(bord::Bordcomputer::meldung);
    let anzeige = Anzeige {
        system: state.active,
        zustand,
        ordner_fehler: computer.err().map(String::as_str),
        hat_programm: computer.is_ok_and(|c| c.programm().is_some()),
        werte,
        meldung: message.as_deref(),
        datei: "",
        terminal: true,
    };
    // Gerollt wird statt gekürzt, darum ohne Grenze für die Höhe.
    let mut satz = state.session.satz(&anzeige, width, f64::INFINITY, size, size / 12.0);
    if let Some(meldung) = &terminal.meldung {
        let spalten = (width / (0.6 * satz.schrift)) as usize;
        let mut zeilen: Vec<bord::Zeile> = Vec::new();
        let mut line = String::new();
        for wort in meldung.split_whitespace() {
            if !line.is_empty() && line.chars().count() + wort.chars().count() >= spalten {
                zeilen.push(bord::Zeile {
                    text: std::mem::take(&mut line),
                    ton: Ton::Warnung,
                    groesse: 1.0,
                    abstand: 0.0,
                });
            }
            if !line.is_empty() {
                line.push(' ');
            }
            line.push_str(wort);
        }
        zeilen.push(bord::Zeile { text: line, ton: Ton::Warnung, groesse: 1.0, abstand: 0.0 });
        satz.zeilen.splice(0..0, zeilen);
    }
    satz
}

#[allow(clippy::type_complexity, clippy::too_many_arguments)]
pub fn draw(
    mut commands: Commands,
    time: Res<Time<Real>>,
    screen: Res<ScreenState>,
    mut game: ResMut<crate::Game>,
    mut outage: ResMut<Outage>,
    mut terminal: ResMut<Terminal>,
    (mut covered, occupied): (ResMut<Covered>, Res<Occupied>),
    camera: Single<&Camera, With<ShipCamera>>,
    mut window: Single<&mut Window>,
    (mut panel, panel_id): (Single<&mut Node, With<Panel>>, Single<Entity, With<Panel>>),
    mut areas: Query<(&Area, &mut Node), Without<Panel>>,
    mut highlights: Query<
        (&Highlight, &mut Node, &mut BackgroundColor),
        (Without<Panel>, Without<Area>, Without<Code>, Without<Text>, Without<Button>),
    >,
    mut codes: Query<
        (Entity, &mut Code, &mut Node),
        (Without<Panel>, Without<Area>, Without<Button>),
    >,
    mut texts: Query<
        (
            &mut Text,
            &mut TextFont,
            &mut TextColor,
            &mut Node,
            Option<&mut BackgroundColor>,
            Option<&Head>,
            Option<&Status>,
            Option<&Gutter>,
            Option<&InfoLine>,
            Option<&More>,
            Option<&Question>,
            Option<&KnobText>,
        ),
        (Without<Panel>, Without<Area>, Without<Code>, Without<Button>),
    >,
    mut knobs: Query<
        (&Knob, &Interaction, &mut Node, &mut BackgroundColor, &mut BorderColor),
        (With<Button>, Without<Panel>, Without<Area>),
    >,
) {
    let terminal = &mut *terminal;
    let size = camera.logical_viewport_size();
    let shown = terminal.open && screen.0.view == ViewKind::Ship;
    let Some(window_size) = size.filter(|_| shown) else {
        (covered.0, covered.1) = (None, None);
        terminal.plan = None;
        let mut node = (**panel).clone();
        node.display = Display::None;
        panel.set_if_neq(node);
        return;
    };
    let mac = cfg!(target_os = "macos");
    let crashed = game.voyage().crash().is_some();
    let werte = game.voyage().steering();
    let state = outage.state();
    let zustand = mark(state);
    // Ein neuer Fehler holt auch seine Zeile ins Bild.
    let fehler = match &zustand {
        Some(Zustand::Fehler(f) | Zustand::Abgestuerzt(f)) => Some(f.explanation.clone()),
        _ => None,
    };

    let l = Layout::new([f64::from(window_size.x), f64::from(window_size.y)]);
    let s = l.scale;
    // Unter allem, was die Leistungsanzeige oben rechts belegt.
    let below = occupied.0.iter().filter(|r| r.min[1] <= 10.0 && r.min[0] > 0.5 * l.window[0]);
    let below = below.map(|r| r.min[1] + r.size[1]).fold(0.0, f64::max);
    let readouts = if state.session.frei(System::Triebwerk) {
        Readouts::Engine
    } else if state.session.geschafft_in(System::Notstrom, 0) {
        Readouts::Battery
    } else {
        Readouts::None
    };
    let side = l.talk(below, readouts);
    let question = if state.tab().datei.konflikt() {
        Some("Die Datei wurde außerhalb geändert. Welcher Stand soll gelten?")
    } else {
        terminal.frage.then_some(
            "Vorlage wiederherstellen? Sie ersetzt den ganzen Text. Rückgängig holt ihn zurück.",
        )
    };
    // Über dem Code würde das Gespräch die Rückfrage verdecken.
    if side.is_none() && question.is_some() && terminal.fragen {
        terminal.focus(false);
    }
    let lengths = |knobs: &[Knob]| -> Vec<usize> {
        let fragen = terminal.fragen;
        knobs.iter().map(|&k| label(k, state, mac, fragen).chars().count()).collect()
    };
    let mut foot = FOOT.to_vec();
    if side.is_none() {
        // Gleich lang, ob „Fragen“ oder „Zum Code“: nichts springt.
        foot.push(Knob::Umschalten);
    }
    let tabs: Vec<Knob> =
        System::ALLE.into_iter().filter(|&s| state.session.frei(s)).map(Knob::Reiter).collect();
    let mut foot_lengths = lengths(&foot);
    if side.is_none() {
        foot_lengths[FOOT.len()] = "Zum Code".len();
    }
    let desk = l.desk(&foot_lengths, &lengths(&tabs));
    let talk_area = side.or_else(|| terminal.fragen.then(|| desk.over()));
    (covered.0, covered.1) = (Some(desk.panel), side);
    let font = desk.font;
    let cw = 0.6 * font;
    let lh = (1.35 * font).round();
    let lift = 0.5 * (lh - 1.2 * font);
    let datei = &mut state.tab_mut().datei;
    let digits = datei.editor.zeilen().to_string().len().max(2);
    let gutter = (digits + 1) as f64 * cw;
    let rows = ((desk.editor.size[1] / lh) as usize).clamp(1, ROWS);
    let cols = ((desk.editor.size[0] - gutter) / cw) as usize;
    // Eine Spalte bleibt für den Cursor am Zeilenende.
    datei.editor.ansicht(cols.saturating_sub(1), rows);
    if terminal.info_stand.0 != fehler
        && let Some(zeile) = datei.editor.fehlerzeile()
    {
        datei.editor.zeige(zeile);
    }
    terminal.plan = Some(Plan {
        text_x: desk.editor.min[0] + gutter,
        cw,
        lh,
        desk: desk.clone(),
        chat: talk_area,
        overlay: side.is_none(),
    });

    let origin = desk.panel.min;
    // Kinder stehen relativ zu ihrem Elternteil, beim Kasten innerhalb des Rands.
    let local = |r: Rect| Rect {
        min: [r.min[0] - origin[0] - 1.0, r.min[1] - origin[1] - 1.0],
        size: r.size,
    };
    let mut node = (**panel).clone();
    node.display = Display::Flex;
    (node.left, node.top) = (px(origin[0]), px(origin[1]));
    (node.width, node.height) = (px(desk.panel.size[0]), px(desk.panel.size[1]));
    node.border = UiRect::all(Val::Px(1.0));
    node.border_radius = BorderRadius::all(px(5.0 * s));
    panel.set_if_neq(node);
    // Wohin getippt wird, hat den betonten Rand.
    let edge = if terminal.fragen { ICE.with_alpha(0.14) } else { TEAL };
    commands.entity(panel_id.into_inner()).insert_if_neq(BorderColor::all(edge));
    for (&area, mut node) in &mut areas {
        let r = if area == Area::Editor { desk.editor } else { desk.info };
        place(&mut node, true, local(r));
    }

    let editor = &state.tab().datei.editor;
    let chars = editor.zeichen();
    let reihen = editor.reihen();
    let oben = editor.oben();
    let (cursor_row, cursor_col) = editor.lage(editor.cursor());
    let cursor_line = reihen[cursor_row].zeile;
    let error = editor.fehlerzeile();
    let selection = editor.auswahl();
    let x = |col: usize| gutter + col as f64 * cw;
    let y = |row: usize| row as f64 * lh;
    // Angefangenes erscheint nur dort, wohin getippt wird.
    let fragen = terminal.fragen;
    let preedit = if fragen { 0 } else { terminal.preedit.chars().count() };
    let blink = (time.elapsed_secs_f64() - terminal.bewegt) % BLINKEN < 0.5 * BLINKEN
        || std::env::var_os("FLIPBURN_SCREENSHOT").is_some();

    for (&highlight, mut node, mut bg) in &mut highlights {
        let (r, color) = match highlight {
            Highlight::Line => {
                // Alle Reihen der Zeile mit dem Cursor.
                let mine: Vec<usize> = (oben..reihen.len().min(oben + rows))
                    .filter(|&i| reihen[i].zeile == cursor_line)
                    .collect();
                let r = mine.first().map(|&first| Rect {
                    min: [0.0, y(first - oben)],
                    size: [desk.editor.size[0], mine.len() as f64 * lh],
                });
                (r, ICE.with_alpha(0.06))
            }
            Highlight::Error(i) => {
                let row = reihen.get(oben + i).filter(|r| i < rows && Some(r.zeile) == error);
                let r = row.map(|_| Rect { min: [0.0, y(i)], size: [desk.editor.size[0], lh] });
                (r, RED.with_alpha(0.30))
            }
            Highlight::Selection(i) => {
                let row = reihen.get(oben + i).filter(|_| i < rows);
                let r = row.zip(selection).and_then(|(r, (von, bis))| {
                    // Ein markiertes Zeilenende ist eine Spalte breit.
                    let ende = r.bis + usize::from(r.letzte);
                    let (a, b) = (von.max(r.von), bis.min(ende));
                    (a < b).then(|| Rect {
                        min: [x(r.einzug + a - r.von), y(i)],
                        size: [(b - a) as f64 * cw, lh],
                    })
                });
                (r, Color::srgba(0.25, 0.55, 0.85, 0.45))
            }
            Highlight::Cursor => {
                let visible = (oben..oben + rows).contains(&cursor_row) && blink && !fragen;
                let r = visible.then(|| Rect {
                    min: [x(cursor_col + preedit) - 1.0, y(cursor_row - oben) + 1.0],
                    size: [2.0, lh - 2.0],
                });
                (r, TEAL)
            }
        };
        place(&mut node, r.is_some(), r.unwrap_or(Rect { min: [0.0; 2], size: [0.0; 2] }));
        bg.set_if_neq(BackgroundColor(if r.is_some() { color } else { Color::NONE }));
    }

    let farben = editor.farben();
    for (entity, mut code, mut node) in &mut codes {
        let i = code.row;
        let row = reihen.get(oben + i).filter(|_| i < rows);
        let mut runs: Vec<(String, Farbe)> = Vec::new();
        if let Some(r) = row {
            for k in r.von..r.bis {
                // Leerzeichen haben keine Farbe und verlängern den Lauf.
                match runs.last_mut() {
                    Some(run) if run.1 == farben[k] || chars[k] == ' ' => run.0.push(chars[k]),
                    _ => runs.push((chars[k].to_string(), farben[k])),
                }
            }
        }
        // Die angefangene Tottaste steht vor dem Cursor.
        if preedit > 0 && oben + i == cursor_row {
            runs.push((terminal.preedit.clone(), Farbe::Lebenszeit));
        }
        let left = row.map_or(0.0, |r| x(r.einzug));
        at(&mut node, !runs.is_empty(), left, y(i) + lift);
        if code.shown.0 != runs || code.shown.1 != font {
            commands
                .entity(entity)
                .despawn_related::<Children>()
                .insert(TextFont { font_size: FontSize::Px(font as f32), ..default() });
            for (run, f) in &runs {
                commands.spawn((
                    TextSpan::new(run.clone()),
                    TextFont { font_size: FontSize::Px(font as f32), ..default() },
                    TextColor(farbe(*f)),
                    ChildOf(entity),
                ));
            }
            code.shown = (runs, font);
        }
    }

    // Unter dem Code: Erklärung, Aufgabe, Werte und Tipps.
    let info_font = l.font(11.5).max(10.5);
    let werte = werte.filter(|_| state.active == System::Lageregelung);
    let satz = info_lines(terminal, state, zustand.as_ref(), werte, desk.info.size[0], info_font);
    let heights: Vec<f64> = satz.zeilen.iter().take(INFO).map(|z| z.hoehe(satz.schrift)).collect();
    let stand = (fehler, state.session.aufgedeckt(state.active));
    // Passt nicht alles, braucht der Hinweis darauf eine eigene Zeile.
    let more_height = 1.25 * info_font;
    let room = if heights.iter().sum::<f64>() > desk.info.size[1] {
        desk.info.size[1] - more_height
    } else {
        desk.info.size[1]
    };
    // So viele Zeilen lassen sich höchstens rollen.
    let mut rest = room;
    let last = heights.iter().rposition(|h| {
        rest -= h;
        rest < 0.0
    });
    let limit = last.map_or(0, |i| i + 1);
    if terminal.info_stand != stand {
        // Ein neuer Tipp steht unten, ein neuer Fehler oben.
        let aufgabe = terminal.info_stand.1.map(|t| t.0);
        let tipp = terminal.info_stand.0 == stand.0
            && stand.1.is_some_and(|(n, zahl)| zahl > 0 && aufgabe.is_none_or(|a| a == n));
        terminal.info_scroll = if tipp { limit } else { 0 };
        terminal.info_stand = stand;
    }
    terminal.info_scroll = terminal.info_scroll.min(limit);
    let first = terminal.info_scroll;

    let name = state.tab().datei.ungespeichert();
    let file = state.active.kapitel().datei;
    let (word, word_tone) = bord::zustand_wort(zustand.as_ref());
    let (word, word_color) =
        if crashed { ("ZERSTÖRT · Esc, R", RED) } else { (word, outage::color(word_tone)) };
    let head_font = l.font(12.5).max(11.0);

    for (mut text, mut tf, mut tint, mut node, bg, head, status, row, line, more, ask, knob) in
        &mut texts
    {
        if head.is_some() {
            let r = local(desk.head);
            at(&mut node, true, r.min[0], r.min[1]);
            // Neben dem Zustandswort: im schmalen Fenster ohne Dateinamen.
            let frei = (desk.head.size[0] / (0.6 * head_font)) as usize;
            let frei = frei.saturating_sub(word.chars().count() + 1);
            let dirty = format!("{file} · ungespeichert");
            let (wanted, color) = if name {
                let lang = dirty.chars().count() <= frei;
                (if lang { dirty.as_str() } else { "ungespeichert" }, AMBER)
            } else {
                (if file.len() <= frei { file } else { "" }, ICE)
            };
            write(&mut text, &mut tf, &mut tint, wanted, head_font, color);
        } else if status.is_some() {
            let r = local(desk.head);
            let w = 0.6 * head_font * word.chars().count() as f64;
            at(&mut node, true, r.min[0] + r.size[0] - w, r.min[1]);
            write(&mut text, &mut tf, &mut tint, word, head_font, word_color);
        } else if let Some(&Gutter(i)) = row {
            let r = reihen.get(oben + i).filter(|r| i < rows && r.erste);
            let wanted = r.map_or(String::new(), |r| format!("{:>digits$}", r.zeile + 1));
            at(&mut node, r.is_some(), 0.0, y(i) + lift);
            let color = match r {
                Some(r) if Some(r.zeile) == error => RED,
                Some(r) if r.zeile == cursor_line => ICE,
                _ => DIM.with_alpha(0.45),
            };
            write(&mut text, &mut tf, &mut tint, &wanted, font, color);
        } else if let Some(&InfoLine(i)) = line {
            let z = satz.zeilen.get(i).filter(|_| i >= first && question.is_none());
            let top: f64 = heights.get(first..i).map_or(0.0, |h| h.iter().sum());
            // Nur ganze Zeilen.
            let z = z.filter(|_| top + heights[i] <= room + 0.5);
            let gap = z.map_or(0.0, |z| z.abstand * satz.schrift);
            at(&mut node, z.is_some(), 0.0, top + gap);
            if let Some(z) = z {
                let size = (z.groesse * satz.schrift).max(1.0);
                let (color, back) = tone(z.ton);
                write(&mut text, &mut tf, &mut tint, &z.text, size, color);
                if let Some(mut bg) = bg {
                    bg.set_if_neq(BackgroundColor(back));
                }
            }
        } else if more.is_some() {
            let below = first < limit && question.is_none();
            let w = 0.6 * info_font * 17.0;
            let pos = [desk.info.size[0] - w, desk.info.size[1] - more_height];
            at(&mut node, below, pos[0], pos[1]);
            write(&mut text, &mut tf, &mut tint, " mehr: Mausrad ↓", info_font, AMBER);
        } else if ask.is_some() {
            at(&mut node, question.is_some(), 0.0, 4.0 * s);
            if let Some(q) = question {
                let spalten = (desk.info.size[0] / (0.6 * head_font)) as usize;
                let wanted = wrap(q, spalten);
                write(&mut text, &mut tf, &mut tint, &wanted, head_font, AMBER);
            }
        } else if let Some(&KnobText(knob)) = knob {
            let dim = matches!(knob, Knob::Tipp | Knob::FrageTipp)
                && state.session.naechster_tipp(state.active).is_none();
            let color = if dim { DIM.with_alpha(0.45) } else { ICE };
            let wanted = label(knob, state, mac, fragen);
            write(&mut text, &mut tf, &mut tint, &wanted, desk.button_font, color);
        }
    }
    let mut answer_x = local(desk.info).min[0];
    let question_rows = question
        .map_or(0, |q| wrap(q, (desk.info.size[0] / (0.6 * head_font)) as usize).lines().count());
    let answer_y = local(desk.info).min[1] + 12.0 * s + 1.25 * head_font * question_rows as f64;
    let mut ordered: Vec<_> = knobs.iter_mut().collect();
    ordered.sort_by_key(|k| *k.0 == Knob::Nein);
    for (&knob, interaction, mut node, mut bg, mut border) in ordered {
        // Die setzt das Gesprächsfeld.
        if knob.im_gespraech() {
            continue;
        }
        let r = match foot.iter().position(|&k| k == knob) {
            Some(i) => Some(local(desk.buttons[i])),
            None if matches!(knob, Knob::Reiter(_)) => {
                tabs.iter().position(|&k| k == knob).map(|i| local(desk.tabs[i]))
            }
            None if knob == Knob::Umschalten => None,
            None => question.map(|_| {
                let chars = label(knob, state, mac, fragen).chars().count() as f64;
                let w = 0.6 * desk.button_font * chars + 14.0 * s;
                let height = desk.buttons[0].size[1];
                // Passt der zweite nicht daneben, steht er darunter.
                let right = local(desk.info).min[0] + desk.info.size[0];
                let below = answer_x + w > right;
                let x = if below { local(desk.info).min[0] } else { answer_x };
                let y = answer_y + if below { height + 5.0 * s } else { 0.0 };
                answer_x = x + w + 6.0 * s;
                Rect { min: [x, y], size: [w, height] }
            }),
        };
        place(&mut node, r.is_some(), r.unwrap_or(Rect { min: [0.0; 2], size: [0.0; 2] }));
        let mut new = node.clone();
        new.border_radius = BorderRadius::all(px(4.0 * s));
        node.set_if_neq(new);
        let hover = *interaction != Interaction::None;
        let main = knob == Knob::Speichern && name || knob == Knob::Reiter(state.active);
        let base = if main { TEAL.with_alpha(0.22) } else { ICE.with_alpha(0.05) };
        bg.set_if_neq(BackgroundColor(if hover { ICE.with_alpha(0.16) } else { base }));
        border.set_if_neq(BorderColor::all(if main { TEAL } else { ICE.with_alpha(0.3) }));
    }

    // Beim Zusammensetzen erscheint das Auswahlfeld von macOS am Cursor.
    if window.ime_enabled && !fragen {
        let pos = Vec2::new(
            (desk.editor.min[0] + x(cursor_col)) as f32,
            (desk.editor.min[1] + y(cursor_row.saturating_sub(oben) + 1)) as f32,
        );
        if window.ime_position.distance(pos) > 1.0 {
            window.ime_position = pos;
        }
    }
}

/// Umbruch an Leerzeichen für die Rückfrage.
fn wrap(text: &str, columns: usize) -> String {
    let mut out = String::new();
    let mut used = 0;
    for word in text.split_whitespace() {
        let n = word.chars().count();
        if used > 0 && used + 1 + n > columns {
            out.push('\n');
            used = 0;
        } else if used > 0 {
            out.push(' ');
            used += 1;
        }
        out.push_str(word);
        used += n;
    }
    out
}

/// Die Zustände der Bildhilfe.
pub fn scene(terminal: &mut Terminal, state: &mut State, wanted: &str) {
    let (vorlage, file) = (state.active.kapitel().vorlage, state.tab().file.clone());
    let datei = &mut state.tab_mut().datei;
    terminal.show();
    match wanted {
        "auswahl" => {
            let text = datei.editor.text();
            let line = text.lines().position(|l| l.contains("pub fn ")).unwrap_or(0);
            let row = datei.editor.reihen().iter().position(|r| r.zeile == line).unwrap_or(0);
            datei.editor.klick(row, 4, false);
            datei.editor.klick(row + 2, 12, true);
        }
        "konflikt" => {
            datei.editor.neue_zeile();
            datei.editor.tippe("// mein Versuch");
            let other = format!("// von außen\n{vorlage}");
            if std::env::var_os("FLIPBURN_PROGRAMME").is_some()
                && let Err(e) = std::fs::write(&file, other)
            {
                eprintln!("Datei nicht geschrieben: {e}");
            }
            datei.abgleichen();
        }
        "vorlage" => terminal.frage = true,
        _ => {}
    }
}

/// Die Systeme, die ohne Fenster laufen; `outage` hängt `draw` dazu.
pub fn add_input(app: &mut App) {
    app.init_resource::<Terminal>()
        .add_message::<KeyboardInput>()
        .add_message::<KeyboardFocusLost>()
        .add_message::<Ime>()
        .add_systems(PreUpdate, input.after(InputSystems));
}

#[cfg(test)]
mod tests;

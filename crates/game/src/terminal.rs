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
    keymap::{EditCommand, Mods, compile},
    menu::{Menu, Options},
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
use bord::{Readout, RunState, Shade, Sheet, System, Tone, Topic};
use lang::t;
use mission::{
    layout::{self, Readouts},
    screen::{Rect, ViewKind},
};
use std::collections::HashSet;

/// So viele Codezeilen, Spalten der Auswahl und Textzeilen gibt es höchstens.
const ROWS: usize = 64;
const INFO_LINES: usize = 120;
const DOUBLE_CLICK: f64 = 0.4;
/// Periode des Cursorblinkens in s.
const BLINK: f64 = 1.06;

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
    fn cell(&self, at: Vec2) -> (isize, usize) {
        let row = (f64::from(at.y) - self.desk.editor.min[1]) / self.lh;
        let column = ((f64::from(at.x) - self.text_x) / self.cw).round().max(0.0);
        (row.floor() as isize, column as usize)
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
    question: bool,
    /// Meldung an den Spieler, etwa ein Fehler beim Speichern.
    message: Option<String>,
    pub plan: Option<Plan>,
    /// Rollen im Feld unter dem Code, in Zeilen.
    info_scroll: usize,
    /// Zuletzt gezeigter Fehler und Zahl der Tipps, für das Mitrollen.
    info_key: (Option<String>, Option<(usize, usize)>),
    dragging: bool,
    /// Zeit und Zelle des letzten Klicks.
    click_at: Option<(f64, isize, usize)>,
    /// Zeit der letzten Eingabe; der Cursor blinkt erst danach.
    moved: f64,
    /// Was das Mausrad noch nicht zu einer Zeile ergeben hat.
    wheel_remainder: f64,
    /// Verlauf und Eingabezeile des Bordcomputers.
    pub talk: bord::Conversation,
    /// Die Tastatur gehört der Frage, nicht dem Code.
    pub asking: bool,
    /// Erster gezeigter Eintrag im Verlauf, und ob er zur neuen Antwort soll.
    chat_scroll: usize,
    chat_jump: bool,
    /// Erstes gezeigtes Zeichen der Eingabezeile.
    chat_offset: usize,
    /// Holt die Funktion der offenen Aufgabe ins Bild.
    jump: bord::Jump,
}

impl Terminal {
    /// Nach einem Wechsel des Reiters gilt nichts Angefangenes mehr.
    fn switched(&mut self) {
        (self.question, self.message, self.click_at, self.dragging) = (false, None, None, false);
        (self.info_scroll, self.info_key) = (0, (None, None));
        self.focus(false);
        (self.chat_scroll, self.chat_jump) = (0, true);
        self.jump.reset();
    }

    /// Eine stehende Meldung wegräumen.
    pub fn forget_message(&mut self) {
        self.message = None;
    }

    /// Code oder Frage.
    pub fn focus(&mut self, asking: bool) {
        self.asking = asking;
        self.dragging = false;
        self.preedit.clear();
    }

    pub fn show(&mut self) {
        self.open = true;
        self.question = false;
        self.focus(false);
        self.chat_jump = true;
        self.jump.reset();
    }

    /// Alles vergessen außer den gedrückten Tasten: für eine andere Reise.
    pub fn reset(&mut self) {
        let (held, stuck) = (std::mem::take(&mut self.held), std::mem::take(&mut self.stuck));
        *self = Self { held, stuck, ..Self::default() };
    }

    pub fn close(&mut self) {
        self.open = false;
        self.question = false;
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
    command: EditCommand,
    terminal: &mut Terminal,
    state: &mut State,
    clipboard: Option<&mut Clipboard>,
) {
    use EditCommand as E;
    if terminal.question {
        // Die Rückfrage wartet; nur Esc bricht sie ab.
        if command == E::Close {
            terminal.question = false;
        }
        return;
    }
    if command == E::Toggle {
        terminal.focus(!terminal.asking);
        return;
    }
    // Was in die Frage geht, erreicht den Code nie.
    if terminal.asking && command != E::Save {
        chat::command(command, terminal, state, clipboard);
        return;
    }
    let station = state.tab_mut();
    let editor = &mut station.document.editor;
    match command {
        E::Text(text) => editor.type_text(&text),
        E::NewLine => editor.newline(),
        E::Indent => editor.indent(),
        E::Outdent => editor.outdent(),
        E::Backspace(extent) => editor.delete_backward(extent),
        E::Delete(extent) => editor.delete_forward(extent),
        E::Move(motion, select) => editor.move_cursor(motion, select),
        E::SelectAll => editor.select_all(),
        E::Copy | E::Cut => {
            let Some(clipboard) = clipboard else { return };
            // Erst ablegen, dann entfernen: sonst wäre der Text weg.
            match clipboard.set_text(editor.copy()) {
                Ok(()) if command == E::Cut => {
                    editor.cut();
                }
                Ok(()) => {}
                Err(e) => {
                    terminal.message = Some(t!(
                        format!("Zwischenablage geht nicht: {e}"),
                        format!("The clipboard is not working: {e}")
                    ));
                }
            }
        }
        E::Paste => {
            let Some(clipboard) = clipboard else { return };
            // Ohne Text in der Zwischenablage passiert nichts.
            if let Some(Ok(text)) = clipboard.fetch_text().poll_result()
                && !editor.paste(&text)
            {
                terminal.message = Some(
                    t!(
                        "Der eingefügte Text war zu lang und ist gekürzt.",
                        "The pasted text was too long and has been cut."
                    )
                    .into(),
                );
            }
        }
        E::Undo => editor.undo(),
        E::Redo => editor.redo(),
        E::Comment => editor.toggle_comment(),
        E::Save => match station.document.save() {
            Ok(text) => {
                terminal.message = None;
                if let Ok(computer) = &mut station.computer {
                    computer.source_saved(&text);
                }
            }
            Err(message) => terminal.message = Some(message),
        },
        E::Close => terminal.close(),
        E::Toggle => {}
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
    (mut screen, menu): (ResMut<ScreenState>, Option<Res<Menu>>),
) {
    let terminal = &mut *terminal;
    // Das Menü hat die Tastatur; hier wird nur mitgezählt, was gedrückt ist.
    if menu.is_some_and(|m| m.open) {
        for event in keyboard.read() {
            if event.state == ButtonState::Released {
                terminal.held.remove(&event.key_code);
                terminal.stuck.remove(&event.key_code);
                terminal.alt_graph &= event.key_code != KeyCode::AltRight;
            } else {
                terminal.held.insert(event.key_code);
            }
        }
        ime.clear();
        if lost.read().count() > 0 {
            terminal.held.clear();
            terminal.stuck.clear();
            terminal.alt_graph = false;
        }
        return;
    }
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
                terminal.moved = now;
                screen.0.view = ViewKind::Ship;
                screen.0.help = false;
            }
            continue;
        }
        if terminal.opener == Some(code) && event.repeat {
            continue;
        }
        if let Some(command) = compile(event, mods, mac) {
            terminal.moved = now;
            terminal.preedit.clear();
            apply(command, terminal, state, clipboard.as_deref_mut());
        }
    }
    // Zusammengesetzte Zeichen aus Tottasten.
    for event in ime.read() {
        match event {
            Ime::Commit { value, .. } if terminal.open => {
                terminal.preedit.clear();
                terminal.moved = now;
                apply(EditCommand::Text(value.clone()), terminal, state, None);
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
        terminal.wheel_remainder -= lines;
        let whole = terminal.wheel_remainder.trunc();
        terminal.wheel_remainder -= whole;
        if plan.chat.is_some_and(over) {
            terminal.chat_scroll = terminal.chat_scroll.saturating_add_signed(whole as isize);
        } else if over(plan.desk.info) {
            terminal.info_scroll = terminal.info_scroll.saturating_add_signed(whole as isize);
        } else {
            state.tab_mut().document.editor.scroll_by(whole as isize);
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
    Save,
    Tip,
    Template,
    Extern,
    Close,
    /// Der Reiter eines freien Systems.
    TabButton(System),
    /// Die beiden Antworten auf eine Rückfrage.
    Yes,
    No,
    /// Ein Baustein im Gesprächsfeld.
    Topic(Topic),
    Need,
    Explain,
    AskTip,
    Trick,
    /// Im kleinen Fenster: zwischen Code und Gespräch.
    Switch,
}

impl Knob {
    fn in_conversation(self) -> bool {
        matches!(self, Self::Topic(_) | Self::Need | Self::Explain | Self::AskTip | Self::Trick)
    }
}

const FOOT: [Knob; 5] = [Knob::Save, Knob::Tip, Knob::Template, Knob::Extern, Knob::Close];

fn label(knob: Knob, state: &State, mac: bool, asking: bool) -> String {
    let document = &state.tab().document;
    let question = document.has_conflict();
    match knob {
        Knob::Save if mac => t!("Speichern und starten (Cmd+S)", "Save and run (Cmd+S)").into(),
        Knob::Save => t!("Speichern und starten (Strg+S)", "Save and run (Ctrl+S)").into(),
        Knob::Topic(topic) => topic.entry().title.get().into(),
        Knob::Need => t!("Was brauche ich?", "What do I need?").into(),
        Knob::Explain => t!("Erklär den Fehler", "Explain the error").into(),
        Knob::Trick => t!("Geht es kürzer?", "Can it be shorter?").into(),
        Knob::Switch if asking => to_code().into(),
        Knob::Switch => t!("Fragen", "Ask").into(),
        Knob::Tip | Knob::AskTip => {
            let next = state.session.next_tip(state.active);
            next.map_or_else(
                || t!("Keine Tipps", "No hints").into(),
                |n| t!(format!("Tipp {n}"), format!("Hint {n}")),
            )
        }
        Knob::TabButton(system) => {
            let dirty = if state.station(system).document.is_unsaved() { " *" } else { "" };
            format!("{}{dirty}", system.chapter().name)
        }
        Knob::Template => t!("Vorlage", "Template").into(),
        Knob::Extern => t!("Extern öffnen", "Open externally").into(),
        Knob::Close => t!("Schließen (Esc)", "Close (Esc)").into(),
        Knob::Yes if question => t!("Meinen Stand behalten", "Keep my version").into(),
        Knob::No if question => t!("Neuen Stand laden", "Load the new version").into(),
        Knob::Yes => t!("Ja, Vorlage", "Yes, template").into(),
        Knob::No => t!("Abbrechen", "Cancel").into(),
    }
}

fn to_code() -> &'static str {
    t!("Zum Code", "To code")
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
        terminal.moved = now;
        let command = match knob {
            Knob::Save => Some(EditCommand::Save),
            Knob::Close => {
                // Der Knopf schließt, auch wenn gerade gefragt wird.
                terminal.focus(false);
                Some(EditCommand::Close)
            }
            Knob::Tip => {
                state.session.reveal_tip(state.active);
                // Der Tipp steht unter dem Gespräch.
                if terminal.plan.as_ref().is_some_and(|p| p.overlay) {
                    terminal.focus(false);
                }
                None
            }
            Knob::Switch => Some(EditCommand::Toggle),
            Knob::Topic(_) | Knob::Need | Knob::Explain | Knob::AskTip | Knob::Trick => {
                // Die Rückfrage hat Vorrang.
                if !terminal.question {
                    chat::click(knob, terminal, state);
                }
                None
            }
            Knob::TabButton(system) => {
                if system != state.active && state.session.is_unlocked(system) {
                    state.active = system;
                    terminal.switched();
                }
                None
            }
            Knob::Template => {
                terminal.question = !state.tab().document.has_conflict();
                None
            }
            Knob::Extern => {
                if state.tab().document.is_unsaved() {
                    terminal.message = Some(
                        t!(
                            "Außen siehst du den gespeicherten Stand. Das Ungespeicherte steht \
                             nur hier.",
                            "Outside you see the saved version. Unsaved changes exist only here."
                        )
                        .into(),
                    );
                }
                state.open(state.active);
                None
            }
            Knob::Yes if state.tab().document.has_conflict() => {
                state.tab_mut().document.keep_mine();
                terminal.message = None;
                None
            }
            Knob::No if state.tab().document.has_conflict() => {
                state.tab_mut().document.take_external();
                terminal.message = None;
                None
            }
            Knob::Yes => {
                state.tab_mut().document.reset_to_template();
                terminal.question = false;
                None
            }
            Knob::No => {
                terminal.question = false;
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
        terminal.dragging = false;
    }
    let Some(at) = cursor else { return };
    if buttons.just_pressed(MouseButton::Left) && !terminal.question {
        if plan.chat.is_some_and(|r| inside(r, at)) {
            terminal.focus(true);
            terminal.moved = now;
            return;
        }
        if inside(plan.desk.editor, at) {
            terminal.focus(false);
        }
    }
    if plan.chat.is_some_and(|r| inside(r, at)) && !terminal.dragging {
        return;
    }
    let (row, column) = plan.cell(at);
    let editor = &mut state.tab_mut().document.editor;
    let absolute_row = editor.top_row().saturating_add_signed(row);
    if buttons.just_pressed(MouseButton::Left) && inside(plan.desk.editor, at) && !terminal.question
    {
        let twice = terminal
            .click_at
            .is_some_and(|(t, r, s)| now - t < DOUBLE_CLICK && r == row && s.abs_diff(column) <= 1);
        if twice {
            editor.select_word(absolute_row, column);
            terminal.click_at = None;
        } else {
            let select = terminal.held.contains(&KeyCode::ShiftLeft)
                || terminal.held.contains(&KeyCode::ShiftRight);
            editor.click(absolute_row, column, select);
            terminal.click_at = Some((now, row, column));
            terminal.dragging = true;
        }
        terminal.moved = now;
    } else if terminal.dragging && terminal.click_at.is_none_or(|(_, r, s)| (r, s) != (row, column))
    {
        // Über den Rand gezogen rollt der Text mit.
        editor.click(absolute_row, column, true);
        terminal.click_at = None;
        terminal.moved = now;
    }
}

/// Die Fehlerzeile nachführen und den Fehler so liefern, wie er jetzt stimmt.
pub fn mark(state: &mut State) -> Option<RunState> {
    let station = state.tab_mut();
    let computer = station.computer.as_ref().ok()?;
    let mut status = computer.status();
    let editor = &mut station.document.editor;
    let (RunState::Problem(f) | RunState::Crashed(f)) = &mut status else {
        editor.set_error_line(None);
        return Some(status);
    };
    let source = computer.source();
    editor
        .set_error_line(f.line.zip(source).map(|(line, q)| (q, (line as usize).saturating_sub(1))));
    if let Some(line) = f.line {
        match editor.error_line() {
            Some(z) => f.line = Some(z as u32 + 1),
            // Lieber keine Zeile als eine falsche.
            None => {
                f.title = t!(
                    format!("{} (gespeichert in Zeile {line})", f.title),
                    format!("{} (line {line} when saved)", f.title)
                );
                f.line = None;
            }
        }
    }
    Some(status)
}

fn color(f: Shade) -> Color {
    match f {
        Shade::Normal => ICE,
        Shade::Keyword => Color::srgb(1.0, 0.62, 0.45),
        Shade::Number => Color::srgb(0.95, 0.82, 0.45),
        Shade::StringLit => Color::srgb(0.62, 0.90, 0.55),
        Shade::Comment => Color::srgb(0.50, 0.62, 0.70),
        Shade::Macro => Color::srgb(0.80, 0.68, 1.0),
        Shade::Type => TEAL,
        Shade::Lifetime => Color::srgb(1.0, 0.55, 0.75),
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
    shown: (Vec<(String, Shade)>, f64),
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
    for i in 0..INFO_LINES {
        commands.spawn((text(), BackgroundColor(Color::NONE), InfoLine(i), ChildOf(info)));
    }
    commands.spawn((text(), BackgroundColor(GROUND), More, ChildOf(info)));
    commands.spawn((text(), BackgroundColor(GROUND), Question, ChildOf(info)));

    let tabs = System::ALL.map(Knob::TabButton);
    let others = [Knob::Yes, Knob::No, Knob::Switch];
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

fn tone(tone: Tone) -> (Color, Color) {
    let back = match tone {
        Tone::Code => Color::srgba(0.0, 0.0, 0.0, 0.55),
        Tone::Banner => TEAL,
        _ => Color::NONE,
    };
    (outage::color(tone), back)
}

/// Alles, was unter dem Code steht.
fn info_lines(
    terminal: &Terminal,
    state: &State,
    status: Option<&RunState>,
    values: Option<(f64, f64)>,
    width: f64,
    size: f64,
) -> Sheet {
    let computer = state.tab().computer.as_ref();
    let message = computer.ok().and_then(bord::BoardComputer::message);
    let panel = Readout {
        system: state.active,
        status,
        folder_problem: computer.err().map(String::as_str),
        has_program: computer.is_ok_and(|c| c.program().is_some()),
        values,
        message: message.as_deref(),
        file: "",
        terminal: true,
    };
    // Gerollt wird statt gekürzt, darum ohne Grenze für die Höhe.
    let mut sheet = state.session.sheet(&panel, width, f64::INFINITY, size, size / 12.0);
    if let Some(message) = &terminal.message {
        let column_count = (width / (0.6 * sheet.font_px)) as usize;
        let mut lines: Vec<bord::Line> = Vec::new();
        let mut line = String::new();
        for word in message.split_whitespace() {
            if !line.is_empty() && line.chars().count() + word.chars().count() >= column_count {
                lines.push(bord::Line {
                    text: std::mem::take(&mut line),
                    tone: Tone::Caution,
                    size: 1.0,
                    space_above: 0.0,
                });
            }
            if !line.is_empty() {
                line.push(' ');
            }
            line.push_str(word);
        }
        lines.push(bord::Line { text: line, tone: Tone::Caution, size: 1.0, space_above: 0.0 });
        sheet.lines.splice(0..0, lines);
    }
    sheet
}

#[allow(clippy::type_complexity, clippy::too_many_arguments)]
pub fn draw(
    mut commands: Commands,
    time: Res<Time<Real>>,
    screen: Res<ScreenState>,
    mut game: ResMut<crate::Game>,
    mut outage: ResMut<Outage>,
    mut terminal: ResMut<Terminal>,
    (mut covered, occupied, options): (ResMut<Covered>, Res<Occupied>, Res<Options>),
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
    let values = game.voyage().steering();
    let state = outage.state();
    let status = mark(state);
    // Ein neuer Fehler holt auch seine Zeile ins Bild.
    let problem = match &status {
        Some(RunState::Problem(f) | RunState::Crashed(f)) => Some(f.explanation.clone()),
        _ => None,
    };

    let l = options.layout([f64::from(window_size.x), f64::from(window_size.y)]);
    let s = l.scale;
    // Unter allem, was die Leistungsanzeige oben rechts belegt.
    let below = occupied.0.iter().filter(|r| r.min[1] <= 10.0 && r.min[0] > 0.5 * l.window[0]);
    let below = below.map(|r| r.min[1] + r.size[1]).fold(0.0, f64::max);
    let readouts = if state.session.is_unlocked(System::Engine) {
        Readouts::Engine
    } else if state.session.is_solved(System::EmergencyPower, 0) {
        Readouts::Battery
    } else {
        Readouts::None
    };
    let side = l.talk(below, readouts);
    let question = if state.tab().document.has_conflict() {
        Some(t!(
            "Die Datei wurde außerhalb geändert. Welcher Stand soll gelten?",
            "The file was changed outside the game. Which version should count?"
        ))
    } else {
        terminal.question.then_some(t!(
            "Vorlage wiederherstellen? Sie ersetzt den ganzen Text. Rückgängig holt ihn zurück.",
            "Restore the template? It replaces the whole text. Undo brings it back."
        ))
    };
    // Über dem Code würde das Gespräch die Rückfrage verdecken.
    if side.is_none() && question.is_some() && terminal.asking {
        terminal.focus(false);
    }
    let lengths = |knobs: &[Knob]| -> Vec<usize> {
        let asking = terminal.asking;
        knobs.iter().map(|&k| label(k, state, mac, asking).chars().count()).collect()
    };
    let mut foot = FOOT.to_vec();
    if side.is_none() {
        // Gleich lang, ob „Fragen“ oder „Zum Code“: nichts springt.
        foot.push(Knob::Switch);
    }
    let tabs: Vec<Knob> = System::ALL
        .into_iter()
        .filter(|&s| state.session.is_unlocked(s))
        .map(Knob::TabButton)
        .collect();
    let mut foot_lengths = lengths(&foot);
    if side.is_none() {
        foot_lengths[FOOT.len()] = to_code().len();
    }
    let desk = l.desk(&foot_lengths, &lengths(&tabs));
    let talk_area = side.or_else(|| terminal.asking.then(|| desk.over()));
    (covered.0, covered.1) = (Some(desk.panel), side);
    let font = desk.font;
    let cw = 0.6 * font;
    let lh = (1.35 * font).round();
    let lift = 0.5 * (lh - 1.2 * font);
    let (system, task) = (state.active, state.session.open_task(state.active));
    let document = &mut state.tab_mut().document;
    terminal.jump.follow(system, task, document);
    let digits = document.editor.line_count().to_string().len().max(2);
    let gutter = (digits + 1) as f64 * cw;
    let rows = ((desk.editor.size[1] / lh) as usize).clamp(1, ROWS);
    let cols = ((desk.editor.size[0] - gutter) / cw) as usize;
    // Eine Spalte bleibt für den Cursor am Zeilenende.
    document.editor.set_view_size(cols.saturating_sub(1), rows);
    if terminal.info_key.0 != problem
        && let Some(line_no) = document.editor.error_line()
    {
        document.editor.scroll_to_line(line_no);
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
    let edge = if terminal.asking { ICE.with_alpha(0.14) } else { TEAL };
    commands.entity(panel_id.into_inner()).insert_if_neq(BorderColor::all(edge));
    for (&area, mut node) in &mut areas {
        let r = if area == Area::Editor { desk.editor } else { desk.info };
        place(&mut node, true, local(r));
    }

    let editor = &state.tab().document.editor;
    let chars = editor.chars();
    let wrapped = editor.rows();
    let top_row = editor.top_row();
    let (cursor_row, cursor_col) = editor.row_column(editor.cursor());
    let cursor_line = wrapped[cursor_row].line;
    let error = editor.error_line();
    let selection = editor.selection();
    let x = |col: usize| gutter + col as f64 * cw;
    let y = |row: usize| row as f64 * lh;
    // Angefangenes erscheint nur dort, wohin getippt wird.
    let asking = terminal.asking;
    let preedit = if asking { 0 } else { terminal.preedit.chars().count() };
    let blink = (time.elapsed_secs_f64() - terminal.moved) % BLINK < 0.5 * BLINK
        || std::env::var_os("FLIPBURN_SCREENSHOT").is_some();

    for (&highlight, mut node, mut bg) in &mut highlights {
        let (r, color) = match highlight {
            Highlight::Line => {
                // Alle Reihen der Zeile mit dem Cursor.
                let mine: Vec<usize> = (top_row..wrapped.len().min(top_row + rows))
                    .filter(|&i| wrapped[i].line == cursor_line)
                    .collect();
                let r = mine.first().map(|&first| Rect {
                    min: [0.0, y(first - top_row)],
                    size: [desk.editor.size[0], mine.len() as f64 * lh],
                });
                (r, ICE.with_alpha(0.06))
            }
            Highlight::Error(i) => {
                let row = wrapped.get(top_row + i).filter(|r| i < rows && Some(r.line) == error);
                let r = row.map(|_| Rect { min: [0.0, y(i)], size: [desk.editor.size[0], lh] });
                (r, RED.with_alpha(0.30))
            }
            Highlight::Selection(i) => {
                let row = wrapped.get(top_row + i).filter(|_| i < rows);
                let r = row.zip(selection).and_then(|(r, (from, to))| {
                    // Ein markiertes Zeilenende ist eine Spalte breit.
                    let row_end = r.end + usize::from(r.is_last);
                    let (a, b) = (from.max(r.start), to.min(row_end));
                    (a < b).then(|| Rect {
                        min: [x(r.indent + a - r.start), y(i)],
                        size: [(b - a) as f64 * cw, lh],
                    })
                });
                (r, Color::srgba(0.25, 0.55, 0.85, 0.45))
            }
            Highlight::Cursor => {
                let visible = (top_row..top_row + rows).contains(&cursor_row) && blink && !asking;
                let r = visible.then(|| Rect {
                    min: [x(cursor_col + preedit) - 1.0, y(cursor_row - top_row) + 1.0],
                    size: [2.0, lh - 2.0],
                });
                (r, TEAL)
            }
        };
        place(&mut node, r.is_some(), r.unwrap_or(Rect { min: [0.0; 2], size: [0.0; 2] }));
        bg.set_if_neq(BackgroundColor(if r.is_some() { color } else { Color::NONE }));
    }

    let colors = editor.colors();
    for (entity, mut code, mut node) in &mut codes {
        let i = code.row;
        let row = wrapped.get(top_row + i).filter(|_| i < rows);
        let mut runs: Vec<(String, Shade)> = Vec::new();
        if let Some(r) = row {
            for k in r.start..r.end {
                // Leerzeichen haben keine Farbe und verlängern den Lauf.
                match runs.last_mut() {
                    Some(run) if run.1 == colors[k] || chars[k] == ' ' => run.0.push(chars[k]),
                    _ => runs.push((chars[k].to_string(), colors[k])),
                }
            }
        }
        // Die angefangene Tottaste steht vor dem Cursor.
        if preedit > 0 && top_row + i == cursor_row {
            runs.push((terminal.preedit.clone(), Shade::Lifetime));
        }
        let left = row.map_or(0.0, |r| x(r.indent));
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
                    TextColor(color(*f)),
                    ChildOf(entity),
                ));
            }
            code.shown = (runs, font);
        }
    }

    // Unter dem Code: Erklärung, Aufgabe, Werte und Tipps.
    let info_font = (l.font(11.5).max(10.5) * desk.text).max(9.5);
    let values = values.filter(|_| state.active == System::Attitude);
    let sheet = info_lines(terminal, state, status.as_ref(), values, desk.info.size[0], info_font);
    let heights: Vec<f64> =
        sheet.lines.iter().take(INFO_LINES).map(|z| z.height(sheet.font_px)).collect();
    let progress = (problem, state.session.tip_state(state.active));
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
    if terminal.info_key != progress {
        // Ein neuer Tipp steht unten, ein neuer Fehler oben.
        let task = terminal.info_key.1.map(|t| t.0);
        let tip = terminal.info_key.0 == progress.0
            && progress.1.is_some_and(|(n, count)| count > 0 && task.is_none_or(|a| a == n));
        terminal.info_scroll = if tip { limit } else { 0 };
        terminal.info_key = progress;
    }
    terminal.info_scroll = terminal.info_scroll.min(limit);
    let first = terminal.info_scroll;

    let name = state.tab().document.is_unsaved();
    let file = state.active.chapter().file;
    let (word, word_tone) = bord::status_word(status.as_ref());
    let (word, word_color) = if crashed {
        (t!("ZERSTÖRT · Esc, R", "DESTROYED · Esc, R"), RED)
    } else {
        (word, outage::color(word_tone))
    };
    let head_font = l.font(12.5).max(11.0);

    for (mut text, mut tf, mut tint, mut node, bg, head, status, row, line, more, ask, knob) in
        &mut texts
    {
        if head.is_some() {
            let r = local(desk.head);
            at(&mut node, true, r.min[0], r.min[1]);
            // Neben dem Zustandswort: im schmalen Fenster ohne Dateinamen.
            let space_left = (desk.head.size[0] / (0.6 * head_font)) as usize;
            let space_left = space_left.saturating_sub(word.chars().count() + 1);
            let unsaved = t!("ungespeichert", "unsaved");
            let dirty = format!("{file} · {unsaved}");
            let (wanted, color) = if name {
                let fits = dirty.chars().count() <= space_left;
                (if fits { dirty.as_str() } else { unsaved }, AMBER)
            } else {
                (if file.len() <= space_left { file } else { "" }, ICE)
            };
            write(&mut text, &mut tf, &mut tint, wanted, head_font, color);
        } else if status.is_some() {
            let r = local(desk.head);
            let w = 0.6 * head_font * word.chars().count() as f64;
            at(&mut node, true, r.min[0] + r.size[0] - w, r.min[1]);
            write(&mut text, &mut tf, &mut tint, word, head_font, word_color);
        } else if let Some(&Gutter(i)) = row {
            let r = wrapped.get(top_row + i).filter(|r| i < rows && r.is_first);
            let wanted = r.map_or(String::new(), |r| format!("{:>digits$}", r.line + 1));
            at(&mut node, r.is_some(), 0.0, y(i) + lift);
            let color = match r {
                Some(r) if Some(r.line) == error => RED,
                Some(r) if r.line == cursor_line => ICE,
                _ => DIM.with_alpha(0.45),
            };
            write(&mut text, &mut tf, &mut tint, &wanted, font, color);
        } else if let Some(&InfoLine(i)) = line {
            let z = sheet.lines.get(i).filter(|_| i >= first && question.is_none());
            let top: f64 = heights.get(first..i).map_or(0.0, |h| h.iter().sum());
            // Nur ganze Zeilen.
            let z = z.filter(|_| top + heights[i] <= room + 0.5);
            let gap = z.map_or(0.0, |z| z.space_above * sheet.font_px);
            at(&mut node, z.is_some(), 0.0, top + gap);
            if let Some(z) = z {
                let size = (z.size * sheet.font_px).max(1.0);
                let (color, back) = tone(z.tone);
                write(&mut text, &mut tf, &mut tint, &z.text, size, color);
                if let Some(mut bg) = bg {
                    bg.set_if_neq(BackgroundColor(back));
                }
            }
        } else if more.is_some() {
            let below = first < limit && question.is_none();
            let w = 0.6 * info_font * (more_text().chars().count() + 1) as f64;
            let pos = [desk.info.size[0] - w, desk.info.size[1] - more_height];
            at(&mut node, below, pos[0], pos[1]);
            write(&mut text, &mut tf, &mut tint, more_text(), info_font, AMBER);
        } else if ask.is_some() {
            at(&mut node, question.is_some(), 0.0, 4.0 * s);
            if let Some(q) = question {
                let column_count = (desk.info.size[0] / (0.6 * head_font)) as usize;
                let wanted = wrap(q, column_count);
                write(&mut text, &mut tf, &mut tint, &wanted, head_font, AMBER);
            }
        } else if let Some(&KnobText(knob)) = knob {
            let dim = matches!(knob, Knob::Tip | Knob::AskTip)
                && state.session.next_tip(state.active).is_none();
            let color = if dim { DIM.with_alpha(0.45) } else { ICE };
            let wanted = label(knob, state, mac, asking);
            write(&mut text, &mut tf, &mut tint, &wanted, desk.button_font, color);
        }
    }
    let mut answer_x = local(desk.info).min[0];
    let question_rows = question
        .map_or(0, |q| wrap(q, (desk.info.size[0] / (0.6 * head_font)) as usize).lines().count());
    let answer_y = local(desk.info).min[1] + 12.0 * s + 1.25 * head_font * question_rows as f64;
    let mut ordered: Vec<_> = knobs.iter_mut().collect();
    ordered.sort_by_key(|k| *k.0 == Knob::No);
    for (&knob, interaction, mut node, mut bg, mut border) in ordered {
        // Die setzt das Gesprächsfeld.
        if knob.in_conversation() {
            continue;
        }
        let r = match foot.iter().position(|&k| k == knob) {
            Some(i) => Some(local(desk.buttons[i])),
            None if matches!(knob, Knob::TabButton(_)) => {
                tabs.iter().position(|&k| k == knob).map(|i| local(desk.tabs[i]))
            }
            None if knob == Knob::Switch => None,
            None => question.map(|_| {
                let chars = label(knob, state, mac, asking).chars().count() as f64;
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
        let main = knob == Knob::Save && name || knob == Knob::TabButton(state.active);
        let base = if main { TEAL.with_alpha(0.22) } else { ICE.with_alpha(0.05) };
        bg.set_if_neq(BackgroundColor(if hover { ICE.with_alpha(0.16) } else { base }));
        border.set_if_neq(BorderColor::all(if main { TEAL } else { ICE.with_alpha(0.3) }));
    }

    // Beim Zusammensetzen erscheint das Auswahlfeld von macOS am Cursor.
    if window.ime_enabled && !asking {
        let pos = Vec2::new(
            (desk.editor.min[0] + x(cursor_col)) as f32,
            (desk.editor.min[1] + y(cursor_row.saturating_sub(top_row) + 1)) as f32,
        );
        if window.ime_position.distance(pos) > 1.0 {
            window.ime_position = pos;
        }
    }
}

/// Der Hinweis, dass darunter noch etwas steht.
fn more_text() -> &'static str {
    t!(" mehr: Mausrad ↓", " more: wheel ↓")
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
    let (template, file) = (state.active.chapter().template, state.tab().file.clone());
    let document = &mut state.tab_mut().document;
    terminal.show();
    match wanted {
        "auswahl" => {
            let text = document.editor.text();
            let line = text.lines().position(|l| l.contains("pub fn ")).unwrap_or(0);
            let row = document.editor.rows().iter().position(|r| r.line == line).unwrap_or(0);
            document.editor.click(row, 4, false);
            document.editor.click(row + 2, 12, true);
        }
        "konflikt" => {
            document.editor.newline();
            document.editor.type_text("// mein Versuch");
            let other = format!("// von außen\n{template}");
            if std::env::var_os("FLIPBURN_PROGRAMME").is_some()
                && let Err(e) = std::fs::write(&file, other)
            {
                eprintln!("Datei nicht geschrieben: {e}");
            }
            document.sync();
        }
        "vorlage" => terminal.question = true,
        _ => {}
    }
}

/// Die Systeme, die ohne Fenster laufen; `outage` hängt `draw` dazu.
pub fn add_input(app: &mut App) {
    app.init_resource::<Terminal>()
        .init_resource::<Options>()
        .add_message::<KeyboardInput>()
        .add_message::<KeyboardFocusLost>()
        .add_message::<Ime>()
        .add_systems(PreUpdate, input.after(InputSystems));
}

#[cfg(test)]
mod tests;

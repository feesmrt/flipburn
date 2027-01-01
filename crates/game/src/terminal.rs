//! The board terminal: code is written inside the game. Text, cursor and file are in `bord`, the
//! translation of keys in `keymap`, the layout in `mission::layout`; here they are only connected
//! and drawn.
//!
//! While it is open the keyboard belongs to the text: [`input`] reads the key presses itself and
//! then clears `ButtonInput`, so that no other system sees them. It runs in `PreUpdate` after
//! Bevy's input (and after the menu's input). [`pointer()`] (buttons and mouse) and [`draw`] run in
//! `Update`, added by the learning mode. The module owns [`Terminal`].
//!
//! Beside the terminal lies the conversation with the board computer ([`chat`]). Typing goes into
//! only one of the two; Cmd+E or Ctrl+E switches.
//!
//! Only for pictures (`FLIPBURN_SCREENSHOT` with its own `FLIPBURN_PROGRAMS`):
//! `FLIPBURN_TERMINAL=1`, `selection`, `conflict` (file conflict) or `template` (template
//! question). With `FLIPBURN_QUESTION="text"` this question is asked; `need`, `error` and `trick`
//! press the buttons of those names, `type:text` leaves the text in the line.

pub mod chat;

use crate::{
    instruments::{AMBER, Covered, DIM, GROUND, ICE, Occupied, RED, TEAL},
    keymap::{EditCommand, Mods, compile},
    menu::{Menu, Options},
    outage::{self, CaptainRun, Outage, State},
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
use bord::{Readout, RunState, Shade, Sheet, System, Tone, Topic, project::Which};
use lang::t;
use mission::{
    layout::{self, Readouts},
    screen::Rect,
    trade::Program as Bought,
};
use std::collections::HashSet;

/// At most this many code rows and selection columns.
const ROWS: usize = 64;
/// At most this many text lines below the code.
const INFO_LINES: usize = 120;
/// Longest time between the clicks of a double click in s.
const DOUBLE_CLICK: f64 = 0.4;
/// Period of the cursor blink in s.
const BLINK: f64 = 1.06;

/// Where things currently are, for mouse and wheel.
#[derive(Clone, Debug)]
pub struct Plan {
    /// Layout of the terminal.
    pub desk: layout::Desk,
    /// Left edge of the code.
    pub text_x: f64,
    /// Character width.
    pub cw: f64,
    /// Line height.
    pub lh: f64,
    /// The chat panel, if visible.
    pub chat: Option<Rect>,
    /// There was no room for it beside the lens: it lies over the code.
    pub overlay: bool,
}

impl Plan {
    /// Row (from the top edge, may be negative) and column under the mouse.
    fn cell(&self, at: Vec2) -> (isize, usize) {
        let row = (f64::from(at.y) - self.desk.editor.min[1]) / self.lh;
        let column = ((f64::from(at.x) - self.text_x) / self.cw).round().max(0.0);
        (row.floor() as isize, column as usize)
    }
}

/// Whether a cursor position lies in a rectangle.
fn inside(r: Rect, at: Vec2) -> bool {
    [at.x, at.y]
        .into_iter()
        .enumerate()
        .all(|(i, v)| f64::from(v) >= r.min[i] && f64::from(v) < r.min[i] + r.size[i])
}

/// State of the terminal apart from text and file.
#[derive(Resource, Default)]
pub struct Terminal {
    /// Shown and owning the keyboard.
    pub open: bool,
    /// Keys held, no matter who receives them.
    held: HashSet<KeyCode>,
    /// Still held when closing: they count only after release.
    stuck: HashSet<KeyCode>,
    /// The key that opened it; its repeats write nothing.
    opener: Option<KeyCode>,
    /// AltGr is held.
    alt_graph: bool,
    /// Dead key in progress (macOS).
    preedit: String,
    /// "Restore template" waits for an answer.
    question: bool,
    /// Message to the player, e.g. a failure when saving.
    message: Option<String>,
    /// Geometry of the last frame drawn.
    pub plan: Option<Plan>,
    /// Scroll position of the field below the code, in lines.
    info_scroll: usize,
    /// Last shown error and hint count, for scrolling along.
    info_key: (Option<String>, Option<(usize, usize)>),
    /// A mouse selection is in progress.
    dragging: bool,
    /// Time and cell of the last click.
    click_at: Option<(f64, isize, usize)>,
    /// Time of the last input; the cursor blinks only after that.
    moved: f64,
    /// What the mouse wheel has not yet added up to a line.
    wheel_remainder: f64,
    /// History and input line of the board computer.
    pub talk: bord::Conversation,
    /// The keyboard belongs to the question, not to the code.
    pub asking: bool,
    /// First entry of the history shown.
    chat_scroll: usize,
    /// Scroll to the new answer at the next draw.
    chat_jump: bool,
    /// First shown character of the input line.
    chat_offset: usize,
    /// Brings the function of the open task into view.
    jump: bord::Jump,
    /// The field below the code shows the story so far.
    pub log: bool,
    /// The name of a new file of the project being typed.
    naming: Option<String>,
}

impl Terminal {
    /// After changing the tab nothing started before holds any more.
    fn switched(&mut self) {
        (self.question, self.message, self.click_at, self.dragging) = (false, None, None, false);
        (self.info_scroll, self.info_key) = (0, (None, None));
        self.focus(false);
        (self.chat_scroll, self.chat_jump) = (0, true);
        self.jump.reset();
        self.log = false;
        self.naming = None;
    }

    /// Removes a standing message.
    pub fn forget_message(&mut self) {
        self.message = None;
    }

    /// Code or question.
    pub fn focus(&mut self, asking: bool) {
        self.asking = asking;
        self.dragging = false;
        self.preedit.clear();
    }

    /// Opens the terminal with the focus on the code.
    pub fn show(&mut self) {
        self.open = true;
        self.question = false;
        self.focus(false);
        self.chat_jump = true;
        self.jump.reset();
    }

    /// Forgets everything except the held keys: for another voyage.
    pub fn reset(&mut self) {
        let (held, stuck) = (std::mem::take(&mut self.held), std::mem::take(&mut self.stuck));
        *self = Self { held, stuck, ..Self::default() };
    }

    /// Closes; keys still held only count again after release.
    pub fn close(&mut self) {
        self.open = false;
        self.question = false;
        self.naming = None;
        self.focus(false);
        self.stuck = self.held.iter().copied().filter(|&k| !is_modifier(k)).collect();
    }

    /// Modifier keys from the held keys.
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

/// Shift, Ctrl, Alt or Cmd.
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

/// Executes an editor command or button: into the question line or the code, unless a confirmation
/// is pending.
pub fn apply(
    command: EditCommand,
    terminal: &mut Terminal,
    state: &mut State,
    clipboard: Option<&mut Clipboard>,
) {
    use EditCommand as E;
    if terminal.question {
        // The confirmation is waiting; only Esc cancels it.
        if command == E::Close {
            terminal.question = false;
        }
        return;
    }
    if terminal.naming.is_some() {
        name_file(command, terminal, state);
        return;
    }
    if command == E::Toggle {
        terminal.focus(!terminal.asking);
        return;
    }
    // What goes into the question never reaches the code.
    if terminal.asking && command != E::Save {
        chat::command(command, terminal, state, clipboard);
        return;
    }
    if command == E::Save {
        save(terminal, state);
        return;
    }
    let editor = &mut state.document_mut().editor;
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
            // Store first, then remove: otherwise the text would be gone.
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
            // Without text in the clipboard nothing happens.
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
        E::Close => terminal.close(),
        E::Save | E::Toggle => {}
    }
}

/// Saves the text shown and starts building it.
fn save(terminal: &mut Terminal, state: &mut State) {
    match state.document_mut().save() {
        Ok(text) => {
            terminal.message = None;
            match state.shown_project_mut() {
                Some(shown) => shown.saved(),
                None => {
                    if let Ok(computer) = &mut state.tab_mut().computer {
                        computer.source_saved(&text);
                    }
                }
            }
        }
        Err(message) => terminal.message = Some(message),
    }
}

/// Keys while the name of a new file is asked for.
fn name_file(command: EditCommand, terminal: &mut Terminal, state: &mut State) {
    use EditCommand as E;
    let Some(name) = &mut terminal.naming else { return };
    match command {
        E::Text(text) => {
            // A little longer than a name may be, so that the refusal can say why.
            name.extend(text.chars().filter(|c| !c.is_control()));
            *name = name.chars().take(32).collect();
        }
        E::Backspace(_) => {
            name.pop();
        }
        E::NewLine => {
            let Some(project) = state.shown_project_mut() else { return };
            match project.create(name) {
                Ok(()) => terminal.switched(),
                Err(why) => terminal.message = Some(why),
            }
        }
        E::Close => {
            terminal.naming = None;
            terminal.message = None;
        }
        _ => {}
    }
}

/// Reads keyboard, dead keys and mouse wheel and keeps them from everybody else.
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
    menu: Option<Res<Menu>>,
) {
    let terminal = &mut *terminal;
    // The menu has the keyboard; here we only keep count of what is pressed.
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
    // Composed characters from dead keys.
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

    // The wheel scrolls whichever of chat, info field or code is under the cursor.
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
            state.document_mut().editor.scroll_by(whole as isize);
        }
        scroll.delta = Vec2::ZERO;
    }

    // macOS composes dead keys only with text input switched on.
    if let Some(window) = window.as_mut() {
        let wanted = mac && terminal.open;
        if window.ime_enabled != wanted {
            window.ime_enabled = wanted;
        }
    }

    // Clear the key state for all other systems; after closing, keep only stuck keys cleared.
    if terminal.open || was_open {
        // Shift stays valid outside the panel: for "RADIAL IN" by click.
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

/// Buttons of the terminal and of the chat panel.
#[derive(Component, Clone, Copy, PartialEq, Debug)]
pub enum Knob {
    /// Save and run.
    Save,
    /// Reveal a hint.
    Tip,
    /// Restore the template.
    Template,
    /// Open in an external editor.
    Extern,
    /// Close the terminal.
    Close,
    /// The tab of an unlocked system.
    TabButton(System),
    /// The two answers to a confirmation.
    Yes,
    /// The second answer.
    No,
    /// A building block in the chat panel.
    Topic(Topic),
    /// "What do I need?"
    Need,
    /// Explain the error.
    Explain,
    /// Hint from the board computer.
    AskTip,
    /// Can it be shorter?
    Trick,
    /// In a small window: between code and conversation.
    Switch,
    /// Between the player's own program and the bought one.
    Source,
    /// The story so far, in place of the tasks.
    Log,
    /// From the chapters to the projects.
    Projects,
    /// From one project to the other.
    OtherProject,
    /// Hands the ship to the captain or takes it back.
    Captain,
    /// Switches between the own and the built-in autopilot.
    OwnPilot,
    /// And back.
    Chapters,
    /// A file of the project.
    ProjectFile(usize),
    /// A new file of the project.
    NewFile,
}

/// The program that can be bought for a system.
fn bought_for(system: System) -> Option<Bought> {
    match system {
        System::Scanner => Some(Bought::Scanner),
        System::Defence => Some(Bought::Defence),
        System::Solar => Some(Bought::Arrays),
        System::Tractor => Some(Bought::Tractor),
        _ => None,
    }
}

/// The program that can be bought for what the terminal shows: a chapter's or the docking
/// program.
fn source_of(state: &State) -> Option<Bought> {
    match (state.viewing_project, state.viewing) {
        (false, _) => bought_for(state.active),
        (true, Which::Docking) => Some(Bought::Docking),
        (true, Which::Captain | Which::Autopilot) => None,
    }
}

impl Knob {
    /// Whether the button belongs to the chat panel.
    fn in_conversation(self) -> bool {
        matches!(self, Self::Topic(_) | Self::Need | Self::Explain | Self::AskTip | Self::Trick)
    }
}

/// Buttons at the foot of the terminal, in order.
const FOOT: [Knob; 5] = [Knob::Save, Knob::Tip, Knob::Template, Knob::Extern, Knob::Close];

/// Caption of a button for the current state.
fn label(knob: Knob, state: &State, mac: bool, asking: bool, bought: bool) -> String {
    let question = state.document().has_conflict();
    match knob {
        Knob::Save if mac => t!("Speichern und starten (Cmd+S)", "Save and run (Cmd+S)").into(),
        Knob::Save => t!("Speichern und starten (Strg+S)", "Save and run (Ctrl+S)").into(),
        Knob::Topic(topic) => topic.entry().title.get().into(),
        Knob::Need => t!("Was brauche ich?", "What do I need?").into(),
        Knob::Explain => t!("Erklär den Fehler", "Explain the error").into(),
        Knob::Trick => t!("Geht es kürzer?", "Can it be shorter?").into(),
        Knob::Switch if asking => to_code().into(),
        Knob::Switch => t!("Fragen", "Ask").into(),
        // Which of the two runs; short, the foot has little room.
        Knob::Source if bought => t!("Gekauft", "Bought").into(),
        Knob::Source => t!("Eigenes", "Own").into(),
        Knob::Log => t!("Funk", "Log").into(),
        Knob::Projects => t!("Projekte", "Projects").into(),
        Knob::OtherProject => match state.viewing.next() {
            Which::Docking => t!("Andocken >", "Docking >").into(),
            Which::Captain => t!("Kapitän >", "Captain >").into(),
            Which::Autopilot => t!("Autopilot >", "Autopilot >").into(),
        },
        Knob::OwnPilot if state.own_autopilot => t!("Fliegt: eigener", "Flies: own").into(),
        Knob::OwnPilot => t!("Fliegt: eingebaut", "Flies: built-in").into(),
        Knob::Captain => match state.captain_run {
            CaptainRun::None => t!("Kapitän starten", "Start captain").into(),
            CaptainRun::Active => t!("Kapitän anhalten", "Stop captain").into(),
            CaptainRun::Paused => t!("Kapitän weiter", "Captain on").into(),
        },
        Knob::Chapters => t!("< Kapitel", "< Chapters").into(),
        Knob::NewFile => t!("+ Neue Datei", "+ New file").into(),
        Knob::ProjectFile(index) => {
            let file = state.shown_project().and_then(|p| p.files().get(index));
            file.map_or_else(String::new, |f| {
                let dirty = if f.document.is_unsaved() { " *" } else { "" };
                format!("{}{dirty}", f.name)
            })
        }
        Knob::Tip | Knob::AskTip => {
            let next = next_tip(state);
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

/// The number of the next hint for what is shown.
fn next_tip(state: &State) -> Option<usize> {
    match state.shown_project() {
        Some(project) => project.next_tip(),
        None => state.session.next_tip(state.active),
    }
}

/// Caption of the switch back to the code.
fn to_code() -> &'static str {
    t!("Zum Code", "To code")
}

/// Buttons and mouse selection in the text.
#[allow(clippy::too_many_arguments)]
pub fn pointer(
    time: Res<Time<Real>>,
    buttons: Res<ButtonInput<MouseButton>>,
    window: Option<Single<&Window>>,
    knobs: Query<(&Interaction, &Knob), Changed<Interaction>>,
    mut clipboard: Option<ResMut<Clipboard>>,
    mut terminal: ResMut<Terminal>,
    mut outage: ResMut<Outage>,
    mut game: ResMut<crate::Game>,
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
                // The button closes even while a question is being typed.
                terminal.focus(false);
                Some(EditCommand::Close)
            }
            Knob::Tip => {
                match state.shown_project_mut() {
                    Some(project) => project.reveal_tip(),
                    None => state.session.reveal_tip(state.active),
                }
                // The hint is shown below the conversation.
                if terminal.plan.as_ref().is_some_and(|p| p.overlay) {
                    terminal.focus(false);
                }
                None
            }
            Knob::Switch => Some(EditCommand::Toggle),
            Knob::Source => {
                if let Some(program) = source_of(state) {
                    let voyage = game.voyage();
                    if voyage.own_solved(program) {
                        voyage.switch_program(program);
                    } else {
                        terminal.message = Some(
                            t!(
                                "Dein eigenes Programm ist noch nicht fertig: Bis dahin läuft \
                                 das gekaufte.",
                                "Your own program is not finished yet: until then the bought one \
                                 runs."
                            )
                            .into(),
                        );
                    }
                }
                None
            }
            Knob::Log => {
                terminal.log = !terminal.log;
                terminal.info_scroll = 0;
                None
            }
            Knob::Topic(_) | Knob::Need | Knob::Explain | Knob::AskTip | Knob::Trick => {
                // The confirmation takes precedence.
                if !terminal.question {
                    chat::click(knob, terminal, state);
                }
                None
            }
            Knob::Projects => {
                let which = state.viewing;
                state.show_project(game.voyage(), which);
                terminal.switched();
                None
            }
            Knob::OtherProject => {
                let which = state.viewing.next();
                state.show_project(game.voyage(), which);
                terminal.switched();
                None
            }
            Knob::Captain => {
                let voyage = game.voyage();
                voyage.toggle_captain();
                terminal.message = voyage.captain_notice().map(|n| n.text().get().into());
                None
            }
            Knob::OwnPilot => {
                let voyage = game.voyage();
                voyage.toggle_own_autopilot();
                state.own_autopilot = voyage.own_autopilot_on();
                terminal.message = voyage.own_notice().map(|n| n.text().get().into());
                None
            }
            Knob::Chapters => {
                state.viewing_project = false;
                terminal.switched();
                None
            }
            Knob::ProjectFile(index) => {
                if let Some(project) = state.shown_project_mut()
                    && project.current() != index
                {
                    project.select(index);
                    terminal.switched();
                }
                None
            }
            Knob::NewFile => {
                terminal.focus(false);
                terminal.naming = Some(String::new());
                terminal.message = None;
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
                terminal.question = !state.document().has_conflict();
                None
            }
            Knob::Extern => {
                if state.document().is_unsaved() {
                    terminal.message = Some(
                        t!(
                            "Außen siehst du den gespeicherten Stand. Das Ungespeicherte steht \
                             nur hier.",
                            "Outside you see the saved version. Unsaved changes exist only here."
                        )
                        .into(),
                    );
                }
                state.open_shown();
                None
            }
            Knob::Yes if state.document().has_conflict() => {
                state.document_mut().keep_mine();
                terminal.message = None;
                None
            }
            Knob::No if state.document().has_conflict() => {
                state.document_mut().take_external();
                terminal.message = None;
                None
            }
            Knob::Yes => {
                state.document_mut().reset_to_template();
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
    let editor = &mut state.document_mut().editor;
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
        // Dragging past the edge scrolls the text along.
        editor.click(absolute_row, column, true);
        terminal.click_at = None;
        terminal.moved = now;
    }
}

/// Updates the error line in the editor and returns the status with the line as it is now (the
/// saved line number may have shifted).
pub fn mark(state: &mut State) -> Option<RunState> {
    if let Some(project) = state.shown_project_mut() {
        let place = project.error_line().map(|(source, line)| (source.to_string(), line));
        let editor = &mut project.document_mut().editor;
        editor.set_error_line(place.as_ref().map(|(source, line)| (source.as_str(), *line)));
        return None;
    }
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
            // Better no line than a wrong one.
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

/// Syntax colour.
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

/// The terminal box.
#[derive(Component)]
pub struct Panel;
/// The two fields of the box.
#[derive(Component, Clone, Copy, PartialEq)]
pub enum Area {
    /// Code.
    Editor,
    /// Explanation below the code.
    Info,
}
/// File name line.
#[derive(Component)]
pub struct Head;
/// Status word at the top right.
#[derive(Component)]
pub struct Status;
/// Line number of a row.
#[derive(Component)]
pub struct Gutter(usize);
/// One code row and what is currently in it.
#[derive(Component, Default)]
pub struct Code {
    /// Row index from the top of the editor field.
    row: usize,
    /// Coloured runs and font size currently spawned.
    shown: (Vec<(String, Shade)>, f64),
}
/// Backgrounds and cursor of the editor.
#[derive(Component, Clone, Copy, PartialEq)]
pub enum Highlight {
    /// The line with the cursor.
    Line,
    /// Error marking of a row.
    Error(usize),
    /// Selection in a row.
    Selection(usize),
    /// The text cursor.
    Cursor,
}
/// Text line below the code.
#[derive(Component)]
pub struct InfoLine(usize);
/// Note that there is more below.
#[derive(Component)]
pub struct More;
/// Confirmation text.
#[derive(Component)]
pub struct Question;
/// Caption of a button.
#[derive(Component)]
pub struct KnobText(Knob);

/// Absolutely positioned node.
fn absolute() -> Node {
    Node { position_type: PositionType::Absolute, ..default() }
}

/// Empty single-line text.
fn text() -> impl Bundle {
    (Text::new(""), TextFont::default(), TextColor(ICE), TextLayout::no_wrap(), absolute())
}

/// Spawns the terminal: head, editor with highlights and rows, info field and buttons
/// (`GlobalZIndex` 10).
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
    // First the backgrounds, the text above them.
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

    // Field below the code.
    let info = area(&mut commands, Area::Info);
    for i in 0..INFO_LINES {
        commands.spawn((text(), BackgroundColor(Color::NONE), InfoLine(i), ChildOf(info)));
    }
    commands.spawn((text(), BackgroundColor(GROUND), More, ChildOf(info)));
    commands.spawn((text(), BackgroundColor(GROUND), Question, ChildOf(info)));

    // All buttons; which are visible is decided per frame.
    let tabs = System::ALL.map(Knob::TabButton);
    let others = [Knob::Yes, Knob::No, Knob::Switch, Knob::Source, Knob::Log];
    let project = (0..bord::docking::MAX_FILES).map(Knob::ProjectFile);
    let more = [Knob::Projects, Knob::Chapters, Knob::NewFile];
    let others_of = [Knob::OtherProject, Knob::Captain, Knob::OwnPilot];
    let project = project.chain(more).chain(others_of);
    for knob in FOOT.into_iter().chain(others).chain(tabs).chain(project) {
        spawn_knob(&mut commands, knob, panel);
    }
}

/// A button with its caption.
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

/// Logical pixels.
fn px(v: f64) -> Val {
    Val::Px(v as f32)
}

/// Shows a node at a rectangle or hides it; set only on change, every new value costs a layout.
fn place(node: &mut Mut<Node>, shown: bool, r: Rect) {
    let mut new = (**node).clone();
    new.display = if shown { Display::Flex } else { Display::None };
    if shown {
        (new.left, new.top) = (px(r.min[0]), px(r.min[1]));
        (new.width, new.height) = (px(r.size[0]), px(r.size[1]));
    }
    node.set_if_neq(new);
}

/// Shows a node at a position or hides it.
fn at(node: &mut Mut<Node>, shown: bool, x: f64, y: f64) {
    let mut new = (**node).clone();
    new.display = if shown { Display::Flex } else { Display::None };
    (new.left, new.top) = (px(x), px(y));
    node.set_if_neq(new);
}

/// Sets text, size and colour, only on change.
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

/// Text and background colour of a tone.
fn tone(tone: Tone) -> (Color, Color) {
    let back = match tone {
        Tone::Code => Color::srgba(0.0, 0.0, 0.0, 0.55),
        Tone::Banner => TEAL,
        _ => Color::NONE,
    };
    (outage::color(tone), back)
}

/// Everything below the code.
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
    // Scrolled instead of shortened, hence no height limit.
    let mut sheet = match state.shown_project() {
        Some(project) => {
            let columns = (width / (0.6 * size)) as usize;
            Sheet { font_px: size, lines: project.lines(columns), shortened: 0 }
        }
        None => state.session.sheet(&panel, width, f64::INFINITY, size, size / 12.0),
    };
    // A message goes on top, wrapped at word boundaries.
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

/// The story so far, the newest first.
fn log_lines(story: &[(&str, &str)], width: f64, font_px: f64) -> Vec<bord::Line> {
    let columns = ((width / (0.6 * font_px)) as usize).max(10);
    let line = |text: String, tone, space_above| bord::Line { text, tone, size: 1.0, space_above };
    let mut out = Vec::new();
    for (sender, text) in story.iter().rev() {
        out.push(line(sender.to_uppercase(), Tone::Good, if out.is_empty() { 0.0 } else { 0.5 }));
        out.extend(wrap(text, columns).lines().map(|l| line(l.into(), Tone::Text, 0.0)));
    }
    out
}

/// Lays out and fills the terminal every frame; hidden unless open in the ship view. Stores the
/// [`Plan`] for mouse input and reports the covered areas in `Covered`.
#[allow(clippy::type_complexity, clippy::too_many_arguments)]
pub fn draw(
    mut commands: Commands,
    time: Res<Time<Real>>,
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
    let shown = terminal.open;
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
    let voyage = game.voyage();
    let in_project = outage.state().viewing_project;
    let source = source_of(outage.state()).filter(|&p| voyage.trade().is_some_and(|t| t.owns(p)));
    let bought = source.is_some_and(|p| voyage.bought(p));
    let free = voyage.trade().is_some();
    let open = voyage.stage() == mission::Stage::Open;
    let story: Vec<(&str, &str)> =
        voyage.story_log().log().iter().map(|m| (m.sender(), m.text())).collect();
    let deals: Vec<String> =
        voyage.captain_log().iter().rev().map(mission::captain::Deal::text).collect();
    let values = game.voyage().steering();
    let state = outage.state();
    let status = mark(state);
    // A new error also brings its line into view.
    let problem = match &status {
        Some(RunState::Problem(f) | RunState::Crashed(f)) => Some(f.explanation.clone()),
        _ => match state.shown_project().map(bord::docking::Project::state) {
            Some(bord::docking::State::Problem(f, _)) => Some(f.explanation),
            _ => None,
        },
    };

    let l = options.layout([f64::from(window_size.x), f64::from(window_size.y)]);
    let s = l.scale;
    // Below everything the performance display takes at the top right.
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
    let naming = terminal.naming.as_ref().map(|name| {
        t!(
            format!("Name der neuen Datei: {name}_\n(Enter: anlegen, Esc: abbrechen)"),
            format!("Name of the new file: {name}_\n(Enter: create, Esc: cancel)")
        )
    });
    let question = if state.document().has_conflict() {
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
    // Over the code the conversation would hide the confirmation.
    if side.is_none() && question.is_some() && terminal.asking {
        terminal.focus(false);
    }
    let lengths = |knobs: &[Knob]| -> Vec<usize> {
        let asking = terminal.asking;
        knobs.iter().map(|&k| label(k, state, mac, asking, bought).chars().count()).collect()
    };
    // The template of a helper file is empty, restoring it would only delete.
    let helper = state.shown_project().is_some_and(|p| p.current() != 0);
    let mut foot = FOOT.to_vec();
    if helper {
        foot.retain(|&k| k != Knob::Template);
    }
    // Same length whether "Ask" or "To code": nothing jumps.
    if side.is_none() {
        // Same length whether "Ask" or "To code": nothing jumps.
        foot.push(Knob::Switch);
    }
    if source.is_some() {
        foot.push(Knob::Source);
    }
    if free && !in_project {
        foot.push(Knob::Log);
    }
    if in_project && state.viewing == Which::Captain {
        foot.push(Knob::Captain);
    }
    if in_project && state.viewing == Which::Autopilot {
        foot.push(Knob::OwnPilot);
    }
    let tabs: Vec<Knob> = if let Some(project) = state.shown_project() {
        let files = (0..project.files().len()).map(Knob::ProjectFile);
        [Knob::Chapters, Knob::OtherProject]
            .into_iter()
            .chain(files)
            .chain([Knob::NewFile])
            .collect()
    } else {
        System::ALL
            .into_iter()
            .filter(|&s| state.session.is_unlocked(s))
            .map(Knob::TabButton)
            .chain(open.then_some(Knob::Projects))
            .collect()
    };
    let mut foot_lengths = lengths(&foot);
    if side.is_none() {
        let switch = foot.iter().position(|&k| k == Knob::Switch).unwrap_or(0);
        foot_lengths[switch] = to_code().len();
    }
    let desk = l.desk(&foot_lengths, &lengths(&tabs));
    let talk_area = side.or_else(|| terminal.asking.then(|| desk.over()));
    (covered.0, covered.1) = (Some(desk.panel), side);
    let font = desk.font;
    let cw = 0.6 * font;
    let lh = (1.35 * font).round();
    let lift = 0.5 * (lh - 1.2 * font);
    if !in_project {
        let (system, task) = (state.active, state.session.open_task(state.active));
        terminal.jump.follow(system, task, &mut state.tab_mut().document);
    }
    let document = state.document_mut();
    let digits = document.editor.line_count().to_string().len().max(2);
    let gutter = (digits + 1) as f64 * cw;
    let rows = ((desk.editor.size[1] / lh) as usize).clamp(1, ROWS);
    let cols = ((desk.editor.size[0] - gutter) / cw) as usize;
    // One column stays free for the cursor at the end of a line.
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
    // Children are placed relative to their parent, in the box inside the border.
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
    // Where typing goes has the emphasised border.
    let edge = if terminal.asking { ICE.with_alpha(0.14) } else { TEAL };
    commands.entity(panel_id.into_inner()).insert_if_neq(BorderColor::all(edge));
    for (&area, mut node) in &mut areas {
        let r = if area == Area::Editor { desk.editor } else { desk.info };
        place(&mut node, true, local(r));
    }

    let editor = &state.document().editor;
    let chars = editor.chars();
    let wrapped = editor.rows();
    let top_row = editor.top_row();
    let (cursor_row, cursor_col) = editor.row_column(editor.cursor());
    let cursor_line = wrapped[cursor_row].line;
    let error = editor.error_line();
    let selection = editor.selection();
    let x = |col: usize| gutter + col as f64 * cw;
    let y = |row: usize| row as f64 * lh;
    // Composing text appears only where typing goes.
    let asking = terminal.asking;
    let preedit = if asking { 0 } else { terminal.preedit.chars().count() };
    let blink = (time.elapsed_secs_f64() - terminal.moved) % BLINK < 0.5 * BLINK
        || std::env::var_os("FLIPBURN_SCREENSHOT").is_some();

    // Highlights: cursor line, error rows, selection, cursor.
    for (&highlight, mut node, mut bg) in &mut highlights {
        let (r, color) = match highlight {
            Highlight::Line => {
                // All rows of the line with the cursor.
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
                    // A selected line end is one column wide.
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

    // Code rows: coloured runs, respawned only when they change.
    let colors = editor.colors();
    for (entity, mut code, mut node) in &mut codes {
        let i = code.row;
        let row = wrapped.get(top_row + i).filter(|_| i < rows);
        let mut runs: Vec<(String, Shade)> = Vec::new();
        if let Some(r) = row {
            for k in r.start..r.end {
                // Spaces have no colour and extend the run.
                match runs.last_mut() {
                    Some(run) if run.1 == colors[k] || chars[k] == ' ' => run.0.push(chars[k]),
                    _ => runs.push((chars[k].to_string(), colors[k])),
                }
            }
        }
        // The dead key in progress stands before the cursor.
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

    // Below the code: explanation, task, values and hints.
    let info_font = (l.font(11.5).max(10.5) * desk.text).max(9.5);
    let values = values.filter(|_| state.active == System::Attitude && !in_project);
    let mut sheet =
        info_lines(terminal, state, status.as_ref(), values, desk.info.size[0], info_font);
    // Below the captain's project: what it has dealt, the newest first.
    if in_project && state.viewing == Which::Captain && !deals.is_empty() {
        let line =
            |text: String, tone, space_above| bord::Line { text, tone, size: 1.0, space_above };
        let heading = t!("GESCHÄFTE", "DEALS").to_string();
        sheet.lines.push(line(heading, Tone::Good, 0.6));
        let columns = ((desk.info.size[0] / (0.6 * sheet.font_px)) as usize).max(10);
        for deal in &deals {
            let wrapped = wrap(deal, columns);
            sheet.lines.extend(wrapped.lines().map(|l| line(l.into(), Tone::Text, 0.0)));
        }
    }
    if terminal.log && free && !in_project {
        sheet.lines = log_lines(&story, desk.info.size[0], sheet.font_px);
    }
    let heights: Vec<f64> =
        sheet.lines.iter().take(INFO_LINES).map(|z| z.height(sheet.font_px)).collect();
    let tips = match state.shown_project() {
        Some(project) => project.tip_state(),
        None => state.session.tip_state(state.active),
    };
    let progress = (problem, tips);
    // If not everything fits, the note about it needs a line of its own.
    let more_height = 1.25 * info_font;
    let room = if heights.iter().sum::<f64>() > desk.info.size[1] {
        desk.info.size[1] - more_height
    } else {
        desk.info.size[1]
    };
    // At most this many lines can be scrolled.
    let mut rest = room;
    let last = heights.iter().rposition(|h| {
        rest -= h;
        rest < 0.0
    });
    let limit = last.map_or(0, |i| i + 1);
    // A new hint is at the bottom, a new error at the top.
    if terminal.info_key != progress {
        // A new hint is at the bottom, a new error at the top.
        let task = terminal.info_key.1.map(|t| t.0);
        let tip = terminal.info_key.0 == progress.0
            && progress.1.is_some_and(|(n, count)| count > 0 && task.is_none_or(|a| a == n));
        terminal.info_scroll = if tip { limit } else { 0 };
        terminal.info_key = progress;
    }
    terminal.info_scroll = terminal.info_scroll.min(limit);
    let first = terminal.info_scroll;

    let name = state.document().is_unsaved();
    let file = match state.shown_project() {
        Some(p) => format!("{}/{}", p.kind().folder, p.file().name),
        None => state.active.chapter().file.into(),
    };
    let file = file.as_str();
    let (word, word_tone) = match state.shown_project() {
        Some(project) => project.status_word(),
        None => bord::status_word(status.as_ref()),
    };
    let (word, word_color) = if crashed {
        (t!("ZERSTÖRT · Esc, R", "DESTROYED · Esc, R"), RED)
    } else {
        (word, outage::color(word_tone))
    };
    let head_font = l.font(12.5).max(11.0);

    // All texts, told apart by their marker component.
    for (mut text, mut tf, mut tint, mut node, bg, head, status, row, line, more, ask, knob) in
        &mut texts
    {
        if head.is_some() {
            let r = local(desk.head);
            at(&mut node, true, r.min[0], r.min[1]);
            // Beside the status word: in a narrow window without file name.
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
            let covered = question.is_some() || naming.is_some();
            let z = sheet.lines.get(i).filter(|_| i >= first && !covered);
            let top: f64 = heights.get(first..i).map_or(0.0, |h| h.iter().sum());
            // Only whole lines.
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
            let below = first < limit && question.is_none() && naming.is_none();
            let w = 0.6 * info_font * (more_text().chars().count() + 1) as f64;
            let pos = [desk.info.size[0] - w, desk.info.size[1] - more_height];
            at(&mut node, below, pos[0], pos[1]);
            write(&mut text, &mut tf, &mut tint, more_text(), info_font, AMBER);
        } else if ask.is_some() {
            let prompt = naming.as_deref().or(question);
            at(&mut node, prompt.is_some(), 0.0, 4.0 * s);
            if let Some(naming) = &naming {
                let message = terminal.message.as_deref().unwrap_or("");
                let columns = (desk.info.size[0] / (0.6 * head_font)) as usize;
                let wanted = format!("{naming}\n{}", wrap(message, columns));
                write(&mut text, &mut tf, &mut tint, &wanted, head_font, AMBER);
            } else if let Some(q) = question {
                let column_count = (desk.info.size[0] / (0.6 * head_font)) as usize;
                let wanted = wrap(q, column_count);
                write(&mut text, &mut tf, &mut tint, &wanted, head_font, AMBER);
            }
        } else if let Some(&KnobText(knob)) = knob {
            let dim = matches!(knob, Knob::Tip | Knob::AskTip) && next_tip(state).is_none();
            let color = if dim { DIM.with_alpha(0.45) } else { ICE };
            let wanted = label(knob, state, mac, asking, bought);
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
        // Those are placed by the chat panel.
        if knob.in_conversation() {
            continue;
        }
        let r = match foot.iter().position(|&k| k == knob) {
            Some(i) => Some(local(desk.buttons[i])),
            None if matches!(
                knob,
                Knob::TabButton(_)
                    | Knob::Projects
                    | Knob::Chapters
                    | Knob::OtherProject
                    | Knob::ProjectFile(_)
                    | Knob::NewFile
            ) =>
            {
                tabs.iter().position(|&k| k == knob).map(|i| local(desk.tabs[i]))
            }
            None if knob == Knob::Switch => None,
            None => question.map(|_| {
                let chars = label(knob, state, mac, asking, bought).chars().count() as f64;
                let w = 0.6 * desk.button_font * chars + 14.0 * s;
                let height = desk.buttons[0].size[1];
                // If the second does not fit beside, it goes below.
                let right = local(desk.info).min[0] + desk.info.size[0];
                // If the second does not fit beside, it goes below.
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
        let active = match state.shown_project() {
            Some(project) => Knob::ProjectFile(project.current()),
            None => Knob::TabButton(state.active),
        };
        let main = knob == Knob::Save && name || knob == active;
        let base = if main { TEAL.with_alpha(0.22) } else { ICE.with_alpha(0.05) };
        bg.set_if_neq(BackgroundColor(if hover { ICE.with_alpha(0.16) } else { base }));
        border.set_if_neq(BorderColor::all(if main { TEAL } else { ICE.with_alpha(0.3) }));
    }

    // While composing, the macOS candidate window appears at the cursor.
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

/// The note that there is more below.
fn more_text() -> &'static str {
    t!(" mehr: Mausrad ↓", " more: wheel ↓")
}

/// Wrap at spaces for the confirmation.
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

/// The states of the picture helper.
pub fn scene(terminal: &mut Terminal, state: &mut State, wanted: &str) {
    let (template, file) = (state.active.chapter().template, state.tab().file.clone());
    let document = &mut state.tab_mut().document;
    terminal.show();
    match wanted {
        "selection" => {
            let text = document.editor.text();
            let line = text.lines().position(|l| l.contains("pub fn ")).unwrap_or(0);
            let row = document.editor.rows().iter().position(|r| r.line == line).unwrap_or(0);
            document.editor.click(row, 4, false);
            document.editor.click(row + 2, 12, true);
        }
        "conflict" => {
            document.editor.newline();
            document.editor.type_text("// mein Versuch");
            let other = format!("// von außen\n{template}");
            if std::env::var_os("FLIPBURN_PROGRAMS").is_some()
                && let Err(e) = std::fs::write(&file, other)
            {
                eprintln!("File not written: {e}");
            }
            document.sync();
        }
        "template" => terminal.question = true,
        _ => {}
    }
}

/// The systems that run without a window; `outage` adds `draw`.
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

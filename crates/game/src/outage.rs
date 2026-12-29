//! Modus „Systemausfall“: Der Spieler schreibt die Lageregelung selbst. Hier
//! werden nur `bord` und die Reise verbunden und die Tafel gezeichnet; Inhalt
//! und Umbruch liegen in `bord`, die Aufteilung in `mission::layout`.
//!
//! - Einschalten mit `FLIPBURN_SYSTEMAUSFALL=1` oder dem Argument
//!   `systemausfall`.
//! - `FLIPBURN_PROGRAMME=<Ordner>`: Ablage der Programmdatei statt
//!   `programme`.
//! - Geschrieben wird im Bordterminal (`terminal`), Punkt öffnet es.
//!
//! Nur fürs Bild (`FLIPBURN_SCREENSHOT`), nachdem übersetzt ist:
//! - `FLIPBURN_ABLAUF=5:6,9:40,-9:40`: Taste (mit Minus: Umschalt) und so
//!   viele Sekunden Flugzeit, nacheinander.
//! - `FLIPBURN_TIPPS=<n>`: danach so viele Tipps aufdecken.

use crate::{
    Game, ScreenState, input,
    instruments::{self, AMBER, DIM, GROUND, ICE, RED, TEAL},
    ship_view::ShipCamera,
    terminal::{self, Terminal},
    ui::{self, UiRoot},
};
use bevy::{prelude::*, text::FontSize};
use bord::{Anzeige, Bordcomputer, Satz, Sitzung, Ton, ZEILE, Zustand};
use mission::{Voyage, layout::Layout, screen::ViewKind};
use sim::Aim;
use std::{
    path::PathBuf,
    process::{Command, Stdio},
    sync::{
        Mutex, PoisonError,
        mpsc::{self, Receiver, Sender},
    },
    thread,
};

const FOLDER: &str = "programme";
/// Zeilen der Tafel; mehr passen in kein Fenster.
const LINES: usize = 64;

pub fn requested() -> bool {
    std::env::var("FLIPBURN_SYSTEMAUSFALL").is_ok_and(|v| v == "1")
        || std::env::args().skip(1).any(|a| a == "systemausfall")
}

/// Der `Mutex` wie bei [`Game`]: Die Empfänger sind nicht `Sync`.
#[derive(Resource)]
pub struct Outage(Mutex<State>);

pub struct State {
    /// Oder warum es keinen Bordcomputer gibt.
    pub computer: Result<Bordcomputer, String>,
    /// Voller Pfad der Datei.
    pub file: PathBuf,
    /// Der Text im Terminal und die Datei dahinter.
    pub datei: bord::Terminal,
    pub session: Sitzung,
    /// Der Konflikt wurde schon gemeldet.
    warned: bool,
    generation: u64,
    journey: u64,
    /// Fehler beim Öffnen des Editors.
    opened: (Sender<String>, Receiver<String>),
    /// Das Bild darf entstehen.
    pub settled: bool,
}

impl Outage {
    pub fn state(&mut self) -> &mut State {
        self.0.get_mut().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn settled(&self) -> bool {
        self.0.lock().unwrap_or_else(PoisonError::into_inner).settled
    }

    fn new() -> Self {
        let folder = std::env::var_os("FLIPBURN_PROGRAMME").map_or(FOLDER.into(), PathBuf::from);
        Self::in_folder(folder)
    }

    pub fn in_folder(folder: PathBuf) -> Self {
        let computer = Bordcomputer::neu(&folder).map_err(|e| {
            eprintln!("Ordner {} nicht beschreibbar: {e}", folder.display());
            e.to_string()
        });
        let file = computer.as_ref().map_or_else(|_| folder.clone(), |c| c.datei().into());
        let file = std::path::absolute(&file).unwrap_or(file);
        let datei = bord::Terminal::neu(&file);
        Self(Mutex::new(State {
            computer,
            file,
            datei,
            warned: false,
            session: Sitzung::default(),
            generation: 0,
            journey: 0,
            opened: mpsc::channel(),
            settled: false,
        }))
    }
}

impl State {
    /// Neues Programm ins Schiff, neue Reise beginnt von vorn.
    fn connect(&mut self, voyage: &mut Voyage) {
        let Ok(computer) = &mut self.computer else { return };
        computer.poll();
        if self.generation != computer.generation() {
            self.generation = computer.generation();
            voyage.set_pilot(computer.programm().map(|p| p as _));
            self.session.neuer_versuch();
        }
        if self.journey != voyage.journey() {
            self.journey = voyage.journey();
            computer.neu_starten();
            self.session.neuer_versuch();
        }
    }

    fn check(&mut self, voyage: &mut Voyage) {
        for r in voyage.take_readings() {
            self.session.messwert(r.time, r.angle, r.rate, r.aid);
        }
    }

    /// Bei Fehlern stehen keine Tipps da, dann wird auch keiner aufgedeckt.
    fn tips_shown(&self) -> bool {
        let zustand = self.computer.as_ref().map(Bordcomputer::zustand);
        matches!(zustand, Ok(Zustand::Laeuft | Zustand::Uebersetzt))
    }

    /// Startet den Editor, ohne zu warten; Fehler kommen über `opened`.
    pub fn open(&self) {
        let (file, errors) = (self.file.clone(), self.opened.0.clone());
        thread::spawn(move || {
            let (program, args) = bord::oeffnen_befehl(std::env::consts::OS, &file);
            let result = Command::new(program)
                .args(args)
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status();
            let error = match result {
                Ok(status) if status.success() => return,
                Ok(status) => format!("{program}: {status}"),
                Err(e) => format!("{program}: {e}"),
            };
            // Ohne Empfänger ist das Spiel schon zu.
            let _ = errors.send(format!("Editor ließ sich nicht öffnen ({error})"));
        });
    }

    /// Der Ablauf der Bildhilfe, sobald übersetzt ist.
    fn script(&mut self, voyage: &mut Voyage) {
        let busy = self.computer.as_ref().is_ok_and(|c| c.zustand() == Zustand::Uebersetzt);
        if self.settled || busy {
            return;
        }
        self.settled = true;
        if std::env::var_os("FLIPBURN_SCREENSHOT").is_none() {
            return;
        }
        let aims = [
            (Aim::Prograde, Aim::Prograde),
            (Aim::Retrograde, Aim::Retrograde),
            (Aim::Target, Aim::AntiTarget),
            (Aim::Normal, Aim::AntiNormal),
            (Aim::RadialOut, Aim::RadialIn),
        ];
        let steps = std::env::var("FLIPBURN_ABLAUF").unwrap_or_default();
        for (key, seconds) in steps.split(',').filter_map(|s| s.split_once(':')) {
            let (Ok(key), Ok(seconds)) = (key.parse::<i32>(), seconds.parse::<f64>()) else {
                continue;
            };
            let Some(&(aim, opposite)) = aims.get((key.unsigned_abs() as usize).wrapping_sub(5))
            else {
                continue;
            };
            let aim = if key < 0 { opposite } else { aim };
            if voyage.assist().is_none_or(|a| a.aim != aim) {
                voyage.aim(aim);
            }
            let end = voyage.clock().elapsed() + seconds;
            while voyage.clock().elapsed() < end && voyage.crash().is_none() {
                voyage.advance(0.25);
                self.check(voyage);
            }
        }
        // Mit Terminal deckt `connect` sie nach dem Öffnen auf.
        if std::env::var_os("FLIPBURN_TERMINAL").is_none() {
            for _ in 0..tips_wanted() {
                self.session.tipp();
            }
        }
    }
}

#[derive(Component)]
struct Panel;
#[derive(Component)]
struct Title;
#[derive(Component)]
struct Status;
#[derive(Component)]
struct Line(usize);
#[derive(Component, Clone, Copy, PartialEq)]
enum Knob {
    Tip,
    Open,
}
#[derive(Component)]
struct KnobText(Knob);

pub struct OutagePlugin;

impl Plugin for OutagePlugin {
    fn build(&self, app: &mut App) {
        terminal::add_input(app);
        app.insert_resource(Outage::new()).add_systems(Startup, (setup, terminal::setup));
        app.add_systems(
            Update,
            (
                (keys, terminal::pointer, connect)
                    .chain()
                    .after(input::keys)
                    .before(input::advance),
                check.after(input::advance).before(instruments::update),
                terminal::draw.after(check).before(instruments::update),
                draw.after(check).after(instruments::update).after(ui::cameras),
            ),
        );
    }
}

fn line(text: &str) -> impl Bundle {
    (Text::new(text), TextFont::default(), TextColor(ICE), TextLayout::no_wrap(), Node::default())
}

fn setup(mut commands: Commands) {
    let node = Node {
        position_type: PositionType::Absolute,
        flex_direction: FlexDirection::Column,
        border: UiRect::all(Val::Px(1.0)),
        overflow: Overflow::clip(),
        display: Display::None,
        ..default()
    };
    let panel = commands
        .spawn((node, BackgroundColor(GROUND), BorderColor::all(ICE.with_alpha(0.14))))
        .insert((Panel, Interaction::default(), UiRoot))
        .id();
    let row = || Node { justify_content: JustifyContent::SpaceBetween, ..default() };
    let head = commands.spawn((row(), ChildOf(panel))).id();
    commands.spawn((line("BORDCOMPUTER"), Title, ChildOf(head)));
    commands.spawn((line(""), Status, ChildOf(head)));
    for i in 0..LINES {
        commands.spawn((line(""), BackgroundColor(Color::NONE), Line(i), ChildOf(panel)));
    }
    let knobs = commands.spawn((Node::default(), ChildOf(panel))).id();
    for knob in [Knob::Tip, Knob::Open] {
        let node = Node {
            border: UiRect::all(Val::Px(1.0)),
            justify_content: JustifyContent::Center,
            ..default()
        };
        let button = commands
            .spawn((Button, node, BackgroundColor(Color::NONE), BorderColor::all(Color::NONE)))
            .insert((knob, ChildOf(knobs)))
            .id();
        commands.spawn((line(""), KnobText(knob), ChildOf(button)));
    }
}

fn keys(
    keys: Res<ButtonInput<KeyCode>>,
    knobs: Query<(&Interaction, &Knob), Changed<Interaction>>,
    mut outage: ResMut<Outage>,
    mut terminal: ResMut<Terminal>,
) {
    if terminal.open {
        return;
    }
    let state = outage.state();
    let clicked = |knob| knobs.iter().any(|(i, &k)| *i == Interaction::Pressed && k == knob);
    if (keys.just_pressed(KeyCode::Digit3) || clicked(Knob::Tip)) && state.tips_shown() {
        state.session.tipp();
    }
    if clicked(Knob::Open) {
        terminal.show();
    }
}

pub fn connect(
    mut game: ResMut<Game>,
    mut outage: ResMut<Outage>,
    mut terminal: ResMut<Terminal>,
    mut pictured: Local<bool>,
) {
    let state = outage.state();
    let voyage = game.voyage();
    state.connect(voyage);
    state.script(voyage);
    state.datei.poll();
    let conflict = state.datei.konflikt();
    if conflict && !state.warned && !terminal.open {
        state.session.hinweis("Die Datei wurde außen geändert: Öffne das Terminal (.)".into());
    }
    state.warned = conflict;
    // Für die Bildhilfe, sobald übersetzt ist.
    if state.settled && !*pictured {
        *pictured = true;
        if let (Some(_), Ok(wanted)) =
            (std::env::var_os("FLIPBURN_SCREENSHOT"), std::env::var("FLIPBURN_TERMINAL"))
        {
            terminal::scene(&mut terminal, state, &wanted);
            for _ in 0..tips_wanted() {
                state.session.tipp();
            }
        }
    }
}

fn tips_wanted() -> usize {
    std::env::var("FLIPBURN_TIPPS").ok().and_then(|t| t.parse().ok()).unwrap_or(0)
}

fn check(time: Res<Time<Real>>, mut game: ResMut<Game>, mut outage: ResMut<Outage>) {
    let state = outage.state();
    state.session.weiter(time.delta_secs_f64());
    if let Ok(error) = state.opened.1.try_recv() {
        state.session.hinweis(error);
    }
    state.check(game.voyage());
}

pub fn color(ton: Ton) -> Color {
    match ton {
        Ton::Text => ICE,
        Ton::Leise => DIM,
        Ton::Titel => ICE,
        Ton::Gut => TEAL,
        Ton::Warnung => AMBER,
        Ton::Fehler => RED,
        Ton::Code => Color::srgb(0.72, 0.95, 0.88),
        Ton::Banner => Color::srgb(0.02, 0.10, 0.09),
    }
}

fn background(ton: Ton) -> Color {
    match ton {
        Ton::Code => Color::srgba(0.0, 0.0, 0.0, 0.55),
        Ton::Banner => TEAL,
        _ => Color::NONE,
    }
}

/// Nur bei Änderung neu setzen: Jeder neue Text kostet ein Layout.
fn set(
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

#[allow(clippy::type_complexity, clippy::too_many_arguments)]
fn draw(
    screen: Res<ScreenState>,
    mut game: ResMut<Game>,
    mut outage: ResMut<Outage>,
    terminal: Res<Terminal>,
    camera: Single<&Camera, With<ShipCamera>>,
    mut panel: Single<&mut Node, With<Panel>>,
    mut texts: Query<
        (
            &mut Text,
            &mut TextFont,
            &mut TextColor,
            &mut Node,
            Option<&Line>,
            Option<&mut BackgroundColor>,
            Option<&Title>,
            Option<&Status>,
            Option<&KnobText>,
        ),
        (Without<Panel>, Without<Knob>),
    >,
    mut knobs: Query<
        (&Knob, &Interaction, &mut Node, &mut BackgroundColor, &mut BorderColor),
        (Without<Panel>, Without<Text>),
    >,
) {
    let Some(window) = camera.logical_viewport_size() else { return };
    let voyage = game.voyage();
    let shown = screen.0.view == ViewKind::Ship
        && !screen.0.help
        && !terminal.open
        && voyage.crash().is_none();
    let mut node = (**panel).clone();
    node.display = if shown { Display::Flex } else { Display::None };
    if !shown {
        panel.set_if_neq(node);
        return;
    }
    let l = Layout::new([f64::from(window.x), f64::from(window.y)]);
    let (s, area) = (l.scale, l.board());
    let px = |v: f64| Val::Px(v as f32);
    (node.left, node.top, node.width) = (px(area.min[0]), px(area.min[1]), px(area.size[0]));
    node.max_height = px(area.size[1]);
    node.padding = UiRect::axes(px(9.0 * s), px(7.0 * s));
    node.border_radius = BorderRadius::all(px(5.0 * s));
    panel.set_if_neq(node);

    let state = outage.state();
    let computer = state.computer.as_ref();
    let zustand = computer.ok().map(Bordcomputer::zustand);
    let message = computer.ok().and_then(Bordcomputer::meldung);
    let file = state.file.display().to_string();
    let anzeige = Anzeige {
        zustand: zustand.as_ref(),
        ordner_fehler: computer.err().map(String::as_str),
        hat_programm: computer.is_ok_and(|c| c.programm().is_some()),
        werte: voyage.steering(),
        meldung: message.as_deref(),
        datei: &file,
        terminal: false,
    };
    let inner = area.size[0] - 20.0 * s;
    let Satz { schrift, zeilen, .. } =
        state.session.satz(&anzeige, inner, area.size[1] - bord::RAHMEN * s, l.font(12.5), s);
    let (word, tone) = bord::zustand_wort(zustand.as_ref());
    let next = state.session.naechster_tipp();
    // Bei Fehlern ist der Knopf gedämpft.
    let tip = next.filter(|_| state.tips_shown());
    // Im winzigen Fenster passen die langen Namen nicht nebeneinander.
    let narrow = area.size[0] < 300.0 * s;
    let label = |knob| match knob {
        Knob::Tip => next.map_or("Keine Tipps".into(), |n| format!("Tipp {n}  (3)")),
        Knob::Open if narrow => "Code (.)".into(),
        Knob::Open => "Programmieren (.)".into(),
    };

    for (mut text, mut font, mut tint, mut node, row, bg, title, status, knob) in &mut texts {
        let mut new = node.clone();
        if let Some(&Line(i)) = row {
            let entry = zeilen.get(i);
            new.display = if entry.is_some() { Display::Flex } else { Display::None };
            if let Some(z) = entry {
                let size = z.groesse * schrift;
                new.height = px(ZEILE * size);
                new.margin.top = px(z.abstand * schrift);
                new.flex_shrink = 0.0;
                set(&mut text, &mut font, &mut tint, &z.text, size.max(1.0), color(z.ton));
                if let Some(mut bg) = bg {
                    bg.set_if_neq(BackgroundColor(background(z.ton)));
                }
            }
        } else if title.is_some() {
            set(&mut text, &mut font, &mut tint, "BORDCOMPUTER", l.font(13.0), ICE);
            new.margin.bottom = px(4.0 * s);
        } else if status.is_some() {
            set(&mut text, &mut font, &mut tint, word, l.font(13.0), color(tone));
        } else if let Some(&KnobText(knob)) = knob {
            let tone = if knob == Knob::Tip && tip.is_none() { DIM.with_alpha(0.45) } else { ICE };
            set(&mut text, &mut font, &mut tint, &label(knob), l.font(11.0), tone);
        }
        node.set_if_neq(new);
    }

    for (&knob, interaction, mut node, mut bg, mut border) in &mut knobs {
        let on = knob == Knob::Open || tip.is_some();
        let mut new = node.clone();
        new.margin = UiRect { top: px(7.0 * s), right: px(7.0 * s), ..default() };
        new.padding = UiRect::axes(px(8.0 * s), px(3.0 * s));
        new.border_radius = BorderRadius::all(px(4.0 * s));
        node.set_if_neq(new);
        let hover = on && *interaction != Interaction::None;
        bg.set_if_neq(BackgroundColor(ICE.with_alpha(if hover { 0.14 } else { 0.05 })));
        border.set_if_neq(BorderColor::all(ICE.with_alpha(if on { 0.3 } else { 0.1 })));
    }
}

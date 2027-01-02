//! Pause menu (Esc): resume, save, load, settings, full restart, quit; also the help (0 or F1).
//! State and rows are in `mission::menu`, the save files in `bord::saves`; here input, game and
//! drawing are connected. The submodules are `draw` and `help` (drawing), `options` (settings) and
//! `saving` (saves and restart).
//!
//! While it is open everything stands still: the systems that fly or listen to input run only when
//! [`closed`]. The keyboard belongs to the menu.
//!
//! [`MenuPlugin`] registers: [`input`] in `PreUpdate` after Bevy's input and before the terminal's
//! input; `clicks` then [`act`] in `Update` before the flight input; `options::apply`, `draw::draw`
//! and `help::draw` after `act`, the clock and the camera switch; `keep` in `Last` after the window
//! exit systems. Its `setup`s run in `PostStartup`. It owns [`Menu`], [`Store`], [`Options`] and
//! [`LastState`].
//!
//! The choice of ship before a new journey is a page of the menu drawn by `ships`.
//!
//! - `FLIPBURN_SAVES=<folder>`: saves there instead of `spielstaende`.
//! - `FLIPBURN_SETTINGS=<file>`: instead of `einstellungen.json`.
//!
//! Only for pictures (`FLIPBURN_SCREENSHOT`):
//! `FLIPBURN_MENU=main|save|load|settings|sound|restart|ships`, `FLIPBURN_HELP=<tab number>`.

mod draw;
mod help;
mod options;
mod saving;
mod ships;
mod trade;

pub use options::Options;

use crate::{
    Game, ScreenState, instruments::MenuHint, outage::Outage, picker, screenshot, terminal,
};
use bevy::{
    input::{
        ButtonState, InputSystems,
        keyboard::{Key, KeyboardFocusLost, KeyboardInput},
        mouse::AccumulatedMouseScroll,
    },
    prelude::*,
    window::ExitSystems,
};
use bord::saves::{self, SaveGame, Slot};
use lang::Lang;
use mission::{
    Stage,
    help::{Click, Tab},
    menu::{self as logic, Action, Context, Page, Place, Screen, text},
    trade::page::{Action as Deal, Key as TradeKey, PageState},
};
use sim::{Mode, ShipId};
use std::{
    collections::HashSet,
    path::PathBuf,
    time::{Duration, Instant},
};

/// Default folder of the saves.
const FOLDER: &str = "spielstaende";
/// How often the state that would be written on quitting with Cmd+Q is captured.
const SNAPSHOT: Duration = Duration::from_secs(1);

/// Pictures and measurements write nothing on their own.
pub(crate) fn picture() -> bool {
    ["FLIPBURN_SCREENSHOT", "FLIPBURN_MEASURE"].iter().any(|v| std::env::var_os(v).is_some())
}

/// A button of the menu by row and column.
#[derive(Component, Clone, Copy, PartialEq)]
pub struct Cell(pub usize, pub usize);

/// Where the saves are.
#[derive(Resource)]
pub struct Store {
    /// Folder of the save files.
    pub folder: PathBuf,
    /// Whether the automatic slot is written on quitting.
    pub auto: bool,
}

/// The open help.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Help {
    /// Shown tab.
    pub tab: Tab,
    /// Closing leads back to the pause menu.
    pub from_menu: bool,
}

/// State of pause menu and help.
#[derive(Resource, Default)]
pub struct Menu {
    /// Menu or help: in both cases everything rests.
    pub open: bool,
    /// The help, if shown.
    help: Option<Help>,
    /// The trade page, if shown.
    trade: Option<PageState>,
    /// What was chosen on it and not yet done by [`act`].
    deals: Vec<Deal>,
    /// Page stack and cursor.
    pages: logic::Menu,
    /// Summaries of the save slots.
    places: Vec<Place>,
    /// Learning mode.
    outage: bool,
    /// The ship is destroyed.
    crashed: bool,
    /// The language in which everything kept was produced.
    spoken: Lang,
    /// After loading and restart, until the programs are compiled.
    waiting: bool,
    /// Message at the foot of the menu.
    message: String,
    /// Whether it reports a problem.
    problem: bool,
    /// Actions chosen and not yet performed by [`act`].
    queue: Vec<Action>,
    /// The slots are to be read again.
    stale: bool,
    /// Page to show after opening; only for the picture.
    wanted: Option<Page>,
    /// Keys currently held.
    held: HashSet<KeyCode>,
    /// Still held when closing: they count only after release.
    stuck: HashSet<KeyCode>,
}

impl Menu {
    /// What `mission::menu` needs to build a page.
    fn context<'a>(&'a self, settings: &'a mission::settings::Settings) -> Context<'a> {
        Context {
            outage: self.outage,
            crashed: self.crashed,
            waiting: self.waiting,
            places: &self.places,
            settings,
        }
    }

    /// Title, text and rows of the current page.
    pub fn screen(&self, settings: &mission::settings::Settings) -> Screen {
        self.pages.screen(&self.context(settings))
    }

    /// The page shown.
    pub fn page(&self) -> Page {
        self.pages.page()
    }

    /// Selected row and column.
    pub fn cursor(&self) -> (usize, usize) {
        self.pages.cursor()
    }

    /// Message at the foot and whether it reports a problem.
    pub fn message(&self) -> (&str, bool) {
        (&self.message, self.problem)
    }

    /// The open help, if any.
    pub fn help(&self) -> Option<Help> {
        self.help
    }

    /// The trade page, if open.
    pub fn trade(&self) -> Option<PageState> {
        self.trade
    }

    /// Opens the trade page.
    fn show_trade(&mut self) {
        self.trade = Some(PageState::default());
        self.deals.clear();
        self.open = true;
    }

    /// Opens the help on `tab`, on top of the menu if that is open.
    fn show_help(&mut self, tab: Tab) {
        self.help = Some(Help { tab, from_menu: self.open });
        self.open = true;
    }

    /// Closes the help; if it was opened from the game, also unfreezes it.
    fn close_help(&mut self) {
        if self.help.take().is_some_and(|h| !h.from_menu) {
            self.close();
        }
    }

    /// Opens the menu on its main page.
    pub fn show(&mut self, crashed: bool) {
        self.help = None;
        self.trade = None;
        self.open = true;
        self.pages = logic::Menu::default();
        (self.crashed, self.stale) = (crashed, true);
        self.queue.clear();
        self.say(String::new(), false);
    }

    /// Closes menu and help and blocks the keys held at this moment.
    fn close(&mut self) {
        self.open = false;
        self.trade = None;
        self.waiting = false;
        self.stuck = self.held.clone();
    }

    /// Sets the message at the foot.
    fn say(&mut self, message: String, problem: bool) {
        (self.message, self.problem) = (message, problem);
    }

    /// A choice; paging happens at once, the rest in [`act`].
    fn choose(&mut self, action: Action, settings: &mission::settings::Settings) {
        let mut pages = std::mem::take(&mut self.pages);
        let before = pages.page();
        if let Some(action) = pages.choose(action, &self.context(settings)) {
            self.queue.push(action);
        }
        if pages.page() != before {
            self.say(String::new(), false);
            self.stale = true;
        }
        self.pages = pages;
    }

    /// A navigation key, with the same handling of page changes as [`Menu::choose`].
    fn press(&mut self, key: logic::Key, settings: &mission::settings::Settings) {
        let mut pages = std::mem::take(&mut self.pages);
        let before = pages.page();
        if let Some(action) = pages.press(key, &self.context(settings)) {
            self.queue.push(action);
        }
        if pages.page() != before {
            self.say(String::new(), false);
            self.stale = true;
        }
        self.pages = pages;
    }
}

/// Run condition of the systems that rest while the menu is open. `true` also without the resource.
pub fn closed(menu: Option<Res<Menu>>) -> bool {
    menu.is_none_or(|m| !m.open)
}

/// Menu meaning of a key press; repeats only for the arrows.
fn meaning(event: &KeyboardInput) -> Option<logic::Key> {
    use logic::Key as K;
    let key = match event.logical_key {
        Key::ArrowUp => K::Up,
        Key::ArrowDown => K::Down,
        Key::ArrowLeft => K::Left,
        Key::ArrowRight => K::Right,
        Key::Enter if !event.repeat => K::Enter,
        Key::Escape if !event.repeat => K::Back,
        Key::Delete | Key::Backspace if !event.repeat => K::Delete,
        _ => return None,
    };
    Some(key)
}

/// Meaning of a key on the trade page; repeats only for the arrows.
fn trade_meaning(event: &KeyboardInput) -> Option<TradeKey> {
    if event.key_code == KeyCode::Digit8 && !event.repeat {
        return Some(TradeKey::Escape);
    }
    let key = match event.logical_key {
        Key::ArrowUp => TradeKey::Up,
        Key::ArrowDown => TradeKey::Down,
        Key::ArrowLeft => TradeKey::Left,
        Key::ArrowRight => TradeKey::Right,
        Key::Tab if !event.repeat => TradeKey::Tab,
        Key::Enter if !event.repeat => TradeKey::Enter,
        Key::Escape if !event.repeat => TradeKey::Escape,
        _ => return None,
    };
    Some(key)
}

/// Esc closes the open list of destinations, otherwise it opens the menu; 0 and F1 open the help.
/// While menu or help are open the keyboard is theirs and no other system
/// sees it or the mouse wheel. Runs before the terminal: if that is open, Esc belongs to it, even
/// when it closes it.
#[allow(clippy::too_many_arguments)]
pub fn input(
    mut keyboard: MessageReader<KeyboardInput>,
    mut lost: MessageReader<KeyboardFocusLost>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    mut logical: ResMut<ButtonInput<Key>>,
    mut scroll: Option<ResMut<AccumulatedMouseScroll>>,
    mut menu: ResMut<Menu>,
    terminal: Option<Res<terminal::Terminal>>,
    options: Res<Options>,
    mut game: ResMut<Game>,
    screen: Option<Res<ScreenState>>,
    outage: Option<Res<Outage>>,
    mut dropdown: Option<ResMut<picker::Dropdown>>,
) {
    let was_open = menu.open;
    let in_terminal = terminal.is_some_and(|t| t.open);
    for event in keyboard.read() {
        let code = event.key_code;
        if event.state == ButtonState::Released {
            menu.held.remove(&code);
            menu.stuck.remove(&code);
            continue;
        }
        menu.held.insert(code);
        // On a Mac F1 is screen brightness, hence 0 as well.
        let help_key = matches!(code, KeyCode::Digit0 | KeyCode::F1) && !event.repeat;
        if let Some(mut page) = menu.trade {
            // Keys that were down when the page opened count only after release.
            if let Some(key) = trade_meaning(event).filter(|_| !menu.stuck.contains(&code)) {
                if let Some(deal) = page.press(key) {
                    menu.deals.push(deal);
                }
                menu.trade = Some(page);
            }
        } else if let Some(help) = menu.help {
            let shift = [KeyCode::ShiftLeft, KeyCode::ShiftRight];
            let back = shift.iter().any(|k| menu.held.contains(k));
            let step = match event.logical_key {
                Key::ArrowLeft => Some(false),
                Key::ArrowRight => Some(true),
                Key::Tab => Some(!back),
                _ => None,
            };
            if help_key || event.logical_key == Key::Escape && !event.repeat {
                menu.close_help();
            } else if let Some(forward) = step {
                let open = game.voyage().stage() == Stage::Open;
                let tab = help.tab.step(forward, outage.is_some(), open);
                menu.help = Some(Help { tab, ..help });
            }
        } else if menu.open {
            if let Some(key) = meaning(event) {
                menu.press(key, &options.settings);
            }
        } else if help_key && !in_terminal && !menu.stuck.contains(&code) {
            let view = screen.as_ref().map(|s| s.0.view).unwrap_or_default();
            let manual = game.voyage().mode() == Mode::Manual;
            let open = game.voyage().stage() == Stage::Open;
            menu.show_help(Tab::first(view, manual, outage.is_some(), open));
        } else if event.logical_key == Key::Escape
            && !event.repeat
            && !in_terminal
            && !menu.stuck.contains(&code)
        {
            // The open list of destinations takes Esc for itself.
            if !dropdown.as_mut().is_some_and(|d| d.0.close()) {
                menu.show(game.voyage().crash().is_some());
            }
        }
    }
    if lost.read().count() > 0 {
        menu.held.clear();
        menu.stuck.clear();
    }
    if menu.open || was_open {
        keys.reset_all();
        logical.reset_all();
        if let Some(scroll) = scroll.as_mut() {
            scroll.delta = Vec2::ZERO;
        }
    } else {
        for &key in &menu.stuck {
            keys.reset(key);
        }
    }
}

/// Mouse: the buttons of the menu, of the help and "Esc: menu" in the HUD.
#[allow(clippy::type_complexity, clippy::too_many_arguments)]
fn clicks(
    cells: Query<(&Interaction, &Cell), Changed<Interaction>>,
    hint: Query<&Interaction, (With<MenuHint>, Changed<Interaction>)>,
    tabs: Query<(&Interaction, &help::HelpButton), Changed<Interaction>>,
    deals: Query<(&Interaction, &trade::TradeButton), Changed<Interaction>>,
    mouse: Option<ResMut<ButtonInput<MouseButton>>>,
    mut menu: ResMut<Menu>,
    terminal: Option<ResMut<terminal::Terminal>>,
    options: Res<Options>,
    mut game: ResMut<Game>,
) {
    if let Some(mut page) = menu.trade {
        for (&interaction, &trade::TradeButton(action)) in &deals {
            let Some(action) = action else { continue };
            match interaction {
                Interaction::Hovered => page.point(action),
                Interaction::Pressed => {
                    page.point(action);
                    menu.deals.push(action);
                    // The click does not drag the camera.
                    if let Some(mouse) = mouse {
                        mouse.into_inner().reset_all();
                    }
                    break;
                }
                Interaction::None => {}
            }
        }
        menu.trade = Some(page);
        return;
    }
    if let Some(help) = menu.help {
        let pressed = tabs.iter().find(|(i, _)| **i == Interaction::Pressed);
        match pressed.map(|(_, b)| b.0) {
            Some(Click::Tab(tab)) => menu.help = Some(Help { tab, ..help }),
            Some(Click::Close) => {
                menu.close_help();
                // The click does not drag the camera.
                if let Some(mut mouse) = mouse {
                    mouse.reset_all();
                }
            }
            None => {}
        }
        return;
    }
    if !menu.open {
        if hint.iter().any(|&i| i == Interaction::Pressed) {
            if let Some(mut terminal) = terminal
                && terminal.open
            {
                terminal.close();
            }
            menu.show(game.voyage().crash().is_some());
        }
        return;
    }
    for (&interaction, &Cell(row, column)) in &cells {
        let rows = menu.screen(&options.settings).rows;
        let Some(item) = rows.get(row).and_then(|r| r.get(column)) else { continue };
        match interaction {
            Interaction::Hovered => menu.pages.select(row, column),
            Interaction::Pressed => {
                if let Some(action) = item.action {
                    menu.pages.select(row, column);
                    menu.choose(action, &options.settings);
                    // The page may have changed.
                    break;
                }
            }
            Interaction::None => {}
        }
    }
}

/// Quits without saving again.
fn quit(world: &mut World) {
    world.resource_mut::<LastState>().done = true;
    world.write_message(AppExit::Success);
}

/// Performs one chosen action on the whole world.
fn perform(world: &mut World, action: Action) {
    let outage = world.contains_resource::<Outage>();
    let say = |world: &mut World, message: String, problem: bool| {
        world.resource_mut::<Menu>().say(message, problem);
    };
    match action {
        Action::Resume => {
            let translating =
                world.get_resource_mut::<Outage>().is_some_and(|mut o| o.state().translating());
            let mut menu = world.resource_mut::<Menu>();
            if menu.waiting && translating {
                return;
            }
            menu.close();
            // The click on "Resume" does not drag the camera.
            if let Some(mut buttons) = world.get_resource_mut::<ButtonInput<MouseButton>>() {
                buttons.reset_all();
            }
        }
        Action::Help => {
            let manual = world.resource_mut::<Game>().voyage().mode() == Mode::Manual;
            let open = world.resource_mut::<Game>().voyage().stage() == Stage::Open;
            let view = world.get_resource::<ScreenState>().map(|s| s.0.view).unwrap_or_default();
            world.resource_mut::<Menu>().show_help(Tab::first(view, manual, outage, open));
        }
        Action::Save(place) => {
            let result = saving::save(world, place);
            world.resource_mut::<Menu>().pages.after_save(result.is_ok());
            match result {
                Ok(crashed) => say(world, text::saved(place, crashed), false),
                Err(why) => say(world, text::save_failed(&why), true),
            }
        }
        Action::Load(place) => match saving::load(world, place) {
            Ok(crashed) => {
                let mut menu = world.resource_mut::<Menu>();
                menu.pages.home();
                (menu.waiting, menu.crashed) = (outage, false);
                menu.say(text::loaded(place, crashed), false);
            }
            Err(message) => {
                world.resource_mut::<Menu>().pages.back();
                say(world, message, true);
            }
        },
        Action::Delete(place) => {
            let store = world.resource::<Store>().folder.clone();
            let mode = if outage { saves::Mode::Outage } else { saves::Mode::Free };
            let slot = if place == 0 { Slot::Auto } else { Slot::Number(place) };
            let result = saves::delete_slot(&store, mode, slot);
            world.resource_mut::<Menu>().pages.back();
            match result {
                Ok(()) => say(world, text::deleted(place), false),
                Err(e) => say(world, text::delete_failed(&e.to_string()), true),
            }
        }
        Action::Step(entry, forward) => {
            let error = world.resource_mut::<Options>().change(|s| s.step(entry, forward));
            let problem = error.is_some();
            say(world, error.unwrap_or_default(), problem);
        }
        Action::Restart | Action::Start(_) => {
            // A restart in the learning mode, a new journey with the chosen ship otherwise.
            let ship = match action {
                Action::Start(ship) => ship,
                _ => ShipId::Kestrel,
            };
            let result = saving::restart(world, ship);
            let mut menu = world.resource_mut::<Menu>();
            menu.pages.home();
            (menu.waiting, menu.crashed) = (outage, false);
            match result {
                Ok(()) if outage => menu.say(text::ERASED.get().into(), false),
                Ok(()) => menu.say(text::STARTED_AGAIN.get().into(), false),
                Err(message) => menu.say(message, true),
            }
        }
        Action::Quit => match saving::auto_save(world) {
            Ok(()) => quit(world),
            Err(why) => {
                let mut menu = world.resource_mut::<Menu>();
                let settings = mission::settings::Settings::default();
                menu.choose(Action::Open(Page::QuitFailed), &settings);
                menu.say(text::save_failed(&why), true);
            }
        },
        Action::ForceQuit => quit(world),
        // Paging is handled by `mission::menu` itself.
        Action::Open(_) | Action::Back => {}
    }
    // Saves, voyage or programs may be different now.
    world.resource_mut::<Menu>().stale |=
        !matches!(action, Action::Step(..) | Action::Resume | Action::Help);
    world.resource_mut::<LastState>().taken = None;
}

/// After switching the language: whatever is not rebuilt every frame. Flight, progress and running
/// programs stay.
fn follow_language(world: &mut World) {
    let mut failed = Vec::new();
    let mut outage = false;
    if let Some(mut state) = world.get_resource_mut::<Outage>() {
        failed = state.state().follow_language();
        outage = true;
    }
    if let Some(mut terminal) = world.get_resource_mut::<terminal::Terminal>() {
        terminal.forget_message();
    }
    let mut menu = world.resource_mut::<Menu>();
    // "Resume" waits until the exchanged templates are compiled.
    menu.waiting = outage && menu.open;
    menu.stale = true;
    if !failed.is_empty() {
        menu.say(failed.join(" "), true);
    }
    world.resource_mut::<LastState>().taken = None;
}

/// Opens the trade page when the voyage asks for it, and does what was chosen on it.
fn trade_page(world: &mut World) {
    let Some(mut game) = world.get_resource_mut::<Game>() else { return };
    let wanted = game.voyage().take_trade_request();
    let mut menu = world.resource_mut::<Menu>();
    if wanted && !menu.open {
        menu.show_trade();
        // The keys held count only after release.
        menu.stuck = menu.held.clone();
        world.resource_mut::<Game>().voyage().look_at_prices();
    }
    let deals = std::mem::take(&mut world.resource_mut::<Menu>().deals);
    for deal in deals {
        let mut page = world.resource::<Menu>().trade;
        let mut game = world.resource_mut::<Game>();
        let voyage = game.voyage();
        match deal {
            Deal::Buy(good, tonnes) => {
                voyage.buy(good, tonnes);
            }
            Deal::Sell(good, tonnes) => {
                voyage.sell(good, tonnes);
            }
            Deal::Program(program) => {
                voyage.buy_program(program);
            }
            Deal::Tab(tab) => {
                if let Some(page) = &mut page {
                    page.open(tab);
                }
            }
            Deal::Close => page = None,
        }
        let mut menu = world.resource_mut::<Menu>();
        menu.trade = page;
        if page.is_none() {
            menu.close();
            break;
        }
    }
    // Without a dock there is nothing to trade.
    if world.resource::<Menu>().trade.is_some()
        && world.resource_mut::<Game>().voyage().market_here().is_none()
    {
        world.resource_mut::<Menu>().close();
    }
}

/// Performs the queued choices, applies a language change and keeps what the menu shows up to date.
pub fn act(world: &mut World) {
    trade_page(world);
    let queue = std::mem::take(&mut world.resource_mut::<Menu>().queue);
    for action in queue {
        perform(world, action);
    }
    let language = world.resource::<Options>().settings.language;
    if world.resource::<Menu>().spoken != language {
        options::speak(language);
        world.resource_mut::<Menu>().spoken = language;
        follow_language(world);
    }
    if !world.resource::<Menu>().open {
        return;
    }
    if world.resource::<Menu>().stale {
        let places = saving::places(world);
        let outage = world.contains_resource::<Outage>();
        let mut menu = world.resource_mut::<Menu>();
        (menu.places, menu.stale) = (places, false);
        menu.outage = outage;
        if let Some(page) = world.resource_mut::<Menu>().wanted.take() {
            let settings = world.resource::<Options>().settings.clone();
            world.resource_mut::<Menu>().choose(Action::Open(page), &settings);
        }
    }
    if world.resource::<Menu>().waiting {
        let translating =
            world.get_resource_mut::<Outage>().is_some_and(|mut o| o.state().translating());
        world.resource_mut::<Menu>().waiting = translating;
    }
}

/// The last captured state. Cmd+Q on a Mac quits without another frame: winit only tears down the
/// world, and on that occasion it is written (see `Drop`).
#[derive(Resource)]
pub struct LastState {
    /// Where to write.
    folder: PathBuf,
    /// Which set of saves.
    mode: saves::Mode,
    /// The captured state.
    game: Option<SaveGame>,
    /// When it was captured.
    taken: Option<Instant>,
    /// Already saved, or deliberately not.
    done: bool,
}

impl Drop for LastState {
    fn drop(&mut self) {
        if let Some(game) = self.game.take().filter(|_| !self.done)
            && let Err(e) = saves::write_slot(&self.folder, self.mode, Slot::Auto, &game)
        {
            eprintln!("{}", text::save_failed(&e.to_string()));
        }
    }
}

/// On quitting (also by closing the window) saves to the automatic slot, otherwise captures the
/// state every second. After the window systems: they report the end only in `Last`.
fn keep(world: &mut World) {
    let exiting = !world.resource::<Messages<AppExit>>().is_empty();
    let last = world.resource::<LastState>();
    let due = last.taken.is_none_or(|t| t.elapsed() >= SNAPSHOT);
    if last.done {
        return;
    }
    if exiting {
        if let Err(why) = saving::auto_save(world) {
            eprintln!("{}", text::save_failed(&why));
        }
        world.resource_mut::<LastState>().done = true;
    } else if due {
        let game = saving::snapshot(world);
        let mode = saving::mode(world);
        let mut last = world.resource_mut::<LastState>();
        (last.mode, last.taken) = (mode, Some(Instant::now()));
        // Not available right now: the previous one stays valid.
        if let Ok(game) = game {
            last.game = game;
        }
    }
}

/// Everything except drawing; this way it also runs without a window (tests).
pub fn add(app: &mut App, store: Store, options: Options) {
    let last = LastState {
        folder: store.folder.clone(),
        mode: saves::Mode::Free,
        game: None,
        taken: None,
        done: false,
    };
    app.insert_resource(Menu { spoken: options.settings.language, ..default() })
        .insert_resource(store)
        .insert_resource(options)
        .insert_resource(last)
        .add_message::<KeyboardInput>()
        .add_message::<KeyboardFocusLost>()
        .add_message::<AppExit>()
        .add_systems(PreUpdate, input.after(InputSystems).before(terminal::input))
        .add_systems(Update, (clicks, act).chain().before(crate::input::keys))
        .add_systems(Last, keep.after(ExitSystems));
}

/// For the picture helper: `FLIPBURN_HELP=1..7` opens the tab with that number.
fn help_for_picture(mut menu: ResMut<Menu>, outage: Option<Res<Outage>>, mut game: ResMut<Game>) {
    let number = std::env::var("FLIPBURN_HELP").ok().and_then(|v| v.parse::<usize>().ok());
    let open = game.voyage().stage() == Stage::Open;
    let tabs = mission::help::tabs(outage.is_some(), open);
    let tab = number.and_then(|n| tabs.get(n.checked_sub(1)?));
    if let Some(&tab) = tab.filter(|_| std::env::var_os("FLIPBURN_SCREENSHOT").is_some()) {
        menu.show_help(tab);
    }
}

/// For the picture helper: opens the menu on the page of `FLIPBURN_MENU`.
fn open_for_picture(mut menu: ResMut<Menu>) {
    let Ok(wanted) = std::env::var("FLIPBURN_MENU") else { return };
    if std::env::var_os("FLIPBURN_SCREENSHOT").is_none() {
        return;
    }
    menu.show(false);
    menu.wanted = match wanted.as_str() {
        "save" => Some(Page::Save),
        "load" => Some(Page::Load),
        "settings" => Some(Page::Settings),
        "sound" => Some(Page::Sound),
        "restart" => Some(Page::Restart),
        "ships" => Some(Page::Ships),
        // Needs a save docked in the free game (`FLIPBURN_LOAD`).
        "trade" | "programs" => {
            menu.show_trade();
            if wanted == "programs"
                && let Some(page) = &mut menu.trade
            {
                page.open(mission::trade::page::Tab::Programs);
            }
            None
        }
        _ => None,
    };
}

/// For the picture helper and scripted runs: `FLIPBURN_LOAD=<place>` loads that save (0 is the
/// automatic one) right at the start, with its view.
fn load_at_start(world: &mut World) {
    let developer = ["FLIPBURN_SCREENSHOT", "FLIPBURN_PLAY"];
    let Some(place) = std::env::var("FLIPBURN_LOAD").ok().and_then(|p| p.parse::<u8>().ok()) else {
        return;
    };
    if developer.iter().any(|v| std::env::var_os(v).is_some())
        && let Err(e) = saving::load(world, place)
    {
        error!("{e}");
    }
}

/// The whole pause menu including drawing.
pub struct MenuPlugin;

impl Plugin for MenuPlugin {
    fn build(&self, app: &mut App) {
        let folder = crate::sandbox::folder("FLIPBURN_SAVES", FOLDER);
        // The warp mode moves the ship about; its journey is not saved by itself.
        let auto = !picture() && !crate::warp::requested();
        add(app, Store { folder, auto }, Options::from_env());
        // Only after `Startup`: another system there would change the order in which HUD and marks
        // lie on top of each other.
        let pictures =
            (load_at_start, open_for_picture, help_for_picture).chain().after(screenshot::setup);
        app.add_systems(
            PostStartup,
            (draw::setup, help::setup, ships::setup, trade::setup, pictures),
        )
        .add_systems(
            Update,
            (
                options::apply,
                draw::draw.after(act).after(crate::input::advance).after(crate::ui::cameras),
                help::draw.after(act).after(crate::input::advance).after(crate::ui::cameras),
                trade::draw.after(act).after(crate::input::advance).after(crate::ui::cameras),
                ships::draw.after(act).after(crate::input::advance).after(crate::ui::cameras),
            ),
        );
    }
}

#[cfg(test)]
mod tests;

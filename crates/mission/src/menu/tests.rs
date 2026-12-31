use super::*;
use crate::Flight;
use sim::ShipId;
use sim::{Body, time::from_date};

fn places() -> Vec<Place> {
    let mut places = vec![Place::Empty; usize::from(PLACES) + 1];
    places[0] = Place::Used("vor 1 min".into());
    places[2] = Place::Used("vor 5 min".into());
    places[3] = Place::Unreadable;
    places
}

fn context<'a>(places: &'a [Place], settings: &'a Settings) -> Context<'a> {
    Context { outage: true, crashed: false, waiting: false, places, settings }
}

/// Chooses the row with this caption.
fn pick(menu: &mut Menu, c: &Context, label: &str) -> Option<Action> {
    let rows = menu.screen(c).rows;
    let row = rows.iter().position(|r| r[0].label.starts_with(label)).unwrap();
    menu.select(row, 0);
    menu.press(Key::Enter, c)
}

#[test]
fn esc_goes_back_and_resumes_from_the_main_page() {
    let (places, settings) = (places(), Settings::default());
    let c = context(&places, &settings);
    let mut menu = Menu::default();
    assert_eq!(menu.press(Key::Back, &c), Some(Action::Resume));
    assert_eq!(pick(&mut menu, &c, text::SETTINGS.get()), None);
    assert_eq!(menu.page(), Page::Settings);
    assert_eq!(menu.press(Key::Back, &c), None);
    assert_eq!(menu.page(), Page::Main);
    // The cursor is still where it was.
    assert_eq!(menu.cursor(), (3, 0));
    assert_eq!(pick(&mut menu, &c, text::QUIT.get()), Some(Action::Quit));
    assert_eq!(pick(&mut menu, &c, text::RESUME.get()), Some(Action::Resume));
}

#[test]
fn while_translating_nothing_resumes() {
    let (places, settings) = (places(), Settings::default());
    let c = Context { waiting: true, ..context(&places, &settings) };
    let mut menu = Menu::default();
    assert_eq!(menu.press(Key::Back, &c), None);
    assert_eq!(menu.press(Key::Enter, &c), None);
    assert!(menu.screen(&c).body.contains(&text::TRANSLATING.get().to_string()));
    assert_eq!(menu.page(), Page::Main);
}

#[test]
fn overwrite_load_and_delete_ask_first_with_cancel_selected() {
    let (places, settings) = (places(), Settings::default());
    let c = context(&places, &settings);
    let mut menu = Menu::default();
    pick(&mut menu, &c, text::SAVE.get());
    // An empty slot is written without asking.
    assert_eq!(pick(&mut menu, &c, "1  "), Some(Action::Save(1)));
    for label in ["2  ", "3  "] {
        assert_eq!(pick(&mut menu, &c, label), None);
        assert!(matches!(menu.page(), Page::Overwrite(_)), "{label}");
        assert_eq!(menu.press(Key::Enter, &c), None, "cancel is preselected");
        assert_eq!(menu.page(), Page::Save);
    }
    // "Delete" lies to the right; for an empty slot it is dimmed.
    menu.select(0, 0);
    menu.press(Key::Right, &c);
    assert_eq!(menu.press(Key::Enter, &c), None);
    assert_eq!(menu.page(), Page::Save);
    menu.select(1, 0);
    assert_eq!(menu.press(Key::Delete, &c), None);
    assert_eq!(menu.page(), Page::Delete(2));
    menu.press(Key::Up, &c);
    assert_eq!(menu.press(Key::Enter, &c), Some(Action::Delete(2)));
    menu.home();
    pick(&mut menu, &c, text::LOAD.get());
    assert_eq!(menu.cursor(), (0, 0));
    // Empty and unreadable ones cannot be loaded.
    for row in [1, 3] {
        menu.select(row, 0);
        assert_eq!(menu.press(Key::Enter, &c), None);
        assert_eq!(menu.page(), Page::Load);
    }
    menu.select(2, 0);
    menu.press(Key::Enter, &c);
    assert_eq!(menu.page(), Page::AskLoad(2));
    menu.press(Key::Up, &c);
    assert_eq!(menu.press(Key::Enter, &c), Some(Action::Load(2)));
}

#[test]
fn asking_before_deleting_is_titled_for_both_pages() {
    let (places, settings) = (places(), Settings::default());
    let c = context(&places, &settings);
    for page in [text::SAVE, text::LOAD] {
        let mut menu = Menu::default();
        pick(&mut menu, &c, page.get());
        menu.select(if page == text::SAVE { 1 } else { 2 }, 0);
        menu.press(Key::Delete, &c);
        assert_eq!(menu.page(), Page::Delete(2), "{page}");
        assert_eq!(menu.screen(&c).title, "LÖSCHEN");
    }
}

#[test]
fn a_restart_preselects_cancel_and_can_save_first() {
    let (places, settings) = (places(), Settings::default());
    let c = context(&places, &settings);
    let mut menu = Menu::default();
    pick(&mut menu, &c, text::RESTART.get());
    assert_eq!(menu.press(Key::Enter, &c), None);
    assert_eq!(menu.page(), Page::Main);
    pick(&mut menu, &c, text::RESTART.get());
    assert_eq!(pick(&mut menu, &c, text::ERASE.get()), Some(Action::Restart));
    pick(&mut menu, &c, text::SAVE_FIRST.get());
    assert_eq!(menu.page(), Page::Save);
    pick(&mut menu, &c, "2  ");
    menu.press(Key::Up, &c);
    assert_eq!(menu.press(Key::Enter, &c), Some(Action::Save(2)));
    menu.after_save(true);
    assert_eq!(menu.page(), Page::Restart);
    // Without a restart below, the save page stays.
    menu.home();
    pick(&mut menu, &c, text::SAVE.get());
    menu.after_save(true);
    assert_eq!(menu.page(), Page::Save);
    let free = Context { outage: false, ..c };
    menu.home();
    pick(&mut menu, &free, text::RESTART.get());
    assert_eq!(pick(&mut menu, &free, text::START_AGAIN.get()), None);
    // The free game chooses the ship of the new journey; the last one is under the cursor.
    assert_eq!(menu.page(), Page::Ships);
    assert_eq!(menu.press(Key::Enter, &free), Some(Action::Start(ShipId::Kestrel)));
    menu.press(Key::Left, &free);
    assert_eq!(menu.press(Key::Enter, &free), Some(Action::Start(ShipId::Swift)));
    for _ in 0..5 {
        menu.press(Key::Right, &free);
    }
    assert_eq!(menu.press(Key::Enter, &free), Some(Action::Start(ShipId::Albatross)));
    menu.press(Key::Back, &free);
    assert_eq!(menu.page(), Page::Restart);
}

#[test]
fn left_and_right_change_a_setting() {
    let (places, settings) = (places(), Settings::default());
    let c = context(&places, &settings);
    let mut menu = Menu::default();
    pick(&mut menu, &c, text::SETTINGS.get());
    // The language comes first.
    menu.press(Key::Down, &c);
    menu.press(Key::Down, &c);
    assert_eq!(menu.press(Key::Left, &c), Some(Action::Step(Entry::Vsync, false)));
    assert_eq!(menu.press(Key::Right, &c), Some(Action::Step(Entry::Vsync, true)));
    assert_eq!(menu.press(Key::Enter, &c), Some(Action::Step(Entry::Vsync, true)));
    (0..3).for_each(|_| {
        menu.press(Key::Up, &c);
    });
    assert_eq!(menu.press(Key::Enter, &c), None);
    assert_eq!(menu.page(), Page::Main);
}

#[test]
fn long_words_and_sentences_wrap() {
    assert_eq!(wrap("aa bb cc", 5), ["aa bb", "cc"]);
    assert_eq!(wrap("abcdefgh", 3), ["abc", "def", "gh"]);
    assert!(wrap(text::ERASE_WARNING.get(), COLUMNS).iter().all(|l| l.chars().count() <= COLUMNS));
}

#[test]
fn a_flight_is_worth_keeping_once_something_happened() {
    let config = FlightConfig {
        date: from_date(2035, 9, 10),
        g: 0.3,
        destination: crate::Destination::usual(Body::Mars),
    };
    let fresh = || Voyage::new(Flight::new(config).unwrap());
    let mut v = fresh();
    for _ in 0..200 {
        v.advance(0.25);
    }
    assert!(!worth_keeping(&v, config), "50 s is still the beginning");
    for _ in 0..50 {
        v.advance(0.25);
    }
    assert!(worth_keeping(&v, config));
    let mut v = fresh();
    v.toggle_manual();
    assert!(worth_keeping(&v, config));
    let mut v = fresh();
    v.pending.g = 0.35;
    assert!(worth_keeping(&v, config));
    v.restart();
    assert!(worth_keeping(&v, config), "the choice stays");
}

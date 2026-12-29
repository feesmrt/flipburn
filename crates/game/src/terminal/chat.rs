//! Das Gesprächsfeld: Verlauf, Bausteine und Eingabezeile. Antworten und
//! Umbruch liegen in `bord`, die Aufteilung in `mission::layout`.

use super::*;
use bord::{Gespraech, Kontext, Rolle, Sitzung};

/// So viele Verlaufszeilen zeigt das Feld höchstens.
const ZEILEN: usize = 96;

const PLATZHALTER_MAC: &str = "Frag mich etwas (Cmd+E)";
const PLATZHALTER: &str = "Frag mich etwas (Strg+E)";
const GRUSS: &str = "Hallo, ich bin dein Bordcomputer. Ich sage dir, welche Bausteine du für eine \
                     Aufgabe brauchst, und erkläre sie. Frag einfach in deinen Worten.";

/// Fragt den Bordcomputer mit dem, was er gerade wissen muss, und holt die
/// Antwort ins Bild.
fn frage(
    terminal: &mut Terminal,
    state: &mut State,
    was: impl FnOnce(&mut Gespraech, &Kontext, &mut Sitzung),
) {
    let fehler = match mark(state) {
        Some(Zustand::Fehler(f) | Zustand::Abgestuerzt(f)) => Some(f),
        _ => None,
    };
    let system = state.active;
    let kontext = Kontext { system, aufgabe: state.session.offen(system), fehler: fehler.as_ref() };
    was(&mut terminal.talk, &kontext, &mut state.session);
    terminal.chat_jump = true;
}

/// Zu eben Geschafftem erscheint der Kniff von selbst, auch wenn das Terminal
/// gerade zu ist.
fn feiern(terminal: &mut Terminal, state: &mut State) {
    for (system, nummer) in state.session.nimm_geschafft() {
        terminal.talk.geschafft(system, nummer);
        terminal.chat_jump |= system == state.active;
    }
}

/// Ein Knopf im Feld.
pub(super) fn click(knob: Knob, terminal: &mut Terminal, state: &mut State) {
    frage(terminal, state, |talk, kontext, sitzung| match knob {
        Knob::Thema(thema) => talk.erklaere(thema, kontext),
        Knob::Brauche => talk.was_brauche_ich(kontext),
        Knob::Erklaere => talk.erklaere_fehler(kontext),
        Knob::FrageTipp => talk.tipp(sitzung, kontext.system),
        Knob::Kniff => talk.kniff(sitzung, kontext),
        _ => {}
    });
}

/// Ein Tastenbefehl, während die Tastatur der Frage gehört.
pub(super) fn command(
    command: Eingabe,
    terminal: &mut Terminal,
    state: &mut State,
    clipboard: Option<&mut Clipboard>,
) {
    use Eingabe as E;
    use bord::{Bewegung as B, Umfang};
    let talk = &mut terminal.talk;
    match command {
        E::Text(text) => talk.tippe(&text),
        E::NeueZeile if !talk.eingabe().trim().is_empty() => {
            frage(terminal, state, |talk, kontext, _| talk.absenden(kontext));
        }
        E::Zurueck(Umfang::Zeichen) => talk.loesche_zurueck(),
        E::Zurueck(umfang) => {
            // Erst die Leerzeichen, dann das Wort bzw. alles davor.
            let davor: Vec<char> = talk.eingabe().chars().take(talk.cursor()).collect();
            let leer = davor.iter().rev().take_while(|&&c| c == ' ').count();
            let wort = davor.iter().rev().skip(leer).take_while(|&&c| c != ' ').count();
            let weg = if umfang == Umfang::Wort { leer + wort } else { davor.len() };
            (0..weg).for_each(|_| talk.loesche_zurueck());
        }
        E::Entfernen(_) => talk.entferne(),
        E::Bewege(wohin, _) => match wohin {
            B::Links | B::WortLinks => talk.links(),
            B::Rechts | B::WortRechts => talk.rechts(),
            B::Pos1 | B::Anfang => talk.anfang(),
            B::Ende | B::Schluss => talk.ende(),
            // Hoch und runter rollen den Verlauf.
            B::Hoch => terminal.chat_scroll = terminal.chat_scroll.saturating_sub(1),
            B::Runter => terminal.chat_scroll += 1,
            B::SeiteHoch => terminal.chat_scroll = terminal.chat_scroll.saturating_sub(5),
            B::SeiteRunter => terminal.chat_scroll += 5,
        },
        E::Einfuegen => {
            if let Some(Ok(text)) = clipboard.and_then(|c| c.fetch_text().poll_result()) {
                talk.tippe(&text);
            }
        }
        E::Schliessen => terminal.focus(false),
        _ => {}
    }
}

/// Die Zustände der Bildhilfe.
pub fn scene(terminal: &mut Terminal, state: &mut State, wanted: &str) {
    terminal.focus(true);
    match wanted {
        "brauche" => click(Knob::Brauche, terminal, state),
        "fehler" => click(Knob::Erklaere, terminal, state),
        "kniff" => click(Knob::Kniff, terminal, state),
        _ => match wanted.strip_prefix("tippen:") {
            Some(text) => terminal.talk.tippe(text),
            None => frage(terminal, state, |talk, kontext, _| talk.frage(wanted, kontext)),
        },
    }
}

#[derive(Component, Clone, Copy, PartialEq)]
pub enum Part {
    Panel,
    Title,
    Label,
    Line(usize),
    More,
    Input,
    InputText,
    Cursor,
}

pub fn setup(mut commands: Commands) {
    let node = Node { display: Display::None, overflow: Overflow::clip(), ..absolute() };
    let panel = commands
        .spawn((node, BackgroundColor(GROUND), BorderColor::all(Color::NONE), Part::Panel))
        // Über dem Terminal, falls es dort liegen muss.
        .insert((Interaction::default(), GlobalZIndex(11), UiRoot))
        .id();
    let part = |commands: &mut Commands, part, parent| {
        commands.spawn((text(), BackgroundColor(Color::NONE), part, ChildOf(parent))).id()
    };
    part(&mut commands, Part::Title, panel);
    part(&mut commands, Part::Label, panel);
    for i in 0..ZEILEN {
        part(&mut commands, Part::Line(i), panel);
    }
    part(&mut commands, Part::More, panel);
    let node = Node { overflow: Overflow::clip(), ..absolute() };
    let input = commands
        .spawn((node, BackgroundColor(Color::NONE), BorderColor::all(Color::NONE), Part::Input))
        .insert(ChildOf(panel))
        .id();
    part(&mut commands, Part::InputText, input);
    commands.spawn((absolute(), BackgroundColor(TEAL), Part::Cursor, ChildOf(input)));
    let themen = Thema::ALLE.map(Knob::Thema);
    for knob in
        themen.into_iter().chain([Knob::Brauche, Knob::Erklaere, Knob::FrageTipp, Knob::Kniff])
    {
        spawn_knob(&mut commands, knob, panel);
    }
}

/// Ein Eintrag im rollbaren Teil.
enum Item {
    /// Eine Zeile Knöpfe: Lage der ersten im Fluss.
    Knobs(Zeile),
    Line(String, Rolle),
}

/// Eine Zeile Knöpfe; `None` steht für „Du brauchst:“.
type Zeile = Vec<(Option<Knob>, Rect)>;

/// Die Knöpfe eines Flusses nach Zeilen.
fn rows(knobs: &[Option<Knob>], places: &[Rect]) -> Vec<(f64, Zeile)> {
    let mut rows: Vec<(f64, Zeile)> = Vec::new();
    for (&knob, &place) in knobs.iter().zip(places) {
        match rows.last_mut() {
            Some(row) if row.0 == place.min[1] => row.1.push((knob, place)),
            _ => rows.push((place.min[1], vec![(knob, place)])),
        }
    }
    rows
}

#[allow(clippy::type_complexity, clippy::too_many_arguments)]
pub fn draw(
    time: Res<Time<Real>>,
    camera: Single<&Camera, With<ShipCamera>>,
    mut window: Single<&mut Window>,
    mut outage: ResMut<Outage>,
    mut terminal: ResMut<Terminal>,
    mut parts: Query<
        (
            &Part,
            &mut Node,
            Option<&mut Text>,
            Option<&mut TextFont>,
            Option<&mut TextColor>,
            Option<&mut BackgroundColor>,
            Option<&mut BorderColor>,
        ),
        Without<Button>,
    >,
    mut knobs: Query<
        (&Knob, &Interaction, &mut Node, &mut BackgroundColor, &mut BorderColor),
        (With<Button>, Without<Part>),
    >,
) {
    let terminal = &mut *terminal;
    feiern(terminal, outage.state());
    let plan = terminal.plan.as_ref().and_then(|p| Some((p.chat?, p.overlay)));
    let (Some(size), Some((area, overlay))) = (camera.logical_viewport_size(), plan) else {
        for (&part, mut node, ..) in &mut parts {
            if part == Part::Panel {
                let mut new = node.clone();
                new.display = Display::None;
                node.set_if_neq(new);
            }
        }
        return;
    };
    let l = Layout::new([f64::from(size.x), f64::from(size.y)]);
    let s = l.scale;
    let mac = cfg!(target_os = "macos");
    let state = outage.state();
    let system = state.active;
    let fehler = matches!(mark(state), Some(Zustand::Fehler(_) | Zustand::Abgestuerzt(_)));
    let fragen = terminal.fragen;

    // Bausteine der offenen Aufgabe, darunter nur, was nicht schon dort steht.
    let needs: &[Thema] = state
        .session
        .offen(system)
        .and_then(|n| system.kapitel().aufgaben.get(n))
        .map_or(&[], |a| a.braucht);
    let mut need_knobs: Vec<Option<Knob>> = needs.iter().map(|&t| Some(Knob::Thema(t))).collect();
    let mut need_lengths: Vec<usize> =
        needs.iter().map(|t| t.eintrag().titel.chars().count()).collect();
    if !needs.is_empty() {
        need_knobs.insert(0, None);
        need_lengths.insert(0, "Du brauchst:".len());
    }
    let suggested: Vec<Thema> =
        terminal.talk.vorschlaege(system).iter().copied().filter(|t| !needs.contains(t)).collect();
    let suggestion_knobs: Vec<Option<Knob>> =
        suggested.iter().map(|&t| Some(Knob::Thema(t))).collect();
    let suggestion_lengths: Vec<usize> =
        suggested.iter().map(|t| t.eintrag().titel.chars().count()).collect();
    let mut actions = vec![Knob::Brauche];
    actions.extend(fehler.then_some(Knob::Erklaere));
    actions.push(Knob::FrageTipp);
    let etwas_geschafft =
        (0..system.kapitel().aufgaben.len()).any(|n| state.session.geschafft_in(system, n));
    actions.extend(etwas_geschafft.then_some(Knob::Kniff));
    let action_lengths: Vec<usize> =
        actions.iter().map(|&k| label(k, state, mac, fragen).chars().count()).collect();
    let t = l.talk_parts(area, &need_lengths, &suggestion_lengths, &action_lengths);

    let cw = 0.6 * t.font;
    let lh = t.line;
    let lift = 0.5 * (lh - 1.2 * t.font);
    let columns = (t.view.size[0] / cw) as usize;
    let lines = terminal.talk.zeilen(system, columns);
    let empty = lines.is_empty();
    let lines = if empty {
        wrap(GRUSS, columns)
            .lines()
            .map(|l| (l.to_string(), Rolle::Bordcomputer))
            .collect::<Vec<_>>()
    } else {
        lines.into_iter().map(|z| (z.text, z.rolle)).collect()
    };

    // Was rollt: die Bausteine, falls oben kein Platz ist, der Verlauf, die
    // Vorschläge ebenso.
    let row_height = |row: &[(Option<Knob>, Rect)]| row[0].1.size[1] + 5.0 * s;
    let mut items: Vec<(f64, Item)> = Vec::new();
    let push_rows = |items: &mut Vec<(f64, Item)>, knobs: &[Option<Knob>], places: &[Rect]| {
        for (_, row) in rows(knobs, places) {
            let height = row_height(&row);
            items.push((height, Item::Knobs(row)));
        }
    };
    if t.needs_top.is_none() {
        push_rows(&mut items, &need_knobs, &t.needs.places);
    }
    // Ab hier zählt die neue Antwort: hinter der letzten Trennzeile.
    let before = items.len();
    let answer = lines
        .iter()
        .rposition(|(text, rolle)| text.is_empty() && *rolle == Rolle::Bordcomputer)
        .map_or(0, |i| before + i + 1);
    items.extend(lines.into_iter().map(|(text, rolle)| (lh, Item::Line(text, rolle))));
    if t.suggestions_top.is_none() {
        push_rows(&mut items, &suggestion_knobs, &t.suggestions.places);
    }

    let total: f64 = items.iter().map(|i| i.0).sum();
    // Passt nicht alles, braucht der Hinweis darauf eine eigene Zeile.
    let room = if total > t.view.size[1] + 0.5 { t.view.size[1] - lh } else { t.view.size[1] };
    let mut rest = room + 0.5;
    let limit = items
        .iter()
        .rposition(|i| {
            rest -= i.0;
            rest < 0.0
        })
        .map_or(0, |i| i + 1);
    if terminal.chat_jump {
        terminal.chat_scroll = if empty { 0 } else { answer };
        terminal.chat_jump = false;
    }
    terminal.chat_scroll = terminal.chat_scroll.min(limit);
    let first = terminal.chat_scroll;

    // Wo welcher Knopf und welche Zeile steht.
    let origin = area.min;
    let local = |r: Rect| Rect {
        min: [r.min[0] - origin[0] - 1.0, r.min[1] - origin[1] - 1.0],
        size: r.size,
    };
    let shift =
        |r: Rect, top: f64| local(Rect { min: [t.left + r.min[0], top + r.min[1]], size: r.size });
    let mut placed: Vec<(Knob, Rect)> = Vec::new();
    let mut texts: Vec<(Rect, String, Rolle)> = Vec::new();
    let mut label_at = None;
    let fixed = [
        (t.needs_top, &need_knobs, &t.needs.places),
        (t.suggestions_top, &suggestion_knobs, &t.suggestions.places),
    ];
    for (top, knobs, places) in fixed {
        let Some(top) = top else { continue };
        for (&knob, &r) in knobs.iter().zip(places) {
            match knob {
                Some(knob) => placed.push((knob, shift(r, top))),
                None => label_at = Some(shift(r, top)),
            }
        }
    }
    let mut y = t.view.min[1];
    for (height, item) in items.into_iter().skip(first) {
        // Nur ganze Zeilen.
        if y + height > t.view.min[1] + room + 0.5 {
            break;
        }
        match item {
            Item::Knobs(row) => {
                let top = y - row[0].1.min[1];
                for (knob, r) in row {
                    match knob {
                        Some(knob) => placed.push((knob, shift(r, top))),
                        None => label_at = Some(shift(r, top)),
                    }
                }
            }
            Item::Line(text, rolle) => {
                let r = Rect { min: [t.left, y], size: [t.view.size[0], lh] };
                texts.push((local(r), text, rolle));
            }
        }
        y += height;
    }
    for (&knob, &r) in actions.iter().zip(&t.actions) {
        placed.push((knob, local(r)));
    }

    // Die Eingabezeile rollt waagerecht, der Cursor bleibt sichtbar.
    let typed: Vec<char> = terminal.talk.eingabe().chars().collect();
    let cursor = terminal.talk.cursor();
    let preedit: Vec<char> = if fragen { terminal.preedit.chars().collect() } else { Vec::new() };
    let mut shown = typed;
    shown.splice(cursor..cursor, preedit.iter().copied());
    let at_cursor = cursor + preedit.len();
    let inset = 6.0 * s;
    let width = (((t.input.size[0] - 2.0 * inset) / cw) as usize).max(2);
    if at_cursor < terminal.chat_ab {
        terminal.chat_ab = at_cursor;
    } else if at_cursor >= terminal.chat_ab + width {
        terminal.chat_ab = at_cursor + 1 - width;
    }
    terminal.chat_ab = terminal.chat_ab.min((shown.len() + 1).saturating_sub(width));
    let ab = terminal.chat_ab;
    let visible: String = shown.iter().skip(ab).take(width).collect();
    let input_y = 0.5 * (t.input.size[1] - 1.2 * t.font) - 1.0;
    let cursor_x = inset + (at_cursor - ab) as f64 * cw;
    let blink = (time.elapsed_secs_f64() - terminal.bewegt) % BLINKEN < 0.5 * BLINKEN
        || std::env::var_os("FLIPBURN_SCREENSHOT").is_some();
    let font = t.font;

    for (&part, mut node, text, tf, tint, bg, border) in &mut parts {
        let put = |wanted: &str, size: f64, color: Color| {
            if let (Some(mut text), Some(mut tf), Some(mut tint)) = (text, tf, tint) {
                write(&mut text, &mut tf, &mut tint, wanted, size, color);
            }
        };
        match part {
            Part::Panel => {
                let mut new = node.clone();
                new.display = Display::Flex;
                (new.left, new.top) = (px(area.min[0]), px(area.min[1]));
                (new.width, new.height) = (px(area.size[0]), px(area.size[1]));
                new.border = UiRect::all(Val::Px(1.0));
                new.border_radius = BorderRadius::all(px(5.0 * s));
                node.set_if_neq(new);
                if let Some(mut border) = border {
                    let edge = if fragen { TEAL } else { ICE.with_alpha(0.14) };
                    border.set_if_neq(BorderColor::all(edge));
                }
                if let Some(mut bg) = bg {
                    // Über dem Code deckend.
                    let alpha = if overlay { 1.0 } else { 0.96 };
                    bg.set_if_neq(BackgroundColor(GROUND.with_alpha(alpha)));
                }
            }
            Part::Title => {
                let r = local(t.head);
                at(&mut node, true, r.min[0], r.min[1]);
                put("BORDCOMPUTER", t.font, TEAL);
            }
            Part::Label => {
                let r = label_at.unwrap_or(Rect { min: [0.0; 2], size: [0.0; 2] });
                at(&mut node, label_at.is_some(), r.min[0], r.min[1] + 4.0 * s);
                put("Du brauchst:", t.button_font, AMBER);
            }
            Part::Line(i) => {
                let line = texts.get(i);
                let r = line.map_or(Rect { min: [0.0; 2], size: [0.0; 2] }, |l| l.0);
                place(&mut node, line.is_some(), r);
                let Some((_, wanted, rolle)) = line else { continue };
                // Der Text sitzt mittig in seiner Zeile.
                let mut new = node.clone();
                new.padding = UiRect::top(px(lift));
                node.set_if_neq(new);
                let (color, back) = match rolle {
                    Rolle::Spieler => (AMBER, Color::NONE),
                    Rolle::Bordcomputer => (ICE, Color::NONE),
                    Rolle::Code => tone(Ton::Code),
                };
                put(wanted, font, color);
                if let Some(mut bg) = bg {
                    bg.set_if_neq(BackgroundColor(back));
                }
            }
            Part::More => {
                let below = first < limit;
                let w = 0.6 * t.font * 17.0;
                let r = local(t.view);
                at(&mut node, below, r.min[0] + r.size[0] - w, r.min[1] + r.size[1] - lh + lift);
                put(" mehr: Mausrad ↓", t.font, DIM);
            }
            Part::Input => {
                place(&mut node, true, local(t.input));
                let mut new = node.clone();
                new.border = UiRect::all(Val::Px(1.0));
                new.border_radius = BorderRadius::all(px(4.0 * s));
                node.set_if_neq(new);
                if let Some(mut border) = border {
                    let edge = if fragen { TEAL } else { ICE.with_alpha(0.3) };
                    border.set_if_neq(BorderColor::all(edge));
                }
                if let Some(mut bg) = bg {
                    bg.set_if_neq(BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.4)));
                }
            }
            Part::InputText => {
                at(&mut node, true, inset, input_y);
                if shown.is_empty() {
                    let hint = if mac { PLATZHALTER_MAC } else { PLATZHALTER };
                    put(hint, t.font, DIM.with_alpha(0.45));
                } else {
                    put(&visible, t.font, ICE);
                }
            }
            Part::Cursor => {
                let r = Rect { min: [cursor_x - 1.0, input_y], size: [2.0, 1.2 * t.font] };
                place(&mut node, fragen && blink, r);
            }
        }
    }

    for (&knob, interaction, mut node, mut bg, mut border) in &mut knobs {
        if !knob.im_gespraech() {
            continue;
        }
        let r = placed.iter().find(|p| p.0 == knob).map(|p| p.1);
        place(&mut node, r.is_some(), r.unwrap_or(Rect { min: [0.0; 2], size: [0.0; 2] }));
        let mut new = node.clone();
        new.border_radius = BorderRadius::all(px(4.0 * s));
        node.set_if_neq(new);
        let hover = *interaction != Interaction::None;
        let need = matches!(knob, Knob::Thema(t) if needs.contains(&t));
        let base = if need { TEAL.with_alpha(0.16) } else { ICE.with_alpha(0.05) };
        bg.set_if_neq(BackgroundColor(if hover { ICE.with_alpha(0.16) } else { base }));
        let edge = if need { TEAL.with_alpha(0.7) } else { ICE.with_alpha(0.3) };
        border.set_if_neq(BorderColor::all(edge));
    }

    // Beim Zusammensetzen erscheint das Auswahlfeld von macOS am Cursor.
    if window.ime_enabled && fragen {
        let pos = Vec2::new(
            (t.input.min[0] + cursor_x) as f32,
            (t.input.min[1] + t.input.size[1]) as f32,
        );
        if window.ime_position.distance(pos) > 1.0 {
            window.ime_position = pos;
        }
    }
}

//! The chat panel beside the terminal: history, building blocks and input line. Answers and
//! wrapping are in `bord`, the layout in `mission::layout`. [`setup`] runs at `Startup`, [`draw`]
//! in `Update` after the terminal's `draw`, both added by the learning mode.

use super::*;
use bord::{Context, Conversation, Role, Session, project::Which};
use lang::{Text as Both, t};

/// At most this many history lines are shown.
const LINE_COUNT: usize = 96;

/// Hint in the empty input line on a Mac.
const PLACEHOLDER_MAC: Both = Both::new("Frag mich etwas (Cmd+E)", "Ask me something (Cmd+E)");
/// Hint in the empty input line elsewhere.
const PLACEHOLDER_OTHER: Both = Both::new("Frag mich etwas (Strg+E)", "Ask me something (Ctrl+E)");
/// Shown while the history is empty.
const GREETING: Both = Both::new(
    "Hallo, ich bin dein Bordcomputer. Ich sage dir, welche Bausteine du für eine Aufgabe \
     brauchst, und erkläre sie. Frag einfach in deinen Worten.",
    "Hello, I am your board computer. I tell you which building blocks you need for a task \
     and explain them. Just ask in your own words.",
);
/// The same in the docking project.
const PROJECT_GREETING: Both = Both::new(
    "Das hier ist dein eigenes Programm. Ich erkläre dir gern die Bausteine: enum, match, \
     struct und self. Frag auch nach ship und Order.",
    "This is your own program. I am happy to explain the building blocks: enum, match, struct \
     and self. Ask me about ship and Order as well.",
);
/// The same in the captain's project.
const CAPTAIN_GREETING: Both = Both::new(
    "Das hier ist dein Handelskapitän. Ich erkläre dir gern die Bausteine: enum, match, struct \
     und self. Frag auch nach ship und Order.",
    "This is your trade captain. I am happy to explain the building blocks: enum, match, struct \
     and self. Ask me about ship and Order as well.",
);
/// The same in the autopilot's project.
const AUTOPILOT_GREETING: Both = Both::new(
    "Das hier ist dein Autopilot. Ich erkläre dir gern die Bausteine: enum, match, struct und \
     self. Frag auch nach ship und Order.",
    "This is your autopilot. I am happy to explain the building blocks: enum, match, struct and \
     self. Ask me about ship and Order as well.",
);
/// Label before the building blocks of the open task.
const YOU_NEED: Both = Both::new("Du brauchst:", "You need:");

/// Asks the board computer with what it needs to know and brings the answer into view.
fn question(
    terminal: &mut Terminal,
    state: &mut State,
    what: impl FnOnce(&mut Conversation, &Context, &mut Session),
) {
    let problem = match mark(state) {
        Some(RunState::Problem(f) | RunState::Crashed(f)) => Some(f),
        _ => None,
    };
    let system = state.active;
    let context =
        Context { system, task: state.session.open_task(system), problem: problem.as_ref() };
    what(&mut terminal.talk, &context, &mut state.session);
    terminal.chat_jump = true;
}

/// What is wrong with the project, if anything.
fn project_problem(state: &State) -> Option<bord::Problem> {
    match state.shown_project()?.state() {
        bord::docking::State::Problem(problem, _) => Some(*problem),
        _ => None,
    }
}

/// For what was just solved, the trick appears on its own, also while the terminal is closed.
fn celebrate(terminal: &mut Terminal, state: &mut State) {
    for (system, number) in state.session.take_solved() {
        terminal.talk.announce_solved(system, number);
        terminal.chat_jump |= system == state.active;
    }
}

/// A button of the panel.
pub(super) fn click(knob: Knob, terminal: &mut Terminal, state: &mut State) {
    if state.viewing_project {
        match knob {
            Knob::Topic(topic) => terminal.talk.explain_in_project(topic),
            Knob::Explain => {
                if let Some(problem) = project_problem(state) {
                    terminal.talk.explain_project_problem(&problem);
                }
            }
            _ => {}
        }
        terminal.chat_jump = true;
        return;
    }
    question(terminal, state, |talk, context, session| match knob {
        Knob::Topic(topic) => talk.explain(topic, context),
        Knob::Need => talk.ask_what_is_needed(context),
        Knob::Explain => talk.explain_problem(context),
        Knob::AskTip => talk.tip(session, context.system),
        Knob::Trick => talk.trick(session, context),
        _ => {}
    });
}

/// A key command while the keyboard belongs to the question.
pub(super) fn command(
    command: EditCommand,
    terminal: &mut Terminal,
    state: &mut State,
    clipboard: Option<&mut Clipboard>,
) {
    use EditCommand as E;
    use bord::{Extent, Motion as B};
    let talk = &mut terminal.talk;
    match command {
        E::Text(text) => talk.type_text(&text),
        E::NewLine if !talk.input().trim().is_empty() => {
            if state.viewing_project {
                talk.submit_project(project_problem(state).as_ref());
                terminal.chat_jump = true;
            } else {
                question(terminal, state, |talk, context, _| talk.submit(context));
            }
        }
        E::Backspace(Extent::Char) => talk.delete_backward(),
        E::Backspace(extent) => {
            // First the spaces, then the word, or everything before.
            let before: Vec<char> = talk.input().chars().take(talk.cursor()).collect();
            let spaces = before.iter().rev().take_while(|&&c| c == ' ').count();
            let word = before.iter().rev().skip(spaces).take_while(|&&c| c != ' ').count();
            let count = if extent == Extent::Word { spaces + word } else { before.len() };
            (0..count).for_each(|_| talk.delete_backward());
        }
        E::Delete(_) => talk.delete_forward(),
        E::Move(where_to, _) => match where_to {
            B::Left | B::WordLeft => talk.left(),
            B::Right | B::WordRight => talk.right(),
            B::Home | B::TextStart => talk.home(),
            B::LineEnd | B::TextEnd => talk.end(),
            // Up and down scroll the history.
            B::Up => terminal.chat_scroll = terminal.chat_scroll.saturating_sub(1),
            B::Down => terminal.chat_scroll += 1,
            B::PageUp => terminal.chat_scroll = terminal.chat_scroll.saturating_sub(5),
            B::PageDown => terminal.chat_scroll += 5,
        },
        E::Paste => {
            if let Some(Ok(text)) = clipboard.and_then(|c| c.fetch_text().poll_result()) {
                talk.type_text(&text);
            }
        }
        E::Close => terminal.focus(false),
        _ => {}
    }
}

/// The states of the picture helper.
pub fn scene(terminal: &mut Terminal, state: &mut State, wanted: &str) {
    terminal.focus(true);
    match wanted {
        "need" => click(Knob::Need, terminal, state),
        "error" => click(Knob::Explain, terminal, state),
        "trick" => click(Knob::Trick, terminal, state),
        _ => match wanted.strip_prefix("type:") {
            Some(text) => terminal.talk.type_text(text),
            None => question(terminal, state, |talk, context, _| talk.ask(wanted, context)),
        },
    }
}

/// Nodes of the panel.
#[derive(Component, Clone, Copy, PartialEq)]
pub enum Part {
    /// Box.
    Panel,
    /// Heading.
    Title,
    /// "You need:".
    Label,
    /// History line.
    Line(usize),
    /// Note that there is more below.
    More,
    /// Input field.
    Input,
    /// Its text.
    InputText,
    /// Text cursor.
    Cursor,
}

/// Spawns the panel with its lines, input field and buttons (`GlobalZIndex` 11).
pub fn setup(mut commands: Commands) {
    let node = Node { display: Display::None, overflow: Overflow::clip(), ..absolute() };
    let panel = commands
        .spawn((node, BackgroundColor(GROUND), BorderColor::all(Color::NONE), Part::Panel))
        // Above the terminal, in case it has to lie there.
        .insert((Interaction::default(), GlobalZIndex(11), UiRoot))
        .id();
    let part = |commands: &mut Commands, part, parent| {
        commands.spawn((text(), BackgroundColor(Color::NONE), part, ChildOf(parent))).id()
    };
    part(&mut commands, Part::Title, panel);
    part(&mut commands, Part::Label, panel);
    for i in 0..LINE_COUNT {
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
    let topics = Topic::ALL.map(Knob::Topic);
    for knob in topics.into_iter().chain([Knob::Need, Knob::Explain, Knob::AskTip, Knob::Trick]) {
        spawn_knob(&mut commands, knob, panel);
    }
}

/// An entry of the scrolling part.
enum Item {
    /// A row of buttons with their places in the flow.
    Knobs(Line),
    /// A line of history and who said it.
    Line(String, Role),
}

/// A row of buttons; `None` stands for "You need:".
type Line = Vec<(Option<Knob>, Rect)>;

/// The buttons of a flow by row.
fn rows(knobs: &[Option<Knob>], places: &[Rect]) -> Vec<(f64, Line)> {
    let mut rows: Vec<(f64, Line)> = Vec::new();
    for (&knob, &place) in knobs.iter().zip(places) {
        match rows.last_mut() {
            Some(row) if row.0 == place.min[1] => row.1.push((knob, place)),
            _ => rows.push((place.min[1], vec![(knob, place)])),
        }
    }
    rows
}

/// Lays out and fills the panel: title, building blocks, scrolling history, suggestions, action
/// buttons and input line.
#[allow(clippy::type_complexity, clippy::too_many_arguments)]
pub fn draw(
    time: Res<Time<Real>>,
    camera: Single<&Camera, With<ShipCamera>>,
    mut window: Single<&mut Window>,
    mut outage: ResMut<Outage>,
    mut terminal: ResMut<Terminal>,
    options: Res<Options>,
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
    // Also while the terminal is closed.
    celebrate(terminal, outage.state());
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
    let l = options.layout([f64::from(size.x), f64::from(size.y)]);
    let s = l.scale;
    let mac = cfg!(target_os = "macos");
    let state = outage.state();
    let system = state.active;
    let in_project = state.viewing_project;
    terminal.talk.about(state.viewing);
    let problem = matches!(mark(state), Some(RunState::Problem(_) | RunState::Crashed(_)))
        || in_project && project_problem(state).is_some();
    let asking = terminal.asking;

    // Building blocks of the open task; below only what is not already listed there.
    let needs: &[Topic] = if in_project {
        &bord::PROJECT_TOPICS
    } else {
        let task = state.session.open_task(system).and_then(|n| system.chapter().tasks.get(n));
        task.map_or(&[], |a| a.needs)
    };
    let mut need_knobs: Vec<Option<Knob>> = needs.iter().map(|&t| Some(Knob::Topic(t))).collect();
    let mut need_lengths: Vec<usize> =
        needs.iter().map(|t| t.entry().title.get().chars().count()).collect();
    if !needs.is_empty() {
        need_knobs.insert(0, None);
        need_lengths.insert(0, YOU_NEED.get().len());
    }
    let suggested: Vec<Topic> = if in_project {
        Vec::new()
    } else {
        let all = terminal.talk.suggestions(system).iter().copied();
        all.filter(|t| !needs.contains(t)).collect()
    };
    let suggestion_knobs: Vec<Option<Knob>> =
        suggested.iter().map(|&t| Some(Knob::Topic(t))).collect();
    let suggestion_lengths: Vec<usize> =
        suggested.iter().map(|t| t.entry().title.get().chars().count()).collect();
    let mut actions = if in_project { Vec::new() } else { vec![Knob::Need] };
    actions.extend(problem.then_some(Knob::Explain));
    actions.extend((!in_project).then_some(Knob::AskTip));
    let something_solved = !in_project
        && (0..system.chapter().tasks.len()).any(|n| state.session.is_solved(system, n));
    actions.extend(something_solved.then_some(Knob::Trick));
    let action_lengths: Vec<usize> =
        actions.iter().map(|&k| label(k, state, mac, asking, false).chars().count()).collect();
    let t = l.talk_parts(area, &need_lengths, &suggestion_lengths, &action_lengths);

    let cw = 0.6 * t.font;
    let lh = t.line;
    let lift = 0.5 * (lh - 1.2 * t.font);
    let columns = (t.view.size[0] / cw) as usize;
    let lines = if in_project {
        terminal.talk.project_lines(columns)
    } else {
        terminal.talk.lines(system, columns)
    };
    let spaces = lines.is_empty();
    let lines = if spaces {
        let greeting = match (in_project, state.viewing) {
            (true, Which::Captain) => CAPTAIN_GREETING,
            (true, Which::Autopilot) => AUTOPILOT_GREETING,
            (true, Which::Docking) => PROJECT_GREETING,
            (false, _) => GREETING,
        };
        wrap(greeting.get(), columns)
            .lines()
            .map(|l| (l.to_string(), Role::BoardComputer))
            .collect::<Vec<_>>()
    } else {
        lines.into_iter().map(|z| (z.text, z.role)).collect()
    };

    // What scrolls: the building blocks if there is no room at the top, the history, the
    // suggestions likewise.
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
    // From here on the new answer counts: after the last blank separator line.
    let before = items.len();
    let answer = lines
        .iter()
        .rposition(|(text, role)| text.is_empty() && *role == Role::BoardComputer)
        .map_or(0, |i| before + i + 1);
    items.extend(lines.into_iter().map(|(text, role)| (lh, Item::Line(text, role))));
    if t.suggestions_top.is_none() {
        push_rows(&mut items, &suggestion_knobs, &t.suggestions.places);
    }

    let total: f64 = items.iter().map(|i| i.0).sum();
    // If not everything fits, the note about it needs a line of its own.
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
        terminal.chat_scroll = if spaces { 0 } else { answer };
        terminal.chat_jump = false;
    }
    terminal.chat_scroll = terminal.chat_scroll.min(limit);
    let first = terminal.chat_scroll;

    // Which button and which line goes where.
    let origin = area.min;
    let local = |r: Rect| Rect {
        min: [r.min[0] - origin[0] - 1.0, r.min[1] - origin[1] - 1.0],
        size: r.size,
    };
    let shift =
        |r: Rect, top: f64| local(Rect { min: [t.left + r.min[0], top + r.min[1]], size: r.size });
    let mut placed: Vec<(Knob, Rect)> = Vec::new();
    let mut texts: Vec<(Rect, String, Role)> = Vec::new();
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
        // Only whole lines.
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
            Item::Line(text, role) => {
                let r = Rect { min: [t.left, y], size: [t.view.size[0], lh] };
                texts.push((local(r), text, role));
            }
        }
        y += height;
    }
    for (&knob, &r) in actions.iter().zip(&t.actions) {
        placed.push((knob, local(r)));
    }

    // The input line scrolls sideways, the cursor stays visible.
    let typed: Vec<char> = terminal.talk.input().chars().collect();
    let cursor = terminal.talk.cursor();
    let preedit: Vec<char> = if asking { terminal.preedit.chars().collect() } else { Vec::new() };
    let mut shown = typed;
    shown.splice(cursor..cursor, preedit.iter().copied());
    let at_cursor = cursor + preedit.len();
    let inset = 6.0 * s;
    let width = (((t.input.size[0] - 2.0 * inset) / cw) as usize).max(2);
    if at_cursor < terminal.chat_offset {
        terminal.chat_offset = at_cursor;
    } else if at_cursor >= terminal.chat_offset + width {
        terminal.chat_offset = at_cursor + 1 - width;
    }
    terminal.chat_offset = terminal.chat_offset.min((shown.len() + 1).saturating_sub(width));
    let from = terminal.chat_offset;
    let visible: String = shown.iter().skip(from).take(width).collect();
    let input_y = 0.5 * (t.input.size[1] - 1.2 * t.font) - 1.0;
    let cursor_x = inset + (at_cursor - from) as f64 * cw;
    let blink = (time.elapsed_secs_f64() - terminal.moved) % BLINK < 0.5 * BLINK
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
                    let edge = if asking { TEAL } else { ICE.with_alpha(0.14) };
                    border.set_if_neq(BorderColor::all(edge));
                }
                if let Some(mut bg) = bg {
                    // Opaque above the code.
                    let alpha = if overlay { 1.0 } else { 0.96 };
                    bg.set_if_neq(BackgroundColor(GROUND.with_alpha(alpha)));
                }
            }
            Part::Title => {
                let r = local(t.head);
                at(&mut node, true, r.min[0], r.min[1]);
                put(t!("BORDCOMPUTER", "BOARD COMPUTER"), t.font, TEAL);
            }
            Part::Label => {
                let r = label_at.unwrap_or(Rect { min: [0.0; 2], size: [0.0; 2] });
                at(&mut node, label_at.is_some(), r.min[0], r.min[1] + 4.0 * s);
                put(YOU_NEED.get(), t.button_font, AMBER);
            }
            Part::Line(i) => {
                let line = texts.get(i);
                let r = line.map_or(Rect { min: [0.0; 2], size: [0.0; 2] }, |l| l.0);
                place(&mut node, line.is_some(), r);
                let Some((_, wanted, role)) = line else { continue };
                // The text sits in the middle of its line.
                let mut new = node.clone();
                new.padding = UiRect::top(px(lift));
                node.set_if_neq(new);
                let (color, back) = match role {
                    Role::Player => (AMBER, Color::NONE),
                    Role::BoardComputer => (ICE, Color::NONE),
                    Role::Code => tone(Tone::Code),
                };
                put(wanted, font, color);
                if let Some(mut bg) = bg {
                    bg.set_if_neq(BackgroundColor(back));
                }
            }
            Part::More => {
                let below = first < limit;
                let w = 0.6 * t.font * (more_text().chars().count() + 1) as f64;
                let r = local(t.view);
                at(&mut node, below, r.min[0] + r.size[0] - w, r.min[1] + r.size[1] - lh + lift);
                put(more_text(), t.font, DIM);
            }
            Part::Input => {
                place(&mut node, true, local(t.input));
                let mut new = node.clone();
                new.border = UiRect::all(Val::Px(1.0));
                new.border_radius = BorderRadius::all(px(4.0 * s));
                node.set_if_neq(new);
                if let Some(mut border) = border {
                    let edge = if asking { TEAL } else { ICE.with_alpha(0.3) };
                    border.set_if_neq(BorderColor::all(edge));
                }
                if let Some(mut bg) = bg {
                    bg.set_if_neq(BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.4)));
                }
            }
            Part::InputText => {
                at(&mut node, true, inset, input_y);
                if shown.is_empty() {
                    let hint = if mac { PLACEHOLDER_MAC } else { PLACEHOLDER_OTHER };
                    put(hint.get(), t.font, DIM.with_alpha(0.45));
                } else {
                    put(&visible, t.font, ICE);
                }
            }
            Part::Cursor => {
                let r = Rect { min: [cursor_x - 1.0, input_y], size: [2.0, 1.2 * t.font] };
                place(&mut node, asking && blink, r);
            }
        }
    }

    for (&knob, interaction, mut node, mut bg, mut border) in &mut knobs {
        if !knob.in_conversation() {
            continue;
        }
        let r = placed.iter().find(|p| p.0 == knob).map(|p| p.1);
        place(&mut node, r.is_some(), r.unwrap_or(Rect { min: [0.0; 2], size: [0.0; 2] }));
        let mut new = node.clone();
        new.border_radius = BorderRadius::all(px(4.0 * s));
        node.set_if_neq(new);
        let hover = *interaction != Interaction::None;
        let need = matches!(knob, Knob::Topic(t) if needs.contains(&t));
        let base = if need { TEAL.with_alpha(0.16) } else { ICE.with_alpha(0.05) };
        bg.set_if_neq(BackgroundColor(if hover { ICE.with_alpha(0.16) } else { base }));
        let edge = if need { TEAL.with_alpha(0.7) } else { ICE.with_alpha(0.3) };
        border.set_if_neq(BorderColor::all(edge));
    }

    // While composing, the macOS candidate window appears at the cursor.
    if window.ime_enabled && asking {
        let pos = Vec2::new(
            (t.input.min[0] + cursor_x) as f32,
            (t.input.min[1] + t.input.size[1]) as f32,
        );
        if window.ime_position.distance(pos) > 1.0 {
            window.ime_position = pos;
        }
    }
}

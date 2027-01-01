//! The text of the mining panel, built from the voyage every frame. The game only places it.

use super::{
    FieldRock, FieldView, PiecePin,
    beam::{RANGE, SLOW},
    kind_name,
};
use crate::{
    Voyage,
    defence::{Display, Mark},
    station::distance_text,
    trade::market::Good,
};
use lang::t;

/// How a line of the panel is to be shown.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ink {
    /// The heading.
    Title,
    /// A value.
    Text,
    /// Something of less weight.
    Quiet,
    /// Something to act on.
    Warn,
    /// Done or well.
    Good,
}

/// Number with one decimal in the chosen language.
fn decimal(x: f64) -> String {
    let text = format!("{x:.1}");
    t!(text.replace('.', ","), text)
}

/// The lines of the panel; empty outside a field or trial.
pub fn lines(voyage: &Voyage) -> Vec<(String, Ink)> {
    let Some(view) = voyage.field_view() else { return Vec::new() };
    let mut out = Vec::new();
    let title = match view.site {
        Some(site) => site.name(),
        None => t!("Probe des Traktorstrahls", "Tractor beam trial").into(),
    };
    out.push((title, Ink::Title));
    let pieces = view.pieces.len();
    if view.site.is_some() {
        let rocks = view.rocks.len();
        out.push((
            t!(
                format!("{rocks} Brocken · {pieces} Stücke"),
                format!("{rocks} rocks · {pieces} pieces")
            ),
            Ink::Text,
        ));
        if let Some((speed, distance)) = voyage.field_motion() {
            let (speed, distance) = (decimal(speed), distance_text(distance));
            out.push((
                t!(
                    format!("zur Feldmitte {distance}, {speed} m/s"),
                    format!("field middle {distance}, {speed} m/s")
                ),
                Ink::Quiet,
            ));
        }
        out.extend(target(voyage, &view));
    } else {
        out.push((t!(format!("{pieces} Stücke"), format!("{pieces} pieces")), Ink::Text));
    }
    out.push(beam(voyage, &view));
    if view.site.is_some() {
        out.extend(hold(voyage));
        let (hull, rounds) = (voyage.defence().hull(), voyage.defence().ammunition());
        out.push((
            t!(
                format!("Rumpf {hull} % · Munition {rounds}"),
                format!("Hull {hull}% · rounds {rounds}")
            ),
            if hull < 50 { Ink::Warn } else { Ink::Quiet },
        ));
        out.push((
            t!("F feuern · Tab Brocken · Shift+T Strahl", "F fire · Tab rocks · Shift+T beam")
                .into(),
            Ink::Quiet,
        ));
    }
    out
}

fn target(voyage: &Voyage, view: &FieldView) -> Option<(String, Ink)> {
    let pick = voyage.field_pick();
    if let Some(piece) = view.pieces.iter().find(|p| Some(p.id) == pick) {
        let kind = voyage.scans_rocks().then_some(piece.kind);
        let kind = kind.map_or(t!("unbekannt", "unknown"), kind_name);
        let mass = decimal(piece.mass / 1e3);
        let away = distance_text(piece.distance);
        let text = t!(
            format!("Ziel: Stück, {kind}, {mass} t, {away}"),
            format!("Target: piece, {kind}, {mass} t, {away}")
        );
        return Some((text, Ink::Text));
    }
    let chosen = view.rocks.iter().find(|r| Some(r.id) == pick);
    let rock = chosen.or_else(|| {
        view.rocks
            .iter()
            .min_by(|a, b| (a.pos.length() - a.radius).total_cmp(&(b.pos.length() - b.radius)))
    })?;
    let kind = rock.kind.map_or(t!("unbekannt", "unknown"), kind_name);
    let size = format!("{:.0} m", rock.radius);
    let away = distance_text((rock.pos.length() - rock.radius).max(0.0));
    let word = if chosen.is_some() { t!("Ziel", "Target") } else { t!("Nächster", "Nearest") };
    Some((format!("{word}: {kind}, {size}, {away}"), Ink::Text))
}

fn beam(voyage: &Voyage, view: &FieldView) -> (String, Ink) {
    if view.site.is_some() && !voyage.beam_on() {
        return (t!("Strahl aus (Shift+T)", "Beam off (Shift+T)").into(), Ink::Warn);
    }
    if !view.powered {
        let text = t!("Strahl ohne Programm (.)", "Beam without a program (.)");
        return (text.into(), Ink::Warn);
    }
    match view.pieces.iter().find(|p| p.locked) {
        Some(p) => {
            let pull = view.beam.map_or(0.0, |b| b.1);
            let pull = (pull * 100.0).round() as i32;
            let (mass, away) = (decimal(p.mass / 1e3), distance_text(p.distance));
            let kind = kind_name(p.kind);
            (
                t!(
                    format!("Strahl: {mass} t {kind}, {away}, Zug {pull} %"),
                    format!("Beam: {mass} t {kind}, {away}, pull {pull}%")
                ),
                Ink::Good,
            )
        }
        None => idle(voyage, view),
    }
}

/// Why the beam holds nothing: what the nearest piece lacks.
fn idle(voyage: &Voyage, view: &FieldView) -> (String, Ink) {
    let nearest = view.pieces.iter().min_by(|a, b| a.distance.total_cmp(&b.distance));
    let Some(nearest) = nearest else {
        let text = t!("Strahl an: erst Brocken zerschießen", "Beam on: break a rock first");
        return (text.into(), Ink::Quiet);
    };
    let away = distance_text(nearest.distance);
    if nearest.distance > RANGE {
        let text = t!(
            format!("Strahl an: Stück {away} weg, reicht {RANGE:.0} m"),
            format!("Beam on: piece {away} away, reaches {RANGE:.0} m")
        );
        return (text, Ink::Warn);
    }
    let mut near = view.pieces.iter().filter(|p| p.distance <= RANGE);
    if near.clone().all(|p| p.speed >= SLOW) {
        let speed = decimal(nearest.speed);
        let text = t!(
            format!("Strahl an: Stück zu schnell, {speed} m/s (bis {SLOW:.0})"),
            format!("Beam on: piece too fast, {speed} m/s (up to {SLOW:.0})")
        );
        return (text, Ink::Warn);
    }
    if voyage.field().is_some() && near.all(|p| p.mass > voyage.hold_room()) {
        let text = t!("Strahl an: kein Platz im Frachtraum", "Beam on: no room in the hold");
        return (text.into(), Ink::Warn);
    }
    (t!("Strahl bereit", "Beam ready").into(), Ink::Quiet)
}

/// The hold: room, goods and what does not make a tonne yet.
fn hold(voyage: &Voyage) -> Vec<(String, Ink)> {
    let full = f64::from(voyage.hold_tonnes());
    let on_board = full - voyage.hold_room() / 1e3;
    let (on_board, full) = (decimal(on_board), format!("{full:.0}"));
    let mut out = vec![(
        t!(format!("Frachtraum {on_board} / {full} t"), format!("Hold {on_board} / {full} t")),
        Ink::Text,
    )];
    let loose = voyage.loose();
    let goods = [Good::Ice, Good::Ore, Good::Platinum];
    let mut parts = Vec::new();
    for (good, loose) in goods.into_iter().zip(loose) {
        let tonnes = f64::from(voyage.cargo_of(good)) + loose / 1e3;
        if tonnes > 0.0 {
            parts.push(format!("{} {} t", good.name(), decimal(tonnes)));
        }
    }
    for part in parts {
        out.push((part, Ink::Quiet));
    }
    out
}

/// The mark beside a piece: "1,2 t · 140 m".
pub fn piece_label(piece: &PiecePin) -> String {
    format!("{} t · {}", decimal(piece.mass / 1e3), distance_text(piece.distance))
}

/// The mark beside the chosen rock: "Eisen/Nickel · 12 m · 1,2 km".
pub fn rock_label(rock: &FieldRock) -> String {
    let kind = rock.kind.map_or(t!("unbekannt", "unknown"), kind_name);
    let away = distance_text((rock.pos.length() - rock.radius).max(0.0));
    format!("{kind} · {:.0} m · {away}", rock.radius)
}

/// The rocks and pieces for the close-range display of the map; `None` outside a field.
pub fn radar_display(voyage: &Voyage) -> Option<Display> {
    let view = voyage.field_view()?;
    let selected = voyage.field_pick().or(voyage.defence().selected());
    let mark = |rock, position, radius, velocity, piece, label: String| Mark {
        rock,
        position,
        radius,
        on_course: false,
        urgency: None,
        selected: selected == Some(rock),
        distance: label.clone(),
        label,
        piece,
        velocity,
    };
    let rocks = view.rocks.iter().map(|r| mark(r.id, r.pos, r.radius, r.vel, false, rock_label(r)));
    let pieces = view
        .pieces
        .iter()
        .map(|p| mark(p.id, p.pos, p.radius, sim::Vec3::ZERO, true, piece_label(p)));
    Some(Display {
        alarm: None,
        hull: String::new(),
        hull_share: 1.0,
        rounds: String::new(),
        rounds_share: 1.0,
        mode: String::new(),
        automatic: false,
        armed: true,
        marks: rocks.chain(pieces).collect(),
    })
}

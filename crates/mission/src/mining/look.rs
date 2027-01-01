//! How the tractor beam looks over time and how thick it is: the fades, the flow of its wave
//! fronts and its radii. Only looks: nothing here reaches the flight or a save. The game draws
//! it (`beam.rs` with `beam.wgsl` and `halo.wgsl`).

use sim::Vec3;

/// Real seconds to lock on or let go.
pub const FADE: f64 = 0.4;
/// Real seconds in which the shown pull follows the real one.
const FOLLOW: f64 = 0.15;
/// Speed of the wave fronts at full pull, m/s.
pub const FLOW: f64 = 11.0;
/// The flow repeats after this length, m: a whole number of the spacings in `beam.wgsl`.
pub const REPEAT: f64 = 48.0;
/// The time of the filaments repeats after this many s.
pub const TIME_WRAP: f64 = 600.0;
/// Radius of the beam at the hatch, m.
pub const MOUTH: f64 = 0.35;

/// Radius of the beam where it reaches a piece of this radius, m: it encloses the piece.
pub fn wide(piece: f64) -> f64 {
    1.6 * piece.max(0.0) + 0.6
}

/// Radius of the glow that grips a piece of this radius, m.
pub fn grip(piece: f64) -> f64 {
    2.4 * piece.max(0.0) + 0.3
}

/// How bright the beam is at this pull (-1 to 1), 0.55 to 1.
pub fn brightness(pull: f64) -> f64 {
    0.55 + 0.45 * pull.abs().min(1.0)
}

/// The piece the beam holds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Target {
    /// Its id in the field.
    pub id: u32,
    /// Where it is, relative to the ship, m.
    pub end: Vec3,
    /// Its radius as drawn, m.
    pub radius: f64,
    /// -1 to 1: positive draws it in, negative brakes it.
    pub pull: f64,
}

/// One beam as it is shown: the one that holds, or one that is just letting go.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Strand {
    /// The piece and where its end is.
    pub target: Target,
    /// 0 (gone) to 1 (locked).
    pub presence: f64,
    /// Way the wave fronts have run, 0 to [`REPEAT`] m.
    pub flow: f64,
}

/// The beams on screen: two, so that a jump to another piece fades over.
#[derive(Clone, Copy, Debug, Default)]
pub struct Beams {
    /// Those shown.
    pub strands: [Option<Strand>; 2],
    /// Time of the filaments, 0 to [`TIME_WRAP`] s.
    pub time: f64,
}

impl Beams {
    /// Advances by `fade` real seconds for locking on and letting go, and by `flow` seconds of
    /// movement (0 while the clock stands). `target` is what the beam holds now; `find` gives
    /// place and radius of a piece that is let go, `None` once it is loaded or lost (the end then
    /// stays where it was).
    pub fn step(
        &mut self,
        target: Option<Target>,
        find: impl Fn(u32) -> Option<(Vec3, f64)>,
        fade: f64,
        flow: f64,
    ) {
        let (fade, flow) = (fade.max(0.0), flow.max(0.0));
        self.time = (self.time + flow).rem_euclid(TIME_WRAP);
        if let Some(target) = target
            && !self.strands.iter().flatten().any(|s| s.target.id == target.id)
        {
            // The emptier place, else the one that has faded more.
            let shown = |i: usize| self.strands[i].map_or(-1.0, |s| s.presence);
            let place = usize::from(shown(1) < shown(0));
            let fresh = Target { pull: 0.0, ..target };
            self.strands[place] = Some(Strand { target: fresh, presence: 0.0, flow: 0.0 });
        }
        let follow = (fade / FOLLOW).min(1.0);
        for place in &mut self.strands {
            let Some(strand) = place else { continue };
            match target.filter(|t| t.id == strand.target.id) {
                Some(held) => {
                    let pull = strand.target.pull;
                    let pull = pull + (held.pull.clamp(-1.0, 1.0) - pull) * follow;
                    strand.target = Target { pull, ..held };
                    strand.presence = (strand.presence + fade / FADE).min(1.0);
                }
                None => {
                    if let Some((end, radius)) = find(strand.target.id) {
                        (strand.target.end, strand.target.radius) = (end, radius);
                    }
                    strand.presence -= fade / FADE;
                }
            }
            strand.flow = (strand.flow + FLOW * strand.target.pull * flow).rem_euclid(REPEAT);
            // A fresh one starts at 0 and stays, also when no time has passed.
            let held = target.is_some_and(|t| t.id == strand.target.id);
            if strand.presence <= 0.0 && !held {
                *place = None;
            }
        }
    }

    /// Sets the moment for a picture: the same state always looks the same.
    pub fn at(&mut self, moment: f64) {
        self.time = moment.rem_euclid(TIME_WRAP);
        for strand in self.strands.iter_mut().flatten() {
            strand.flow = (FLOW * strand.target.pull * moment).rem_euclid(REPEAT);
        }
    }

    /// Whether anything is shown.
    pub fn any(&self) -> bool {
        self.strands.iter().any(Option::is_some)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn target(id: u32, pull: f64) -> Option<Target> {
        Some(Target { id, end: Vec3::new(50.0, 0.0, 0.0), radius: 0.5, pull })
    }

    fn gone(_: u32) -> Option<(Vec3, f64)> {
        None
    }

    #[test]
    fn locking_on_and_letting_go_take_the_fade_time() {
        let mut beams = Beams::default();
        beams.step(target(1, 1.0), gone, FADE / 2.0, 0.0);
        let strand = beams.strands.iter().flatten().next().unwrap();
        assert!((strand.presence - 0.5).abs() < 1e-9);
        beams.step(target(1, 1.0), gone, FADE, 0.0);
        assert_eq!(beams.strands.iter().flatten().next().unwrap().presence, 1.0);
        beams.step(None, gone, FADE / 2.0, 0.0);
        assert!(beams.any());
        beams.step(None, gone, FADE, 0.0);
        assert!(!beams.any());
    }

    #[test]
    fn a_jump_to_another_piece_fades_over_and_a_third_takes_the_fainter() {
        let mut beams = Beams::default();
        beams.step(target(1, 1.0), gone, 1.0, 0.0);
        beams.step(target(2, 1.0), gone, FADE / 4.0, 0.0);
        let ids: Vec<u32> = beams.strands.iter().flatten().map(|s| s.target.id).collect();
        assert_eq!(ids.len(), 2);
        beams.step(target(3, 1.0), gone, 0.0, 0.0);
        let mut ids: Vec<u32> = beams.strands.iter().flatten().map(|s| s.target.id).collect();
        ids.sort_unstable();
        assert_eq!(ids, [1, 3]);
    }

    #[test]
    fn the_fronts_run_with_the_pull_and_stand_with_the_clock() {
        let mut beams = Beams::default();
        beams.step(target(1, 1.0), gone, 1.0, 0.0);
        beams.step(target(1, 1.0), gone, 0.0, 0.5);
        let flow = beams.strands.iter().flatten().next().unwrap().flow;
        assert!((flow - 0.5 * FLOW).abs() < 1e-9);
        beams.step(target(1, 1.0), gone, 1.0, 0.0);
        assert_eq!(beams.strands.iter().flatten().next().unwrap().flow, flow);
        beams.step(target(1, -1.0), gone, 1.0, 0.25);
        let back = beams.strands.iter().flatten().next().unwrap().flow;
        assert!((back - (flow - 0.25 * FLOW)).abs() < 1e-9);
    }

    #[test]
    fn a_picture_of_the_same_state_is_the_same() {
        let (mut a, mut b) = (Beams::default(), Beams::default());
        a.step(target(1, -0.5), gone, 10.0, 0.0);
        b.step(target(1, -0.5), gone, 10.0, 3.0);
        a.at(0.4);
        b.at(0.4);
        assert_eq!(a.strands, b.strands);
        assert_eq!(a.time, b.time);
    }

    #[test]
    fn the_beam_encloses_the_piece_and_brightens_with_the_pull() {
        for radius in [0.0, 0.3, 1.0, 5.0] {
            assert!(wide(radius) > radius && wide(radius) > MOUTH && grip(radius) > radius);
        }
        assert!(brightness(-1.0) == brightness(1.0) && brightness(0.0) < brightness(0.5));
        assert_eq!(brightness(7.0), 1.0);
    }
}

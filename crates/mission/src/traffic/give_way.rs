//! No ship runs into the player's: where one would pass closer than [`LEAST`], it is shown moved
//! sideways. The timetable itself does not change.

use sim::Vec3;

/// No ship in flight passes the player closer than this, m.
pub const LEAST: f64 = 2_200.0;
/// Within this distance along its way the full sideways step is taken; it fades out to twice it.
const ALONG: f64 = 4_000.0;

/// The place to show a ship at that is at `ship` while the player is at `player`; `velocity` is
/// the ship's relative to the player. `share` from 0 to 1: how much it gives way (a ship near its
/// port does not leave its axis).
pub fn place(ship: Vec3, player: Vec3, velocity: Vec3, share: f64) -> Vec3 {
    let off = ship - player;
    let way = velocity.normalize();
    // Along the way and across it.
    let along = if velocity.length() > 1.0 { off.dot(way) } else { 0.0 };
    let across = off - way * along;
    let weight = share * super::smooth(2.0 - along.abs() / ALONG);
    let miss = across.length();
    if weight <= 0.0 || miss >= LEAST {
        return ship;
    }
    let mut side = across.normalize();
    if side == Vec3::ZERO {
        side = way.cross(Vec3::Z).normalize();
    }
    if side == Vec3::ZERO {
        side = Vec3::new(1.0, 0.0, 0.0);
    }
    ship + side * ((LEAST - miss) * weight)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn passes_wide_and_without_jumps() {
        let speed = Vec3::new(300.0, 0.0, 0.0);
        for miss in [0.0, 1.0, 500.0, 2_000.0, 3_000.0] {
            let mut last: Option<Vec3> = None;
            for i in -2_000..=2_000 {
                let ship = Vec3::new(f64::from(i) * 10.0, miss, 0.0);
                let at = place(ship, Vec3::ZERO, speed, 1.0);
                assert!(at.length() >= 2_000.0, "{miss} {i}: {at:?}");
                if let Some(last) = last {
                    assert!((at - last).length() < 40.0, "{miss} {i}");
                }
                last = Some(at);
            }
        }
        let far = Vec3::new(0.0, 5_000.0, 0.0);
        assert_eq!(place(far, Vec3::ZERO, speed, 1.0), far);
        assert_eq!(place(far * 0.1, Vec3::ZERO, speed, 0.0), far * 0.1);
    }
}

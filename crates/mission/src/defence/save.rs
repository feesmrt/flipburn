//! The defence in a save. Written only when something differs from the state of a fresh ship, so
//! that other saves stay as they were; a save without it has a whole hull, a full magazine and
//! automatic defence. A running swarm is saved with its rounds and with what the player's program
//! ordered last. A practice is not saved, only what it took the place of.

use super::{Course, Defence, Frequency, HULL, Schedule, Turret, fire::Order, swarm::Stream};
use crate::fleet::design;
use crate::save::{bad, boolean, field, int, list, optional, read_vec3, vec3};
use serde_json::{Value, json};
use sim::{
    ShipId, Vec3,
    debris::{Field, MAX_ROCKS, MAX_ROUNDS, ROUND_LIFE, Rng, Rock, Round, Size},
};

/// Limits for positions, velocities and ticks of a swarm.
const FAR: f64 = 1e8;
const FAST: f64 = 1e6;
const TICKS: u64 = 1 << 53;

pub(crate) fn write(d: &Defence) -> Option<Value> {
    if d.drill {
        let mut without = d.clone();
        without.end_drill();
        return write(&without);
    }
    let fresh = d.hull == HULL
        && d.ammunition == design(d.ship).ammunition
        && d.automatic
        && d.frequency == Frequency::Off
        && d.schedule == Schedule::default()
        && d.practice == 0
        && !d.active();
    if fresh && !d.repairing && !d.reloading {
        return None;
    }
    let Schedule { leg, planned, due } = &d.schedule;
    let mut out = json!({
        "hull": d.hull,
        "ammunition": d.ammunition,
        "automatic": d.automatic,
        "swarms": d.frequency.code(),
        "leg": leg,
        "planned": planned.map(Frequency::code),
        "due": due,
        "practice": d.practice,
    });
    if d.repairing || d.reloading {
        out["service"] = json!([d.repairing, d.reloading, d.repaired]);
    }
    if d.active() {
        let rocks: Vec<Value> = d
            .field
            .rocks
            .iter()
            .map(|r| json!([r.id, r.size as u8, vec3(r.pos), vec3(r.vel), r.hits, vec3(r.spin)]))
            .collect();
        let rounds: Vec<Value> = d
            .field
            .rounds
            .iter()
            .map(|r| json!([vec3(r.pos), vec3(r.vel), r.age, r.target, r.gun]))
            .collect();
        let courses: Vec<Value> = d.courses.iter().map(|c| json!([c.rock, c.hit])).collect();
        let turrets = turrets(d);
        out["field"] = json!({
            "tick": d.tick,
            "since": d.since,
            "rng": d.field.rng.0,
            "last_id": d.field.last_id,
            "selected": d.selected,
            "rocks": rocks,
            "rounds": rounds,
            "courses": courses,
            "turrets": turrets,
        });
        if let Some(o) = &d.order {
            out["field"]["order"] = json!([o.rock, vec3(o.point), o.tick, o.permit]);
        }
        if let Some(stream) = d.stream.as_ref().filter(|s| !s.waves.is_empty()) {
            out["field"]["stream"] = json!([vec3(stream.source), stream.waves, stream.rng.0]);
        }
    }
    Some(out)
}

/// The poses of the guns.
pub(crate) fn turrets(d: &Defence) -> Vec<Value> {
    d.turrets
        .iter()
        .map(|t| {
            let wanted = t.wanted.map(|(a, b)| [a, b]);
            json!([t.yaw, t.elevation, t.spin, t.barrels, wanted, t.target, t.load, t.flash])
        })
        .collect()
}

/// What [`turrets`] wrote, into `d`.
pub(crate) fn read_turrets(v: &Value, d: &mut Defence) -> Result<(), String> {
    let id = |x: &Value, key: &str| whole(x, key, u32::MAX.into()).map(|n| n as u32);
    let turrets = list(v, "turrets", d.turrets.len())?;
    if turrets.len() != d.turrets.len() {
        return Err(bad("turrets"));
    }
    for (turret, saved) in d.turrets.iter_mut().zip(turrets) {
        let [yaw, elevation, spin, barrels, wanted, target, load, flash] =
            row::<8>(saved, "turrets")?;
        let angle = |x: &Value| real(x, "turrets", 10.0);
        let wanted = (!wanted.is_null())
            .then(|| {
                let [a, b] = row::<2>(wanted, "turrets")?;
                Ok::<_, String>((angle(a)?, angle(b)?))
            })
            .transpose()?;
        *turret = Turret {
            yaw: angle(yaw)?,
            elevation: angle(elevation)?,
            spin: angle(spin)?,
            barrels: angle(barrels)?,
            wanted,
            target: (!target.is_null()).then(|| id(target, "turrets")).transpose()?,
            flash: flash.as_bool().ok_or_else(|| bad("turrets"))?,
            stow: turret.stow,
            load: angle(load)?,
        };
    }
    Ok(())
}

/// The values of an array of exactly this length.
pub(crate) fn row<'a, const N: usize>(v: &'a Value, key: &str) -> Result<&'a [Value; N], String> {
    v.as_array().and_then(|a| a.as_slice().try_into().ok()).ok_or_else(|| bad(key))
}

pub(crate) fn whole(v: &Value, key: &str, max: u64) -> Result<u64, String> {
    v.as_u64().filter(|&n| n <= max).ok_or_else(|| bad(key))
}

pub(crate) fn real(v: &Value, key: &str, max: f64) -> Result<f64, String> {
    v.as_f64().filter(|x| x.abs() <= max).ok_or_else(|| bad(key))
}

fn frequency(v: &Value, key: &str) -> Result<Frequency, String> {
    v.as_str().and_then(Frequency::from_code).ok_or_else(|| bad(key))
}

fn point(v: &Value, key: &str, max: f64) -> Result<Vec3, String> {
    read_vec3(v, key, max)
}

/// The defence of a save at clock tick `now`.
pub(crate) fn read(v: &Value, now: u64, ship: ShipId) -> Result<Defence, String> {
    let small = |key: &str, max: u32| int(v, key, max.into()).map(|n| n as u32);
    let due = list(v, "due", 16)?.iter().map(|t| whole(t, "due", TICKS));
    let mut d = Defence {
        hull: small("hull", HULL)?,
        ammunition: small("ammunition", design(ship).ammunition)?,
        automatic: boolean(v, "automatic")?,
        frequency: frequency(field(v, "swarms")?, "swarms")?,
        schedule: Schedule {
            leg: int(v, "leg", TICKS)?,
            planned: optional(v, "planned")?.map(|f| frequency(f, "planned")).transpose()?,
            due: due.collect::<Result<_, _>>()?,
        },
        practice: int(v, "practice", TICKS)?,
        tick: now,
        ..Defence::new(ship)
    };
    if let Some(service) = v.get("service") {
        let [repairing, reloading, repaired] = row::<3>(service, "service")?;
        d.repairing = repairing.as_bool().ok_or_else(|| bad("service"))?;
        d.reloading = reloading.as_bool().ok_or_else(|| bad("service"))?;
        d.repaired = whole(repaired, "service", 1000)? as u32;
    }
    let Some(f) = v.get("field") else { return Ok(d) };
    d.tick = int(f, "tick", TICKS)?;
    d.since = int(f, "since", d.tick)?;
    // The swarm and the clock belong together.
    if d.tick != now {
        return Err(bad("field"));
    }
    d.selected = optional(f, "selected")?
        .map(|x| whole(x, "selected", u32::MAX.into()).map(|n| n as u32))
        .transpose()?;
    let id = |x: &Value, key: &str| whole(x, key, u32::MAX.into()).map(|n| n as u32);
    let mut out = Field::new(0);
    out.ship = ship;
    out.rng = Rng(field(f, "rng")?.as_u64().ok_or_else(|| bad("rng"))?);
    out.last_id = id(field(f, "last_id")?, "last_id")?;
    for rock in list(f, "rocks", MAX_ROCKS)? {
        let [r, size, pos, vel, hits, spin] = row::<6>(rock, "rocks")?;
        let size = Size::ALL[whole(size, "rocks", 2)? as usize];
        out.rocks.push(Rock {
            id: id(r, "rocks")?,
            size,
            pos: point(pos, "rocks", FAR)?,
            vel: point(vel, "rocks", FAST)?,
            hits: whole(hits, "rocks", size.hit_points().into())? as u32,
            spin: point(spin, "rocks", 1e3)?,
        });
    }
    for round in list(f, "rounds", MAX_ROUNDS)? {
        let [pos, vel, age, target, gun] = row::<5>(round, "rounds")?;
        out.rounds.push(Round {
            pos: point(pos, "rounds", FAR)?,
            vel: point(vel, "rounds", FAST)?,
            age: whole(age, "rounds", ROUND_LIFE.into())? as u32,
            target: id(target, "rounds")?,
            gun: whole(gun, "rounds", d.turrets.len() as u64 - 1)? as u8,
        });
    }
    d.field = out;
    if let Some(order) = f.get("order") {
        let [rock, aim, tick, permit] = row::<4>(order, "order")?;
        let permit = permit.as_array().filter(|p| p.len() == d.turrets.len());
        let permit = permit.ok_or_else(|| bad("order"))?.iter();
        d.order = Some(Order {
            rock: id(rock, "order")?,
            point: point(aim, "order", FAR)?,
            tick: whole(tick, "order", d.tick)?,
            permit: permit
                .map(|p| p.as_bool().ok_or_else(|| bad("order")))
                .collect::<Result<_, _>>()?,
        });
    }
    // Saves from before had all rocks in sight at once.
    if let Some(stream) = f.get("stream") {
        let [source, waves, rng] = row::<3>(stream, "stream")?;
        let waves = waves.as_array().filter(|w| w.len() <= 8).ok_or_else(|| bad("stream"))?;
        d.stream = Some(Stream {
            source: point(source, "stream", 1.1)?,
            waves: waves.iter().map(|t| whole(t, "stream", TICKS)).collect::<Result<_, _>>()?,
            rng: Rng(rng.as_u64().ok_or_else(|| bad("stream"))?),
        });
    }
    for course in list(f, "courses", 2 * MAX_ROCKS)? {
        let [rock, hit] = row::<2>(course, "courses")?;
        let hit = (!hit.is_null()).then(|| whole(hit, "courses", TICKS)).transpose()?;
        d.courses.push(Course { rock: id(rock, "courses")?, hit });
    }
    read_turrets(f, &mut d)?;
    Ok(d)
}

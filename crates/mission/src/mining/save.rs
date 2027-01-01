//! Mining in saves: written only when something differs from a ship that has never mined, so that
//! other saves stay as they were. A field is saved with its rocks, pieces and rounds, the beam and
//! the guns, so that it goes on bit for bit the same. A trial is not saved.

use super::{
    FieldSite, Memory, ROCKS, layout,
    voyage::{Active, Grab, Mined, Mining},
};
use crate::{
    defence::{Defence, read_turrets, real, row, turrets, whole},
    save::{bad, boolean, field, int, list, optional, read_vec3, vec3},
};
use serde_json::{Value, json};
use sim::{
    debris::{ROUND_LIFE, Rng, Round},
    mining::{Boulder, Cloud, Kind, MAX_BOULDERS, MAX_PIECES, MAX_ROUNDS, Piece},
};

const FAR: f64 = 1e8;
const FAST: f64 = 1e6;

/// `None` if nothing differs; `defence` holds the guns.
pub(crate) fn write(mining: &Mining, defence: &Defence) -> Option<Value> {
    let Mining { mined, loose, active, off, .. } = mining;
    let fresh = mined.iter().all(|m| *m == Mined::default())
        && loose.iter().all(|&m| m == 0.0)
        && active.is_none()
        && !off;
    if fresh {
        return None;
    }
    let mined: Vec<Value> = mined.iter().map(|m| json!([m.period, m.broken])).collect();
    let mut out = json!({ "mined": mined, "loose": loose, "off": off });
    if let Some(a) = active {
        let c = &a.cloud;
        let boulders: Vec<Value> = c
            .boulders
            .iter()
            .map(|b| {
                if b.sway.is_some() {
                    json!([b.id, b.hits])
                } else {
                    json!([
                        b.id,
                        b.radius,
                        b.kind.index(),
                        vec3(b.pos),
                        vec3(b.vel),
                        b.hits,
                        vec3(b.spin)
                    ])
                }
            })
            .collect();
        let pieces: Vec<Value> = c
            .pieces
            .iter()
            .map(|p| json!([p.id, p.mass, p.kind.index(), vec3(p.pos), vec3(p.vel)]))
            .collect();
        let rounds: Vec<Value> = c
            .rounds
            .iter()
            .map(|r| json!([vec3(r.pos), vec3(r.vel), r.age, r.target, r.gun]))
            .collect();
        let g = a.grab;
        out["field"] = json!({
            "site": a.site.index(),
            "period": a.period,
            "rng": c.rng.0,
            "last_id": c.last_id,
            "boulders": boulders,
            "pieces": pieces,
            "rounds": rounds,
            "lock": g.lock,
            "memory": [g.memory.distance, g.memory.note],
            "pull": g.pull,
            "selected": defence.selected(),
            "turrets": turrets(defence),
        });
        // Written only when set, so that other saves stay as they were.
        if let Some(pick) = a.pick {
            out["field"]["pick"] = json!(pick);
        }
    }
    Some(out)
}

/// kg of the hold that do not make a tonne, for the ship's mass before the rest is read.
pub(crate) fn loose(v: &Value) -> Result<f64, String> {
    let loose = list(v, "loose", 3)?;
    loose.iter().map(|x| real(x, "loose", 1000.0).map(|m| m.max(0.0))).sum()
}

fn kind(v: &Value) -> Result<Kind, String> {
    Ok(Kind::ALL[whole(v, "kind", 2)? as usize])
}

/// What [`write`] wrote. `seed` is the journey's, `t` the clock's time; `defence` gets the guns.
pub(crate) fn read(
    v: &Value,
    seed: u64,
    t: f64,
    defence: &mut Defence,
    hold: f64,
) -> Result<Mining, String> {
    let mut mining = Mining::default();
    let mined = list(v, "mined", 4)?;
    if mined.len() != 4 {
        return Err(bad("mined"));
    }
    for (slot, x) in mining.mined.iter_mut().zip(mined) {
        let [period, broken] = row::<2>(x, "mined")?;
        *slot = Mined {
            period: whole(period, "mined", 1 << 32)?,
            broken: whole(broken, "mined", (1 << ROCKS) - 1)?,
        };
    }
    let loose = list(v, "loose", 3)?;
    if loose.len() != 3 {
        return Err(bad("loose"));
    }
    for (slot, x) in mining.loose.iter_mut().zip(loose) {
        *slot = real(x, "loose", 1000.0)
            .and_then(|m| if m >= 0.0 { Ok(m) } else { Err(bad("loose")) })?;
    }
    mining.off = boolean(v, "off")?;
    if mining.loose_mass() > hold {
        return Err(bad("loose"));
    }
    let Some(f) = v.get("field") else { return Ok(mining) };
    let site = FieldSite::ALL[int(f, "site", 3)? as usize];
    let period = int(f, "period", 1 << 32)?;
    let rng = Rng(field(f, "rng")?.as_u64().ok_or_else(|| bad("rng"))?);
    let mut cloud = Cloud::new(rng, int(f, "last_id", u32::MAX.into())? as u32);
    let intact = layout(seed, site, period, t);
    for x in list(f, "boulders", MAX_BOULDERS)? {
        let items = x.as_array().ok_or_else(|| bad("boulders"))?;
        let id = whole(items.first().ok_or_else(|| bad("boulders"))?, "boulders", u32::MAX.into())?
            as u32;
        let boulder = if items.len() == 2 {
            let mut rock = *intact.iter().find(|r| r.id == id).ok_or_else(|| bad("boulders"))?;
            rock.hits = whole(&items[1], "boulders", rock.hits.into())? as u32;
            rock
        } else {
            let [_, radius, what, pos, vel, hits, spin] = row::<7>(x, "boulders")?;
            let radius = real(radius, "boulders", 100.0)?;
            Boulder {
                id,
                radius,
                kind: kind(what)?,
                pos: read_vec3(pos, "boulders", FAR)?,
                vel: read_vec3(vel, "boulders", FAST)?,
                hits: whole(hits, "boulders", 1000)? as u32,
                spin: read_vec3(spin, "boulders", 10.0)?,
                sway: None,
            }
        };
        cloud.boulders.push(boulder);
    }
    for x in list(f, "pieces", MAX_PIECES)? {
        let [id, mass, what, pos, vel] = row::<5>(x, "pieces")?;
        let mass = real(mass, "pieces", 5000.0)?;
        if mass <= 0.0 {
            return Err(bad("pieces"));
        }
        cloud.pieces.push(Piece {
            id: whole(id, "pieces", u32::MAX.into())? as u32,
            mass,
            kind: kind(what)?,
            pos: read_vec3(pos, "pieces", FAR)?,
            vel: read_vec3(vel, "pieces", FAST)?,
        });
    }
    for x in list(f, "rounds", MAX_ROUNDS)? {
        let [pos, vel, age, target, gun] = row::<5>(x, "rounds")?;
        cloud.rounds.push(Round {
            pos: read_vec3(pos, "rounds", FAR)?,
            vel: read_vec3(vel, "rounds", FAST)?,
            age: whole(age, "rounds", ROUND_LIFE.into())? as u32,
            target: whole(target, "rounds", u32::MAX.into())? as u32,
            gun: whole(gun, "rounds", 64)? as u8,
        });
    }
    let lock = optional(f, "lock")?
        .map(|x| whole(x, "lock", u32::MAX.into()).map(|n| n as u32))
        .transpose()?;
    let [distance, note] = row::<2>(field(f, "memory")?, "memory")?;
    let memory =
        Memory { distance: real(distance, "memory", FAR)?, note: real(note, "memory", FAR)? };
    let pull = real(field(f, "pull")?, "pull", 1e6)?;
    let selected = optional(f, "selected")?
        .map(|x| whole(x, "selected", u32::MAX.into()).map(|n| n as u32))
        .transpose()?;
    let pick =
        f.get("pick").map(|x| whole(x, "pick", u32::MAX.into()).map(|n| n as u32)).transpose()?;
    defence.set_selected(selected);
    read_turrets(f, defence)?;
    mining.active = Some(Active { site, period, cloud, grab: Grab { lock, memory, pull }, pick });
    Ok(mining)
}

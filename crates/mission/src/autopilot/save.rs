//! The own autopilot in saves: the choice between own and built-in, and a flight under way with
//! the program's memory. Written only when one of them is there, so that other saves stay as
//! they were.

use super::{
    Order,
    voyage::{Flying, OwnPilot, Run, Saved},
};
use crate::{
    save::{bad, boolean, int, num, read_vec3, vec3},
    station::Site,
};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use serde_json::{Value, json};
use sim::clock::WARP_LEVELS;

/// Longest saved state of a program, in bytes of its base64 text.
const MAX_STATE: usize = 4 << 20;
const MAX_TICKS: u64 = 1 << 53;

fn order_json(order: Order) -> Value {
    match order {
        Order::Burn { along, g, seconds } => {
            json!({ "burn": vec3(along), "g": g, "seconds": seconds })
        }
        Order::Coast { seconds } => json!({ "seconds": seconds }),
        // Never in force: it ends the flight.
        Order::Arrived => json!({ "seconds": 1.0 }),
    }
}

fn read_order(v: &Value) -> Result<Order, String> {
    let seconds = num(v, "seconds", super::SHORTEST, super::LONGEST)?;
    Ok(match v.get("burn") {
        Some(along) => Order::Burn {
            along: read_vec3(along, "burn", 1.001)?,
            g: num(v, "g", 0.0, 100.0)?,
            seconds,
        },
        None => Order::Coast { seconds },
    })
}

/// `None` while it is off and does not fly.
pub(crate) fn write(own: &OwnPilot) -> Option<Value> {
    if !own.on && own.run.is_none() {
        return None;
    }
    let mut out = json!({ "on": own.on });
    if let Some(run) = &own.run {
        let (fingerprint, state) = match &run.flying {
            Flying::Waiting(saved) => (saved.fingerprint, saved.state.clone()),
            Flying::Running { fingerprint, instance } => (*fingerprint, instance.snapshot()),
        };
        let site = Site::ALL.iter().position(|&s| s == run.site).unwrap_or(0);
        out["run"] = json!({
            "fingerprint": format!("{fingerprint:016x}"),
            "state": STANDARD.encode(state),
            "site": site,
            "since": run.since,
            "next": run.next,
            "order": run.order.map(order_json),
            "estimate": run.estimate,
            "warp": run.warp,
        });
    }
    Some(out)
}

fn read_run(v: &Value, ticks: u64) -> Result<Run, String> {
    let fingerprint = v.get("fingerprint").and_then(Value::as_str);
    let fingerprint = fingerprint.and_then(|s| u64::from_str_radix(s, 16).ok());
    let fingerprint = fingerprint.ok_or_else(|| bad("fingerprint"))?;
    let text = v.get("state").and_then(Value::as_str).filter(|s| s.len() <= MAX_STATE);
    let state = text.and_then(|s| STANDARD.decode(s).ok()).ok_or_else(|| bad("state"))?;
    let warp = int(v, "warp", u64::from(u32::MAX))? as u32;
    if !WARP_LEVELS.contains(&warp) {
        return Err(bad("warp"));
    }
    let order = match v.get("order") {
        Some(Value::Null) | None => None,
        Some(order) => Some(read_order(order)?),
    };
    let run = Run {
        flying: Flying::Waiting(Saved { fingerprint, state }),
        site: Site::ALL[int(v, "site", Site::ALL.len() as u64 - 1)? as usize],
        since: int(v, "since", MAX_TICKS)?,
        next: int(v, "next", MAX_TICKS)?,
        order,
        estimate: num(v, "estimate", 0.0, 3e7)?,
        warp,
    };
    // A call far beyond the clock or a start after it would stall the flight.
    let far = ticks + (super::LONGEST as u64 + 1) * super::STEP;
    if run.since > ticks || run.next > far {
        return Err(bad("next"));
    }
    Ok(run)
}

/// Reads what [`write()`] wrote, for a clock at `ticks`.
pub(crate) fn read(v: &Value, ticks: u64) -> Result<OwnPilot, String> {
    let mut own = OwnPilot::default();
    own.on = boolean(v, "on")?;
    own.run = v.get("run").map(|run| read_run(run, ticks)).transpose()?;
    Ok(own)
}

/// The order in force of a flight under way.
impl OwnPilot {
    pub(crate) fn order(&self) -> Option<Option<Order>> {
        self.run.as_ref().map(|r| r.order)
    }
}

//! The captain in saves: its memory, what it is doing and the log of its deals. Written only once
//! there is a captain or a deal, so that other saves stay as they were.

use super::{
    Deal, LOG, Last, MOST_REFUSALS, Order, Why,
    voyage::{Captaincy, Flying, Run, Saved},
};
use crate::{
    save::{bad, boolean, int, list},
    station::Site,
    trade::market::Good,
};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use serde_json::{Value, json};
use sim::clock::WARP_LEVELS;

/// Longest saved state of a program, in bytes of its base64 text.
const MAX_STATE: usize = 4 << 20;
const MAX_TICKS: u64 = 1 << 53;

fn site_number(site: Site) -> u64 {
    Site::ALL.iter().position(|&s| s == site).unwrap_or(0) as u64
}

fn order_json(order: Order) -> Value {
    match order {
        Order::Wait => json!(["wait"]),
        Order::FlyTo(site) => json!(["fly", site_number(site)]),
        Order::Dock => json!(["dock"]),
        Order::Undock => json!(["undock"]),
        Order::Buy(good, n) => json!(["buy", good.index(), n]),
        Order::Sell(good, n) => json!(["sell", good.index(), n]),
        Order::Refuel => json!(["refuel"]),
    }
}

fn site_of(v: Option<&Value>) -> Option<Site> {
    Site::ALL.get(v?.as_u64()? as usize).copied()
}

fn good_of(v: Option<&Value>) -> Option<Good> {
    Good::ALL.get(v?.as_u64()? as usize).copied()
}

fn read_order(v: Option<&Value>) -> Option<Order> {
    let items = v?.as_array()?;
    let tonnes = || items.get(2)?.as_u64().and_then(|n| u32::try_from(n).ok());
    Some(match items.first()?.as_str()? {
        "wait" => Order::Wait,
        "fly" => Order::FlyTo(site_of(items.get(1))?),
        "dock" => Order::Dock,
        "undock" => Order::Undock,
        "buy" => Order::Buy(good_of(items.get(1))?, tonnes()?),
        "sell" => Order::Sell(good_of(items.get(1))?, tonnes()?),
        "refuel" => Order::Refuel,
        _ => return None,
    })
}

/// 0 nothing, 1 running, 2 done, else the reason of a refusal plus 2.
pub(crate) fn last_code(last: Last) -> u64 {
    match last {
        Last::Nothing => 0,
        Last::Running => 1,
        Last::Done => 2,
        Last::Refused(why) => 2 + why.code(),
    }
}

fn last_of(code: u64) -> Option<Last> {
    Some(match code {
        0 => Last::Nothing,
        1 => Last::Running,
        2 => Last::Done,
        n => Last::Refused(*Why::ALL.get(n as usize - 3)?),
    })
}

/// `None` without a captain and without deals.
pub(crate) fn write(captain: &Captaincy) -> Option<Value> {
    if captain.run.is_none() && captain.log.is_empty() {
        return None;
    }
    let mut out = json!({});
    if !captain.log.is_empty() {
        out["log"] = captain
            .log
            .iter()
            .map(|d| {
                json!([d.t, site_number(d.site), d.good.index(), d.tonnes, d.credits, d.bought])
            })
            .collect();
    }
    if let Some(run) = &captain.run {
        let (fingerprint, state) = match &run.flying {
            Flying::Waiting(saved) => (saved.fingerprint, saved.state.clone()),
            Flying::Running { fingerprint, instance } => (*fingerprint, instance.snapshot()),
        };
        out["run"] = json!({
            "fingerprint": format!("{fingerprint:016x}"),
            "state": STANDARD.encode(state),
            "paused": run.paused,
            "since": run.since,
            "next": run.next,
            "asked": run.asked,
            "order": order_json(run.order),
            "last": last_code(run.last),
            "waiting": run.waiting,
            "refusals": run.refusals,
            "by_hand": run.by_hand,
            "warp": run.warp,
        });
    }
    Some(out)
}

fn read_deal(v: &Value) -> Option<Deal> {
    let items = v.as_array().filter(|a| a.len() == 6)?;
    Some(Deal {
        t: items[0].as_f64().filter(|t| t.abs() <= 2e9)?,
        site: site_of(items.get(1))?,
        good: good_of(items.get(2))?,
        tonnes: u32::try_from(items[3].as_u64()?).ok()?,
        credits: items[4].as_u64()?,
        bought: items[5].as_bool()?,
    })
}

fn read_run(v: &Value) -> Result<Run, String> {
    let fingerprint = v.get("fingerprint").and_then(Value::as_str);
    let fingerprint = fingerprint.and_then(|s| u64::from_str_radix(s, 16).ok());
    let fingerprint = fingerprint.ok_or_else(|| bad("fingerprint"))?;
    let text = v.get("state").and_then(Value::as_str).filter(|s| s.len() <= MAX_STATE);
    let state = text.and_then(|s| STANDARD.decode(s).ok()).ok_or_else(|| bad("state"))?;
    let warp = int(v, "warp", u64::from(u32::MAX))? as u32;
    if !WARP_LEVELS.contains(&warp) {
        return Err(bad("warp"));
    }
    Ok(Run {
        flying: Flying::Waiting(Saved { fingerprint, state }),
        paused: boolean(v, "paused")?,
        since: int(v, "since", MAX_TICKS)?,
        next: int(v, "next", MAX_TICKS)?,
        asked: int(v, "asked", MAX_TICKS)?,
        order: read_order(v.get("order")).ok_or_else(|| bad("order"))?,
        last: last_of(int(v, "last", 2 + Why::ALL.len() as u64)?).ok_or_else(|| bad("last"))?,
        waiting: boolean(v, "waiting")?,
        refusals: int(v, "refusals", u64::from(MOST_REFUSALS))? as u32,
        by_hand: boolean(v, "by_hand")?,
        warp,
    })
}

/// Reads what [`write()`] wrote, for a clock at `ticks`.
pub(crate) fn read(v: &Value, ticks: u64) -> Result<Captaincy, String> {
    let mut captain = Captaincy::default();
    if v.get("log").is_some() {
        for x in list(v, "log", LOG)? {
            captain.log.push(read_deal(x).ok_or_else(|| bad("log"))?);
        }
    }
    if let Some(run) = v.get("run") {
        let run = read_run(run)?;
        // A look far beyond the clock or a start after it would stall the captain.
        let far = ticks + 700 * 64;
        if run.since > ticks || run.asked > ticks || !run.paused && run.next > far {
            return Err(bad("next"));
        }
        captain.run = Some(run);
    }
    Ok(captain)
}

//! Trade and story in saves: written only when they differ from a fresh journey, so that other
//! saves stay as they were.

use super::{
    Bill, Seen, Trade,
    market::{GOODS, MARKETS, Own},
};
use crate::save::{bad, int, list, num};
use serde_json::{Value, json};

/// Far more than anyone earns.
const MAX_MONEY: u64 = 1 << 50;
const MAX_T: f64 = 2e9;

/// `None` for the start values.
pub(crate) fn write(trade: &Trade) -> Option<Value> {
    if *trade == Trade::default() {
        return None;
    }
    let Trade { money, debt, lent, cargo, influence, seen, owned, prefer_own, bills } = trade;
    let influence: Vec<Value> =
        influence.iter().map(|m| m.iter().map(|o| json!([o.taken, o.since])).collect()).collect();
    let seen: Vec<Value> = seen
        .iter()
        .map(|s| match s {
            Some(Seen { t, buy, sell }) => json!({ "t": t, "buy": buy, "sell": sell }),
            None => Value::Null,
        })
        .collect();
    let bills: Vec<Value> = bills
        .iter()
        .map(|b| match b {
            Some(Bill { start, billed, limit, cash }) => {
                json!({ "start": start, "billed": billed, "limit": limit, "cash": cash })
            }
            None => Value::Null,
        })
        .collect();
    // Trailing places that were never used are left out, so that older saves stay as they were.
    let trim = |flags: &[bool; 5], least: usize| {
        let used = flags.iter().rposition(|&f| f).map_or(0, |i| i + 1);
        flags[..used.max(least)].to_vec()
    };
    let (owned, prefer_own) = (trim(owned, 4), trim(prefer_own, 3));
    Some(json!({
        "money": money,
        "debt": debt,
        "lent": lent,
        "cargo": cargo,
        "influence": influence,
        "seen": seen,
        "owned": owned,
        "prefer_own": prefer_own,
        "bills": bills,
    }))
}

fn whole<const N: usize>(v: &Value, key: &str, max: u64) -> Result<[u64; N], String> {
    let items = list(v, key, N)?;
    let numbers: Option<Vec<u64>> =
        items.iter().map(|x| x.as_u64().filter(|&n| n <= max)).collect();
    numbers.and_then(|n| n.try_into().ok()).ok_or_else(|| bad(key))
}

fn flags<const N: usize>(v: &Value, key: &str) -> Result<[bool; N], String> {
    let items = list(v, key, N)?;
    let mut flags = [false; N];
    for (flag, x) in flags.iter_mut().zip(items) {
        *flag = x.as_bool().ok_or_else(|| bad(key))?;
    }
    Ok(flags)
}

/// What [`write()`] wrote, for a ship that takes `hold` tonnes.
pub(crate) fn read(v: &Value, hold: u32) -> Result<Trade, String> {
    let cargo = whole::<GOODS>(v, "cargo", u64::from(hold))?.map(|n| n as u32);
    if cargo.iter().map(|&n| u64::from(n)).sum::<u64>() > u64::from(hold) {
        return Err(bad("cargo"));
    }
    let mut influence = [[Own::default(); GOODS]; MARKETS];
    let markets = list(v, "influence", MARKETS)?;
    for (row, market) in influence.iter_mut().zip(markets) {
        let entries =
            market.as_array().filter(|a| a.len() == GOODS).ok_or_else(|| bad("influence"))?;
        for (own, x) in row.iter_mut().zip(entries) {
            let pair = x.as_array().map(Vec::as_slice);
            let Some([taken, since]) = pair else { return Err(bad("influence")) };
            let taken =
                taken.as_f64().filter(|n| n.abs() <= 1e6).ok_or_else(|| bad("influence"))?;
            let since =
                since.as_f64().filter(|n| n.abs() <= MAX_T).ok_or_else(|| bad("influence"))?;
            *own = Own { taken, since };
        }
    }
    let mut seen = [None; MARKETS];
    for (slot, x) in seen.iter_mut().zip(list(v, "seen", MARKETS)?) {
        if !x.is_null() {
            *slot = Some(Seen {
                t: num(x, "t", -MAX_T, MAX_T)?,
                buy: whole(x, "buy", MAX_MONEY)?,
                sell: whole(x, "sell", MAX_MONEY)?,
            });
        }
    }
    let mut bills = [None; 3];
    for (slot, x) in bills.iter_mut().zip(list(v, "bills", 3)?) {
        if !x.is_null() {
            *slot = Some(Bill {
                start: num(x, "start", 0.0, 1e12)?,
                billed: int(x, "billed", MAX_MONEY)?,
                limit: int(x, "limit", 1 << 32)?,
                cash: int(x, "cash", 1 << 32)?,
            });
        }
    }
    Ok(Trade {
        money: int(v, "money", MAX_MONEY)?,
        debt: int(v, "debt", MAX_MONEY)?,
        lent: int(v, "lent", MAX_MONEY)?,
        cargo,
        influence,
        seen,
        owned: flags(v, "owned")?,
        prefer_own: flags(v, "prefer_own")?,
        bills,
    })
}

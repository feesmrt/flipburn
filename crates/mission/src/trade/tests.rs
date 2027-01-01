//! The pure market model: prices, buying and selling, and what a trader earns over many dates.

use super::market::*;
use super::*;
use sim::time::DAY;

const SEED: u64 = 0x5eed_1234;
fn dealer(market: &'static Market, t: f64) -> Dealer {
    Dealer { market, seed: SEED, t, size: 1.0, supply: [0.0; GOODS] }
}

const MARKETS_ALL: [&Market; 4] = [&HARBOR, &DEPOT, &CERES, &VESTA];

#[test]
fn prices_stay_in_range_and_move_smoothly() {
    for market in MARKETS_ALL {
        for good in Good::ALL {
            let (mut low, mut high) = (f64::MAX, 0.0_f64);
            let mut before = swing(SEED, market, good, 0.0);
            for hour in 1..24 * 400 {
                let s = swing(SEED, market, good, f64::from(hour) * 3_600.0);
                assert!((1.0 - SWING..=1.0 + SWING).contains(&s));
                assert!((s - before).abs() < 0.004, "{good:?} jumps");
                (low, high, before) = (low.min(s), high.max(s), s);
            }
            assert!(high - low > 0.1, "{good:?} hardly moves: {low}..{high}");
        }
    }
}

#[test]
fn the_same_date_gives_the_same_price_in_any_order() {
    let dates: Vec<f64> = (0..50).map(|i| f64::from(i) * 7.3 * DAY).collect();
    let price = |t: f64| Good::ALL.map(|g| dealer(&HARBOR, t).buy_price(g, 0.0));
    let forward: Vec<_> = dates.iter().map(|&t| price(t)).collect();
    let mut backward: Vec<_> = dates.iter().rev().map(|&t| price(t)).collect();
    backward.reverse();
    assert_eq!(forward, backward);
    // Another journey has other prices.
    let other: Vec<_> = dates
        .iter()
        .map(|&t| {
            Good::ALL.map(|g| Dealer { seed: SEED + 1, ..dealer(&HARBOR, t) }.buy_price(g, 0.0))
        })
        .collect();
    assert_ne!(forward, other);
}

#[test]
fn one_tonne_moves_a_price_by_at_most_three_percent() {
    for market in MARKETS_ALL {
        for good in Good::ALL {
            let at = dealer(market, 40.0 * DAY);
            let (from, to) = (-at.demand(good) as i32, at.stock(good) as i32);
            for taken in from..to {
                let (a, b) = (f64::from(taken), f64::from(taken + 1));
                let step = at.middle(good, b) / at.middle(good, a) - 1.0;
                assert!((0.0..=0.03).contains(&step), "{good:?} at {taken}: {step}");
            }
            // Buying and selling lie a little further apart than the spread alone.
            let (buy, sell) = (at.buy_price(good, 0.0), at.sell_price(good, 0.0));
            assert!(sell < buy && buy as f64 / (sell as f64) < 1.07 + 2.0 / sell as f64);
        }
    }
}

#[test]
fn buying_and_selling_keep_the_books() {
    let t = 100.0 * DAY;
    let mut trade = Trade::default();
    let (bought, cost) = trade.buy(dealer(&HARBOR, t), Good::Food, 5, 60);
    assert_eq!((bought, trade.cargo(Good::Food)), (5, 5));
    assert_eq!(trade.money, START_MONEY - cost);
    // At once back to the same station: always a loss, tonne by tonne.
    let (sold, revenue) = trade.sell(dealer(&HARBOR, t), Good::Food, 9);
    assert_eq!((sold, trade.load()), (5, 0));
    assert!(revenue < cost, "{revenue} {cost}");
    assert_eq!(trade.money, START_MONEY - cost + revenue);
    assert!(trade.taken(&HARBOR, Good::Food, t).abs() < 1e-9);
}

#[test]
fn own_trade_moves_the_price_and_wears_off() {
    let t = 30.0 * DAY;
    let mut trade = Trade { money: 1_000_000, ..Trade::default() };
    let first = dealer(&HARBOR, t).buy_price(Good::Parts, 0.0);
    let (bought, cost) = trade.buy(dealer(&HARBOR, t), Good::Parts, 1_000, 1_000);
    assert_eq!(f64::from(bought), dealer(&HARBOR, t).stock(Good::Parts), "the stock is limited");
    assert!(cost > u64::from(bought) * first, "buying makes it dearer");
    let taken = trade.taken(&HARBOR, Good::Parts, t);
    assert!(dealer(&HARBOR, t).buy_price(Good::Parts, taken) > first);
    assert_eq!(dealer(&HARBOR, t).available(Good::Parts, taken), 0);
    let later = trade.taken(&HARBOR, Good::Parts, t + HALF_LIFE);
    assert!((later - 0.5 * taken).abs() < 1e-9);
    assert!(dealer(&HARBOR, t).available(Good::Parts, later) > 0, "stock comes back");
    // Selling makes it cheaper, and the demand is limited.
    let mut seller = Trade { money: 0, ..Trade::default() };
    seller.cargo[Good::Ore.index()] = 1_000;
    let top = dealer(&HARBOR, t).sell_price(Good::Ore, 0.0);
    let (sold, revenue) = seller.sell(dealer(&HARBOR, t), Good::Ore, 1_000);
    assert_eq!(f64::from(sold), dealer(&HARBOR, t).demand(Good::Ore));
    assert!(revenue < u64::from(sold) * top);
}

#[test]
fn the_hold_the_money_and_the_debt_limit() {
    let t = 0.0;
    let mut trade = Trade::default();
    assert_eq!(trade.buy(dealer(&HARBOR, t), Good::Food, 100, 3).0, 3);
    let mut poor = Trade { money: 10, lent: GOODS_CREDIT, ..Trade::default() };
    assert_eq!(poor.buy(dealer(&HARBOR, t), Good::Medicine, 1, 60), (0, 0));
    assert_eq!(poor.money, 10);
    // Without money, goods are had on credit, and only up to the line.
    let mut broke = Trade { money: 0, debt: 5_000, ..Trade::default() };
    let (bought, cost) = broke.buy(dealer(&HARBOR, t), Good::Food, 100, 60);
    assert!(bought > 0 && cost <= GOODS_CREDIT);
    assert_eq!((broke.money, broke.debt, broke.lent), (0, 5_000 + cost, cost));
    assert_eq!(broke.buy(dealer(&HARBOR, t), Good::Medicine, 1, 60), (0, 0));
    broke.sell(dealer(&DEPOT, t), Good::Food, 100);
    assert_eq!(broke.lent, 0, "the goods are settled first");
    // A sale pays the debt first.
    let mut owing = Trade { money: 0, debt: 100, ..Trade::default() };
    owing.cargo[Good::Food.index()] = 2;
    let (_, revenue) = owing.sell(dealer(&DEPOT, t), Good::Food, 2);
    assert_eq!((owing.debt, owing.money), (0, revenue - 100));
}

#[test]
fn bills_never_spend_money_twice_and_go_into_debt_beyond_it() {
    let mut trade = Trade { money: 100, ..Trade::default() };
    trade.bills[Billed::Fuel as usize] = Some(Bill { start: 0.0, billed: 0, limit: 8, cash: 8 });
    assert_eq!(trade.free_money(), 100 - 8 * FUEL_PRICE);
    trade.charge(Billed::Fuel, 3);
    trade.charge(Billed::Fuel, 3);
    assert_eq!((trade.money, trade.free_money()), (64, 4));
    trade.charge(Billed::Fuel, 100);
    assert_eq!((trade.money, trade.debt), (4, 0));
    // Credit: the first units cost money, the rest is written down.
    trade.bills[Billed::Fuel as usize] = Some(Bill { start: 0.0, billed: 0, limit: 10, cash: 0 });
    trade.charge(Billed::Fuel, 10);
    assert_eq!((trade.money, trade.debt), (4, 10 * FUEL_PRICE));
}

/// A way between two stations as the model assumes it: days and tonnes of propellant.
#[derive(Clone, Copy)]
struct Way {
    days: f64,
    fuel: u64,
}

/// What a trader who knows the prices does at `here` before flying to `there`: sells what it
/// has, pays for the propellant of the way behind it (the tank holds two ways and more, so that
/// can wait until the goods are sold), then fills the hold with what gains the most.
fn visit(trade: &mut Trade, here: Dealer, there: Dealer, hold: u32) {
    loop {
        let room = hold - trade.load();
        let best = Good::ALL
            .into_iter()
            .filter_map(|good| {
                let taken = trade.taken(here.market, good, here.t);
                let buy = here.buy_price(good, taken);
                let carried = trade.cargo(good);
                let sold_there = trade.taken(there.market, good, there.t) - f64::from(carried);
                let price = there.sell_price(good, sold_there);
                let ok = room > 0
                    && here.available(good, taken) > 0
                    && there.wanted(good, sold_there) > 0
                    && buy <= trade.buying_power(here.size)
                    && price > buy;
                ok.then(|| (good, (price - buy) as f64))
            })
            .max_by(|a, b| a.1.total_cmp(&b.1));
        let Some((good, _)) = best else { break };
        trade.buy(here, good, 1, room);
    }
}

fn sell_all(trade: &mut Trade, at: Dealer) {
    for good in Good::ALL {
        trade.sell(at, good, u32::MAX);
    }
}

/// Flies `legs` in turn from `start`, paying propellant; returns the money at the start of each
/// round and the end.
fn trader(route: &[(&'static Market, Way)], start: f64, rounds: usize, hold: u32) -> Vec<i64> {
    let mut trade = Trade::default();
    let mut t = start;
    let mut worth = vec![trade.money as i64];
    let size = Dealer::size_for(hold);
    for _ in 0..rounds {
        for (i, &(here, way)) in route.iter().enumerate() {
            let there = route[(i + 1) % route.len()].0;
            let later = t + way.days * DAY;
            let at = |market, t| Dealer { size, ..dealer(market, t) };
            visit(&mut trade, at(here, t), at(there, later), hold);
            t = later;
            sell_all(&mut trade, at(there, t));
            // The fuel of the way; without money it is a debt.
            let cost = way.fuel * FUEL_PRICE;
            let cash = cost.min(trade.money);
            trade.money -= cash;
            trade.debt += cost - cash;
        }
        worth.push(trade.money as i64 - trade.debt as i64);
    }
    worth
}

/// Profit per round over many starting dates: (first round, mean of later ones).
fn balance(name: &str, route: &[(&'static Market, Way)], hold: u32) -> (Vec<i64>, f64, f64) {
    let (mut first, mut later) = (Vec::new(), Vec::new());
    for i in 0..60 {
        let start = 26.0 * 365.25 * DAY + f64::from(i) * 13.0 * DAY;
        let worth = trader(route, start, 6, hold);
        first.push(worth[1] - worth[0]);
        later.push((worth[6] - worth[2]) as f64 / 4.0);
    }
    let mean = |v: &[i64]| v.iter().sum::<i64>() as f64 / v.len() as f64;
    let (lo, hi) = (first.iter().min().copied(), first.iter().max().copied());
    let later = later.iter().sum::<f64>() / later.len() as f64;
    println!(
        "{name}: first round {:.0} Cr (from {} to {}), later rounds {later:.0} Cr each",
        mean(&first),
        lo.unwrap_or(0),
        hi.unwrap_or(0)
    );
    let m = mean(&first);
    (first, m, later)
}

/// Kestrel at 0.1 g: about ten days and 110 t a leg between Earth and Mars.
const EARTH_MARS: Way = Way { days: 10.0, fuel: 110 };

#[test]
fn a_round_trip_earns_what_the_design_asks_for() {
    let route = [(&HARBOR, EARTH_MARS), (&DEPOT, EARTH_MARS)];
    let (first, mean, later) = balance("Earth-Mars (Kestrel)", &route, 60);
    assert!((4_000.0..=8_000.0).contains(&mean), "{mean}");
    assert!(first.iter().all(|&p| p > 1_000), "every date pays: {first:?}");
    // Several good flights for a program: no program from a single round.
    assert!(later < 15_000.0 && later > 4_000.0, "{later}");
}

/// The belt is not on this branch: assumed times and propellant for a Kestrel at 0.1 g.
#[test]
fn the_belt_pays_for_its_longer_ways() {
    let belt = Way { days: 18.0, fuel: 170 };
    let across = Way { days: 12.0, fuel: 130 };
    // Mars has nothing the belt lacks, so it is a way station: Earth, Mars, the belt, Earth.
    let routes: [(&str, Vec<(&'static Market, Way)>); 4] = [
        ("Earth-Ceres", vec![(&HARBOR, belt), (&CERES, belt)]),
        ("Earth-Vesta", vec![(&HARBOR, belt), (&VESTA, belt)]),
        ("Earth-Mars-Ceres", vec![(&HARBOR, EARTH_MARS), (&DEPOT, across), (&CERES, belt)]),
        ("Earth-Mars-Vesta", vec![(&HARBOR, EARTH_MARS), (&DEPOT, across), (&VESTA, belt)]),
    ];
    for (name, route) in routes {
        let (_, mean, later) = balance(name, &route, 60);
        assert!((2_000.0..=15_000.0).contains(&mean), "{name}: {mean}");
        assert!((2_000.0..=20_000.0).contains(&later), "{name}: {later}");
    }
    // The bigger ships earn more, the small one little.
    let albatross = Way { days: 18.0, fuel: 600 };
    balance("Earth-Mars (Albatross, assumed)", &[(&HARBOR, albatross), (&DEPOT, albatross)], 1_500);
    let heron = Way { days: 14.0, fuel: 280 };
    balance("Earth-Mars (Heron, assumed)", &[(&HARBOR, heron), (&DEPOT, heron)], 250);
    let swift = Way { days: 8.0, fuel: 4 };
    balance("Earth-Mars (Swift, assumed)", &[(&HARBOR, swift), (&DEPOT, swift)], 5);
}

#[test]
fn a_save_from_before_the_beam_loads_and_is_written_as_it_was() {
    let mut trade = Trade { money: 12_345, ..Trade::default() };
    trade.owned[0] = true;
    trade.prefer_own[0] = true;
    let old = super::save::write(&trade).unwrap();
    assert_eq!(old["owned"].as_array().unwrap().len(), 4);
    assert_eq!(old["prefer_own"].as_array().unwrap().len(), 3);
    let read = super::save::read(&old, 60).unwrap();
    assert_eq!(read, trade);
    assert!(!read.owns(Program::Tractor));
    assert_eq!(super::save::write(&read).unwrap(), old);
    trade.owned[Program::Tractor.index()] = true;
    let new = super::save::write(&trade).unwrap();
    assert!(super::save::read(&new, 60).unwrap().owns(Program::Tractor));
}

//! Balance of the defence, measured over 200 seeded swarms thrusting at 0.3 g and coasting, with
//! the automatic defence and with nothing at all. Run with `--nocapture` for the table.

use mission::{
    Destination, Flight, FlightConfig, Voyage,
    defence::{AMMUNITION, Defence, DrillReport, Env, Flaw, Gunner, HULL, RockView},
    fleet::design,
};
use sim::{Body, G0, Quat, ShipId, Vec3, attitude::NOSE, debris::Rng, time::from_date};
use std::sync::Arc;

const RUNS: u64 = 200;

#[derive(Default)]
struct Sum {
    survived: u32,
    lost: f64,
    hits: f64,
    rounds: f64,
    most_rounds: u32,
    seconds: Vec<f64>,
}

fn fly(automatic: bool, g: f64) -> Sum {
    let mut sum = Sum::default();
    for run in 0..RUNS {
        let mut rng = Rng(run + 1000);
        let attitude = Quat::look_along(rng.direction(), rng.direction());
        let thrust = attitude.rotate(NOSE) * (g * G0);
        let env = Env { thrust, from: attitude, to: attitude };
        let mut d = Defence::default();
        d.set_automatic(automatic);
        d.start_swarm(run, 0, thrust, attitude);
        let (mut ticks, mut hits) = (0_u64, 0);
        while d.running() && d.hull() > 0 {
            if d.tick(env).strike.is_some() {
                hits += 1;
            }
            ticks += 1;
            assert!(ticks < 300 * 64, "run {run} does not end");
        }
        sum.survived += u32::from(d.hull() > 0);
        sum.lost += f64::from(HULL - d.hull());
        sum.hits += f64::from(hits);
        let used = AMMUNITION - d.ammunition();
        sum.rounds += f64::from(used);
        sum.most_rounds = sum.most_rounds.max(used);
        sum.seconds.push(ticks as f64 / 64.0);
    }
    sum.lost /= RUNS as f64;
    sum.hits /= RUNS as f64;
    sum.rounds /= RUNS as f64;
    sum.seconds.sort_by(f64::total_cmp);
    sum
}

#[test]
fn balance_of_two_hundred_swarms() {
    println!(
        "defence    thrust  survived  hull lost  hits  rounds (most)  seconds 5%/median/95% (mean)"
    );
    for automatic in [true, false] {
        for g in [0.3, 0.0] {
            let s = fly(automatic, g);
            let n = s.seconds.len();
            let mean = s.seconds.iter().sum::<f64>() / n as f64;
            let at = |q: usize| s.seconds[n * q / 100];
            println!(
                "{:<10} {g:>4} g  {:>7.1}%  {:>8.1}%  {:>4.2}  {:>6.0} ({:>4})  {:>3.0}/{:>3.0}/{:>3.0} ({mean:.0})",
                if automatic { "automatic" } else { "nothing" },
                f64::from(s.survived) * 100.0 / RUNS as f64,
                s.lost,
                s.hits,
                s.rounds,
                s.most_rounds,
                at(5),
                at(50),
                at(95),
            );
            if automatic {
                assert!(s.survived * 100 >= 99 * RUNS as u32, "{g}: {}", s.survived);
                assert!(s.lost < 10.0, "{g}: {}", s.lost);
                assert!(s.most_rounds < AMMUNITION / 2, "{g}: {}", s.most_rounds);
                assert!((40.0..=90.0).contains(&mean), "{g}: {mean}");
            } else {
                assert!((30.0..=90.0).contains(&s.lost), "{g}: {}", s.lost);
            }
        }
    }
}

/// What a program of the player might do.
#[derive(Clone, Copy, Debug)]
enum Player {
    /// The tasks as asked, with the simple aim ahead.
    Simple,
    /// The better aim: the flight time worked out again for the new place.
    Better,
    NoLead,
    /// The one that is coming and arrives last.
    Latest,
    /// The smallest time, whether it comes or not.
    AnyTime,
    /// The first one in the list that is coming.
    First,
}

impl Gunner for Player {
    fn choose(&self, rocks: &[RockView]) -> Option<usize> {
        let coming = |r: &RockView| r.miss.is_some_and(|m| m < 50.0);
        let mut list = rocks.iter().enumerate();
        let by_time =
            |a: &(usize, &RockView), b: &(usize, &RockView)| a.1.time.total_cmp(&b.1.time);
        match self {
            Self::Latest => list.filter(|(_, r)| coming(r)).max_by(by_time),
            Self::AnyTime => list.min_by(by_time),
            Self::First => list.find(|(_, r)| coming(r)),
            _ => list.filter(|(_, r)| coming(r)).min_by(by_time),
        }
        .map(|(i, _)| i)
    }

    fn aim(&self, r: &RockView) -> Option<Vec3> {
        let time = r.position.length() / 1500.0;
        let simple = r.position + r.velocity * time;
        Some(match self {
            Self::NoLead => r.position,
            Self::Better => r.position + r.velocity * (simple.length() / 1500.0),
            _ => simple,
        })
    }

    fn fire(&self, _: &RockView, error: f64) -> bool {
        error < 0.02
    }
}

/// One practice to its end.
fn practice(number: u64, player: Player) -> DrillReport {
    let config = FlightConfig {
        date: from_date(2035, 9, 10),
        g: 0.3,
        destination: Destination::usual(Body::Mars),
    };
    let mut v = Voyage::new(Flight::new(config).unwrap());
    v.start_outage();
    v.start_drill(number, Some(Arc::new(player)));
    for _ in 0..1500 {
        v.advance(0.25);
        if let Some(report) = v.take_drill_report() {
            return report;
        }
    }
    panic!("practice {number} does not end");
}

/// The first `count` practices of a player, on all cores.
fn practices(player: Player, count: u64) -> Vec<DrillReport> {
    let cores = std::thread::available_parallelism().map_or(1, |n| n.get() as u64);
    std::thread::scope(|scope| {
        let threads: Vec<_> = (0..cores)
            .map(|c| {
                let numbers = (c..count).step_by(cores as usize);
                scope.spawn(move || numbers.map(|n| practice(n, player)).collect::<Vec<_>>())
            })
            .collect();
        threads.into_iter().flat_map(|t| t.join().expect("practice")).collect()
    })
}

#[test]
fn balance_of_two_hundred_practices() {
    println!("player    passed  hull lost (most)  most frequent reason");
    for player in [
        Player::Simple,
        Player::Better,
        Player::NoLead,
        Player::Latest,
        Player::AnyTime,
        Player::First,
    ] {
        let reports = practices(player, RUNS);
        let passed = reports.iter().filter(|r| r.passed).count() as u64;
        let lost = reports.iter().map(|r| f64::from(HULL - r.hull)).sum::<f64>() / RUNS as f64;
        let most = reports.iter().map(|r| HULL - r.hull).max().unwrap();
        let flaws: Vec<Flaw> = reports.iter().filter_map(|r| r.flaw).collect();
        let count = |f: Flaw| flaws.iter().filter(|&&x| x == f).count();
        let all = [
            Flaw::NoTarget,
            Flaw::Passing,
            Flaw::Order,
            Flaw::NoLead,
            Flaw::BadLead,
            Flaw::NoFire,
            Flaw::Hits,
        ];
        let reasons: Vec<String> = all
            .into_iter()
            .filter(|&f| count(f) > 0)
            .map(|f| format!("{f:?} {}", count(f)))
            .collect();
        println!(
            "{player:<9?} {:>5.1}%  {lost:>5.1}% ({most:>3}%)  {}",
            passed as f64 * 100.0 / RUNS as f64,
            reasons.join(", ")
        );
        match player {
            Player::Simple => assert!(passed * 100 >= 97 * RUNS, "{passed}"),
            Player::Better => assert!(passed * 100 >= 99 * RUNS, "{passed}"),
            // Without lead a practice must clearly fail, and say why.
            Player::NoLead => {
                assert!(passed * 100 <= 8 * RUNS, "{passed}");
                assert!(count(Flaw::NoLead) as u64 * 100 >= 80 * RUNS);
            }
            Player::Latest | Player::AnyTime => assert!(passed * 100 <= 35 * RUNS, "{passed}"),
            // The tests of the task catch it; in flight it only does worse.
            Player::First => assert!(passed * 100 <= 92 * RUNS, "{passed}"),
        }
    }
}

/// How the player holds the ship while the automatic defence fires.
#[derive(Clone, Copy, PartialEq)]
enum Helm {
    /// Not touched.
    Still,
    /// The nose goes after the most urgent rock, as fast as the ship turns.
    Turned,
}

/// `nose` turned towards `target` by one tick with the limits of the ship; `rate` is the turning
/// speed so far.
fn steer(attitude: Quat, target: Vec3, rate: &mut f64, ship: ShipId) -> Quat {
    let limits = ship.spec().limits;
    let nose = attitude.rotate(NOSE);
    let axis = nose.cross(target);
    let angle = axis.length().atan2(nose.dot(target));
    if angle < 1e-3 || axis.length() < 1e-9 {
        *rate = 0.0;
        return attitude;
    }
    // As a pilot would: brake in time.
    let wanted = (1.5 * limits.accel * angle).sqrt().min(limits.rate);
    *rate += (wanted - *rate).clamp(-limits.accel / 64.0, limits.accel / 64.0);
    let step = (*rate / 64.0).min(angle);
    Quat::from_axis_angle(axis * (1.0 / axis.length()), step) * attitude
}

/// Share of the swarms survived, mean hull lost in percent and mean rounds spent.
fn defend(ship: ShipId, helm: Helm, g: f64) -> (f64, f64, f64) {
    let (mut survived, mut lost, mut rounds) = (0_u32, 0.0, 0.0);
    for run in 0..RUNS {
        let mut rng = Rng(run + 1000);
        let mut attitude = Quat::look_along(rng.direction(), rng.direction());
        // A burn holds its direction only while nobody turns the ship.
        let thrust = attitude.rotate(NOSE) * (g * G0);
        let mut d = Defence::new(ship);
        d.start_swarm(run, 0, thrust, attitude);
        let full = d.ammunition();
        let (mut ticks, mut rate) = (0_u64, 0.0);
        while d.running() && d.hull() > 0 {
            let from = attitude;
            if helm == Helm::Turned {
                let urgent = d
                    .rocks()
                    .iter()
                    .filter_map(|r| Some((d.time_to_hit(r.id)?, r.pos)))
                    .min_by(|a, b| a.0.total_cmp(&b.0));
                if let Some((_, at)) = urgent {
                    attitude = steer(attitude, at * (1.0 / at.length()), &mut rate, ship);
                }
            }
            let thrust = attitude.rotate(NOSE) * (g * G0);
            d.tick(Env { thrust, from, to: attitude });
            ticks += 1;
            assert!(ticks < 300 * 64, "run {run} does not end");
        }
        survived += u32::from(d.hull() > 0);
        lost += f64::from(HULL - d.hull());
        rounds += f64::from(full - d.ammunition());
    }
    let runs = RUNS as f64;
    (f64::from(survived) / runs, lost / runs, rounds / runs)
}

/// The automatic defence of every ship, left alone and helped by turning. The Swift's guns see
/// ahead only: alone it is in danger, turned towards the rocks it wins.
#[test]
fn balance_of_every_ship() {
    println!("ship       helm    thrust  survived  hull lost  rounds");
    // Every ship on a core of its own, the results in order.
    let results: Vec<_> = std::thread::scope(|scope| {
        let threads: Vec<_> = [ShipId::Swift, ShipId::Kestrel, ShipId::Heron, ShipId::Albatross]
            .into_iter()
            .flat_map(|ship| [Helm::Still, Helm::Turned].map(|helm| (ship, helm)))
            .map(|(ship, helm)| scope.spawn(move || [0.3, 0.0].map(|g| defend(ship, helm, g))))
            .collect();
        threads.into_iter().flat_map(|t| t.join().expect("balance")).collect()
    });
    let mut results = results.into_iter();
    for ship in [ShipId::Swift, ShipId::Kestrel, ShipId::Heron, ShipId::Albatross] {
        for helm in [Helm::Still, Helm::Turned] {
            for g in [0.3, 0.0] {
                let (survived, lost, rounds) = results.next().unwrap();
                let how = if helm == Helm::Still { "still" } else { "turned" };
                println!(
                    "{:<10} {how:<7} {g:>4} g  {:>7.1}%  {lost:>8.1}%  {rounds:>6.0}",
                    ship.code(),
                    100.0 * survived
                );
                let full = f64::from(design(ship).ammunition);
                // A full magazine lasts for several swarms.
                assert!(rounds < full / 2.5, "{ship:?}: {rounds}");
                if ship != ShipId::Swift || helm == Helm::Turned {
                    assert!(survived >= 0.99, "{ship:?} {g}: {survived}");
                    assert!(lost < 15.0, "{ship:?} {g}: {lost}");
                }
            }
        }
    }
}

/// What a pilot without guns does against a swarm.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Evade {
    /// Flies on.
    No,
    /// Cuts the engine once at the alarm.
    Cut,
    /// Switches the engine whenever fewer rocks would strike then.
    Switch,
    /// Turns the nose aside and burns on.
    Aside,
}

/// One simple move helps but does not win alone; a pilot who keeps watching the display and
/// switches again for every wave gets through.
#[test]
fn balance_of_evading() {
    println!("evading  guns  survived  hull lost  rounds");
    let fly = |how: Evade, guns: bool| {
        let (mut survived, mut lost, mut rounds) = (0_u32, 0.0, 0.0);
        for run in 0..RUNS {
            let mut rng = Rng(run + 1000);
            let mut attitude = Quat::look_along(rng.direction(), rng.direction());
            let aside = attitude.rotate(Vec3::Z);
            let (mut on, mut rate, mut waited) = (true, 0.0, 0);
            let push = |on: bool, q: Quat| q.rotate(NOSE) * if on { 0.3 * G0 } else { 0.0 };
            let mut d = Defence::default();
            d.set_automatic(guns);
            d.start_swarm(run, 0, push(true, attitude), attitude);
            while d.running() && d.hull() > 0 {
                let from = attitude;
                waited += 1;
                // A pilot needs three seconds to react.
                if waited > 3 * 64 {
                    match how {
                        Evade::No => {}
                        Evade::Cut => on = false,
                        Evade::Switch => {
                            let (now, other) = d.threats();
                            if other < now {
                                (on, waited) = (!on, 0);
                            }
                        }
                        Evade::Aside => {
                            attitude = steer(attitude, aside, &mut rate, ShipId::Kestrel);
                        }
                    }
                }
                d.tick(Env { thrust: push(on, attitude), from, to: attitude });
            }
            survived += u32::from(d.hull() > 0);
            lost += f64::from(HULL - d.hull());
            rounds += f64::from(AMMUNITION - d.ammunition());
        }
        let runs = RUNS as f64;
        let (survived, lost) = (100.0 * f64::from(survived) / runs, lost / runs);
        println!("{how:<7?}  {guns:<5} {survived:>7.1}%  {lost:>8.1}%  {:>6.0}", rounds / runs);
        (survived, lost)
    };
    let (_, stay) = fly(Evade::No, false);
    for how in [Evade::Cut, Evade::Switch, Evade::Aside] {
        let (_, lost) = fly(how, false);
        assert!(lost < 0.85 * stay, "{how:?} helps: {lost} of {stay}");
        if how == Evade::Switch {
            assert!(lost < 10.0, "watching pays: {lost}");
        } else {
            assert!(lost > 0.15 * stay, "{how:?} does not win alone: {lost} of {stay}");
        }
        let (survived, _) = fly(how, true);
        assert!(survived >= 99.0, "{how:?}: {survived}");
    }
}

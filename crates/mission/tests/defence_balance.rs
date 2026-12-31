//! Balance of the defence, measured over 200 seeded swarms thrusting at 0.3 g and coasting, with
//! the automatic defence and with nothing at all. Run with `--nocapture` for the table.

use mission::defence::{AMMUNITION, Defence, Env, HULL};
use sim::{G0, Quat, attitude::NOSE, debris::Rng};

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

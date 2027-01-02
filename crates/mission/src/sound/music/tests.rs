use super::*;

const DT: f64 = 1.0 / 60.0;
const ALL: Library = Library([true; 4]);
const FLYING: [f32; STEMS] = [1.0, 1.0, 1.0, 0.0, 0.0];

fn calm() -> Situation {
    Situation {
        piece: Piece::OpenFlight,
        burning: false,
        danger: false,
        docked: false,
        crashed: false,
        dead: false,
        quiet: false,
        volume: 1.0,
        muted: false,
    }
}

/// Runs for `seconds` and returns the orders of every frame.
fn run(director: &mut Director, now: Situation, seconds: f64) -> Vec<[Order; VOICES]> {
    (0..(seconds / DT).round() as usize).map(|_| director.direct(&now, DT)).collect()
}

fn last(director: &mut Director, now: Situation, seconds: f64) -> [Order; VOICES] {
    *run(director, now, seconds).last().unwrap()
}

/// The order that sounds loudest, its gains without the headroom of the whole music.
fn main(orders: [Order; VOICES]) -> Order {
    let loud = |o: &Order| o.gains.iter().sum::<f32>();
    let mut order = if loud(&orders[0]) >= loud(&orders[1]) { orders[0] } else { orders[1] };
    order.gains = order.gains.map(|g| g / table::gain(table::HEADROOM));
    order
}

fn near(a: [f32; STEMS], b: [f32; STEMS]) -> bool {
    a.iter().zip(b).all(|(a, b)| (a - b).abs() < 0.02)
}

#[test]
fn flight_burn_and_dock_have_their_stems() {
    let mut d = Director::new(ALL, 1);
    let flying = main(last(&mut d, calm(), 5.0));
    assert_eq!(flying.piece, Some(Piece::OpenFlight));
    assert!(near(flying.gains, FLYING), "{:?}", flying.gains);
    let burn = Situation { burning: true, ..calm() };
    assert_eq!(main(last(&mut d, burn, 1.9)).gains[3], 0.0, "not before two seconds");
    let fading = main(last(&mut d, burn, 1.6)).gains[3];
    assert!(fading > 0.3 && fading < 0.7, "{fading}");
    assert!(main(last(&mut d, burn, 3.0)).gains[3] > 0.99);
    // A short pause of the engine changes nothing.
    assert!(main(last(&mut d, calm(), 1.0)).gains[3] > 0.99);
    assert!(main(last(&mut d, burn, 1.0)).gains[3] > 0.99);
    assert_eq!(main(last(&mut d, calm(), 5.0)).gains[3], 0.0);
    // Short burns never bring it, and docked there is none.
    for _ in 0..10 {
        assert_eq!(main(last(&mut d, burn, 1.0)).gains[3], 0.0);
        last(&mut d, calm(), 0.5);
    }
    assert_eq!(main(last(&mut d, Situation { docked: true, ..burn }, 10.0)).gains[3], 0.0);
}

#[test]
fn danger_comes_at_once_and_leaves_slowly() {
    let mut d = Director::new(ALL, 1);
    last(&mut d, calm(), 10.0);
    let attack = Situation { danger: true, ..calm() };
    let there = main(last(&mut d, attack, 0.25)).gains;
    assert!(near(there, [0.501, 0.355, 0.355, 0.0, 1.0]), "{there:?}");
    // It leaves over one bar.
    let leaving = main(last(&mut d, calm(), 1.2)).gains[4];
    assert!(leaving > 0.4 && leaving < 0.6, "{leaving}");
    assert!(near(main(last(&mut d, calm(), 1.3)).gains, FLYING));
    // With the engine burning the thrust stem stays, 9 dB down.
    let burn = Situation { burning: true, ..calm() };
    last(&mut d, burn, 6.0);
    let both = main(last(&mut d, Situation { danger: true, ..burn }, 0.3)).gains;
    assert!(near(both, [0.501, 0.355, 0.355, 0.355, 1.0]), "{both:?}");
}

#[test]
fn a_long_coast_now_and_then_rests_the_motion() {
    let mut d = Director::new(ALL, 1);
    let mut motion = Vec::new();
    for _ in 0..200 {
        let order = main(last(&mut d, calm(), 1.0));
        if order.gains[0] > 0.99 {
            motion.push(order.gains[2]);
        }
    }
    assert!(motion[..50].iter().all(|&g| g > 0.99), "not before a minute");
    assert!(motion.contains(&0.0) && motion.iter().any(|&g| g > 0.99));
}

#[test]
fn pieces_end_in_silence_and_danger_breaks_it() {
    let mut d = Director::new(ALL, 7);
    let mut lengths = Vec::new();
    let mut sounding = true;
    let mut since = 0.0;
    for step in 0..40 * 60 * 10 {
        let orders = d.direct(&calm(), 0.1);
        let now = orders.iter().any(|o| o.piece.is_some());
        if now != sounding {
            let length = f64::from(step) * 0.1 - since;
            lengths.push((sounding, length));
            (sounding, since) = (now, f64::from(step) * 0.1);
        }
    }
    assert!(lengths.len() > 6);
    for (played, length) in lengths {
        let (low, high) = if played { (120.0, 247.0) } else { (52.0, 181.0) };
        assert!((low..high).contains(&length), "{played} {length}");
    }
    // In the silence an attack is heard within a quarter of a second.
    let mut d = Director::new(ALL, 7);
    while d.direct(&calm(), 0.1).iter().any(|o| o.piece.is_some()) || d.since_change < 1.0 {}
    let attack = Situation { danger: true, ..calm() };
    let heard = main(last(&mut d, attack, 0.3));
    assert!(heard.gains[4] > 0.99 && heard.gains[0] > 0.49, "{:?}", heard.gains);
}

#[test]
fn pieces_change_with_the_situation_but_not_in_haste() {
    let mut d = Director::new(ALL, 1);
    last(&mut d, calm(), 5.0);
    let station = Situation { piece: Piece::Station, ..calm() };
    assert_eq!(main(last(&mut d, station, 14.0)).piece, Some(Piece::OpenFlight), "too soon");
    let frames = run(&mut d, station, 8.0);
    let after = main(*frames.last().unwrap());
    assert_eq!(after.piece, Some(Piece::Station));
    // Both sound during the change, and neither jumps.
    assert!(frames.iter().any(|f| f.iter().all(|o| o.gains[0] > 0.15)));
    for pair in frames.windows(2) {
        for voice in 0..VOICES {
            assert!((pair[0][voice].gains[0] - pair[1][voice].gains[0]).abs() < 0.01);
        }
    }
    // A glance at the map does not change the piece; danger holds it.
    last(&mut d, station, 20.0);
    let map = Situation { piece: Piece::Map, ..calm() };
    assert_eq!(main(last(&mut d, map, 2.0)).piece, Some(Piece::Station));
    let attack = Situation { danger: true, ..map };
    assert_eq!(main(last(&mut d, attack, 10.0)).piece, Some(Piece::Station));
}

#[test]
fn missing_pieces_fall_back_to_the_open_flight() {
    let mut d = Director::new(Library::of(|p| p == Piece::OpenFlight), 1);
    let belt = Situation { piece: Piece::Belt, ..calm() };
    assert_eq!(main(last(&mut d, belt, 5.0)).piece, Some(Piece::OpenFlight));
    let mut none = Director::new(Library::default(), 1);
    assert!(last(&mut none, belt, 5.0).iter().all(|o| o.piece.is_none()));
}

#[test]
fn crash_dead_board_and_no_volume_stop_at_once() {
    for stop in [
        Situation { crashed: true, ..calm() },
        Situation { dead: true, ..calm() },
        Situation { volume: 0.0, ..calm() },
    ] {
        let mut d = Director::new(ALL, 1);
        let before = main(last(&mut d, calm(), 5.0));
        let orders = d.direct(&stop, DT);
        assert!(orders.iter().all(|o| o.piece.is_none() && o.gains == [0.0; STEMS]));
        assert!(orders.iter().any(|o| o.generation != before.generation));
        assert!(last(&mut d, stop, 500.0).iter().all(|o| o.piece.is_none()));
        // The next voyage has music again, from the start and softly.
        let again = main(d.direct(&calm(), DT));
        assert_eq!(again.piece, Some(Piece::OpenFlight));
        assert!(again.gains[0] < 0.01);
    }
}

#[test]
fn quiet_in_pause_and_silent_in_the_background() {
    let mut d = Director::new(ALL, 1);
    last(&mut d, calm(), 5.0);
    let paused = main(last(&mut d, Situation { quiet: true, ..calm() }, 2.0));
    assert!(near(paused.gains, FLYING.map(|g| g * 0.5)));
    // The map is the louder piece and is played 3 dB down.
    let mut m = Director::new(ALL, 1);
    let map = main(last(&mut m, Situation { piece: Piece::Map, ..calm() }, 6.0));
    assert!(near(map.gains, FLYING.map(|g| g * 0.708)), "{:?}", map.gains);
    let away = last(&mut d, Situation { muted: true, ..calm() }, 2.0);
    assert!(away.iter().all(|o| o.gains == [0.0; STEMS]));
}

#[test]
fn a_frame_of_no_time_is_fine() {
    let mut d = Director::new(ALL, 1);
    for now in [calm(), Situation { danger: true, ..calm() }, calm()] {
        let orders = d.direct(&now, 0.0);
        assert!(orders.iter().all(|o| o.gains.iter().all(|g| g.is_finite())));
        d.direct(&now, DT);
    }
}

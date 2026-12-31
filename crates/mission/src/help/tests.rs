use super::*;
use lang::Lang;

/// Everything locked, half free, everything free and the normal game.
fn contexts() -> Vec<Context> {
    let locked = Systems::default();
    let part = Systems { yaw: true, ..locked };
    let all = Systems {
        yaw: true,
        thrusters: true,
        hold: true,
        throttle: true,
        boost: true,
        aim: true,
        engine: true,
        drill: true,
        guns: true,
        arrays: true,
        repaired: true,
    };
    let mut list = vec![Context::default(), Context { from_menu: true, ..Context::default() }];
    for systems in [locked, part, all] {
        list.push(Context { outage: true, systems: Some(systems), from_menu: false });
    }
    list
}

fn every_page(check: impl Fn(Tab, Context, Page)) {
    for lang in Lang::ALL {
        lang::with(lang, || {
            for context in contexts() {
                for &tab in tabs(context.outage) {
                    check(tab, context, page(tab, context));
                }
            }
        });
    }
}

fn texts(page: &Page) -> Vec<(Rect, &str, f64)> {
    page.elements
        .iter()
        .filter_map(|e| match e {
            Element::Text { rect, text, size, .. } => Some((*rect, text.as_str(), *size)),
            Element::Button { rect, label, size, .. } => Some((*rect, label.as_str(), *size)),
            _ => None,
        })
        .collect()
}

fn inside(r: Rect, outer: Rect) -> bool {
    (0..2).all(|i| {
        r.min[i] >= outer.min[i] - 1e-6
            && r.min[i] + r.size[i] <= outer.min[i] + outer.size[i] + 1e-6
    })
}

#[test]
fn everything_fits_and_nothing_overlaps() {
    every_page(|tab, context, page| {
        let what = format!("{tab:?} {context:?} {:?}", lang::current());
        let panel = rect(0.0, 0.0, SIZE[0], SIZE[1]);
        let content = rect(0.0, TOP, SIZE[0], BOTTOM - TOP);
        let texts = texts(&page);
        for &(r, text, size) in &texts {
            assert!(width(text, size) <= r.size[0] + 0.5, "{what}: too wide: {text}");
            assert!(inside(r, panel), "{what}: outside: {text}");
        }
        for (i, &(a, x, _)) in texts.iter().enumerate() {
            for &(b, y, _) in &texts[i + 1..] {
                assert!(!a.overlaps(&b), "{what}: {x} / {y}");
            }
        }
        let caps: Vec<Rect> = page
            .elements
            .iter()
            .filter_map(|e| match e {
                Element::Cap { rect, .. } | Element::Symbol { rect, .. } => Some(*rect),
                _ => None,
            })
            .collect();
        for (i, &a) in caps.iter().enumerate() {
            assert!(inside(a, content), "{what}: cap outside {a:?}");
            assert!(caps[i + 1..].iter().all(|b| !a.overlaps(b)), "{what}: caps {a:?}");
            for &(b, text, _) in &texts {
                assert!(!a.overlaps(&b) || inside(b, a), "{what}: {text} over {a:?}");
            }
        }
    });
}

#[test]
fn only_characters_the_font_has() {
    every_page(|_, _, page| {
        for (_, text, _) in texts(&page) {
            let ok = |c: char| c.is_ascii() || "äöüÄÖÜß·…←↑→↓„“”".contains(c);
            assert!(text.chars().all(ok), "{text}");
        }
    });
}

#[test]
fn english_has_no_german_left() {
    lang::with(Lang::English, || {
        for context in contexts() {
            for &tab in tabs(context.outage) {
                for (_, text, _) in texts(&page(tab, context)) {
                    assert!(!text.contains(['ä', 'ö', 'ü', 'ß']), "{text}");
                    let words = text.split(|c: char| !c.is_alphabetic()).map(str::to_lowercase);
                    for w in words {
                        let german = ["und", "der", "die", "das", "nicht", "mit", "oder", "zum"];
                        assert!(!german.contains(&w.as_str()), "{text}");
                    }
                }
            }
        }
    });
}

#[test]
fn first_steps_are_at_most_six_sentences() {
    for context in contexts() {
        let mut rows: Vec<f64> = page(Tab::Start, context)
            .elements
            .iter()
            .filter_map(|e| match e {
                Element::Cap { rect, .. } => Some(rect.min[1]),
                _ => None,
            })
            .collect();
        rows.dedup();
        // Plus the sentence of the introduction.
        assert!(rows.len() < 6, "{rows:?}");
    }
}

#[test]
fn the_first_tab_fits_the_situation() {
    use ViewKind::{Map, Ship};
    assert_eq!(Tab::first(Ship, false, false), Tab::Start);
    assert_eq!(Tab::first(Ship, true, false), Tab::Fly);
    assert_eq!(Tab::first(Ship, false, true), Tab::Terminal);
    assert_eq!(Tab::first(Ship, true, true), Tab::Fly);
    assert_eq!(Tab::first(Map, true, true), Tab::Map);
}

#[test]
fn tabs_go_around_and_the_terminal_is_only_there_in_lessons() {
    assert_eq!(Tab::Plan.step(true, false), Tab::Start);
    assert_eq!(Tab::Start.step(false, false), Tab::Plan);
    assert_eq!(Tab::Plan.step(true, true), Tab::Terminal);
    assert_eq!(Tab::Start.step(false, true), Tab::Terminal);
    assert!(!tabs(false).contains(&Tab::Terminal));
}

#[test]
fn locked_keys_name_the_missing_system() {
    lang::with(Lang::German, || {
        let all = |context: Context| {
            tabs(context.outage)
                .iter()
                .flat_map(|&t| {
                    texts(&page(t, context))
                        .into_iter()
                        .map(|x| x.1.to_string())
                        .collect::<Vec<_>>()
                })
                .collect::<Vec<_>>()
                .join("\n")
        };
        let free = all(Context::default());
        assert!(!free.contains("gesperrt"));
        let lessons =
            all(Context { outage: true, systems: Some(Systems::default()), from_menu: false });
        for system in ["Handsteuerung", "Lageregelung", "Triebwerk", "Autopilot"] {
            assert!(lessons.contains(&format!("gesperrt: {system}")), "{system}");
        }
        assert!(lessons.contains("nächsten Tipp"));
        assert!(free.contains("Z oder Y"));
    });
}

#[test]
fn the_panel_is_whole_in_every_window() {
    for window in [[640.0, 360.0], [1280.0, 720.0], [1920.0, 1080.0], [3840.0, 2160.0]] {
        for size in [0.8, 1.0, 1.4] {
            let (scale, [x, y]) = place(window, size);
            assert!(x >= 0.0 && y >= 0.0, "{window:?} {size}");
            assert!(x + scale * SIZE[0] <= window[0] && y + scale * SIZE[1] <= window[1]);
            // The text stays readable even in the smallest window.
            assert!(scale * BODY >= 8.5, "{window:?} {size} {scale}");
        }
    }
}

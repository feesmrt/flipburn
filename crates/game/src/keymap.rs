//! Tastendruck → Editorbefehl, als reine Funktion.
//!
//! Zeichen kommen immer aus der logischen Eingabe, nie aus dem `KeyCode`: Auf
//! der deutschen Tastatur liegen `{ } [ ] | \ ~ @` auf Option bzw. AltGr. So
//! liefert es winit 0.30:
//! - macOS: `logical_key` und `text` enthalten die Wirkung von Option und
//!   Umschalt. Mit Cmd oder Strg bleibt Option außen vor.
//! - Windows: `text` kommt aus dem Tastaturtreiber, samt Tottasten und AltGr.
//!   AltGr meldet sich als `AltGraph`, je nach Belegung auch als Strg+Alt;
//!   beides ist kein Kürzel.

use bevy::input::keyboard::{Key, KeyboardInput};
use bord::{Bewegung, Umfang};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Mods {
    pub shift: bool,
    pub ctrl: bool,
    pub alt: bool,
    pub alt_graph: bool,
    /// Cmd bzw. Windows-Taste.
    pub cmd: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Eingabe {
    Text(String),
    NeueZeile,
    Einruecken,
    Ausruecken,
    Zurueck(Umfang),
    Entfernen(Umfang),
    Bewege(Bewegung, bool),
    Alles,
    Kopieren,
    Ausschneiden,
    Einfuegen,
    Rueckgaengig,
    Wiederholen,
    Kommentar,
    Speichern,
    Schliessen,
    /// Zwischen Code und Frage an den Bordcomputer.
    Wechseln,
}

/// Zeichen, die wirklich in den Text gehören; macOS meldet Funktionstasten in
/// einem privaten Bereich.
fn druckbar(c: char) -> bool {
    !c.is_control() && !('\u{f700}'..='\u{f8ff}').contains(&c)
}

/// Was ein gedrückter (auch wiederholter) Tastendruck bedeutet.
pub fn uebersetze(event: &KeyboardInput, mods: Mods, mac: bool) -> Option<Eingabe> {
    use Bewegung as B;
    use Eingabe as E;
    // Die Taste, mit der Kürzel beginnen.
    let haupt = if mac { mods.cmd } else { mods.ctrl && !mods.alt && !mods.alt_graph };
    let wort = if mac { mods.alt } else { haupt };
    let umfang = if wort {
        Umfang::Wort
    } else if mac && mods.cmd {
        Umfang::Zeile
    } else {
        Umfang::Zeichen
    };
    let geh = |b| Some(E::Bewege(b, mods.shift));
    match &event.logical_key {
        Key::Escape => return Some(E::Schliessen),
        Key::Enter => return Some(E::NeueZeile),
        Key::Tab if mods.shift => return Some(E::Ausruecken),
        Key::Tab => return Some(E::Einruecken),
        Key::Backspace => return Some(E::Zurueck(umfang)),
        Key::Delete => return Some(E::Entfernen(umfang)),
        Key::ArrowLeft if mac && mods.cmd => return geh(B::Pos1),
        Key::ArrowRight if mac && mods.cmd => return geh(B::Ende),
        Key::ArrowUp if mac && mods.cmd => return geh(B::Anfang),
        Key::ArrowDown if mac && mods.cmd => return geh(B::Schluss),
        Key::ArrowLeft => return geh(if wort { B::WortLinks } else { B::Links }),
        Key::ArrowRight => return geh(if wort { B::WortRechts } else { B::Rechts }),
        Key::ArrowUp => return geh(B::Hoch),
        Key::ArrowDown => return geh(B::Runter),
        Key::Home => return geh(if haupt { B::Anfang } else { B::Pos1 }),
        Key::End => return geh(if haupt { B::Schluss } else { B::Ende }),
        Key::PageUp => return geh(B::SeiteHoch),
        Key::PageDown => return geh(B::SeiteRunter),
        _ => {}
    }
    if haupt {
        // Nach der logischen Taste: Z und Y sind auf QWERTZ vertauscht.
        let Key::Character(c) = &event.logical_key else { return None };
        return match c.to_lowercase().as_str() {
            "s" => Some(E::Speichern),
            "z" if mods.shift => Some(E::Wiederholen),
            "z" => Some(E::Rueckgaengig),
            "y" => Some(E::Wiederholen),
            "x" => Some(E::Ausschneiden),
            "c" => Some(E::Kopieren),
            "v" => Some(E::Einfuegen),
            "a" => Some(E::Alles),
            // Gehalten soll es nicht hin und her springen.
            "e" if !event.repeat => Some(E::Wechseln),
            "/" | "#" => Some(E::Kommentar),
            _ => None,
        };
    }
    let kuerzel = if mac {
        mods.ctrl
    } else {
        // Alt allein ist fürs Menü, die Windows-Taste fürs System.
        mods.cmd || mods.alt && !mods.ctrl && !mods.alt_graph
    };
    if kuerzel {
        return None;
    }
    if event.logical_key == Key::Space {
        return Some(E::Text(" ".into()));
    }
    let roh = match (&event.text, &event.logical_key) {
        (Some(text), _) => text.as_str(),
        (None, Key::Character(c)) => c.as_str(),
        _ => return None,
    };
    let text: String = roh.chars().filter(|&c| druckbar(c)).collect();
    (!text.is_empty()).then_some(E::Text(text))
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use bevy::{input::ButtonState, prelude::*};

    pub fn druck(code: KeyCode, key: Key, text: Option<&str>) -> KeyboardInput {
        KeyboardInput {
            key_code: code,
            logical_key: key,
            state: ButtonState::Pressed,
            text: text.map(Into::into),
            repeat: false,
            window: Entity::PLACEHOLDER,
        }
    }

    fn zeichen(code: KeyCode, c: &str) -> KeyboardInput {
        druck(code, Key::Character(c.into()), Some(c))
    }

    const NICHTS: Mods =
        Mods { shift: false, ctrl: false, alt: false, alt_graph: false, cmd: false };
    const CMD: Mods = Mods { cmd: true, ..NICHTS };
    const STRG: Mods = Mods { ctrl: true, ..NICHTS };
    const OPTION: Mods = Mods { alt: true, ..NICHTS };

    fn text(t: &str) -> Option<Eingabe> {
        Some(Eingabe::Text(t.into()))
    }

    #[test]
    fn brackets_on_a_german_mac_need_option() {
        // Option+8 und Option+9 sind { und }, Option+5 und 7 [ und |.
        for (code, c) in [
            (KeyCode::Digit8, "{"),
            (KeyCode::Digit9, "}"),
            (KeyCode::Digit5, "["),
            (KeyCode::Digit7, "|"),
            (KeyCode::KeyL, "@"),
        ] {
            assert_eq!(uebersetze(&zeichen(code, c), OPTION, true), text(c));
        }
        let mods = Mods { shift: true, ..OPTION };
        assert_eq!(uebersetze(&zeichen(KeyCode::Digit7, "\\"), mods, true), text("\\"));
    }

    #[test]
    fn alt_gr_on_windows_is_no_shortcut() {
        let altgr = Mods { alt_graph: true, ..NICHTS };
        // So meldet es winit mit AltGr-Belegung bzw. als Strg+Alt.
        for mods in [altgr, Mods { ctrl: true, ..altgr }, Mods { alt: true, ..STRG }] {
            for (code, c) in [(KeyCode::Digit7, "{"), (KeyCode::KeyQ, "@"), (KeyCode::Minus, "\\")]
            {
                assert_eq!(uebersetze(&zeichen(code, c), mods, false), text(c), "{mods:?}");
            }
        }
        assert_eq!(uebersetze(&zeichen(KeyCode::KeyS, "s"), STRG, false), Some(Eingabe::Speichern));
        assert_eq!(uebersetze(&zeichen(KeyCode::KeyF, "f"), OPTION, false), None);
        assert_eq!(uebersetze(&zeichen(KeyCode::KeyF, "f"), STRG, false), None);
    }

    #[test]
    fn shortcuts_follow_the_letter_on_the_key() {
        use Eingabe::*;
        // QWERTZ: Die Z-Taste liegt an der Stelle von `KeyY`.
        for (mac, haupt) in [(true, CMD), (false, STRG)] {
            let um = Mods { shift: true, ..haupt };
            for (code, c, mods, soll) in [
                (KeyCode::KeyY, "z", haupt, Rueckgaengig),
                (KeyCode::KeyY, "Z", um, Wiederholen),
                (KeyCode::KeyZ, "y", haupt, Wiederholen),
                (KeyCode::KeyS, "s", haupt, Speichern),
                (KeyCode::KeyC, "c", haupt, Kopieren),
                (KeyCode::KeyX, "x", haupt, Ausschneiden),
                (KeyCode::KeyV, "v", haupt, Einfuegen),
                (KeyCode::KeyA, "a", haupt, Alles),
                (KeyCode::KeyE, "e", haupt, Wechseln),
                (KeyCode::Digit7, "/", um, Kommentar),
                (KeyCode::Backslash, "#", haupt, Kommentar),
            ] {
                assert_eq!(uebersetze(&zeichen(code, c), mods, mac), Some(soll), "{c} {mac}");
            }
        }
        // Auf dem Mac ist Strg keine Befehlstaste und schreibt auch nichts.
        assert_eq!(uebersetze(&zeichen(KeyCode::KeyS, "s"), STRG, true), None);
    }

    #[test]
    fn dead_keys_and_repeats_and_space() {
        let tot = druck(KeyCode::Backquote, Key::Dead(Some('^')), None);
        assert_eq!(uebersetze(&tot, NICHTS, false), None);
        // Windows: danach kommt beides oder das zusammengesetzte Zeichen.
        let a = druck(KeyCode::KeyA, Key::Character("â".into()), Some("â"));
        assert_eq!(uebersetze(&a, NICHTS, false), text("â"));
        let x = druck(KeyCode::KeyX, Key::Character("x".into()), Some("^x"));
        assert_eq!(uebersetze(&x, NICHTS, false), text("^x"));
        let mut wieder = zeichen(KeyCode::KeyA, "a");
        wieder.repeat = true;
        assert_eq!(uebersetze(&wieder, NICHTS, true), text("a"));
        let leer = druck(KeyCode::Space, Key::Space, Some(" "));
        assert_eq!(uebersetze(&leer, OPTION, true), text(" "));
    }

    #[test]
    fn named_keys_and_movement() {
        use Bewegung as B;
        let name = |key: Key| druck(KeyCode::F35, key, None);
        let geh = |b, s| Some(Eingabe::Bewege(b, s));
        assert_eq!(uebersetze(&name(Key::ArrowLeft), OPTION, true), geh(B::WortLinks, false));
        assert_eq!(uebersetze(&name(Key::ArrowLeft), STRG, false), geh(B::WortLinks, false));
        assert_eq!(uebersetze(&name(Key::ArrowLeft), CMD, true), geh(B::Pos1, false));
        let um = Mods { shift: true, ..NICHTS };
        assert_eq!(uebersetze(&name(Key::End), um, false), geh(B::Ende, true));
        assert_eq!(uebersetze(&name(Key::Home), STRG, false), geh(B::Anfang, false));
        assert_eq!(uebersetze(&name(Key::Tab), um, true), Some(Eingabe::Ausruecken));
        assert_eq!(
            uebersetze(&name(Key::Backspace), OPTION, true),
            Some(Eingabe::Zurueck(Umfang::Wort))
        );
        assert_eq!(uebersetze(&name(Key::Escape), NICHTS, true), Some(Eingabe::Schliessen));
        // Funktionstasten schreiben nichts.
        let f5 = druck(KeyCode::F5, Key::F5, Some("\u{f708}"));
        assert_eq!(uebersetze(&f5, NICHTS, true), None);
    }
}

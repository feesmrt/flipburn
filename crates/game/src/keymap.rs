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
use bord::{Extent, Motion};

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
pub enum EditCommand {
    Text(String),
    NewLine,
    Indent,
    Outdent,
    Backspace(Extent),
    Delete(Extent),
    Move(Motion, bool),
    SelectAll,
    Copy,
    Cut,
    Paste,
    Undo,
    Redo,
    Comment,
    Save,
    Close,
    /// Zwischen Code und Frage an den Bordcomputer.
    Toggle,
}

/// Zeichen, die wirklich in den Text gehören; macOS meldet Funktionstasten in
/// einem privaten Bereich.
fn printable(c: char) -> bool {
    !c.is_control() && !('\u{f700}'..='\u{f8ff}').contains(&c)
}

/// Was ein gedrückter (auch wiederholter) Tastendruck bedeutet.
pub fn compile(event: &KeyboardInput, mods: Mods, mac: bool) -> Option<EditCommand> {
    use EditCommand as E;
    use Motion as B;
    // Die Taste, mit der Kürzel beginnen.
    let main_part = if mac { mods.cmd } else { mods.ctrl && !mods.alt && !mods.alt_graph };
    let word = if mac { mods.alt } else { main_part };
    let extent = if word {
        Extent::Word
    } else if mac && mods.cmd {
        Extent::Line
    } else {
        Extent::Char
    };
    let go = |b| Some(E::Move(b, mods.shift));
    match &event.logical_key {
        Key::Escape => return Some(E::Close),
        Key::Enter => return Some(E::NewLine),
        Key::Tab if mods.shift => return Some(E::Outdent),
        Key::Tab => return Some(E::Indent),
        Key::Backspace => return Some(E::Backspace(extent)),
        Key::Delete => return Some(E::Delete(extent)),
        Key::ArrowLeft if mac && mods.cmd => return go(B::Home),
        Key::ArrowRight if mac && mods.cmd => return go(B::LineEnd),
        Key::ArrowUp if mac && mods.cmd => return go(B::TextStart),
        Key::ArrowDown if mac && mods.cmd => return go(B::TextEnd),
        Key::ArrowLeft => return go(if word { B::WordLeft } else { B::Left }),
        Key::ArrowRight => return go(if word { B::WordRight } else { B::Right }),
        Key::ArrowUp => return go(B::Up),
        Key::ArrowDown => return go(B::Down),
        Key::Home => return go(if main_part { B::TextStart } else { B::Home }),
        Key::End => return go(if main_part { B::TextEnd } else { B::LineEnd }),
        Key::PageUp => return go(B::PageUp),
        Key::PageDown => return go(B::PageDown),
        _ => {}
    }
    if main_part {
        // Nach der logischen Taste: Z und Y sind auf QWERTZ vertauscht.
        let Key::Character(c) = &event.logical_key else { return None };
        return match c.to_lowercase().as_str() {
            "s" => Some(E::Save),
            "z" if mods.shift => Some(E::Redo),
            "z" => Some(E::Undo),
            "y" => Some(E::Redo),
            "x" => Some(E::Cut),
            "c" => Some(E::Copy),
            "v" => Some(E::Paste),
            "a" => Some(E::SelectAll),
            // Gehalten soll es nicht hin und her springen.
            "e" if !event.repeat => Some(E::Toggle),
            "/" | "#" => Some(E::Comment),
            _ => None,
        };
    }
    let shortcut = if mac {
        mods.ctrl
    } else {
        // Alt allein ist fürs Menü, die Windows-Taste fürs System.
        mods.cmd || mods.alt && !mods.ctrl && !mods.alt_graph
    };
    if shortcut {
        return None;
    }
    if event.logical_key == Key::Space {
        return Some(E::Text(" ".into()));
    }
    let raw = match (&event.text, &event.logical_key) {
        (Some(text), _) => text.as_str(),
        (None, Key::Character(c)) => c.as_str(),
        _ => return None,
    };
    let text: String = raw.chars().filter(|&c| printable(c)).collect();
    (!text.is_empty()).then_some(E::Text(text))
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use bevy::{input::ButtonState, prelude::*};

    pub fn print_count(code: KeyCode, key: Key, text: Option<&str>) -> KeyboardInput {
        KeyboardInput {
            key_code: code,
            logical_key: key,
            state: ButtonState::Pressed,
            text: text.map(Into::into),
            repeat: false,
            window: Entity::PLACEHOLDER,
        }
    }

    fn chars(code: KeyCode, c: &str) -> KeyboardInput {
        print_count(code, Key::Character(c.into()), Some(c))
    }

    const NOTHING: Mods =
        Mods { shift: false, ctrl: false, alt: false, alt_graph: false, cmd: false };
    const CMD: Mods = Mods { cmd: true, ..NOTHING };
    const CTRL: Mods = Mods { ctrl: true, ..NOTHING };
    const OPTION: Mods = Mods { alt: true, ..NOTHING };

    fn text(t: &str) -> Option<EditCommand> {
        Some(EditCommand::Text(t.into()))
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
            assert_eq!(compile(&chars(code, c), OPTION, true), text(c));
        }
        let mods = Mods { shift: true, ..OPTION };
        assert_eq!(compile(&chars(KeyCode::Digit7, "\\"), mods, true), text("\\"));
    }

    #[test]
    fn alt_gr_on_windows_is_no_shortcut() {
        let altgr = Mods { alt_graph: true, ..NOTHING };
        // So meldet es winit mit AltGr-Belegung bzw. als Strg+Alt.
        for mods in [altgr, Mods { ctrl: true, ..altgr }, Mods { alt: true, ..CTRL }] {
            for (code, c) in [(KeyCode::Digit7, "{"), (KeyCode::KeyQ, "@"), (KeyCode::Minus, "\\")]
            {
                assert_eq!(compile(&chars(code, c), mods, false), text(c), "{mods:?}");
            }
        }
        assert_eq!(compile(&chars(KeyCode::KeyS, "s"), CTRL, false), Some(EditCommand::Save));
        assert_eq!(compile(&chars(KeyCode::KeyF, "f"), OPTION, false), None);
        assert_eq!(compile(&chars(KeyCode::KeyF, "f"), CTRL, false), None);
    }

    #[test]
    fn shortcuts_follow_the_letter_on_the_key() {
        use EditCommand::*;
        // QWERTZ: Die Z-Taste liegt an der Stelle von `KeyY`.
        for (mac, main_part) in [(true, CMD), (false, CTRL)] {
            let around = Mods { shift: true, ..main_part };
            for (code, c, mods, expected) in [
                (KeyCode::KeyY, "z", main_part, Undo),
                (KeyCode::KeyY, "Z", around, Redo),
                (KeyCode::KeyZ, "y", main_part, Redo),
                (KeyCode::KeyS, "s", main_part, Save),
                (KeyCode::KeyC, "c", main_part, Copy),
                (KeyCode::KeyX, "x", main_part, Cut),
                (KeyCode::KeyV, "v", main_part, Paste),
                (KeyCode::KeyA, "a", main_part, SelectAll),
                (KeyCode::KeyE, "e", main_part, Toggle),
                (KeyCode::Digit7, "/", around, Comment),
                (KeyCode::Backslash, "#", main_part, Comment),
            ] {
                assert_eq!(compile(&chars(code, c), mods, mac), Some(expected), "{c} {mac}");
            }
        }
        // Auf dem Mac ist Strg keine Befehlstaste und schreibt auch nichts.
        assert_eq!(compile(&chars(KeyCode::KeyS, "s"), CTRL, true), None);
    }

    #[test]
    fn dead_keys_and_repeats_and_space() {
        let dead = print_count(KeyCode::Backquote, Key::Dead(Some('^')), None);
        assert_eq!(compile(&dead, NOTHING, false), None);
        // Windows: danach kommt beides oder das zusammengesetzte Zeichen.
        let a = print_count(KeyCode::KeyA, Key::Character("â".into()), Some("â"));
        assert_eq!(compile(&a, NOTHING, false), text("â"));
        let x = print_count(KeyCode::KeyX, Key::Character("x".into()), Some("^x"));
        assert_eq!(compile(&x, NOTHING, false), text("^x"));
        let mut repeated = chars(KeyCode::KeyA, "a");
        repeated.repeat = true;
        assert_eq!(compile(&repeated, NOTHING, true), text("a"));
        let empty = print_count(KeyCode::Space, Key::Space, Some(" "));
        assert_eq!(compile(&empty, OPTION, true), text(" "));
    }

    #[test]
    fn named_keys_and_movement() {
        use Motion as B;
        let name = |key: Key| print_count(KeyCode::F35, key, None);
        let go = |b, s| Some(EditCommand::Move(b, s));
        assert_eq!(compile(&name(Key::ArrowLeft), OPTION, true), go(B::WordLeft, false));
        assert_eq!(compile(&name(Key::ArrowLeft), CTRL, false), go(B::WordLeft, false));
        assert_eq!(compile(&name(Key::ArrowLeft), CMD, true), go(B::Home, false));
        let around = Mods { shift: true, ..NOTHING };
        assert_eq!(compile(&name(Key::End), around, false), go(B::LineEnd, true));
        assert_eq!(compile(&name(Key::Home), CTRL, false), go(B::TextStart, false));
        assert_eq!(compile(&name(Key::Tab), around, true), Some(EditCommand::Outdent));
        assert_eq!(
            compile(&name(Key::Backspace), OPTION, true),
            Some(EditCommand::Backspace(Extent::Word))
        );
        assert_eq!(compile(&name(Key::Escape), NOTHING, true), Some(EditCommand::Close));
        // Funktionstasten schreiben nichts.
        let f5 = print_count(KeyCode::F5, Key::F5, Some("\u{f708}"));
        assert_eq!(compile(&f5, NOTHING, true), None);
    }
}

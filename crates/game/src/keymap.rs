//! Key press to editor command, as a pure function ([`compile`]), used by the board terminal.
//!
//! Characters always come from the logical input, never from the key code: on a German keyboard `{
//! } [ ] | \ ~ @` sit on Option or AltGr. winit 0.30 delivers this as follows:
//!
//! - macOS: `logical_key` and `text` include the effect of Option and Shift. With Cmd or Ctrl,
//!   Option is left out.
//! - Windows: `text` comes from the keyboard driver, including dead keys and AltGr. AltGr reports
//!   as `AltGraph`, depending on the layout also as Ctrl+Alt; neither is a shortcut.

use bevy::input::keyboard::{Key, KeyboardInput};
use bord::{Extent, Motion};

/// Modifier keys held at the time of a press.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Mods {
    /// Either Shift key.
    pub shift: bool,
    /// Either Ctrl key.
    pub ctrl: bool,
    /// Alt / Option.
    pub alt: bool,
    /// AltGr (right Alt on layouts that use it to type characters).
    pub alt_graph: bool,
    /// Cmd or Windows key.
    pub cmd: bool,
}

/// What a key press or terminal button does to the text.
#[derive(Clone, Debug, PartialEq)]
pub enum EditCommand {
    /// Insert these characters.
    Text(String),
    /// Line break (in the question line: ask).
    NewLine,
    /// Indent line or selection.
    Indent,
    /// Remove one level of indentation.
    Outdent,
    /// Delete backwards by character, word or line.
    Backspace(Extent),
    /// Delete forwards.
    Delete(Extent),
    /// Move the cursor; `true` extends the selection.
    Move(Motion, bool),
    /// Select the whole text.
    SelectAll,
    /// Copy the selection.
    Copy,
    /// Copy and remove the selection.
    Cut,
    /// Insert the clipboard.
    Paste,
    /// Undo the last change.
    Undo,
    /// Redo an undone change.
    Redo,
    /// Comment the lines in or out.
    Comment,
    /// Save the file and compile it.
    Save,
    /// Close the terminal (or leave the question line).
    Close,
    /// Switch between the code and the question to the board computer.
    Toggle,
}

/// Characters that really belong into the text; macOS reports function keys in a private use area.
fn printable(c: char) -> bool {
    !c.is_control() && !('\u{f700}'..='\u{f8ff}').contains(&c)
}

/// What a pressed (also repeated) key means. `mac` selects the macOS conventions (Cmd) over the
/// others (Ctrl). `None`: the key writes and does nothing.
pub fn compile(event: &KeyboardInput, mods: Mods, mac: bool) -> Option<EditCommand> {
    use EditCommand as E;
    use Motion as B;
    // The key that starts a shortcut.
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
        // By the logical key: Z and Y are swapped on QWERTZ.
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
            // Held down it must not jump back and forth.
            "e" if !event.repeat => Some(E::Toggle),
            "/" | "#" => Some(E::Comment),
            _ => None,
        };
    }
    let shortcut = if mac {
        mods.ctrl
    } else {
        // Alt alone is for the menu, the Windows key for the system.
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
        // Option+8 and Option+9 are { and }, Option+5 and 7 are [ and |.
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
        // This is how winit reports it with an AltGr layout, or as Ctrl+Alt.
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
        // QWERTZ: the Z key sits where QWERTY has Y.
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
        // On the Mac, Ctrl is not a command key and writes nothing either.
        assert_eq!(compile(&chars(KeyCode::KeyS, "s"), CTRL, true), None);
    }

    #[test]
    fn dead_keys_and_repeats_and_space() {
        let dead = print_count(KeyCode::Backquote, Key::Dead(Some('^')), None);
        assert_eq!(compile(&dead, NOTHING, false), None);
        // Windows: afterwards either both or the composed character arrive.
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
        // Function keys write nothing.
        let f5 = print_count(KeyCode::F5, Key::F5, Some("\u{f708}"));
        assert_eq!(compile(&f5, NOTHING, true), None);
    }
}

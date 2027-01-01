//! Files from the time of the German names: at startup the file with the English
//! name is created once, including the functions that did not exist back then.
//! Only the names belonging to the ship are renamed, everything of the player's
//! own stays, and the old version is kept byte for byte as
//! `<old name>.vorher`.
//!
//! The renaming works on tokens, not on text replacement: fields, functions and
//! types in code, in comments only what is clearly code. If the player already
//! uses one of the new names, the file keeps the old names and a notice says
//! which one is in the way.

use crate::{
    PROGRESS_FILE, Progress, System,
    colors::{Shade, colors},
    file::write_atomic,
    names::{fields, functions, types},
    save_progress,
    source_text::{Kind, SourceText},
};
use lang::t;
use serde_json::Value;
use std::{collections::BTreeMap, fs, io, io::Write, path::Path};

/// What the system's file used to be called.
pub(crate) fn old_file(system: System) -> Option<&'static str> {
    match system {
        System::EmergencyPower => Some("notstrom.rs"),
        System::ManualControl => Some("handsteuerung.rs"),
        System::Attitude => Some("lageregelung.rs"),
        System::Engine => Some("triebwerk.rs"),
        System::Scanner | System::Defence | System::Solar | System::Tractor => None,
    }
}

/// This sabotaged function belongs to the system's debugging task.
fn added_function(system: System) -> Option<&'static str> {
    match system {
        System::Attitude => Some("shortest_way"),
        System::Engine => Some("mean"),
        _ => None,
    }
}

/// The function including the comment above it, taken from the template.
fn missing_block(system: System, text: &str) -> Option<String> {
    let name = added_function(system)?;
    if text.trim().is_empty() || defines_fn(text, name) {
        return None;
    }
    let lines: Vec<&str> = system.chapter().template.get().lines().collect();
    let keyword = lines.iter().position(|l| l.starts_with(&format!("pub fn {name}(")))?;
    let from =
        (0..keyword).rev().take_while(|&i| lines[i].starts_with("//")).last().unwrap_or(keyword);
    let close = (keyword..lines.len()).find(|&i| lines[i] == "}")?;
    Some(lines[from..=close].join("\n") + "\n")
}

/// A commented-out `fn` does not count.
fn defines_fn(source: &str, name: &str) -> bool {
    let src = SourceText::new(source);
    src.tokens.windows(2).any(|p| p[0].is("fn") && p[1].is(name))
}

/// `text` with the block below it, using its line endings.
fn append_missing(system: System, text: &str) -> String {
    let Some(missing_block) = missing_block(system, text) else { return text.into() };
    let eol = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let gap = match () {
        () if text.ends_with(&format!("{eol}{eol}")) => String::new(),
        () if text.ends_with(eol) => eol.into(),
        () => format!("{eol}{eol}"),
    };
    format!("{text}{gap}{}", missing_block.replace('\n', eol))
}

fn lookup(pairs: crate::names::Pairs, old: &str) -> Option<&'static str> {
    pairs.iter().find(|p| p.0 == old).map(|p| p.1)
}

/// A name of the player's own that is in the way of a new one.
fn conflicting_name(system: System, src: &SourceText) -> Option<String> {
    let new_names: Vec<&str> = [functions(system), types(system)]
        .iter()
        .flat_map(|p| p.iter().map(|p| p.1))
        .chain(["report"])
        .collect();
    let s = &src.tokens;
    let kind = ["fn", "struct", "enum", "const", "static", "type", "mod", "trait", "macro_rules"];
    for i in 1..s.len() {
        let prev = if s[i - 1].is("!") && i > 1 { &s[i - 2] } else { &s[i - 1] };
        if kind.iter().any(|a| prev.is(a)) && new_names.contains(&s[i].text.as_str()) {
            return Some(s[i].text.clone());
        }
        // An own `struct` with a field that the ship has too: behind a dot one
        // could no longer see whose it is.
        if s[i - 1].is("struct") {
            let open = (i..s.len()).find(|&k| s[k].is("{") || s[k].is(";"));
            if let Some(open) = open.filter(|&k| s[k].is("{")) {
                let field = (open + 1..src.closing_brace(open)).find(|&k| {
                    s.get(k + 1).is_some_and(|n| n.is(":"))
                        && lookup(fields(system), &s[k].text).is_some()
                });
                if let Some(k) = field {
                    return Some(s[k].text.clone());
                }
            }
        }
    }
    None
}

/// Positions (in characters) and their replacement: old length and new text.
type Edits = BTreeMap<usize, (usize, String)>;

/// The parameter `t: &Engine` is now called `e`, if `e` is still free. Returns
/// the token positions to rename.
fn params(src: &SourceText) -> Vec<usize> {
    let s = &src.tokens;
    let e_unused = s.iter().all(|p| !p.is("e"));
    let t_in_format = s.iter().any(|p| p.kind == Kind::Literal && p.text.contains("{t"));
    if !e_unused || t_in_format {
        return Vec::new();
    }
    let mut positions = Vec::new();
    for keyword in (0..s.len()).filter(|&i| s[i].is("fn")) {
        let Some(open) = (keyword..s.len()).find(|&i| s[i].is("{")) else { continue };
        let has = (keyword..open.saturating_sub(3)).any(|i| {
            s[i].is("t") && s[i + 1].is(":") && s[i + 2].is("&") && s[i + 3].is("Triebwerk")
        });
        if has {
            let close = src.closing_brace(open).min(s.len() - 1);
            positions.extend((keyword..=close).filter(|&i| s[i].is("t") && !s[i - 1].is(".")));
        }
    }
    positions
}

fn rename_code(
    system: System,
    src: &SourceText,
    t_to_e: &[usize],
    offset_of: impl Fn(usize) -> usize,
) -> Edits {
    let s = &src.tokens;
    let mut edits = Edits::new();
    let mut edit = |i: usize, text: String| {
        edits.insert(offset_of(i), (s[i].text.chars().count(), text));
    };
    for i in 0..s.len() {
        if s[i].kind != Kind::Word {
            continue;
        }
        let name = s[i].text.as_str();
        let preceded_by = |k: usize, z: &str| i >= k && s[i - k].is(z);
        let next_is = |z: &str| s.get(i + 1).is_some_and(|n| n.is(z));
        if preceded_by(1, ".") {
            if let Some(n) = lookup(fields(system), name).filter(|_| !next_is("(")) {
                edit(i, n.into());
            }
        } else if let Some(n) = lookup(functions(system), name)
            .filter(|_| preceded_by(1, "fn") || preceded_by(1, "::") || next_is("("))
        {
            edit(i, n.into());
        } else if let Some(n) = lookup(types(system), name) {
            edit(i, n.into());
        } else if name == "melde" && next_is("!") {
            edit(i, "report".into());
        } else if t_to_e.contains(&i) {
            edit(i, "e".into());
        }
    }
    // Fields when building and destructuring: `Sensoren { winkel, .. }`.
    for i in 0..s.len().saturating_sub(1) {
        let type_of = types(system).iter().any(|p| s[i].is(p.0));
        if !type_of || !s[i + 1].is("{") || i > 0 && (s[i - 1].is("->") || s[i - 1].is("struct")) {
            continue;
        }
        let close = src.closing_brace(i + 1).min(s.len());
        let mut depth = 0;
        for k in i + 2..close {
            depth += i32::from(s[k].is("{") || s[k].is("("));
            depth -= i32::from(s[k].is("}") || s[k].is(")"));
            let at_start = s[k - 1].is("{") || s[k - 1].is(",");
            let Some(n) = lookup(fields(system), &s[k].text).filter(|_| depth == 0 && at_start)
            else {
                continue;
            };
            let with_value = s.get(k + 1).is_some_and(|p| p.is(":"));
            let text = if with_value { n.into() } else { format!("{n}: {}", s[k].text) };
            edits.insert(offset_of(k), (s[k].text.chars().count(), text));
        }
    }
    edits
}

/// In comments only what is clearly code: `s.winkel`, `ausrichten(`,
/// `fn thrust`, `&Sensoren`, `melde!`.
fn rename_comments(system: System, chars: &[char], t_to_e: bool, edits: &mut Edits) {
    let shades = colors(chars);
    let word = |c: char| c.is_alphanumeric() || c == '_';
    let mut i = 0;
    while i < chars.len() {
        if shades[i] != Shade::Comment || !word(chars[i]) || i > 0 && word(chars[i - 1]) {
            i += 1;
            continue;
        }
        let end = (i..chars.len()).find(|&k| !word(chars[k])).unwrap_or(chars.len());
        let name: String = chars[i..end].iter().collect();
        let prev: String = chars[i.saturating_sub(3)..i].iter().collect();
        let next_is = chars.get(end).copied();
        // After `s.` or `t.`, not in the middle of a sentence.
        let at_value = |v: char| {
            i >= 2 && chars[i - 1] == '.' && chars[i - 2] == v && (i == 2 || !word(chars[i - 3]))
        };
        let replacement = if at_value('s') || at_value('t') {
            lookup(fields(system), &name)
        } else if next_is == Some('(') || prev.ends_with("fn ") {
            lookup(functions(system), &name)
        } else if prev.ends_with('&') {
            lookup(types(system), &name)
        } else if name == "melde" && next_is == Some('!') {
            Some("report")
        } else if name.contains('_') {
            lookup(types(system), &name)
        } else if t_to_e && name == "t" && next_is == Some('.') {
            Some("e")
        } else {
            None
        };
        if let Some(replacement) = replacement {
            edits.insert(i, (end - i, replacement.into()));
        }
        i = end;
    }
}

/// The text with the English names. `Err`: a name that is in the way.
pub(crate) fn translate(system: System, text: &str) -> Result<String, String> {
    let src = SourceText::new(text);
    if let Some(name) = conflicting_name(system, &src) {
        return Err(name);
    }
    let chars: Vec<char> = text.chars().collect();
    let starts: Vec<usize> = std::iter::once(0)
        .chain(chars.iter().enumerate().filter(|&(_, &c)| c == '\n').map(|(i, _)| i + 1))
        .collect();
    let offset_of = |i: usize| starts[src.tokens[i].line - 1] + src.tokens[i].column - 1;
    let t_to_e = if system == System::Engine { params(&src) } else { Vec::new() };
    let mut edits = rename_code(system, &src, &t_to_e, offset_of);
    rename_comments(system, &chars, !t_to_e.is_empty(), &mut edits);
    let mut out = String::new();
    let mut copied = 0;
    for (from, (length, replacement)) in edits {
        out.extend(&chars[copied..from]);
        out.push_str(&replacement);
        copied = from + length;
    }
    out.extend(&chars[copied..]);
    Ok(out)
}

/// Translates if possible and appends what is missing.
fn convert(system: System, text: &str) -> String {
    append_missing(system, &translate(system, text).unwrap_or_else(|_| text.into()))
}

/// The kept versions of a name, as [`set_aside`] names them.
pub(crate) fn kept_files(folder: &Path, file: &str) -> Vec<String> {
    let starts = [format!("{file}.vorher"), format!("{file}.sicherung.vorher")];
    fs::read_dir(folder)
        .into_iter()
        .flatten()
        .filter_map(|e| e.ok()?.file_name().into_string().ok())
        .filter(|n| {
            starts.iter().filter_map(|a| n.strip_prefix(a.as_str())).any(|rest| {
                rest.is_empty()
                    || rest.strip_prefix('-').is_some_and(|number| number.parse::<u32>().is_ok())
            })
        })
        .collect()
}

/// Keeps `bytes` next to the file without ever replacing an older version.
fn set_aside(file: &Path, bytes: &[u8]) -> io::Result<()> {
    for number in 1.. {
        let mut name = file.as_os_str().to_owned();
        name.push(".vorher");
        if number > 1 {
            name.push(format!("-{number}"));
        }
        match fs::File::create_new(&name) {
            Ok(mut file) => return file.write_all(bytes),
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {
                if fs::read(&name).is_ok_and(|old| old == bytes) {
                    return Ok(());
                }
            }
            Err(e) => return Err(e),
        }
    }
    Ok(())
}

fn with_suffix(file: &Path, suffix: &str) -> std::path::PathBuf {
    let mut name = file.as_os_str().to_owned();
    name.push(suffix);
    name.into()
}

/// The unsaved text moves too. If it was based on the old file, it counts as
/// based on the new one, otherwise only a conflict would remain.
fn migrate_backup(system: System, old: &Path, edits: &Path, file: Option<&str>) -> io::Result<()> {
    let (source, target_of) = (with_suffix(old, ".sicherung"), with_suffix(edits, ".sicherung"));
    let Ok(bytes) = fs::read(&source) else { return Ok(()) };
    let Ok(json) = serde_json::from_slice::<Value>(&bytes) else { return Ok(()) };
    let (Some(base), Some(text)) = (json["basis"].as_str(), json["text"].as_str()) else {
        return Ok(());
    };
    if !target_of.exists() {
        // The backup is written in the editor's characters.
        let same = file.is_some_and(|d| crate::sanitize(d) == crate::sanitize(base));
        let base = match file {
            Some(d) if same => convert(system, d),
            _ => convert(system, base),
        };
        let content = serde_json::json!({ "basis": base, "text": convert(system, text) });
        write_atomic(&target_of, &content.to_string())?;
    }
    Ok(())
}

/// What happened to a file, for the notice.
#[derive(Default)]
struct Report {
    migrated: bool,
    edits: Vec<String>,
    problems: Vec<String>,
}

fn migrate_system(
    system: System,
    folder: &Path,
    progress: &mut Progress,
    report: &mut Report,
) -> io::Result<()> {
    let Some(old_name) = old_file(system) else { return Ok(()) };
    let name = system.chapter().file;
    let (old, edits) = (folder.join(old_name), folder.join(name));
    if edits.exists() {
        return Ok(());
    }
    let bytes = match fs::read(&old) {
        Ok(b) => Some(b),
        Err(e) if e.kind() == io::ErrorKind::NotFound => None,
        Err(e) => return Err(e),
    };
    let text = bytes.as_deref().map(String::from_utf8_lossy);
    let text = text.as_deref().filter(|t| !t.trim().is_empty());
    let Some(text) = text else {
        // Without a file there may still be unsaved text.
        return migrate_backup(system, &old, &edits, None);
    };
    // Progress first: if it breaks off after that, the next start catches up on
    // the rest, and the ship never silently steers with the sabotaged function.
    let added = missing_block(system, &translate(system, text).unwrap_or_else(|_| text.into()));
    if added.is_some() && progress[system.number()][1] {
        let mut reopened = *progress;
        reopened[system.number()][1] = false;
        save_progress(folder, &reopened)
            .map_err(|e| io::Error::new(e.kind(), format!("{PROGRESS_FILE}: {e}")))?;
        *progress = reopened;
    }
    let read_only = fs::metadata(&old)?.permissions().readonly();
    set_aside(&old, bytes.as_deref().unwrap_or_default())?;
    migrate_backup(system, &old, &edits, Some(text))?;
    if let Err(word) = translate(system, text) {
        report.problems.push(t!(
            format!(
                "{name} behält die alten Namen, denn „{word}“ benutzt du schon selbst: Benenne um."
            ),
            format!(
                "{name} keeps the old names, because you already use \"{word}\" yourself: rename it."
            )
        ));
    }
    // From here on the new file counts.
    write_atomic(&edits, &convert(system, text))?;
    report.migrated = true;
    if added.is_some() {
        report.edits.extend(added_function(system).map(|f| format!("{f} in {name}")));
    }
    // A write-protected file stays where it is.
    if !read_only {
        fs::remove_file(&old)?;
        let is_unsaved = with_suffix(&old, ".sicherung");
        if let Ok(rest) = fs::read(&is_unsaved) {
            set_aside(&is_unsaved, &rest)?;
            fs::remove_file(&is_unsaved)?;
        }
    }
    Ok(())
}

/// At startup, before the files are read. `progress` is the saved progress: if a
/// sabotaged function is added, the debugging task is open again. Returns the
/// notices for the player.
pub fn migrate(folder: &Path, progress: &mut Progress) -> Vec<String> {
    let mut report = Report::default();
    for system in System::ALL {
        if let Err(e) = migrate_system(system, folder, progress, &mut report) {
            let name = old_file(system).unwrap_or_default();
            report.problems.push(t!(
                format!("{name} nicht umgestellt ({e})."),
                format!("{name} was not converted ({e}).")
            ));
        }
    }
    let mut notices = Vec::new();
    if report.migrated {
        notices.push(
            t!(
                "Dateien und Namen sind jetzt englisch, das Alte liegt als .vorher daneben.",
                "Files and names are in English now; the old ones are kept next to them as .vorher."
            )
            .into(),
        );
    }
    if !report.edits.is_empty() {
        let added = |between| report.edits.join(between);
        notices.push(t!(
            format!("Neu ist {}, deshalb ist dort Aufgabe 2 offen.", added(" und ")),
            format!("New: {}, so task 2 is open again there.", added(" and "))
        ));
    }
    notices.extend(report.problems);
    notices
}

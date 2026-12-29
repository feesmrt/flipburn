//! Die Tafel „BORDCOMPUTER“ als reiner Text: was darauf steht, umbrochen und
//! in der Schrift so klein, dass alles hineinpasst. Gezeichnet wird in `game`.
//!
//! Die Schrift hat feste Breite ([`ZEICHEN`] je Punkt), darum steht hier schon
//! fest, wo eine Zeile endet.

use crate::{AUFGABEN, Fehler, Pruefung, Zustand};
use std::path::Path;

/// Zeichenbreite je Punkt Schriftgröße (Fira Mono).
pub const ZEICHEN: f64 = 0.6;
/// Zeilenhöhe je Punkt Schriftgröße.
pub const ZEILE: f64 = 1.25;
/// Kleiner wird die Schrift nie.
const KLEINSTE: f64 = 9.5;
/// So lange steht „GESCHAFFT“ auf der Tafel, in s.
const BANNER: f64 = 5.0;
const HINWEIS: f64 = 6.0;
/// Abstand zwischen Abschnitten je Punkt Schriftgröße.
const LUECKE: f64 = 0.45;
/// So oft wird gekürzt, bevor abgeschnitten wird.
const STUFEN: u8 = 4;

const GLUECKWUNSCH: &str = "Glückwunsch! Alle drei Aufgaben sind geschafft. Jetzt steuert dein \
                            eigener Code das Schiff: Die Tasten 5 bis 9 richten mit deinem \
                            Programm aus.";

/// Wofür eine Zeile steht; danach richtet sich die Farbe.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ton {
    Text,
    Leise,
    Titel,
    Gut,
    Warnung,
    Fehler,
    Code,
    Banner,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Zeile {
    pub text: String,
    pub ton: Ton,
    /// Anteil der Schriftgröße der Tafel.
    pub groesse: f64,
    /// Abstand nach oben je Punkt Schriftgröße.
    pub abstand: f64,
}

impl Zeile {
    /// Höhe bei dieser Schriftgröße der Tafel.
    pub fn hoehe(&self, schrift: f64) -> f64 {
        (ZEILE * self.groesse + self.abstand) * schrift
    }

    /// Breite bei dieser Schriftgröße der Tafel.
    pub fn breite(&self, schrift: f64) -> f64 {
        ZEICHEN * self.groesse * schrift * self.text.chars().count() as f64
    }
}

/// Was gerade gilt.
#[derive(Clone, Copy, Debug, Default)]
pub struct Anzeige<'a> {
    /// `None`: Es gibt keinen Bordcomputer, siehe `ordner_fehler`.
    pub zustand: Option<&'a Zustand>,
    pub ordner_fehler: Option<&'a str>,
    /// Ein übersetztes Programm ist geladen.
    pub hat_programm: bool,
    /// Winkel und Drehrate, solange die Ausrichthilfe an ist.
    pub werte: Option<(f64, f64)>,
    pub meldung: Option<&'a str>,
    pub datei: &'a str,
    /// Im Terminal steht der Code daneben: Der Fehler kommt dann zuerst, ohne
    /// Codezeile.
    pub terminal: bool,
}

/// Text in der Größe `schrift`, der in die verlangte Fläche passt.
#[derive(Clone, Debug, PartialEq)]
pub struct Satz {
    pub schrift: f64,
    pub zeilen: Vec<Zeile>,
    /// Wie stark gekürzt wurde; 0: alles steht da.
    pub gekuerzt: u8,
}

impl Satz {
    pub fn hoehe(&self) -> f64 {
        self.zeilen.iter().map(|z| z.hoehe(self.schrift)).sum()
    }
}

/// Wort und Farbe rechts neben dem Titel.
pub fn zustand_wort(zustand: Option<&Zustand>) -> (&'static str, Ton) {
    match zustand {
        Some(Zustand::Laeuft) => ("LÄUFT", Ton::Gut),
        Some(Zustand::Uebersetzt) => ("ÜBERSETZE", Ton::Warnung),
        Some(Zustand::Fehler(_)) => ("FEHLER", Ton::Fehler),
        Some(Zustand::Abgestuerzt(_)) => ("ABGESTÜRZT", Ton::Fehler),
        Some(Zustand::Fehlt(..)) | None => ("ES FEHLT ETWAS", Ton::Warnung),
    }
}

/// Programm und Argumente, die `datei` im Texteditor öffnen; `system` wie
/// [`std::env::consts::OS`]. Ohne Shell, der Pfad ist ein Argument.
pub fn oeffnen_befehl<'a>(
    system: &str,
    datei: &'a Path,
) -> (&'static str, Vec<&'a std::ffi::OsStr>) {
    let datei = datei.as_os_str();
    match system {
        "macos" => ("open", vec!["-t".as_ref(), datei]),
        "windows" => ("notepad", vec![datei]),
        _ => ("xdg-open", vec![datei]),
    }
}

/// Fortschritt und aufgedeckte Tipps der Sitzung.
#[derive(Clone, Debug, Default)]
pub struct Sitzung {
    pruefung: Pruefung,
    tipps: [usize; 3],
    /// Zuletzt geschaffte Aufgabe und Restzeit der Anzeige.
    banner: Option<(usize, f64)>,
    hinweis: Option<(String, f64)>,
}

impl Sitzung {
    /// Wie [`Pruefung::fuettere`].
    pub fn messwert(&mut self, zeit: f64, winkel: f64, drehrate: f64, hilfe_an: bool) {
        let vorher = [0, 1, 2].map(|i| self.pruefung.geschafft(i));
        self.pruefung.fuettere(zeit, winkel, drehrate, hilfe_an);
        for (i, war) in vorher.into_iter().enumerate() {
            if !war && self.pruefung.geschafft(i) {
                self.banner = Some((i, BANNER));
            }
        }
    }

    pub fn neuer_versuch(&mut self) {
        self.pruefung.neuer_versuch();
    }

    pub fn geschafft(&self, nummer: usize) -> bool {
        self.pruefung.geschafft(nummer)
    }

    /// Deckt den nächsten Tipp der offenen Aufgabe auf.
    pub fn tipp(&mut self) {
        if let Some(offen) = self.pruefung.offen() {
            self.tipps[offen] = (self.tipps[offen] + 1).min(AUFGABEN[offen].tipps.len());
        }
    }

    /// Nummer des nächsten Tipps, ab 1, falls es noch einen gibt.
    pub fn naechster_tipp(&self) -> Option<usize> {
        let offen = self.pruefung.offen()?;
        (self.tipps[offen] < AUFGABEN[offen].tipps.len()).then(|| self.tipps[offen] + 1)
    }

    /// Offene Aufgabe und wie viele ihrer Tipps aufgedeckt sind.
    pub fn aufgedeckt(&self) -> Option<(usize, usize)> {
        self.pruefung.offen().map(|n| (n, self.tipps[n]))
    }

    pub fn hinweis(&mut self, text: String) {
        self.hinweis = Some((text, HINWEIS));
    }

    /// Ein Bild später.
    pub fn weiter(&mut self, dt: f64) {
        for rest in self.banner.iter_mut().map(|b| &mut b.1) {
            *rest -= dt;
        }
        self.banner = self.banner.filter(|b| b.1 > 0.0);
        if let Some((_, rest)) = &mut self.hinweis {
            *rest -= dt;
        }
        self.hinweis = self.hinweis.take().filter(|h| h.1 > 0.0);
    }

    /// Alles unter der Titelzeile für eine Fläche von `breite` × `hoehe` bei
    /// der Wunschgröße `schrift`. `skala` ist die des übrigen HUD.
    pub fn satz(&self, a: &Anzeige, breite: f64, hoehe: f64, schrift: f64, skala: f64) -> Satz {
        // Lieber etwas kürzen als zu klein schreiben.
        let lesbar = (11.0 * skala).max(KLEINSTE);
        for stufe in 0..=STUFEN {
            let kleinste = if stufe < 2 { lesbar } else { KLEINSTE };
            let mut groesse = schrift.max(kleinste);
            loop {
                let satz = Satz {
                    schrift: groesse,
                    zeilen: self.zeilen(a, breite / (ZEICHEN * groesse), stufe),
                    gekuerzt: stufe,
                };
                if satz.hoehe() <= hoehe {
                    return satz;
                }
                if groesse <= kleinste {
                    break;
                }
                groesse = (groesse - 0.25).max(kleinste);
            }
        }
        // Winzige Fenster: unten abschneiden.
        let mut zeilen = self.zeilen(a, breite / (ZEICHEN * KLEINSTE), STUFEN);
        let mut satz = Satz { schrift: KLEINSTE, zeilen: Vec::new(), gekuerzt: STUFEN + 1 };
        let mut belegt = 0.0;
        zeilen.retain(|z| {
            belegt += z.hoehe(KLEINSTE);
            belegt <= hoehe
        });
        satz.zeilen = zeilen;
        satz
    }

    fn zeilen(&self, a: &Anzeige, spalten: f64, stufe: u8) -> Vec<Zeile> {
        let mut out = Blatt { zeilen: Vec::new(), spalten: (spalten as usize).max(10) };
        if let Some((nummer, _)) = self.banner {
            out.absatz(&format!("GESCHAFFT: {}!", AUFGABEN[nummer].titel), Ton::Banner, 1.25);
        }
        let fehler = match a.zustand {
            Some(Zustand::Fehler(f) | Zustand::Abgestuerzt(f)) => Some(f),
            _ => None,
        };
        if let Some(f) = fehler.filter(|_| a.terminal) {
            erklaere(&mut out, a, f, stufe);
            out.luecke();
        }
        if stufe < 2 {
            let haken: Vec<String> = AUFGABEN
                .iter()
                .enumerate()
                .map(|(i, a)| {
                    format!("[{}] {}", if self.geschafft(i) { "x" } else { " " }, a.titel)
                })
                .collect();
            out.teile(&haken, "  ", Ton::Leise, 1.0);
        }
        let fehlt = matches!(a.zustand, Some(Zustand::Fehlt(..)) | None);
        let offen = self.pruefung.offen();
        match offen {
            Some(n) => {
                out.luecke();
                let titel = format!("Aufgabe {} von 3: {}", n + 1, AUFGABEN[n].titel);
                out.absatz(&titel, Ton::Titel, 1.0);
                let platz_fehlt = stufe >= 3 && (fehler.is_some() || self.tipps[n] > 0);
                if !platz_fehlt && !fehlt {
                    out.absatz(AUFGABEN[n].auftrag, Ton::Text, 1.0);
                }
            }
            None => {
                out.luecke();
                out.absatz(GLUECKWUNSCH, Ton::Gut, 1.0);
            }
        }

        if !fehlt {
            out.luecke();
            self.lage(a, &mut out);
        }

        match (a.zustand, fehler) {
            (_, Some(f)) if !a.terminal => erklaere(&mut out, a, f, stufe),
            (_, Some(_)) => {}
            (Some(Zustand::Fehlt(_, befehl)), _) => {
                out.luecke();
                out.absatz(
                    "Zum Übersetzen deines Programms fehlt etwas. Gib diesen Befehl in ein \
                     Terminal ein:",
                    Ton::Text,
                    1.0,
                );
                out.code(befehl);
                out.absatz("Danach geht es hier von selbst weiter.", Ton::Leise, 1.0);
            }
            (None, _) => {
                out.luecke();
                let grund = a.ordner_fehler.unwrap_or("unbekannter Fehler");
                out.absatz(
                    "Der Ordner für dein Programm lässt sich nicht anlegen oder beschreiben. \
                     Starte das Spiel aus einem Ordner, in dem du schreiben darfst.",
                    Ton::Warnung,
                    1.0,
                );
                out.gekuerzt(grund, Ton::Leise, 0.85, 3);
            }
            _ => {
                if let Some(n) = offen {
                    let gezeigt = self.tipps[n];
                    let erster = if stufe >= 1 { gezeigt.saturating_sub(1) } else { 0 };
                    for (i, text) in AUFGABEN[n].tipps.iter().enumerate().take(gezeigt).skip(erster)
                    {
                        tipp(&mut out, i, text);
                    }
                }
            }
        }

        if let Some((hinweis, _)) = &self.hinweis {
            out.luecke();
            out.gekuerzt(hinweis, Ton::Warnung, 1.0, 3);
        }
        if !a.datei.is_empty() {
            out.luecke();
            out.pfad(a.datei, if stufe >= 4 { 1 } else { 3 });
        }
        out.zeilen
    }

    /// Messwerte, `melde!` und ob überhaupt jemand antwortet.
    fn lage(&self, a: &Anzeige, out: &mut Blatt) {
        let stumm = !a.hat_programm || matches!(a.zustand, Some(Zustand::Abgestuerzt(_)));
        match a.werte {
            Some((winkel, drehrate)) => {
                let werte =
                    [format!("s.winkel = {winkel:+.1}"), format!("s.drehrate = {drehrate:+.2}")];
                out.teile(&werte, "   ", Ton::Code, 1.0);
                if stumm {
                    out.absatz("Kein Programm antwortet: Die Düsen bleiben aus.", Ton::Fehler, 1.0);
                }
            }
            None => {
                let text = if a.terminal {
                    "Sobald du eine Richtung anklickst, stehen hier s.winkel und s.drehrate."
                } else if stumm {
                    "Noch antwortet kein Programm auf die Tasten 5 bis 9."
                } else {
                    "Drücke 5 bis 9: Dann fragt das Schiff dein Programm."
                };
                out.absatz(text, Ton::Leise, 1.0);
            }
        }
        if let Some(meldung) = a.meldung {
            out.gekuerzt(&format!("melde!: {meldung}"), Ton::Text, 1.0, 2);
        }
    }
}

fn erklaere(out: &mut Blatt, a: &Anzeige, f: &Fehler, stufe: u8) {
    out.luecke();
    let titel = match f.line {
        Some(line) => format!("Zeile {line}: {}", f.title),
        None => f.title.clone(),
    };
    out.absatz(&titel, Ton::Fehler, 1.0);
    if let Some(source) = f.source.as_ref().filter(|_| !a.terminal) {
        out.code(source);
    }
    out.absatz(&f.explanation, Ton::Text, 1.0);
    if a.hat_programm && matches!(a.zustand, Some(Zustand::Fehler(_))) {
        out.absatz("Dein letztes laufendes Programm steuert weiter.", Ton::Warnung, 1.0);
    }
    if stufe < 3 {
        out.gekuerzt(&f.original, Ton::Leise, 0.85, 2);
    }
}

/// Der letzte Tipp ist (fast) Code und steht auch so da.
fn tipp(out: &mut Blatt, nummer: usize, text: &str) {
    out.luecke();
    let marke = format!("Tipp {}: ", nummer + 1);
    if nummer < 2 {
        out.absatz(&format!("{marke}{text}"), Ton::Text, 1.0);
        return;
    }
    let (satz, code) = text.split_once("durch: ").map_or(("", text), |(s, c)| (s, c));
    let satz = if satz.is_empty() { String::new() } else { format!("{satz}durch:") };
    out.absatz(&format!("{marke}{satz}"), Ton::Text, 1.0);
    for line in code.lines() {
        out.code(line);
    }
}

struct Blatt {
    zeilen: Vec<Zeile>,
    /// Zeichen je Zeile in voller Größe.
    spalten: usize,
}

impl Blatt {
    fn breite(&self, groesse: f64) -> usize {
        (self.spalten as f64 / groesse) as usize
    }

    fn zeile(&mut self, text: String, ton: Ton, groesse: f64) {
        self.zeilen.push(Zeile { text, ton, groesse, abstand: 0.0 });
    }

    /// Die nächste Zeile beginnt mit Abstand.
    fn luecke(&mut self) {
        if !self.zeilen.is_empty() {
            self.zeilen.push(Zeile {
                text: String::new(),
                ton: Ton::Text,
                groesse: 0.0,
                abstand: LUECKE,
            });
        }
    }

    fn absatz(&mut self, text: &str, ton: Ton, groesse: f64) {
        for line in umbruch(text, self.breite(groesse)) {
            self.zeile(line, ton, groesse);
        }
    }

    /// Höchstens `zeilen` Zeilen, der Rest wird zu „...“.
    fn gekuerzt(&mut self, text: &str, ton: Ton, groesse: f64, zeilen: usize) {
        let breite = self.breite(groesse);
        let mut lines = umbruch(&text.replace(char::is_control, " "), breite);
        if lines.len() > zeilen {
            lines.truncate(zeilen);
            let last = &mut lines[zeilen - 1];
            *last = last.chars().take(breite.saturating_sub(3)).collect::<String>() + "...";
        }
        for line in lines {
            self.zeile(line, ton, groesse);
        }
    }

    /// Stücke nebeneinander, solange sie in eine Zeile passen.
    fn teile(&mut self, teile: &[String], zwischen: &str, ton: Ton, groesse: f64) {
        let breite = self.breite(groesse);
        let mut line = String::new();
        for teil in teile {
            if line.is_empty() {
                line.clone_from(teil);
            } else if line.chars().count() + zwischen.len() + teil.chars().count() <= breite {
                line = line + zwischen + teil;
            } else {
                self.zeile(std::mem::replace(&mut line, teil.clone()), ton, groesse);
            }
        }
        self.zeile(line, ton, groesse);
    }

    /// Code behält seine Einrückung; etwas zu lange Zeilen werden kleiner.
    fn code(&mut self, line: &str) {
        let line = line.replace('\t', "    ");
        let zeichen = line.chars().count().max(1);
        let groesse = (self.spalten as f64 / zeichen as f64).clamp(0.85, 1.0);
        let breite = self.breite(groesse);
        let chars: Vec<char> = line.chars().collect();
        let mut rest = &chars[..];
        loop {
            // Möglichst an einem Leerzeichen trennen.
            let schnitt = if rest.len() <= breite {
                rest.len()
            } else {
                rest[..=breite]
                    .iter()
                    .rposition(|&c| c == ' ')
                    .filter(|&p| p > breite / 2)
                    .unwrap_or(breite)
            };
            self.zeile(rest[..schnitt].iter().collect(), Ton::Code, groesse);
            rest = &rest[schnitt..];
            if rest.is_empty() {
                break;
            }
        }
    }

    /// Ein Pfad bricht an beliebiger Stelle; vom zu langen bleibt das Ende.
    fn pfad(&mut self, pfad: &str, zeilen: usize) {
        let groesse = 0.85;
        let breite = self.breite(groesse).max(4);
        let mut chars: Vec<char> = pfad.chars().collect();
        if chars.len() > zeilen * breite {
            let ende = chars.split_off(chars.len() - (zeilen * breite - 3));
            chars = "...".chars().chain(ende).collect();
        }
        for line in chars.chunks(breite) {
            self.zeile(line.iter().collect(), Ton::Leise, groesse);
        }
    }
}

/// Umbruch an Leerzeichen; längere Wörter werden geteilt.
fn umbruch(text: &str, breite: usize) -> Vec<String> {
    let breite = breite.max(1);
    let mut out = Vec::new();
    for absatz in text.lines() {
        let mut line = String::new();
        for wort in absatz.split_whitespace() {
            let mut wort: Vec<char> = wort.chars().collect();
            let belegt = line.chars().count();
            if belegt > 0 && belegt + 1 + wort.len() <= breite {
                line.push(' ');
                line.extend(wort);
                continue;
            }
            if belegt > 0 {
                out.push(std::mem::take(&mut line));
            }
            while wort.len() > breite {
                out.push(wort.drain(..breite).collect());
            }
            line.extend(wort);
        }
        if !line.is_empty() {
            out.push(line);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wraps_words_and_splits_long_ones() {
        assert_eq!(umbruch("eins zwei drei", 9), ["eins zwei", "drei"]);
        assert_eq!(umbruch("abcdefgh ij", 3), ["abc", "def", "gh", "ij"]);
        assert_eq!(umbruch("a\nb", 9), ["a", "b"]);
    }
}

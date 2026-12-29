//! Die Tafel „BORDCOMPUTER“ als reiner Text: was darauf steht, umbrochen und
//! in der Schrift so klein, dass alles hineinpasst. Gezeichnet wird in `game`.
//!
//! Die Schrift hat feste Breite ([`ZEICHEN`] je Punkt), darum steht hier schon
//! fest, wo eine Zeile endet.

use crate::{
    Fehler, Programm, Pruefung, Stand, System, Zustand,
    aufgaben::{Bremsprobe, Soll},
    programm::{aufruf, wert},
};
use mission::burn::{self, Burn, End};
use std::{collections::VecDeque, path::Path, sync::Arc};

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
/// Tempo, ab dem das Triebwerk als gezündet gilt, in m/s.
const GEZUENDET: f64 = 5.0;
/// So weit darf es über das Ziel hinausgehen, in m/s.
const DARUEBER: f64 = 2.0;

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
    /// Das gezeigte Kapitel.
    pub system: System,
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

/// Fortschritt, aufgedeckte Tipps und Meldungen der Sitzung.
#[derive(Clone, Debug, Default)]
pub struct Sitzung {
    /// Die Flugprüfung der Lageregelung, mit ihrem Fortschritt.
    pruefung: Pruefung,
    /// Fortschritt der übrigen Systeme.
    geschafft: Stand,
    tipps: [[usize; 3]; System::ANZAHL],
    /// Die zuletzt geprüften Programme.
    programme: [Option<Arc<Programm>>; System::ANZAHL],
    /// Was die festen Testwerte ergaben.
    befund: [Option<String>; System::ANZAHL],
    /// Die Rechnung stimmt, es fehlt nur noch der Flug.
    flugreif: [bool; System::ANZAHL],
    bremsprobe: Bremsprobe,
    /// Der laufende Lauf des Triebwerksprogramms.
    brennen: Option<Burn>,
    temperatur: f64,
    /// Wie der letzte Lauf ausging.
    bericht: Option<(Ton, String)>,
    /// Meldungen des Bordcomputers, die noch nicht weggeklickt sind.
    meldungen: VecDeque<&'static str>,
    /// Zuletzt geschaffte Aufgabe und Restzeit der Anzeige.
    banner: Option<((System, usize), f64)>,
    hinweis: Option<(String, f64)>,
    /// Gerade geschafft, der Kniff dazu steht noch aus.
    neu_geschafft: Vec<(System, usize)>,
}

/// Die erste Abweichung von den festen Testwerten einer Aufgabe; `Err("")`,
/// wenn das Programm gestorben ist.
fn rechne_nach(system: System, nummer: usize, programm: &Programm) -> Result<(), String> {
    let kapitel = system.kapitel();
    for fall in kapitel.aufgaben[nummer].faelle {
        let Some(ist) = programm.rufe(fall.funktion, fall.args) else {
            return Err(String::new());
        };
        let (passt, soll) = match fall.soll {
            Soll::Gleich(x) => ((ist - x).abs() <= 0.01, None),
            Soll::UnterNull => (ist < 0.0, Some("eine Zahl unter 0.0")),
            Soll::UeberNull => (ist > 0.0, Some("eine Zahl über 0.0")),
        };
        if passt {
            continue;
        }
        let art = kapitel.funktionen[fall.funktion].antwort;
        let soll = match (soll, &fall.soll) {
            (Some(text), _) => text.to_string(),
            (None, &Soll::Gleich(x)) => wert(art, x),
            _ => String::new(),
        };
        return Err(format!(
            "{} sollte {soll} liefern, dein Programm liefert {}.",
            aufruf(system, fall.funktion, fall.args),
            wert(art, ist)
        ));
    }
    Ok(())
}

/// Zahl mit Komma und einer Stelle.
fn komma(x: f64) -> String {
    format!("{x:.1}").replace('.', ",")
}

/// Wie ein Lauf ausging, mit Zahlen.
fn bericht(lauf: &Burn) -> (Ton, String) {
    let zeit = komma(lauf.seconds());
    let stand = format!("{} von {:.0} m/s", komma(lauf.gained), lauf.goal);
    let ueber = komma(lauf.over());
    let zu_weit = lauf.over() > DARUEBER;
    match lauf.end {
        Some(End::Overheat) => {
            let dabei = if zu_weit {
                format!("Da warst du schon {ueber} m/s über dem Ziel.")
            } else {
                format!("Erreicht waren {stand}.")
            };
            let text = format!("Schutzabschaltung bei 1000 °C nach {zeit} s. {dabei}");
            (Ton::Fehler, text)
        }
        _ if zu_weit => {
            let text = format!("Bei {ueber} m/s über dem Ziel abgeschaltet, erlaubt sind 2,0.");
            (Ton::Warnung, text)
        }
        Some(End::Done) => {
            let heiss = lauf.peak;
            (Ton::Gut, format!("Ziel erreicht: {stand} in {zeit} s, höchstens {heiss:.0} °C."))
        }
        _ => (Ton::Warnung, format!("Abgebrochen bei {stand} nach {zeit} s.")),
    }
}

impl Sitzung {
    /// Die nächste Zündung bekommt das weite Ziel: ab „Nicht überhitzen“.
    pub fn weites_ziel(&self) -> bool {
        !matches!(self.offen(System::Triebwerk), Some(0 | 1))
    }

    /// Einmal je Bild: der laufende Lauf, falls es einen gibt.
    pub fn brennt(&mut self, lauf: Option<Burn>, temperatur: f64) {
        (self.brennen, self.temperatur) = (lauf, temperatur);
        if let Some(lauf) = lauf {
            self.bericht = None;
            self.gezuendet(&lauf);
        }
    }

    /// Ein Lauf ist zu Ende.
    pub fn brennschluss(&mut self, lauf: &Burn) {
        let system = System::Triebwerk;
        self.brennen = None;
        self.bericht = Some(bericht(lauf));
        self.gezuendet(lauf);
        if lauf.end != Some(End::Done) || lauf.over() > DARUEBER {
            return;
        }
        match self.offen(system) {
            Some(1) => self.loese(system, 1),
            // Nur, wer das weite Ziel hatte.
            Some(2) if lauf.long => self.loese(system, 2),
            _ => {}
        }
    }

    fn gezuendet(&mut self, lauf: &Burn) {
        let system = System::Triebwerk;
        if self.frei(system) && self.offen(system) == Some(0) && lauf.gained >= GEZUENDET {
            self.loese(system, 0);
        }
    }

    /// Mit gespeichertem Fortschritt; der Bordcomputer meldet sich zum offenen
    /// Kapitel.
    pub fn mit_stand(stand: Stand) -> Self {
        let pruefung = Pruefung::mit(stand[System::Lageregelung.nummer()]);
        let mut sitzung = Self { pruefung, geschafft: stand, ..Self::default() };
        let system = sitzung.aktuell();
        if !sitzung.fertig(system) {
            sitzung.meldungen.push_back(system.kapitel().beginn);
        }
        sitzung
    }

    pub fn stand(&self) -> Stand {
        let mut stand = self.geschafft;
        stand[System::Lageregelung.nummer()] = self.pruefung.stand();
        stand
    }

    pub fn geschafft_in(&self, system: System, nummer: usize) -> bool {
        self.stand()[system.nummer()].get(nummer).copied().unwrap_or(false)
    }

    /// Eine Aufgabe der Lageregelung.
    pub fn geschafft(&self, nummer: usize) -> bool {
        self.pruefung.geschafft(nummer)
    }

    /// Die erste offene Aufgabe des Systems.
    pub fn offen(&self, system: System) -> Option<usize> {
        self.stand()[system.nummer()].iter().position(|&g| !g)
    }

    pub fn fertig(&self, system: System) -> bool {
        self.offen(system).is_none()
    }

    /// Alle Kapitel davor sind geschafft.
    pub fn frei(&self, system: System) -> bool {
        System::ALLE.into_iter().take(system.nummer()).all(|s| self.fertig(s))
    }

    /// Das erste nicht geschaffte Kapitel, am Ende das letzte.
    pub fn aktuell(&self) -> System {
        let letztes = System::ALLE[System::ANZAHL - 1];
        System::ALLE.into_iter().find(|&s| !self.fertig(s)).unwrap_or(letztes)
    }

    /// Ein neu geladenes Programm: sofort nachrechnen.
    pub fn pruefe(&mut self, programm: Arc<Programm>) {
        let system = programm.system();
        self.programme[system.nummer()] = Some(programm);
        if system == System::Triebwerk {
            self.bericht = None;
        }
        if system == System::Handsteuerung {
            self.bremsprobe = Bremsprobe::default();
        }
        self.rechne(system);
    }

    /// Die Aufgaben der Reihe nach, bis eine nicht gelingt. Geschaffte bleiben
    /// geschafft, auch wenn der Code nicht mehr stimmt; das steht dann da.
    fn rechne(&mut self, system: System) {
        let s = system.nummer();
        (self.befund[s], self.flugreif[s]) = (None, false);
        let Some(programm) = self.programme[s].clone() else { return };
        for (n, aufgabe) in system.kapitel().aufgaben.iter().enumerate() {
            // Die Lageregelung wird nur im Flug geprüft.
            if aufgabe.faelle.is_empty() {
                break;
            }
            let ergebnis = rechne_nach(system, n, &programm);
            if self.geschafft_in(system, n) {
                if let Err(text) = ergebnis
                    && !text.is_empty()
                {
                    self.befund[s].get_or_insert(format!("Achtung: {text}"));
                }
                continue;
            }
            match ergebnis {
                Err(text) => {
                    self.befund[s] = Some(text).filter(|t| !t.is_empty());
                    break;
                }
                Ok(()) if aufgabe.flug => {
                    self.flugreif[s] = true;
                    break;
                }
                Ok(()) => self.loese(system, n),
            }
        }
    }

    fn loese(&mut self, system: System, nummer: usize) {
        self.geschafft[system.nummer()][nummer] = true;
        self.gefeiert(system, nummer);
    }

    /// Banner und, am Ende eines Kapitels, die Meldungen.
    fn gefeiert(&mut self, system: System, nummer: usize) {
        self.banner = Some(((system, nummer), BANNER));
        self.neu_geschafft.push((system, nummer));
        if self.fertig(system) {
            // Der Anfang ist dann überholt, auch wenn ihn niemand weggeklickt hat.
            self.meldungen.retain(|&m| m != system.kapitel().beginn);
            self.meldungen.push_back(system.kapitel().ende);
            if let Some(&next) = System::ALLE.get(system.nummer() + 1)
                && !self.fertig(next)
            {
                self.meldungen.push_back(next.kapitel().beginn);
            }
        }
    }

    /// Wie [`Pruefung::fuettere`].
    pub fn messwert(&mut self, zeit: f64, winkel: f64, drehrate: f64, hilfe_an: bool) {
        let vorher = self.pruefung.stand();
        self.pruefung.fuettere(zeit, winkel, drehrate, hilfe_an);
        for (i, war) in vorher.into_iter().enumerate() {
            if !war && self.pruefung.geschafft(i) {
                self.gefeiert(System::Lageregelung, i);
            }
        }
    }

    /// Ein Messwert zur Handsteuerung: Flugzeit in s, Drehrate in °/s, ob H an
    /// ist und ob eine Drehtaste gehalten wird.
    pub fn flug(&mut self, zeit: f64, drehung: f64, halten: bool, taste: bool) {
        let system = System::Handsteuerung;
        let Some(n) = self.offen(system) else { return };
        if !self.flugreif[system.nummer()] || !system.kapitel().aufgaben[n].flug {
            return;
        }
        if self.bremsprobe.fuettere(zeit, drehung, halten, taste) {
            self.loese(system, n);
            self.rechne(system);
        }
    }

    pub fn neuer_versuch(&mut self) {
        self.pruefung.neuer_versuch();
        self.bremsprobe = Bremsprobe::default();
        (self.brennen, self.bericht) = (None, None);
    }

    /// Deckt den nächsten Tipp der offenen Aufgabe auf.
    pub fn tipp(&mut self, system: System) {
        if let Some(offen) = self.offen(system) {
            let tipps = &mut self.tipps[system.nummer()][offen];
            *tipps = (*tipps + 1).min(system.kapitel().aufgaben[offen].tipps.len());
        }
    }

    /// Nummer des nächsten Tipps, ab 1, falls es noch einen gibt.
    pub fn naechster_tipp(&self, system: System) -> Option<usize> {
        let (offen, gezeigt) = self.aufgedeckt(system)?;
        (gezeigt < system.kapitel().aufgaben[offen].tipps.len()).then(|| gezeigt + 1)
    }

    /// Seit dem letzten Aufruf Geschafftes, der Reihe nach.
    pub fn nimm_geschafft(&mut self) -> Vec<(System, usize)> {
        std::mem::take(&mut self.neu_geschafft)
    }

    /// Offene Aufgabe und wie viele ihrer Tipps aufgedeckt sind.
    pub fn aufgedeckt(&self, system: System) -> Option<(usize, usize)> {
        self.offen(system).map(|n| (n, self.tipps[system.nummer()][n]))
    }

    /// Die älteste Meldung des Bordcomputers, die noch dasteht.
    pub fn meldung(&self) -> Option<&'static str> {
        self.meldungen.front().copied()
    }

    /// Weggeklickt.
    pub fn verstanden(&mut self) {
        self.meldungen.pop_front();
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
        let system = a.system;
        let kapitel = system.kapitel();
        let aufgaben = kapitel.aufgaben;
        if let Some(((s, nummer), _)) = self.banner {
            let titel = s.kapitel().aufgaben[nummer].titel;
            out.absatz(&format!("GESCHAFFT: {titel}!"), Ton::Banner, 1.25);
            if !a.terminal && stufe < 2 {
                out.absatz("Dazu gibt es einen Kniff: Punkt (.) zeigt ihn.", Ton::Leise, 1.0);
            }
        }
        let fehler = match a.zustand {
            Some(Zustand::Fehler(f) | Zustand::Abgestuerzt(f)) => Some(f),
            _ => None,
        };
        if let Some(f) = fehler.filter(|_| a.terminal) {
            erklaere(&mut out, a, f, stufe);
            out.luecke();
        }
        if stufe < 3 {
            out.luecke();
            let titel = format!("Kapitel {}: {}", system.nummer() + 1, kapitel.name);
            out.absatz(&titel, Ton::Titel, 1.0);
        }
        if stufe < 2 {
            let haken: Vec<String> = aufgaben
                .iter()
                .enumerate()
                .map(|(i, a)| {
                    let haken = if self.geschafft_in(system, i) { "x" } else { " " };
                    format!("[{haken}] {}", a.titel)
                })
                .collect();
            out.teile(&haken, "  ", Ton::Leise, 1.0);
        }
        let fehlt = matches!(a.zustand, Some(Zustand::Fehlt(..)) | None);
        let offen = self.offen(system);
        match offen {
            Some(n) => {
                out.luecke();
                let titel = format!("Aufgabe {} von 3: {}", n + 1, aufgaben[n].titel);
                out.absatz(&titel, Ton::Titel, 1.0);
                let platz_fehlt =
                    stufe >= 3 && (fehler.is_some() || self.tipps[system.nummer()][n] > 0);
                if !platz_fehlt && !fehlt {
                    out.absatz(aufgaben[n].auftrag, Ton::Text, 1.0);
                }
            }
            None => {
                out.luecke();
                out.absatz(kapitel.geschafft, Ton::Gut, 1.0);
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
                    let gezeigt = self.tipps[system.nummer()][n];
                    let erster = if stufe >= 1 { gezeigt.saturating_sub(1) } else { 0 };
                    for (i, text) in aufgaben[n].tipps.iter().enumerate().take(gezeigt).skip(erster)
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

    /// Messwerte bzw. Ergebnis der Testwerte, `melde!` und ob überhaupt
    /// jemand antwortet.
    fn lage(&self, a: &Anzeige, out: &mut Blatt) {
        if a.system == System::Triebwerk {
            self.triebwerk(a, out);
            return;
        }
        if a.system != System::Lageregelung {
            let s = a.system.nummer();
            if let Some(befund) = &self.befund[s] {
                out.absatz(befund, Ton::Warnung, 1.0);
            } else if self.flugreif[s] {
                out.absatz("Die Rechnung stimmt. Jetzt im Flug: Esc, A, dann H.", Ton::Gut, 1.0);
            }
            if let Some(meldung) = a.meldung {
                out.gekuerzt(&format!("melde!: {meldung}"), Ton::Text, 1.0, 2);
            }
            return;
        }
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

impl Sitzung {
    /// Die Werte während des Brennens, danach wie es ausging.
    fn triebwerk(&self, a: &Anzeige, out: &mut Blatt) {
        let stumm = !a.hat_programm || matches!(a.zustand, Some(Zustand::Abgestuerzt(_)));
        if let Some(lauf) = self.brennen {
            let werte = [
                format!("t.tempo = {:.1}", lauf.gained),
                format!("t.ziel = {:.0}", lauf.goal),
                format!("t.temperatur = {:.0}", self.temperatur),
            ];
            out.teile(&werte, "   ", Ton::Code, 1.0);
            if stumm {
                let text = "Kein Programm antwortet: Das Triebwerk bleibt aus.";
                out.absatz(text, Ton::Fehler, 1.0);
            } else if lauf.over() > DARUEBER {
                let text =
                    format!("Schon {} m/s über dem Ziel. Komma bricht ab.", komma(lauf.over()));
                out.absatz(&text, Ton::Warnung, 1.0);
            } else if lauf.thrust == 0.0 && lauf.gained < lauf.goal && lauf.peak < burn::WARM {
                let text = "Dein Programm gibt gerade keinen Schub. Komma bricht ab.";
                out.absatz(text, Ton::Warnung, 1.0);
            }
        } else if let Some((ton, text)) = &self.bericht {
            out.absatz(text, *ton, 1.0);
        } else if stumm {
            out.absatz("Noch antwortet kein Programm auf Komma.", Ton::Leise, 1.0);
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
        let tut = if a.system == System::Lageregelung { "steuert" } else { "läuft" };
        let text = format!("Dein letztes laufendes Programm {tut} weiter.");
        out.absatz(&text, Ton::Warnung, 1.0);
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
        for stueck in code_umbruch(&line, self.breite(groesse)) {
            self.zeile(stueck, Ton::Code, groesse);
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

/// Eine Codezeile in Stücke von höchstens `breite` Zeichen, mit Einrückung.
pub(crate) fn code_umbruch(line: &str, breite: usize) -> Vec<String> {
    let breite = breite.max(1);
    let chars: Vec<char> = line.chars().collect();
    let mut rest = &chars[..];
    let mut out = Vec::new();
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
        out.push(rest[..schnitt].iter().collect());
        rest = &rest[schnitt..];
        if rest.is_empty() {
            return out;
        }
    }
}

/// Umbruch an Leerzeichen; längere Wörter werden geteilt.
pub(crate) fn umbruch(text: &str, breite: usize) -> Vec<String> {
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

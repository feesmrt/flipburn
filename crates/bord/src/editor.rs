//! Der Text im Bordterminal: Cursor, Auswahl, Rückgängig, Umbruch und Rollen.
//! Ohne Engine; gezeichnet wird in `game`.
//!
//! Gerechnet wird in Zeichen (`char`), nicht in Bytes, so wird kein Umlaut
//! zerschnitten. Lange Zeilen werden umbrochen statt waagrecht gerollt: Die
//! Kommentare der Vorlage bleiben so auch im schmalen Fenster ganz lesbar.

use crate::farben::{Farbe, farben};

/// Mehr Zeichen nimmt Tippen und Einfügen nicht an.
pub const HOECHSTENS: usize = 100_000;
const STUFE: usize = 4;
const SCHRITTE: usize = 500;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Bewegung {
    Links,
    Rechts,
    WortLinks,
    WortRechts,
    Hoch,
    Runter,
    SeiteHoch,
    SeiteRunter,
    /// Erst zur Einrückung, dann ganz an den Anfang.
    Pos1,
    Ende,
    Anfang,
    Schluss,
}

/// Wie viel das Löschen mitnimmt.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Umfang {
    Zeichen,
    Wort,
    Zeile,
}

/// Womit sich ein Schritt zum Rückgängigmachen verlängern lässt.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Art {
    Tippen,
    Zurueck,
    Entfernen,
    Einzeln,
}

#[derive(Clone, Debug)]
struct Schritt {
    bei: usize,
    weg: Vec<char>,
    neu: Vec<char>,
    /// Cursor und Anker davor und danach.
    davor: (usize, usize),
    danach: (usize, usize),
    art: Art,
}

/// Eine Bildschirmzeile: das Stück `von..bis` des Texts, um `einzug` Spalten
/// eingerückt.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Reihe {
    /// Zeilennummer ab 0.
    pub zeile: usize,
    pub von: usize,
    pub bis: usize,
    pub einzug: usize,
    /// Erste bzw. letzte Reihe ihrer Zeile.
    pub erste: bool,
    pub letzte: bool,
}

#[derive(Clone, Debug)]
struct Marke {
    /// Stand, zu dem die Fehlerzeile gehört.
    quelle: Vec<char>,
    zeile: usize,
    /// Beginn der Zeile im jetzigen Text; `None`: dort wurde geändert.
    beginn: Option<usize>,
}

#[derive(Clone, Debug)]
pub struct Editor {
    text: Vec<char>,
    cursor: usize,
    anker: usize,
    zurueck: Vec<Schritt>,
    vor: Vec<Schritt>,
    /// Der letzte Schritt darf noch wachsen.
    offen: bool,
    /// Wunschspalte beim Hoch- und Runtergehen.
    spalte: Option<usize>,
    breite: usize,
    hoehe: usize,
    oben: usize,
    reihen: Vec<Reihe>,
    farben: Vec<Farbe>,
    marke: Option<Marke>,
    stand: u64,
    /// Beim nächsten Festlegen der Größe steht der Cursor im unteren Drittel.
    mittig: bool,
}

/// Macht Eingefügtes harmlos: nur `\n` als Zeilenende, keine Tabs und
/// Steuerzeichen.
pub fn saeubern(text: &str) -> Vec<char> {
    let mut out = Vec::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\r' => {
                if chars.peek() != Some(&'\n') {
                    out.push('\n');
                }
            }
            '\n' => out.push('\n'),
            '\t' => out.extend([' '; STUFE]),
            // Geschütztes Leerzeichen: sieht gleich aus, Rust mag es nicht.
            '\u{a0}' => out.push(' '),
            '\u{feff}' | '\u{f700}'..='\u{f8ff}' => {}
            c if c.is_control() => {}
            c => out.push(c),
        }
    }
    out
}

fn wortzeichen(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// Teilt eine Zeile in Reihen von höchstens `breite` Spalten.
fn umbrechen(zeile: &[char], breite: usize) -> Vec<(usize, usize, usize)> {
    let breite = breite.max(8);
    let rand = zeile.iter().take_while(|&&c| c == ' ').count().min(breite / 2);
    let mut out = Vec::new();
    let mut von = 0;
    loop {
        let einzug = if von == 0 { 0 } else { rand };
        let platz = breite - einzug;
        if zeile.len() - von <= platz {
            out.push((von, zeile.len(), einzug));
            return out;
        }
        // Möglichst hinter einem Leerzeichen trennen.
        let bis = (von + platz / 2 + 1..=von + platz)
            .rev()
            .find(|&k| zeile[k - 1] == ' ')
            .unwrap_or(von + platz);
        out.push((von, bis, einzug));
        von = bis;
    }
}

impl Editor {
    pub fn neu(text: &str) -> Self {
        let mut editor = Self {
            text: saeubern(text),
            cursor: 0,
            anker: 0,
            zurueck: Vec::new(),
            vor: Vec::new(),
            offen: false,
            spalte: None,
            breite: 80,
            hoehe: 20,
            oben: 0,
            reihen: Vec::new(),
            farben: Vec::new(),
            marke: None,
            stand: 0,
            mittig: false,
        };
        editor.ordnen();
        editor
    }

    pub fn text(&self) -> String {
        self.text.iter().collect()
    }

    pub fn zeichen(&self) -> &[char] {
        &self.text
    }

    /// Eine Farbe je Zeichen.
    pub fn farben(&self) -> &[Farbe] {
        &self.farben
    }

    /// Zählt jede Änderung des Texts und des Umbruchs.
    pub fn stand(&self) -> u64 {
        self.stand
    }

    pub fn cursor(&self) -> usize {
        self.cursor
    }

    /// Markierter Bereich.
    pub fn auswahl(&self) -> Option<(usize, usize)> {
        (self.cursor != self.anker)
            .then(|| (self.cursor.min(self.anker), self.cursor.max(self.anker)))
    }

    pub fn reihen(&self) -> &[Reihe] {
        &self.reihen
    }

    /// Oberste sichtbare Reihe.
    pub fn oben(&self) -> usize {
        self.oben
    }

    pub fn zeilen(&self) -> usize {
        self.reihen.last().map_or(1, |r| r.zeile + 1)
    }

    /// Reihe und Spalte einer Textstelle.
    pub fn lage(&self, stelle: usize) -> (usize, usize) {
        let i = self.reihen.partition_point(|r| r.von <= stelle).saturating_sub(1);
        let r = self.reihen[i];
        (i, r.einzug + stelle.saturating_sub(r.von).min(r.bis - r.von))
    }

    /// Textstelle zu Reihe und Spalte, auch außerhalb.
    pub fn stelle(&self, reihe: usize, spalte: usize) -> usize {
        let Some(r) = self.reihen.get(reihe) else { return self.text.len() };
        // Das Ende einer umbrochenen Reihe gehört schon zur nächsten.
        let ende = if r.letzte { r.bis } else { r.bis.saturating_sub(1).max(r.von) };
        (r.von + spalte.saturating_sub(r.einzug)).min(ende)
    }

    /// Größe des sichtbaren Felds in Spalten und Reihen.
    pub fn ansicht(&mut self, breite: usize, hoehe: usize) {
        if (breite, hoehe.max(1)) != (self.breite, self.hoehe) || self.mittig {
            self.breite = breite;
            self.hoehe = hoehe.max(1);
            self.ordnen();
            if std::mem::take(&mut self.mittig) {
                self.oben = 0;
                self.zeige_zeile(self.lage(self.cursor).0);
            }
            self.zeige_cursor();
        }
    }

    /// Rollt, falls nötig, so dass die Reihe mit etwas Nachlauf zu sehen ist.
    fn zeige_zeile(&mut self, reihe: usize) {
        if !(self.oben..self.oben + self.hoehe).contains(&reihe) {
            self.oben = reihe.saturating_sub(self.hoehe * 2 / 3);
            self.rollen(0);
        }
    }

    /// Holt eine Zeile (ab 0) ins Bild, ohne den Cursor zu bewegen.
    pub fn zeige(&mut self, zeile: usize) {
        let reihe = self.reihen.partition_point(|r| r.zeile < zeile);
        self.zeige_zeile(reihe.min(self.reihen.len() - 1));
    }

    /// Setzt den Cursor an das Ende der letzten Zeile im Rumpf der Funktion,
    /// die der Spieler schreiben soll.
    pub fn in_die_funktion(&mut self) {
        let text = self.text();
        let funktion = |l: &str| l.contains("fn ausrichten") || l.contains("fn schub(");
        let Some(kopf) = text.lines().position(funktion) else { return };
        // Die erste `}` ganz links danach schließt sie.
        let Some(ende) = text.lines().skip(kopf + 1).position(|l| l.starts_with('}')) else {
            return;
        };
        let davor: usize = text.lines().take(kopf + 1 + ende).map(|l| l.chars().count() + 1).sum();
        self.setze(davor.saturating_sub(1), false);
        self.mittig = true;
    }

    /// Mit dem Mausrad: der Cursor bleibt, wo er ist.
    pub fn rollen(&mut self, reihen: isize) {
        let letzte = self.reihen.len().saturating_sub(self.hoehe);
        self.oben = self.oben.saturating_add_signed(reihen).min(letzte);
    }

    fn zeige_cursor(&mut self) {
        let (reihe, _) = self.lage(self.cursor);
        self.oben = self.oben.min(reihe).max((reihe + 1).saturating_sub(self.hoehe));
        self.oben = self.oben.min(self.reihen.len().saturating_sub(self.hoehe));
    }

    fn ordnen(&mut self) {
        self.reihen.clear();
        let mut beginn = 0;
        for (zeile, inhalt) in self.text.split(|&c| c == '\n').enumerate() {
            let stuecke = umbrechen(inhalt, self.breite);
            let letzte = stuecke.len() - 1;
            for (i, (von, bis, einzug)) in stuecke.into_iter().enumerate() {
                self.reihen.push(Reihe {
                    zeile,
                    von: beginn + von,
                    bis: beginn + bis,
                    einzug,
                    erste: i == 0,
                    letzte: i == letzte,
                });
            }
            beginn += inhalt.len() + 1;
        }
        self.farben = farben(&self.text);
        self.stand += 1;
    }

    fn zeilenanfang(&self, stelle: usize) -> usize {
        self.text[..stelle].iter().rposition(|&c| c == '\n').map_or(0, |i| i + 1)
    }

    fn zeilenende(&self, stelle: usize) -> usize {
        self.text[stelle..].iter().position(|&c| c == '\n').map_or(self.text.len(), |i| stelle + i)
    }

    /// Leerzeichen am Anfang der Zeile, die bei `anfang` beginnt.
    fn einzug(&self, anfang: usize) -> usize {
        self.text[anfang..].iter().take_while(|&&c| c == ' ').count()
    }

    fn wort_links(&self, mut i: usize) -> usize {
        while i > 0 && !wortzeichen(self.text[i - 1]) {
            i -= 1;
        }
        while i > 0 && wortzeichen(self.text[i - 1]) {
            i -= 1;
        }
        i
    }

    fn wort_rechts(&self, mut i: usize) -> usize {
        let n = self.text.len();
        while i < n && !wortzeichen(self.text[i]) {
            i += 1;
        }
        while i < n && wortzeichen(self.text[i]) {
            i += 1;
        }
        i
    }

    fn setze(&mut self, cursor: usize, waehlen: bool) {
        self.cursor = cursor.min(self.text.len());
        if !waehlen {
            self.anker = self.cursor;
        }
        self.offen = false;
    }

    pub fn bewege(&mut self, wohin: Bewegung, waehlen: bool) {
        use Bewegung::*;
        let senkrecht = matches!(wohin, Hoch | Runter | SeiteHoch | SeiteRunter);
        let c = self.cursor;
        let ziel = match (wohin, self.auswahl()) {
            (Links, Some((von, _))) if !waehlen => von,
            (Rechts, Some((_, bis))) if !waehlen => bis,
            (Links, _) => c.saturating_sub(1),
            (Rechts, _) => c + 1,
            (WortLinks, _) => self.wort_links(c),
            (WortRechts, _) => self.wort_rechts(c),
            (Pos1, _) => {
                let anfang = self.zeilenanfang(c);
                let text = anfang + self.einzug(anfang);
                if c == text { anfang } else { text }
            }
            (Ende, _) => self.zeilenende(c),
            (Anfang, _) => 0,
            (Schluss, _) => self.text.len(),
            (Hoch | Runter | SeiteHoch | SeiteRunter, _) => {
                let (reihe, spalte) = self.lage(c);
                let spalte = *self.spalte.get_or_insert(spalte);
                let seite = self.hoehe.saturating_sub(1).max(1) as isize;
                let weit = match wohin {
                    Hoch => -1,
                    Runter => 1,
                    SeiteHoch => -seite,
                    _ => seite,
                };
                if matches!(wohin, SeiteHoch | SeiteRunter) {
                    self.rollen(weit);
                }
                match reihe.checked_add_signed(weit) {
                    None => 0,
                    Some(r) if r >= self.reihen.len() => self.text.len(),
                    Some(r) => self.stelle(r, spalte),
                }
            }
        };
        if !senkrecht {
            self.spalte = None;
        }
        self.setze(ziel, waehlen);
        self.zeige_cursor();
    }

    /// Mausklick auf Reihe (ab 0 im ganzen Text) und Spalte.
    pub fn klick(&mut self, reihe: usize, spalte: usize, waehlen: bool) {
        let ziel = self.stelle(reihe, spalte);
        self.spalte = None;
        self.setze(ziel, waehlen);
        self.zeige_cursor();
    }

    /// Doppelklick: das Wort bzw. das einzelne Zeichen unter der Maus.
    pub fn wort_waehlen(&mut self, reihe: usize, spalte: usize) {
        let i = self.stelle(reihe, spalte);
        let passt = |k: usize| self.text.get(k).is_some_and(|&c| wortzeichen(c));
        let (mut von, mut bis) = (i, i);
        if passt(i) || i > 0 && passt(i - 1) {
            while von > 0 && passt(von - 1) {
                von -= 1;
            }
            while passt(bis) {
                bis += 1;
            }
        } else if self.text.get(i).is_some_and(|&c| c != '\n') {
            bis += 1;
        }
        (self.anker, self.cursor, self.offen) = (von, bis, false);
    }

    pub fn alles(&mut self) {
        (self.anker, self.cursor, self.offen) = (0, self.text.len(), false);
    }

    /// Jede Änderung läuft hier durch.
    fn anwenden(&mut self, bei: usize, weg: usize, neu: &[char]) -> Vec<char> {
        let beginn = self.marke.as_ref().and_then(|m| m.beginn);
        // Wo die markierte Zeile danach beginnt, falls sie unberührt bleibt.
        let danach = beginn.and_then(|beginn| {
            let ende = self.zeilenende(beginn);
            if bei > ende || bei == ende && weg == 0 && neu.first() == Some(&'\n') {
                Some(beginn)
            } else {
                (bei + weg <= beginn).then(|| beginn - weg + neu.len())
            }
        });
        let entfernt = self.text.splice(bei..bei + weg, neu.iter().copied()).collect();
        if let Some(m) = &mut self.marke {
            // Die Zeile muss noch für sich allein beginnen.
            m.beginn = danach.filter(|&b| b == 0 || self.text.get(b - 1) == Some(&'\n'));
        }
        entfernt
    }

    /// Ersetzt `von..bis` und setzt danach Cursor und Anker.
    fn ersetze(&mut self, von: usize, bis: usize, neu: &[char], danach: (usize, usize), art: Art) {
        if von == bis && neu.is_empty() {
            return;
        }
        let davor = (self.cursor, self.anker);
        let weg = self.anwenden(von, bis - von, neu);
        (self.cursor, self.anker) = danach;
        self.vor.clear();
        self.spalte = None;
        let angehaengt = self.offen
            && self.zurueck.last_mut().is_some_and(|s| {
                if s.art != art || s.danach != davor {
                    return false;
                }
                match art {
                    // Ein neues Wort ist ein neuer Schritt.
                    Art::Tippen
                        if weg.is_empty()
                            && s.bei + s.neu.len() == von
                            && !(s.neu.last() == Some(&' ') && neu != [' ']) =>
                    {
                        s.neu.extend_from_slice(neu);
                    }
                    Art::Zurueck if von + weg.len() == s.bei => {
                        s.bei = von;
                        s.weg.splice(0..0, weg.iter().copied());
                    }
                    Art::Entfernen if von == s.bei => s.weg.extend_from_slice(&weg),
                    _ => return false,
                }
                s.danach = danach;
                true
            });
        if !angehaengt {
            self.zurueck.push(Schritt { bei: von, weg, neu: neu.to_vec(), davor, danach, art });
            if self.zurueck.len() > SCHRITTE {
                self.zurueck.remove(0);
            }
        }
        self.offen = art != Art::Einzeln;
        self.ordnen();
        self.zeige_cursor();
    }

    /// Ersetzt die Auswahl (oder nichts) und steht danach dahinter.
    fn schreibe(&mut self, neu: &[char], art: Art) {
        let (von, bis) = self.auswahl().unwrap_or((self.cursor, self.cursor));
        let frei = HOECHSTENS.saturating_sub(self.text.len() - (bis - von));
        let neu = &neu[..neu.len().min(frei)];
        let ziel = von + neu.len();
        self.ersetze(von, bis, neu, (ziel, ziel), art);
    }

    /// Getippte Zeichen.
    pub fn tippe(&mut self, text: &str) {
        let neu = saeubern(text);
        if neu.is_empty() {
            return;
        }
        if neu == ['}'] && self.auswahl().is_none() && self.ausruecken_vor_klammer() {
            return;
        }
        let art = if neu.len() == 1 && neu[0] != '\n' && self.auswahl().is_none() {
            Art::Tippen
        } else {
            Art::Einzeln
        };
        self.schreibe(&neu, art);
    }

    /// Eine `}` am Zeilenanfang rückt auf die Höhe ihrer `{`.
    fn ausruecken_vor_klammer(&mut self) -> bool {
        let anfang = self.zeilenanfang(self.cursor);
        if self.text[anfang..self.cursor].iter().any(|&c| c != ' ') {
            return false;
        }
        let mut tiefe = 0;
        let offen = (0..anfang).rev().find(|&i| {
            if matches!(self.farben[i], Farbe::Kommentar | Farbe::Zeichenkette) {
                return false;
            }
            match self.text[i] {
                '}' => tiefe += 1,
                '{' if tiefe == 0 => return true,
                '{' => tiefe -= 1,
                _ => {}
            }
            false
        });
        let Some(offen) = offen else { return false };
        let soll = self.einzug(self.zeilenanfang(offen));
        if soll >= self.cursor - anfang {
            return false;
        }
        let ziel = anfang + soll + 1;
        self.ersetze(anfang + soll, self.cursor, &['}'], (ziel, ziel), Art::Einzeln);
        true
    }

    /// Neue Zeile, so weit eingerückt wie die vorige, nach `{` eine Stufe mehr.
    pub fn neue_zeile(&mut self) {
        let (von, bis) = self.auswahl().unwrap_or((self.cursor, self.cursor));
        let anfang = self.zeilenanfang(von);
        let davor = &self.text[anfang..von];
        let basis = davor.iter().take_while(|&&c| c == ' ').count();
        let oeffnet = davor.iter().rev().find(|&&c| c != ' ') == Some(&'{');
        // Leerzeichen hinter dem Cursor gehen in der Einrückung auf.
        let rest = bis + self.text[bis..].iter().take_while(|&&c| c == ' ').count();
        let schliesst = self.text.get(rest) == Some(&'}');
        let tiefe = if oeffnet {
            basis + STUFE
        } else if schliesst {
            basis.saturating_sub(STUFE)
        } else {
            basis
        };
        let mut neu = vec!['\n'];
        neu.extend(std::iter::repeat_n(' ', tiefe));
        let ziel = von + neu.len();
        if oeffnet && schliesst {
            neu.push('\n');
            neu.extend(std::iter::repeat_n(' ', basis));
        }
        if self.text.len() + neu.len() <= HOECHSTENS {
            self.ersetze(von, rest, &neu, (ziel, ziel), Art::Einzeln);
        }
    }

    pub fn loesche_zurueck(&mut self, umfang: Umfang) {
        if let Some((von, bis)) = self.auswahl() {
            return self.ersetze(von, bis, &[], (von, von), Art::Einzeln);
        }
        let c = self.cursor;
        let anfang = self.zeilenanfang(c);
        let von = match umfang {
            Umfang::Zeichen => {
                let spalte = c - anfang;
                // In der Einrückung eine ganze Stufe.
                if spalte > 0 && self.text[anfang..c].iter().all(|&z| z == ' ') {
                    anfang + (spalte - 1) / STUFE * STUFE
                } else {
                    c.saturating_sub(1)
                }
            }
            Umfang::Wort => self.wort_links(c),
            Umfang::Zeile if c > anfang => anfang,
            Umfang::Zeile => c.saturating_sub(1),
        };
        let art = if umfang == Umfang::Zeichen { Art::Zurueck } else { Art::Einzeln };
        self.ersetze(von, c, &[], (von, von), art);
    }

    pub fn entferne(&mut self, umfang: Umfang) {
        if let Some((von, bis)) = self.auswahl() {
            return self.ersetze(von, bis, &[], (von, von), Art::Einzeln);
        }
        let c = self.cursor;
        let bis = match umfang {
            Umfang::Zeichen => (c + 1).min(self.text.len()),
            Umfang::Wort => self.wort_rechts(c),
            Umfang::Zeile => self.zeilenende(c).max((c + 1).min(self.text.len())),
        };
        let art = if umfang == Umfang::Zeichen { Art::Entfernen } else { Art::Einzeln };
        self.ersetze(c, bis, &[], (c, c), art);
    }

    /// Anfang und Ende der Zeilen, die die Auswahl berührt.
    fn block(&self) -> (usize, usize) {
        let (von, mut bis) = self.auswahl().unwrap_or((self.cursor, self.cursor));
        // Wer bis an den Zeilenanfang zieht, meint die Zeile nicht mehr.
        if bis > von && self.text[bis - 1] == '\n' {
            bis -= 1;
        }
        (self.zeilenanfang(von), self.zeilenende(bis))
    }

    /// Ändert jede Zeile der Auswahl; `aendern` liefert für eine Zeile die
    /// Stelle, wie viel dort wegfällt und was hinzukommt.
    fn je_zeile(&mut self, aendern: impl Fn(&[char]) -> (usize, usize, &'static str)) {
        let (von, bis) = self.block();
        let mut neu: Vec<char> = Vec::new();
        let (mut cursor, mut anker) = (self.cursor, self.anker);
        let (mut alt, mut jetzt) = (von, von);
        for (i, zeile) in self.text[von..bis].split(|&c| c == '\n').enumerate() {
            if i > 0 {
                neu.push('\n');
                alt += 1;
                jetzt += 1;
            }
            let (bei, weg, dazu) = aendern(zeile);
            let dazu_laenge = dazu.chars().count();
            neu.extend_from_slice(&zeile[..bei]);
            neu.extend(dazu.chars());
            neu.extend_from_slice(&zeile[bei + weg..]);
            // Cursor und Anker wandern mit ihrem Text.
            for (stelle, alte) in [(&mut cursor, self.cursor), (&mut anker, self.anker)] {
                if (alt..=alt + zeile.len()).contains(&alte) {
                    let spalte = alte - alt;
                    let spalte = if spalte < bei {
                        spalte
                    } else {
                        spalte.saturating_sub(weg).max(bei) + dazu_laenge
                    };
                    *stelle = jetzt + spalte;
                }
            }
            alt += zeile.len();
            jetzt += zeile.len() - weg + dazu_laenge;
        }
        // Stellen hinter dem Block verschieben sich um die Längenänderung.
        for (stelle, alte) in [(&mut cursor, self.cursor), (&mut anker, self.anker)] {
            if alte > bis {
                *stelle = alte - (bis - von) + neu.len();
            }
        }
        if neu[..] != self.text[von..bis] && self.text.len() - (bis - von) + neu.len() <= HOECHSTENS
        {
            self.ersetze(von, bis, &neu, (cursor, anker), Art::Einzeln);
        }
    }

    /// Tab: vier Leerzeichen, mit Auswahl rücken deren Zeilen ein.
    pub fn einruecken(&mut self) {
        if self.auswahl().is_none() {
            self.schreibe(&[' '; STUFE], Art::Einzeln);
        } else {
            self.je_zeile(|z| (0, 0, if z.is_empty() { "" } else { "    " }));
        }
    }

    pub fn ausruecken(&mut self) {
        self.je_zeile(|z| (0, z.iter().take(STUFE).take_while(|&&c| c == ' ').count(), ""));
    }

    /// Macht aus den Zeilen Kommentare oder nimmt die `//` wieder weg.
    pub fn kommentar(&mut self) {
        let (von, bis) = self.block();
        let zeilen = || self.text[von..bis].split(|&c| c == '\n');
        let einzug = |z: &[char]| z.iter().take_while(|&&c| c == ' ').count();
        let voll = |z: &&[char]| einzug(z) < z.len();
        let auskommentiert = zeilen().any(|z| voll(&z))
            && zeilen().filter(voll).all(|z| z[einzug(z)..].starts_with(&['/', '/']));
        let rand = zeilen().filter(voll).map(einzug).min().unwrap_or(0);
        if auskommentiert {
            self.je_zeile(|z| {
                let n = einzug(z);
                if !z[n..].starts_with(&['/', '/']) {
                    return (0, 0, "");
                }
                (n, 2 + usize::from(z.get(n + 2) == Some(&' ')), "")
            });
        } else {
            self.je_zeile(|z| if einzug(z) < z.len() { (rand, 0, "// ") } else { (0, 0, "") });
        }
    }

    /// Der markierte Text, ohne Auswahl die ganze Zeile.
    pub fn kopiere(&self) -> String {
        let (von, bis) = self.auswahl().unwrap_or_else(|| {
            let ende = self.zeilenende(self.cursor);
            (self.zeilenanfang(self.cursor), (ende + 1).min(self.text.len()))
        });
        self.text[von..bis].iter().collect()
    }

    pub fn schneide_aus(&mut self) -> String {
        let text = self.kopiere();
        if self.auswahl().is_none() {
            let anfang = self.zeilenanfang(self.cursor);
            let ende = (self.zeilenende(self.cursor) + 1).min(self.text.len());
            self.ersetze(anfang, ende, &[], (anfang, anfang), Art::Einzeln);
        } else {
            self.loesche_zurueck(Umfang::Zeichen);
        }
        text
    }

    /// `false`: Der Text war zu lang und wurde gekürzt.
    pub fn fuege_ein(&mut self, text: &str) -> bool {
        let neu = saeubern(text);
        let (von, bis) = self.auswahl().unwrap_or((self.cursor, self.cursor));
        let passt = self.text.len() - (bis - von) + neu.len() <= HOECHSTENS;
        if !neu.is_empty() {
            self.schreibe(&neu, Art::Einzeln);
        }
        passt
    }

    /// Setzt den ganzen Text neu als einen Schritt; der Cursor bleibt möglichst
    /// in seiner Zeile und Spalte.
    pub fn ersetze_alles(&mut self, text: &str) {
        let neu = saeubern(text);
        let vorn = self.text.iter().zip(&neu).take_while(|(a, b)| a == b).count();
        let hinten = self.text[vorn..]
            .iter()
            .rev()
            .zip(neu[vorn..].iter().rev())
            .take_while(|(a, b)| a == b)
            .count();
        let (alt_bis, neu_bis) = (self.text.len() - hinten, neu.len() - hinten);
        let anfang = self.zeilenanfang(self.cursor);
        let zeile = self.text[..anfang].iter().filter(|&&c| c == '\n').count();
        let spalte = self.cursor - anfang;
        let beginn: usize = neu.split(|&c| c == '\n').take(zeile).map(|z| z.len() + 1).sum();
        let beginn = beginn.min(neu.len());
        let laenge = neu[beginn..].iter().take_while(|&&c| c != '\n').count();
        let ziel = beginn + spalte.min(laenge);
        self.ersetze(vorn, alt_bis, &neu[vorn..neu_bis], (ziel, ziel), Art::Einzeln);
    }

    pub fn rueckgaengig(&mut self) {
        let Some(s) = self.zurueck.pop() else { return };
        self.anwenden(s.bei, s.neu.len(), &s.weg);
        (self.cursor, self.anker) = s.davor;
        self.vor.push(s);
        self.nach_schritt();
    }

    pub fn wiederholen(&mut self) {
        let Some(s) = self.vor.pop() else { return };
        self.anwenden(s.bei, s.weg.len(), &s.neu);
        (self.cursor, self.anker) = s.danach;
        self.zurueck.push(s);
        self.nach_schritt();
    }

    fn nach_schritt(&mut self) {
        self.offen = false;
        self.spalte = None;
        self.ordnen();
        self.zeige_cursor();
    }

    /// Merkt die Fehlerzeile (ab 0) des Stands `quelle`; `None` löscht sie.
    pub fn markiere(&mut self, fehler: Option<(&str, usize)>) {
        let Some((quelle, zeile)) = fehler else {
            self.marke = None;
            return;
        };
        let quelle = saeubern(quelle);
        let gleich = quelle == self.text;
        let bekannt = self.marke.as_ref().is_some_and(|m| m.zeile == zeile && m.quelle == quelle);
        // Weicht der Text schon ab, steht die Zeile vielleicht woanders.
        if bekannt && !gleich {
            return;
        }
        let beginn = gleich
            .then(|| quelle.split(|&c| c == '\n').take(zeile).map(|z| z.len() + 1).sum::<usize>())
            .filter(|&b| b <= self.text.len());
        self.marke = Some(Marke { quelle, zeile, beginn });
    }

    /// Zeile (ab 0), in der der Fehler jetzt steht, falls das sicher ist.
    pub fn fehlerzeile(&self) -> Option<usize> {
        let m = self.marke.as_ref()?;
        if m.quelle == self.text {
            return Some(m.zeile);
        }
        m.beginn.map(|b| self.text[..b].iter().filter(|&&c| c == '\n').count())
    }
}

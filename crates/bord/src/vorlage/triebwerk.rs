// Kapitel 4: Triebwerk.
//
// Das Haupttriebwerk ist heil, sein Regler nicht.
// Komma (,) oder der Knopf ZÜNDEN startet dein Programm,
// X bricht immer ab. Speichern: Cmd+S (Strg+S).
//
// Während es brennt, fragt das Schiff achtmal je Sekunde:
// Wie viel Schub? 0.0 ist aus, 1.0 ist voll.
//
// t.tempo       seit der Zündung gewonnen, in m/s
// t.ziel        so viel soll es werden, in m/s
// t.temperatur  in °C. Bei 1000 schaltet der Schutz ab.
//
// t bündelt mehrere Werte, der Punkt holt einen heraus.
// Du darfst auch eigene Funktionen schreiben.
// Zwei Bedingungen zugleich verbindet && (und).

use crate::*;

pub fn schub(t: &Triebwerk) -> f64 {
    0.0
}

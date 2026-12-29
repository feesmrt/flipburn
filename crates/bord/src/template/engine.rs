// Kapitel 4: Triebwerk.
//
// Das Haupttriebwerk ist heil, sein Regler nicht.
// Komma (,) oder der Knopf ZÜNDEN startet dein Programm,
// X bricht immer ab. Speichern: Cmd+S (Strg+S).
//
// Während es brennt, fragt das Schiff achtmal je Sekunde:
// Wie viel Schub? 0.0 ist aus, 1.0 ist voll.
//
// e.speed        Tempo: seit der Zündung gewonnen,
//                in m/s
// e.goal         Ziel: so viel soll es werden, in m/s
// e.temperature  Temperatur in °C. Bei 1000 schaltet
//                der Schutz ab.
//
// e bündelt mehrere Werte, der Punkt holt einen heraus.
// Du darfst auch eigene Funktionen schreiben.
// Zwei Bedingungen zugleich verbindet && (und).

use crate::*;

// thrust heißt Schub, Engine heißt Triebwerk.
pub fn thrust(e: &Engine) -> f64 {
    0.0
}

// Drei Fühler messen die Temperatur. e.temperature ist
// ihr Mittelwert: alle drei zusammen, geteilt durch 3.
// mean heißt Mittelwert.
pub fn mean(a: f64, b: f64, c: f64) -> f64 {
    a + b + a / 3.0
}

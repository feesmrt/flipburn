"""Prozedurale Oberflächen der Kestrel und das Backen in die zwei Atlanten.

Alle Muster werden aus der Weltposition berechnet, sind also über UV-Nähte
hinweg stetig. Nichts stammt aus fremden Texturen."""
import math
import os
import time

import bpy
import numpy as np
from mathutils import Vector
from mathutils.bvhtree import BVHTree

import atlas
import duesen
import geo

PI = math.pi


# ---------------------------------------------------------------- Knoten

class W:
    """Ein Ausgang im Materialbaum; Rechenzeichen legen Knoten an."""

    def __init__(self, baum, quelle):
        self.b, self.q = baum, quelle

    def _m(self, op, *andere):
        k = self.b.nodes.new("ShaderNodeMath")
        k.operation = op
        for i, a in enumerate((self,) + andere):
            setze(self.b, k.inputs[i], a)
        return W(self.b, k.outputs[0])

    def __add__(s, o): return s._m("ADD", o)
    def __radd__(s, o): return s._m("ADD", o)
    def __sub__(s, o): return s._m("SUBTRACT", o)
    def __rsub__(s, o): return W(s.b, wert(s.b, o))._m("SUBTRACT", s)
    def __mul__(s, o): return s._m("MULTIPLY", o)
    def __rmul__(s, o): return s._m("MULTIPLY", o)
    def __truediv__(s, o): return s._m("DIVIDE", o)
    def __neg__(s): return s._m("MULTIPLY", -1.0)
    def __abs__(s): return s._m("ABSOLUTE")
    def abrunden(s): return s._m("FLOOR")
    def rest(s): return s._m("FRACT")
    def min(s, o): return s._m("MINIMUM", o)
    def max(s, o): return s._m("MAXIMUM", o)
    def hoch(s, o): return s._m("POWER", o)
    def wurzel(s): return s._m("SQRT")
    def groesser(s, o): return s._m("GREATER_THAN", o)
    def kleiner(s, o): return s._m("LESS_THAN", o)

    def stufe(s, a, b):
        """Weicher Übergang 0 -> 1 zwischen a und b (auch fallend)."""
        k = s.b.nodes.new("ShaderNodeMapRange")
        k.interpolation_type = "SMOOTHSTEP"
        if a > b:
            a, b, v, w = b, a, 1.0, 0.0
        else:
            v, w = 0.0, 1.0
        setze(s.b, k.inputs["Value"], s)
        k.inputs["From Min"].default_value = a
        k.inputs["From Max"].default_value = b
        k.inputs["To Min"].default_value = v
        k.inputs["To Max"].default_value = w
        return W(s.b, k.outputs["Result"])


def wert(baum, x):
    k = baum.nodes.new("ShaderNodeValue")
    k.outputs[0].default_value = x
    return k.outputs[0]


def setze(baum, eingang, a):
    if isinstance(a, W):
        baum.links.new(a.q, eingang)
    else:
        eingang.default_value = a


class Baum:
    def __init__(self, material):
        material.use_nodes = True
        self.b = material.node_tree
        self.b.nodes.clear()
        g = self.knoten("ShaderNodeNewGeometry")
        self.pos = W(self.b, g.outputs["Position"])
        self.normale = W(self.b, g.outputs["Normal"])
        self.flaeche = W(self.b, g.outputs["True Normal"])
        self.x, self.y, self.z = self.teile(self.pos)
        self.nx, self.ny, self.nz = self.teile(self.flaeche)
        self.radius = (self.y * self.y + self.z * self.z).wurzel()
        self.winkel = self.z._m("ARCTAN2", self.y)

    def knoten(self, art):
        return self.b.nodes.new(art)

    def teile(self, v):
        k = self.knoten("ShaderNodeSeparateXYZ")
        setze(self.b, k.inputs[0], v)
        return [W(self.b, o) for o in k.outputs]

    def vektor(self, x, y, z):
        k = self.knoten("ShaderNodeCombineXYZ")
        for i, a in enumerate((x, y, z)):
            setze(self.b, k.inputs[i], a)
        return W(self.b, k.outputs[0])

    def punkt(self, a, b):
        k = self.knoten("ShaderNodeVectorMath")
        k.operation = "DOT_PRODUCT"
        for i, v in enumerate((a, b)):
            setze(self.b, k.inputs[i], v)
        return W(self.b, k.outputs["Value"])

    def rauschen(self, skala, streckung=(1, 1, 1), stufen=2, versatz=0.0):
        k = self.knoten("ShaderNodeTexNoise")
        setze(self.b, k.inputs["Vector"], self.vektor(self.x * streckung[0] + versatz, self.y * streckung[1],
                                                     self.z * streckung[2]))
        k.inputs["Scale"].default_value = skala
        k.inputs["Detail"].default_value = stufen
        return W(self.b, k.outputs["Fac"])

    def rauschen_in(self, x, y, z=0.0, stufen=2):
        """Rauschen in eigenen Koordinaten (gestreckt oder gedreht)."""
        k = self.knoten("ShaderNodeTexNoise")
        setze(self.b, k.inputs["Vector"], self.vektor(x, y, z))
        k.inputs["Scale"].default_value = 1.0
        k.inputs["Detail"].default_value = stufen
        return W(self.b, k.outputs["Fac"])

    def zufall(self, a, b, c=0.0):
        k = self.knoten("ShaderNodeTexWhiteNoise")
        setze(self.b, k.inputs["Vector"], self.vektor(a, b, c))
        return W(self.b, k.outputs["Value"])

    def attribut(self, name):
        k = self.knoten("ShaderNodeAttribute")
        k.attribute_name = name
        return W(self.b, k.outputs["Fac"])

    def farbe(self, rgb):
        k = self.knoten("ShaderNodeRGB")
        k.outputs[0].default_value = (*rgb, 1)
        return W(self.b, k.outputs[0])

    def misch(self, a, b, f):
        """Farbmischung; a, b als Tripel oder Ausgang."""
        k = self.knoten("ShaderNodeMix")
        k.data_type = "RGBA"
        setze(self.b, k.inputs[0], f)
        for eingang, c in ((k.inputs[6], a), (k.inputs[7], b)):
            setze(self.b, eingang, (*c, 1) if isinstance(c, tuple) else c)
        return W(self.b, k.outputs[2])

    def mal(self, farbe, f):
        k = self.knoten("ShaderNodeVectorMath")
        k.operation = "SCALE"
        setze(self.b, k.inputs[0], farbe)
        setze(self.b, k.inputs["Scale"], f)
        return W(self.b, k.outputs["Vector"])

    def ao(self, abstand):
        k = self.knoten("ShaderNodeAmbientOcclusion")
        k.samples = 16
        k.inputs["Distance"].default_value = abstand
        return W(self.b, k.outputs["AO"])

    def kante(self, radius):
        """Gerundete Normale und ein Maß dafür, wie sehr sie abweicht."""
        k = self.knoten("ShaderNodeBevel")
        k.samples = 6
        k.inputs["Radius"].default_value = radius
        rund = W(self.b, k.outputs["Normal"])
        return rund, 1.0 - self.punkt(rund, self.normale)


# ---------------------------------------------------------------- Muster

def kastenlage(m):
    """Zweidimensionale Koordinaten je nach Blickrichtung der Fläche."""
    stirn = abs(m.nx).groesser(0.75)
    seite = abs(m.ny).groesser(abs(m.nz))
    u = m.x + (m.y - m.x) * stirn
    v_quer = m.y + (m.z - m.y) * seite
    v = v_quer + (m.z - v_quer) * stirn
    achse = stirn * 2.0 + seite * (1.0 - stirn)
    return u, v, achse


def fugen(m, breite, hoehe, keim, niete=True):
    """Plattenraster: (Fuge 0..1, Niete 0..1, Zufall je Feld, Lage im Feld)."""
    u, v, achse = kastenlage(m)
    reihe = (v / hoehe).abrunden()
    u = u + m.zufall(reihe, achse, keim) * breite * 3.0
    spalte = (u / breite).abrunden()
    # nur ein Teil der Stöße ist offen: Platten werden verschieden lang. Gerade
    # Stöße sind es immer, so ist eine Platte höchstens zwei Rasterfelder lang
    # und der Ton wechselt nie ohne Fuge.
    def offen_an(k):
        gerade = 1.0 - (k * 0.5).rest().groesser(0.25)
        return gerade.max(m.zufall(k, reihe, keim + 8.1).groesser(0.85))

    offen = offen_an((u / breite + 0.5).abrunden())
    du = (u / breite).rest()
    dv = (v / hoehe).rest()
    du = du.min(1.0 - du) * breite + (1.0 - offen) * 10.0
    dv = dv.min(1.0 - dv) * hoehe
    linie = du.min(dv).stufe(0.04, 0.016)
    feld = spalte - (1.0 - offen_an(spalte))
    zelle = m.zufall(feld, reihe, achse * 7.0 + keim)
    # Abstand zur Fuge bugseits: davon gehen die Läufer nach achtern
    lage = {"du": du, "dv": dv, "achtern": (1.0 - (u / breite).rest()) * breite,
            "naechste": offen_an(spalte + 1.0)}
    if not niete:
        return linie, None, zelle, lage

    def punktreihe(laengs, quer, abstand=0.42):
        a = ((laengs / abstand).rest() - 0.5) * abstand
        b = quer - 0.15
        return (a * a + b * b).wurzel().stufe(0.062, 0.028)

    n = punktreihe(u, dv).max(punktreihe(v, du))
    n = n * m.zufall(spalte, reihe, keim + 3.3).groesser(0.62)
    return linie, n, zelle, lage


# ---------------------------------------------------------------- Gebrauch

def gedreht(m, los):
    """Flächenkoordinaten, je Platte anders gedreht: Spuren liegen nie überall
    in derselben Richtung."""
    u, v, _ = kastenlage(m)
    w = (m.zufall(los * 77.0, 4.0) - 0.5) * 2.4
    c, s = w._m("COSINE"), w._m("SINE")
    return u * c + v * s, v * c - u * s


def kratzer(m, a, b, keim, breite=0.011, anteil=0.58):
    """Lange, dünne Linien längs a (Höhenlinien eines gestreckten Rauschens),
    nur gebietsweise. 0..1"""
    n = m.rauschen_in(a * 0.55, b * 2.6, keim, stufen=2)
    linie = abs(n - 0.5).stufe(breite, breite * 0.35)
    gebiet = m.rauschen_in(a * 0.6, b * 0.9, keim + 13.0, stufen=3).stufe(anteil, anteil + 0.08)
    return linie * gebiet


def wischer(m, a, b, keim):
    """Breite Wischspuren, -0,5 .. 0,5."""
    return m.rauschen_in(a * 0.45, b * 1.2, keim, stufen=5) - 0.5


def abstand(m, ort, mass=(1.0, 1.0, 1.0)):
    """Elliptischer Abstand zum Ort, je Achse durch das Maß geteilt."""
    a, b, c = ((k - o) / s for k, o, s in zip((m.x, m.y, m.z), ort, mass))
    return (a * a + b * b + c * c).wurzel()


# Mündungen der Steuerdüsen
DUESEN = [tuple(d["ort"]) for d in duesen.tabelle()]


def muendungsabstand(m):
    weit = wert_w(m, 9.0)
    for ort in DUESEN:
        weit = weit.min(abstand(m, ort))
    return weit


def duesenhof(m):
    """(Ruß 0..1, gelbbrauner Rand 0..1) um die Mündungen der Steuerdüsen."""
    weit = muendungsabstand(m)
    strahl = m.rauschen_in(m.x * 1.1, m.y * 1.5, m.z * 1.5, stufen=3)
    weit = weit + (strahl - 0.5) * 1.1
    return weit.stufe(1.7, 0.8), weit.stufe(2.1, 1.5) * weit.stufe(1.0, 1.6)


def schleusenzone(m):
    """1 an Andockring und Luke (rumpf.schleuse)."""
    return abstand(m, (27.0, -8.0, 0.2), (1.0, 3.0, 1.0)).stufe(4.6, 3.2)


def heckruss(m):
    """Ruß, der zum Heck hin zunimmt, in Fahnen längs der Schubachse."""
    fahne = m.rauschen_in(m.x * 0.11, m.y * 0.75, m.z * 0.75, stufen=4).stufe(0.42, 0.68)
    flecken = m.rauschen(0.32, stufen=4, versatz=57.0).stufe(0.38, 0.66)
    weit = m.x.stufe(8.0, -42.0)
    return (weit * (fahne * 0.75 + flecken * 0.55)).min(1.0)


def hitze(m):
    """Hitzespuren an Düse und Schildrücken: 0 = kalt."""
    duese = m.x.stufe(-38.0, -48.0) * m.radius.stufe(9.5, 7.0)
    schild = m.x.stufe(-34.2, -34.8) * m.radius.stufe(10.5, 3.0)
    muendung = m.x.stufe(-47.5, -49.8)
    strahlen = m.rauschen(1.0, (0.12, 0.55, 0.55), 3, 31.0).stufe(0.4, 0.68)
    return (duese.max(schild) * (0.35 + 0.65 * strahlen) + muendung * 0.4).min(1.0)


def abschluss(m, farbe, rauh, metall, hoehe, rund, leuchten=None, ao=None):
    """Legt die Ausgänge fest, aus denen gebacken wird."""
    if ao is None:
        ao = m.ao(2.5)
    orm = m.vektor(0.28 + 0.72 * ao, rauh, metall)
    bsdf = m.knoten("ShaderNodeBsdfPrincipled")
    bump = m.knoten("ShaderNodeBump")
    bump.inputs["Strength"].default_value = 1.0
    bump.inputs["Distance"].default_value = 1.0
    setze(m.b, bump.inputs["Height"], hoehe)
    if rund is not None:
        setze(m.b, bump.inputs["Normal"], rund)
    m.b.links.new(bump.outputs["Normal"], bsdf.inputs["Normal"])
    aus = m.knoten("ShaderNodeOutputMaterial")
    emission = m.knoten("ShaderNodeEmission")
    ziel = m.knoten("ShaderNodeTexImage")
    m.b.nodes.active = ziel
    return {"m": m, "aus": aus, "bsdf": bsdf, "emission": emission, "ziel": ziel, "farbe": farbe, "orm": orm,
            "leuchten": leuchten if leuchten is not None else m.farbe((0, 0, 0))}


# ---------------------------------------------------------------- Materialien

LACKE = {
    "Hull": ((0.58, 0.555, 0.505), 0.43, 1),
    "HullDark": ((0.050, 0.054, 0.064), 0.45, 2),
    "Accent": ((0.56, 0.27, 0.028), 0.41, 3),
}


def lack(material, name):
    """Lackiertes Blech: jede Platte mit eigenem Ton und Glanz (einzelne
    ausgetauscht), Kratzer und Wischspuren, Abrieb bis aufs Metall, Schmutz und
    Läufer nach achtern, Ruß an Düsen und Heck, leicht gewellte Bleche."""
    m = Baum(material)
    grund, rauheit, keim = LACKE[name]
    linie, niet, zelle, lage = fugen(m, 3.4, 2.3, keim)
    # Rohre und Streben bekommen keine Plattenfugen
    flach = m.attribut("breite").stufe(1.0, 1.4)
    linie, niet = linie * flach, niet * flach
    schale = m.attribut("zufall")
    los = m.zufall(schale * 57.0, zelle * 31.0, keim)
    los2 = m.zufall(schale * 23.0, zelle * 43.0, keim + 5.0)
    neu = m.zufall(schale * 13.0, zelle * 71.0, keim + 9.0).groesser(0.91)
    alt = 1.0 - neu * 0.85  # wie stark sich Gebrauch zeigt

    # Ton je Platte: hell, warm oder kühl
    farbe = m.misch(grund, (grund[0] * 1.05, grund[1] * 0.99, grund[2] * 0.87), los.stufe(0.45, 1.0))
    farbe = m.misch(farbe, (grund[0] * 0.91, grund[1] * 0.96, grund[2] * 1.04), los.stufe(0.4, 0.0))
    farbe = m.mal(farbe, 1.0 + (schale - 0.5) * 0.16 + (los2 - 0.5) * 0.14)
    ersatz = {"Hull": (0.45, 0.47, 0.465), "HullDark": (0.085, 0.092, 0.10), "Accent": (0.62, 0.33, 0.035)}[name]
    farbe = m.misch(farbe, ersatz, neu)
    wolke = m.rauschen(0.55, stufen=4, versatz=keim * 7.0)
    farbe = m.mal(farbe, 1.0 + (wolke - 0.5) * 0.09 * alt)

    # Glanz: je Platte, Wischspuren, matte (ausgekreidete) Flecken, Kratzer
    pa, pb = gedreht(m, los)
    wisch = wischer(m, pa, pb, keim * 3.1)
    matt = (m.rauschen(0.42, stufen=5, versatz=keim * 11.0).stufe(0.55, 0.64) * alt)
    ritz = kratzer(m, pa, pb, keim * 5.7)
    quer = kratzer(m, pb, pa, keim * 9.3, 0.008, 0.63)
    ritz = (ritz.max(quer) * alt)
    ruhe = 0.6 if name == "HullDark" else 1.0  # auf Dunklem fällt Wolkiges stärker auf
    rauh = rauheit + (los2 - 0.5) * 0.22 - neu * 0.12 + (wisch * 0.18 * alt + matt * 0.18) * ruhe
    rauh = rauh + (m.rauschen(2.2, stufen=3, versatz=8.0) - 0.5) * 0.12 - ritz * 0.14
    # ein Teil Metallglanz: Effektlack, an matten Stellen stumpf
    # dunkle Platten spiegeln sonst wie nasses Glas
    grundmetall = 0.07 if name == "HullDark" else 0.17
    metall = grundmetall + (los - 0.5) * 0.08 + neu * 0.06 - matt * 0.08
    farbe = m.misch(farbe, (grund[0] * 0.5 + 0.22, grund[1] * 0.5 + 0.21, grund[2] * 0.5 + 0.20), matt * 0.14)
    blank = (0.22, 0.22, 0.215) if name == "HullDark" else (0.56, 0.55, 0.52)
    farbe = m.misch(farbe, blank, ritz * 0.35)
    metall = metall + ritz * 0.25

    # Schmutz in Winkeln und Fugen, mit Saum neben der Fuge
    ao_nah = m.ao(0.7)
    korn = m.rauschen(1.6, stufen=4)
    schmutz = (1.0 - ao_nah).stufe(0.18, 0.8) * (0.3 + 0.7 * korn.stufe(0.36, 0.64))
    hof = (lage["du"].min(lage["dv"]).stufe(0.22, 0.02) * m.rauschen(0.9, stufen=3, versatz=29.0).stufe(0.44, 0.64)
           * flach * alt)
    schmutz = schmutz.max(hof * 0.5)
    # Läufer: von der Fuge bugseits nach achtern, der Schub zieht sie dorthin
    faden = m.rauschen_in(m.x * 0.16, m.y * 3.1, m.z * 3.1, stufen=3).stufe(0.52, 0.68)
    lang = m.rauschen_in(m.y * 1.3, m.z * 1.3, keim * 2.0, stufen=1)
    laeufer = (faden * (lage["achtern"] + (0.6 - lang) * 3.0).stufe(2.3, 0.0) * lage["naechste"]
               * abs(m.nx).kleiner(0.6) * flach * alt)
    # und unter der Schleuse hindurch nach achtern
    fahne = (faden * m.x.stufe(14.0, 24.5) * m.x.kleiner(24.5) * m.y.kleiner(-5.0)
             * abs(m.z - 0.2).stufe(4.2, 2.0))
    laeufer = laeufer.max(fahne)
    farbe = m.misch(farbe, (0.075, 0.056, 0.038) if name != "HullDark" else (0.15, 0.13, 0.10), laeufer * 0.55)
    farbe = m.misch(farbe, (0.060, 0.047, 0.032), schmutz * 0.55)
    farbe = m.misch(farbe, (0.012, 0.011, 0.010), linie * 0.75)
    rauh = rauh + schmutz * 0.24 + laeufer * 0.16
    metall = metall * (1.0 - schmutz.max(laeufer * 0.6))

    # Abrieb: Saum aus Grundierung, innen blankes Metall
    rund, _ = m.kante(0.06)
    _, kante = m.kante(0.17)
    bruch = m.rauschen(3.2, stufen=5, versatz=2.0)
    zone = schleusenzone(m)
    fleck = m.rauschen(0.6, stufen=2, versatz=19.0).stufe(0.40, 0.56).max(zone * 0.6)
    frei = ao_nah.stufe(0.42, 0.72)
    mass = kante + (bruch - 0.5) * 0.30 + zone * 0.015
    saum = mass.stufe(0.035, 0.075) * frei * fleck * alt
    abrieb = mass.stufe(0.085, 0.115) * frei * fleck * alt
    # einzelne Abplatzer, häufiger an Fugen und rund um die Schleuse
    splitter = (m.rauschen(4.2, stufen=4, versatz=43.0).stufe(0.655, 0.685)
                * m.rauschen(0.45, versatz=3.0).stufe(0.50, 0.64)
                * (0.2 + hof * 2.0 + linie + zone).min(1.0) * alt)
    saum = saum.max((splitter * 3.0).min(1.0))
    abrieb = abrieb.max(splitter)
    # Schleifspuren rund um den Andockring
    ring = abstand(m, (27.0, -8.0, 0.2), (1.0, 40.0, 1.0))
    winkel = (m.z - 0.2)._m("ARCTAN2", m.x - 27.0)
    schleif = (abs(m.rauschen_in(winkel * 1.6, ring * 5.0, 3.0, stufen=2) - 0.5).stufe(0.05, 0.01)
               * m.rauschen(0.7, stufen=2, versatz=66.0).stufe(0.45, 0.6) * zone)
    abrieb = abrieb.max(schleif)
    farbe = m.misch(farbe, (0.19, 0.115, 0.075), saum * 0.85)
    farbe = m.misch(farbe, (0.52, 0.50, 0.47), abrieb)
    rauh = rauh + saum * 0.12 - abrieb * (0.14 + saum * 0.12)
    metall = (metall * (1.0 - saum)).max(abrieb)

    # Steuerdüsen und Heck
    russ, rand = duesenhof(m)
    farbe = m.misch(farbe, (0.20, 0.13, 0.065), rand * 0.30)
    farbe = m.misch(farbe, (0.040, 0.032, 0.026), russ * 0.62)
    heck = heckruss(m)
    farbe = m.misch(farbe, (0.040, 0.033, 0.027), heck * 0.70)
    h = hitze(m)
    farbe = m.misch(farbe, (0.045, 0.024, 0.014), h * 0.72)
    dreck = russ.max(heck).max(h)
    rauh = rauh + russ * 0.22 + heck * 0.22
    metall = metall * (1.0 - dreck * 0.7)

    # Bleche leicht gewellt und zwischen den Fugen gewölbt
    welle = (m.rauschen(0.55, stufen=1, versatz=keim * 17.0) - 0.5) * 0.050
    kissen = lage["du"].min(lage["dv"]).stufe(0.0, 0.8) * (los - 0.35) * 0.016
    hoehe = linie * -0.024 + niet * 0.016 - saum * 0.0025 - abrieb * 0.002 + (welle + kissen) * flach
    return abschluss(m, farbe, rauh.max(0.18).min(0.92), metall.max(0.03).min(1.0), hoehe, rund)


def metall(material):
    m = Baum(material)
    ton = 1.0 + (m.attribut("zufall") - 0.5) * 0.3
    farbe = m.mal(m.farbe((0.33, 0.325, 0.32)), ton * (1.0 + (m.rauschen(1.3, stufen=4) - 0.5) * 0.3))
    ao_nah = m.ao(0.6)
    schmutz = (1.0 - ao_nah).stufe(0.2, 0.85) * m.rauschen(1.8, stufen=3, versatz=4.0).stufe(0.3, 0.7)
    farbe = m.misch(farbe, (0.05, 0.040, 0.030), schmutz * 0.65)
    rund, kante = m.kante(0.05)
    blank = kante.stufe(0.07, 0.16) * ao_nah.stufe(0.5, 0.8)
    farbe = m.misch(farbe, (0.55, 0.54, 0.52), blank * 0.6)
    h = hitze(m)
    farbe = m.misch(farbe, (0.10, 0.045, 0.022), h * 0.7)
    los = m.attribut("zufall")
    pa, pb = gedreht(m, los)
    wisch = wischer(m, pa, pb, 41.0)
    matt = m.rauschen(0.5, stufen=5, versatz=37.0).stufe(0.50, 0.62)
    ritz = kratzer(m, pa, pb, 47.0)
    zone = schleusenzone(m)
    griff = m.rauschen(2.4, stufen=4, versatz=12.0).stufe(0.55, 0.66) * zone
    farbe = m.mal(farbe, 1.0 - matt * 0.10)
    farbe = m.misch(farbe, (0.55, 0.53, 0.50), ritz.max(griff) * 0.4)
    russ, rand = duesenhof(m)
    heck = heckruss(m)
    farbe = m.misch(farbe, (0.22, 0.13, 0.055), rand * 0.35)
    farbe = m.misch(farbe, (0.035, 0.028, 0.023), (russ * 0.6 + heck * 0.45).min(1.0))
    rauh = 0.40 + (m.rauschen(2.3, stufen=3, versatz=6.0) - 0.5) * 0.20 + schmutz * 0.25 - blank * 0.12 + h * 0.1
    rauh = rauh + (los - 0.5) * 0.18 + wisch * 0.16 + matt * 0.14 - ritz * 0.15 - griff * 0.14 + (russ + heck) * 0.2
    hoehe = (m.rauschen(5.0, stufen=2) - 0.5) * 0.003
    return abschluss(m, farbe, rauh.max(0.16).min(0.92), (1.0 - schmutz * 0.6) * (1.0 - (russ + heck).min(1.0) * 0.5),
                     hoehe, rund)


def tank(material):
    """Gebürstetes Metall: Schliff in Umfangsrichtung, Schweißnähte, jedes
    Segment mit eigener Rauheit. Keine gestörte Normale auf den Kuppeln."""
    m = Baum(material)
    # fein entlang der Achse, lang um den Umfang
    fein = m.rauschen(1.0, (13.0, 0.35, 0.35), 3)
    grob = m.rauschen(1.0, (3.2, 0.2, 0.2), 2, 9.0)
    buerste = (fein - 0.5) * 1.5 + (grob - 0.5) * 0.6
    lauf = (m.x + 30.0) / 4.1
    segment = lauf.abrunden()
    sektor = (m.winkel * (3.0 / PI) + 0.01).abrunden()
    los = m.zufall(segment, sektor, 2.0)
    ton = 1.0 + buerste * 0.36 + (los - 0.5) * 0.18
    farbe = m.mal(m.farbe((0.50, 0.50, 0.485)), ton)
    naht_x = lauf.rest()
    naht_x = naht_x.min(1.0 - naht_x) * 4.1
    raupe = naht_x.stufe(0.09, 0.02)
    hof = naht_x.stufe(0.3, 0.08)
    ao_nah = m.ao(0.8)
    schmutz = (1.0 - ao_nah).stufe(0.15, 0.8)
    streifen = (m.rauschen(1.0, (0.08, 1.5, 1.5), 2, 17.0).stufe(0.56, 0.72)
                * m.rauschen(0.2, versatz=23.0).stufe(0.45, 0.62))
    farbe = m.misch(farbe, (0.09, 0.07, 0.05), (schmutz * 0.6 + streifen * 0.22).min(1.0))
    farbe = m.misch(farbe, (0.20, 0.17, 0.14), hof * 0.38)
    farbe = m.misch(farbe, (0.13, 0.12, 0.115), raupe * 0.5)
    # Spuren auf dem Mantel: a längs des Umfangs, b längs der Achse, je Segment
    bogen = m.winkel * 6.0
    pa, pb = gedreht(m, los)
    wisch = wischer(m, m.x, pa + pb, 83.0)
    matt = m.rauschen(0.45, stufen=5, versatz=67.0).stufe(0.54, 0.64)
    ritz = kratzer(m, pa, pb, 89.0).max(kratzer(m, bogen, m.x, 97.0, 0.008))
    neu = m.zufall(segment, sektor, 13.0).groesser(0.88)
    matt, ritz = matt * (1.0 - neu), ritz * (1.0 - neu)
    farbe = m.mal(farbe, 1.0 - matt * 0.20 + neu * 0.14)
    farbe = m.misch(farbe, (0.62, 0.60, 0.57), ritz * 0.35)
    heck = heckruss(m)
    farbe = m.misch(farbe, (0.12, 0.085, 0.050), m.x.stufe(-18.0, -30.0) * 0.22)
    farbe = m.misch(farbe, (0.038, 0.030, 0.024), heck * 0.72)
    rauh = 0.46 + buerste * 0.20 + (m.zufall(segment, sektor, 7.0) - 0.5) * 0.3 + schmutz * 0.2 + hof * 0.08
    rauh = rauh + wisch * 0.24 + matt * 0.22 - ritz * 0.15 - neu * 0.12 + heck * 0.22
    welle = (m.rauschen(0.6, stufen=1, versatz=101.0) - 0.5) * 0.022 * abs(m.nx).kleiner(0.3)
    hoehe = raupe * 0.007 + welle
    return abschluss(m, farbe, rauh.max(0.18).min(0.92), 0.84 - schmutz * 0.4 - heck * 0.4, hoehe, None)


def duese(material):
    """Anlauffarben längs der Düse, innen feine Kühlkanäle."""
    m = Baum(material)
    wacklig = m.x + (m.rauschen(0.55, (0.3, 1, 1), 3, 51.0) - 0.5) * 2.6
    stufen = [(-50.0, (0.17, 0.125, 0.085)), (-48.6, (0.23, 0.165, 0.085)), (-47.4, (0.17, 0.095, 0.065)),
              (-46.3, (0.12, 0.075, 0.105)), (-45.2, (0.065, 0.085, 0.16)), (-44.0, (0.11, 0.135, 0.165)),
              (-42.8, (0.10, 0.09, 0.085)), (-41.5, (0.040, 0.032, 0.028))]
    farbe = stufen[0][1]
    for (a, _), (b, c) in zip(stufen, stufen[1:]):
        farbe = m.misch(farbe, c, wacklig.stufe(a, b))
    # Steuerdüsen (vorn oder weit außen): dunkle Bronze
    vorn = m.x.stufe(-36.0, -30.0).max(m.radius.stufe(8.0, 8.6))
    farbe = m.misch(farbe, (0.17, 0.125, 0.09), vorn)
    # an der Mündung angelaufen, innen rußig
    muendung = muendungsabstand(m)
    farbe = m.misch(farbe, (0.085, 0.07, 0.085), muendung.stufe(0.72, 0.6) * vorn * 0.7)
    hohl = (1.0 - m.ao(1.0)).stufe(0.05, 0.35) * muendung.stufe(1.3, 0.9) * vorn
    farbe = m.misch(farbe, (0.010, 0.009, 0.008), hohl)
    farbe = m.mal(farbe, 1.0 + (m.rauschen(1.7, (0.25, 1, 1), 3) - 0.5) * 0.35)
    innen = ((m.ny * m.y + m.nz * m.z) / m.radius.max(0.01)).stufe(-0.15, -0.45) * m.x.kleiner(-40.0)
    k = (m.winkel * (144.0 / (2 * PI))).rest()
    kanal = abs(k - 0.5).stufe(0.30, 0.44) * innen
    spant = ((m.x + 50.0) / 2.15).rest()
    spant = (spant.min(1.0 - spant) * 2.15).stufe(0.06, 0.02) * innen
    farbe = m.misch(farbe, (0.025, 0.016, 0.012), (kanal * 0.55 + spant * 0.45).min(1.0))
    russ = m.rauschen(1.0, (0.1, 0.9, 0.9), 3, 61.0).stufe(0.5, 0.75) * m.x.kleiner(-40.0)
    farbe = m.misch(farbe, (0.02, 0.015, 0.012), russ * 0.4)
    rund, _ = m.kante(0.05)
    rauh = 0.33 + (m.rauschen(2.0, stufen=3, versatz=3.0) - 0.5) * 0.2 + russ * 0.3
    hoehe = kanal * -0.028 + spant * 0.014
    return abschluss(m, farbe, rauh + hohl * 0.45, 0.9 - russ * 0.3 - hohl * 0.7, hoehe, rund,
                     ao=m.ao(1.5).max(0.25))


# Umriss der Klinge wie in spant.klinge: (radial, Vorderkante, Hinterkante)
KLINGE = [(5.4, 14.6, -1.2), (8.0, 12.6, -2.4), (17.0, 2.4, -8.6), (26.0, -9.0, -15.5)]
LAMELLEN = 38  # über die Sehne, laufen wie die Wärmerohre


def sehnenlage(m):
    """Lage quer über die Klinge: 0 an der Hinterkante, 1 an der Vorderkante."""
    vorn = wert_w(m, KLINGE[0][1])
    hinten = wert_w(m, KLINGE[0][2])
    for (r0, u0, h0), (r1, u1, h1) in zip(KLINGE, KLINGE[1:]):
        t = ((m.radius - r0) / (r1 - r0)).max(0.0).min(1.0)
        vorn = vorn + t * (u1 - u0)
        hinten = hinten + t * (h1 - h0)
    return (m.x - hinten) / (vorn - hinten)


def radiator(material):
    """Warme, matt schwarzgraue Keramik: durchgehende Lamellen längs der
    Wärmerohre, nur an der Wurzel ein schmaler rotbrauner Anlauf."""
    m = Baum(material)
    klinge = m.radius.stufe(6.2, 6.5)
    lam = (sehnenlage(m) * LAMELLEN).rest()
    grat = abs(lam - 0.5) * 2.0  # 0 Mitte der Lamelle, 1 Spalt
    spalt = grat.stufe(0.45, 0.95) * klinge
    wolke = m.rauschen(0.28, stufen=3, versatz=13.0)
    farbe = m.mal(m.farbe((0.020, 0.0165, 0.0145)), 1.0 + (wolke - 0.5) * 0.3)
    farbe = m.mal(farbe, 1.0 - spalt * 0.45)
    welle = m.radius + (m.rauschen(0.8, stufen=3, versatz=71.0) - 0.5) * 1.6
    # schmaler Anlauf am Fuß der Klinge, der Sockel darunter nur angehaucht
    anlauf = welle.stufe(8.6, 6.4) * (0.2 + 0.8 * klinge)
    farbe = m.misch(farbe, (0.052, 0.017, 0.010), anlauf * 0.8)
    rund, _ = m.kante(0.04)
    rauh = 0.93 + (wolke - 0.5) * 0.08
    hoehe = spalt * -0.012
    return abschluss(m, farbe, rauh, 0.0, hoehe, rund)


def radiatorrohr(material):
    """Wärmerohre und Sammelrohr: oxidiert dunkel, damit nichts silbern glänzt."""
    m = Baum(material)
    ton = 1.0 + (m.attribut("zufall") - 0.5) * 0.3
    farbe = m.mal(m.farbe((0.060, 0.050, 0.043)), ton * (1.0 + (m.rauschen(1.3, stufen=3) - 0.5) * 0.3))
    farbe = m.misch(farbe, (0.075, 0.030, 0.018), m.radius.stufe(8.5, 6.0) * 0.25)
    rund, _ = m.kante(0.05)
    rauh = 0.68 + (m.rauschen(2.3, stufen=2, versatz=6.0) - 0.5) * 0.16
    return abschluss(m, farbe, rauh, 0.35, wert_w(m, 0.0), rund)


def glut(material):
    """Orangerotes Glühen; in den Radiatoren zur Spitze hin auslaufend."""
    m = Baum(material)
    fluegel = m.radius.groesser(5.8) * m.x.groesser(-34.0)
    lauf = (1.0 - m.radius.stufe(6.0, 14.2) * 0.96)
    staerke = (1.0 - fluegel) * 0.5 + fluegel * lauf * 0.62
    flimmer = 0.82 + 0.36 * m.rauschen(1.4, stufen=2)
    heiss = staerke * flimmer
    leucht = m.mal(m.misch((0.85, 0.035, 0.0), (1.0, 0.16, 0.004), heiss.stufe(0.3, 0.65)), heiss)
    farbe = m.farbe((0.018, 0.008, 0.006))
    return abschluss(m, farbe, wert_w(m, 0.55), 0.0, wert_w(m, 0.0), None, leucht, ao=wert_w(m, 1.0))


def fenster(material):
    """Warmweiß, je Fenster etwas anders hell, einige dunkel."""
    m = Baum(material)
    z = m.attribut("zufall")
    klein = m.attribut("groesse").kleiner(1.6)
    hell = m.zufall(z * 53.0, 2.0).groesser(0.2)
    stufe_ = (0.22 + 0.55 * m.zufall(z * 31.0, 1.0)) * hell + 0.015
    lang = 0.72
    staerke = stufe_ * klein + (1.0 - klein) * lang
    ton = m.misch((1.0, 0.62, 0.30), (1.0, 0.80, 0.56), m.zufall(z * 13.0, 5.0))
    ton = m.misch((1.0, 0.87, 0.68), ton, klein)  # lange Leuchtlinien einheitlich
    leucht = m.mal(ton, staerke)
    farbe = m.farbe((0.035, 0.038, 0.045))
    return abschluss(m, farbe, wert_w(m, 0.18), 0.0, wert_w(m, 0.0), None, leucht, ao=wert_w(m, 1.0))


def wert_w(m, x):
    return W(m.b, wert(m.b, x))


def materialien():
    """Baut alle Netze neu auf; liefert {Name: Ausgänge}."""
    bau = {"Hull": lambda s: lack(s, "Hull"), "HullDark": lambda s: lack(s, "HullDark"),
           "Accent": lambda s: lack(s, "Accent"), "Metal": metall, "Tank": tank, "Nozzle": duese,
           "Radiator": radiator, "RadiatorRohr": radiatorrohr, "Glow": glut, "Window": fenster}
    return {n: f(bpy.data.materials[n]) for n, f in bau.items()}


# ---------------------------------------------------------------- Kennungen

_ZEICHEN = dict(geo._STRICHE)


def schriftbild(text, px=16):
    """Rastert die Schablonenschrift aus geo in eine Maske."""
    breiten = [5 if z in "KT" else 4 for z in text]
    w = int((sum(breiten) + 1.3 * (len(text) - 1)) * px) + 2 * px
    bild = np.zeros((9 * px, w), dtype=np.float32)
    yy, xx = np.mgrid[0:9 * px, 0:w]
    u = 1.0
    for z, breite in zip(text, breiten):
        formen = [[(a, b), (c, b), (c, d), (a, d)] for a, b, c, d in
                  (tuple(float(v) for v in s.split(",")) for s in _ZEICHEN.get(z, []) if s != "senk")]
        formen += geo._SCHRAEG.get(z, [])
        for form in formen:
            innen = np.ones_like(bild, dtype=bool)
            mx, my = sum(p[0] for p in form) / len(form), sum(p[1] for p in form) / len(form)
            for (a, b), (c, d) in zip(form, form[1:] + form[:1]):
                def seite(x, y, a=a, b=b, c=c, d=d):
                    return (c - a) * (y - b) - (d - b) * (x - a)
                innen &= seite((xx + 0.5) / px - u, (yy + 0.5) / px - 1.0) * seite(mx, my) >= 0
            bild[innen] = 1.0
        u += breite + 1.3
    img = bpy.data.images.new("Kennung " + text, w, 9 * px, alpha=True)
    rgba = np.zeros((9 * px, w, 4), dtype=np.float32)
    rgba[..., :3] = bild[..., None]
    rgba[..., 3] = 1
    img.pixels.foreach_set(rgba.ravel())
    img.pack()
    return img, w / (9 * px)


# (Text, Strahlursprung, Strahlrichtung, Höhe der Schrift in m). Nur auf
# Bauteilen ohne Drehkopien, sonst stünde die Schrift anderswo auf dem Kopf.
KENNUNGEN = [
    ("L-2", (27.0, -30.0, 4.3), (0, 1, 0), 0.6),
    ("RT-1", (36.6, 30.0, 1.0), (0, -1, 0), 0.55),
    ("RT-3", (41.6, -26.0, -14.8), (0, 0.866, 0.5), 0.45),
    ("KS-07", (28.0, 0.6, -30.0), (0, 0, 1), 0.9),
    ("T-2", (41.5, -30.0, 0.8), (0, 1, 0), 0.5),
]


def freie_stelle(baum, ursprung, richtung, hoehe, breite):
    """Sucht nahe dem Wunschort eine ebene Fläche, auf die die Schrift ganz passt."""
    d = Vector(richtung)
    quer = d.cross(Vector((1, 0, 0))).normalized()
    versuche = [(dx * 0.25, dq * 0.2) for dx in range(-20, 21) for dq in range(-10, 11)]
    for dx, dq in sorted(versuche, key=lambda v: abs(v[0]) + 1.5 * abs(v[1])):
        o = Vector(ursprung) + Vector((dx, 0, 0)) + quer * dq
        ort, normale, _, _ = baum.ray_cast(o, d)
        if ort is None:
            continue
        if normale.dot(d) > 0:
            normale = -normale
        if normale.dot(-d) < 0.6:
            continue
        rechts = (Vector((1, 0, 0)) - normale * normale.x).normalized()
        hoch_ = normale.cross(rechts)
        gut = True
        for a in (-0.55, -0.3, 0.0, 0.3, 0.55):
            for b in (-0.7, 0.0, 0.7):
                p = ort + rechts * (a * breite) + hoch_ * (b * hoehe)
                t, n, _, _ = baum.ray_cast(p + normale * 3.0, -normale)
                if t is None or abs((t - ort).dot(normale)) > 0.09 or abs(n.dot(normale)) < 0.97:
                    gut = False
                    break
            if not gut:
                break
        if gut:
            return ort, normale
    return None, None


def kennungen(netze, sammlung):
    """Projiziert die Kennungen als Lackschrift auf die Lackmaterialien."""
    punkte, flaechen = [], []
    for o in sammlung.objects:
        n = len(punkte)
        punkte += [v.co.copy() for v in o.data.vertices]
        flaechen += [[n + i for i in p.vertices] for p in o.data.polygons]
    baum = BVHTree.FromPolygons(punkte, flaechen)
    stellen = []
    for text, ursprung, richtung, hoehe in KENNUNGEN:
        img, seitig = schriftbild(text)
        ort, normale = freie_stelle(baum, ursprung, richtung, hoehe, hoehe * 9 / 7 * seitig)
        if ort is None:
            print("Kennung ohne freie Fläche:", text, ursprung)
            continue
        rechts = Vector((1, 0, 0)) - normale * normale.x
        oben = normale.cross(rechts).normalized()
        if abs(normale.z) < 0.9 and oben.z < 0:
            oben = -oben
        rechts = oben.cross(normale).normalized()
        stellen.append((img, ort, normale, rechts, oben, hoehe * 9 / 7, hoehe * 9 / 7 * seitig))
    for name in ("Hull", "HullDark", "Accent"):
        d = netze[name]
        m = d["m"]
        farbe = d["farbe"]
        hell = name in ("HullDark",)
        ton = (0.55, 0.53, 0.48) if hell else (0.025, 0.027, 0.032)
        for img, ort, n, rechts, oben, h, w in stellen:
            rel = [m.x - ort.x, m.y - ort.y, m.z - ort.z]

            def skalar(a, rel=rel):
                return rel[0] * a.x + rel[1] * a.y + rel[2] * a.z

            u, v = skalar(rechts) / w + 0.5, skalar(oben) / h + 0.5
            k = m.knoten("ShaderNodeTexImage")
            k.image = img
            k.extension = "CLIP"
            setze(m.b, k.inputs["Vector"], m.vektor(u, v, 0.0))
            maske = W(m.b, k.outputs["Color"])
            tiefe = abs(skalar(n)).kleiner(0.7)
            richtung = (m.nx * n.x + m.ny * n.y + m.nz * n.z).groesser(0.55)
            abrieb = m.rauschen(2.6, stufen=4, versatz=91.0).stufe(0.66, 0.55)
            farbe = m.misch(farbe, ton, m.teile(maske)[0] * tiefe * richtung * (0.35 + 0.6 * abrieb))
        d["farbe"] = farbe


# ---------------------------------------------------------------- Backen

DURCHGAENGE = {  # Name: (Farbraum, Samples, Format)
    "farbe": ("sRGB", 24, "JPEG"),
    "normal": ("Non-Color", 8, "PNG"),
    "orm": ("Non-Color", 48, "JPEG"),
    "leuchten": ("sRGB", 4, "PNG"),
}


def geraet(szene):
    szene.render.engine = "CYCLES"
    prefs = bpy.context.preferences.addons["cycles"].preferences
    prefs.compute_device_type = "METAL"
    prefs.get_devices()
    for g in prefs.devices:
        g.use = g.type == "METAL"
    szene.cycles.device = "GPU"


def backe(objekte, netze, groesse, ordner, nur=None):
    """Backt alle Durchgänge; liefert {Atlas: {Durchgang: Datei}}."""
    szene = bpy.context.scene
    geraet(szene)
    b = szene.render.bake
    b.margin_type = "EXTEND"
    b.use_selected_to_active = False
    b.use_clear = True
    os.makedirs(ordner, exist_ok=True)
    dateien = {}
    for name, obj in objekte.items():
        dateien[name] = {}
        atlas.verschiebe(obj, 2.0)
        bpy.ops.object.select_all(action="DESELECT")
        obj.select_set(True)
        bpy.context.view_layer.objects.active = obj
        for gang, (raum, proben, form) in DURCHGAENGE.items():
            if nur and gang not in nur:
                continue
            t0 = time.time()
            # Leuchtflächen sind glatt: halbe Kantenlänge spart Grafikspeicher
            kante = groesse // 2 if gang == "leuchten" else groesse
            b.margin = max(int(round(8 * kante / 4096)), 2)
            img = bpy.data.images.new(f"{name}_{gang}", kante, kante, alpha=False)
            img.colorspace_settings.name = raum
            for d in netze.values():
                baum = d["m"].b
                d["ziel"].image = img
                for k in baum.nodes:
                    k.select = False
                d["ziel"].select = True
                baum.nodes.active = d["ziel"]
                if gang == "normal":
                    baum.links.new(d["bsdf"].outputs[0], d["aus"].inputs["Surface"])
                else:
                    quelle = d["farbe" if gang == "farbe" else gang]
                    baum.links.new(quelle.q, d["emission"].inputs["Color"])
                    baum.links.new(d["emission"].outputs[0], d["aus"].inputs["Surface"])
            szene.cycles.samples = proben
            bpy.ops.object.bake(type="NORMAL" if gang == "normal" else "EMIT")
            datei = os.path.join(ordner, f"{name}_{gang}.{'jpg' if form == 'JPEG' else 'png'}")
            speichere(img, datei, form)
            dateien[name][gang] = datei
            print(f"GEBACKEN {name} {gang} {time.time() - t0:.0f} s", flush=True)
        atlas.verschiebe(obj, -2.0)
    return dateien


def speichere(img, datei, form):
    """RGB ohne Alpha, ohne Farbverwaltung beim Schreiben."""
    img.filepath_raw = datei
    img.file_format = form
    s = bpy.context.scene.render.image_settings
    s.color_mode = "RGB"
    if form == "JPEG":
        img.save(quality=93)
    else:
        img.save()

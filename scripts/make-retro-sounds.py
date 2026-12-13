#!/usr/bin/env python3
"""Synthesizes the other notification sounds (the secret room's choices, 1405/08/23).

Short 8-bit style stingers and a soft chime, all original: generated here from square, triangle
and sine waves, so there is no licence to track (no game's sound or tune is copied). Each is
16-bit mono WAV, like the punch clock (scripts/make-punch-sound.py).

    python3 -I scripts/make-retro-sounds.py crates/sound
"""

import sys
import wave
from pathlib import Path

import numpy as np

RATE = 22050
rng = np.random.default_rng(1405)


def t(seconds):
    return np.arange(int(seconds * RATE)) / RATE


def note(name):
    """'A5' → Hz (equal temperament, A4 = 440)."""
    steps = {"C": -9, "C#": -8, "D": -7, "D#": -6, "E": -5, "F": -4, "F#": -3,
             "G": -2, "G#": -1, "A": 0, "A#": 1, "B": 2}
    pitch, octave = name[:-1], int(name[-1])
    return 440.0 * 2 ** ((steps[pitch] + 12 * (octave - 4)) / 12)


def square(freq, length, duty=0.5):
    """A pulse wave; `freq` may be an array (a sweep)."""
    phase = np.cumsum(np.broadcast_to(freq, (int(length * RATE),)) / RATE) % 1.0
    return np.where(phase < duty, 1.0, -1.0)


def triangle(freq, length):
    phase = np.cumsum(np.broadcast_to(freq, (int(length * RATE),)) / RATE) % 1.0
    return 4 * np.abs(phase - 0.5) - 1


def env(length, attack=0.003, decay=0.08, sustain=0.6, release=0.05):
    """Attack, decay to `sustain`, hold, release; never a click at either end."""
    n = int(length * RATE)
    e = np.full(n, sustain)
    a, d, r = int(attack * RATE), int(decay * RATE), int(release * RATE)
    e[:a] = np.linspace(0, 1, a)
    e[a:a + d] = np.linspace(1, sustain, len(e[a:a + d]))
    e[-r:] *= np.linspace(1, 0, r)
    return e


def place(buf, at, sound, gain=1.0):
    i = int(at * RATE)
    buf[i:i + len(sound)] += gain * sound[: len(buf) - i]


def echo(x, delay, gain):
    out = x.copy()
    d = int(delay * RATE)
    out[d:] += gain * x[:-d]
    return out


def coin():
    """«سکه»: a bright three-step pickup, then a ringing top note."""
    out = np.zeros(int(0.55 * RATE))
    steps = [("E6", 0.0, 0.05), ("A6", 0.045, 0.05), ("E7", 0.09, 0.42)]
    for name, at, length in steps:
        f = note(name)
        tone = square(f, length, 0.25) * env(length, decay=0.04, sustain=0.5, release=0.3 if length > 0.1 else 0.01)
        place(out, at, tone, 0.5)
    return out


def alert():
    """«هشدار!»: a sharp two-voice stab that jumps up and holds, with a hit of noise."""
    length = 0.5
    x = t(length)
    rise = np.where(x < 0.03, 0.75 + 0.25 * x / 0.03, 1.0)
    f = note("D6") * rise
    stab = (square(f, length, 0.5) + 0.7 * square(f * 1.5, length, 0.25)) / 1.7
    stab *= env(length, attack=0.001, decay=0.12, sustain=0.45, release=0.18)
    hit = rng.standard_normal(int(0.04 * RATE)) * np.linspace(1, 0, int(0.04 * RATE))
    out = np.zeros(int(0.6 * RATE))
    place(out, 0, stab, 0.6)
    place(out, 0, hit, 0.25)
    return echo(out, 0.09, 0.25)


def secret():
    """«کشف راز»: a climbing arpeggio that opens out, with a soft echo."""
    names = ["G5", "B5", "D6", "F#6", "A6", "D7"]
    out = np.zeros(int(1.0 * RATE))
    for i, name in enumerate(names):
        length = 0.09 if i < len(names) - 1 else 0.45
        tone = (0.7 * triangle(note(name), length) + 0.3 * square(note(name), length, 0.125))
        tone *= env(length, decay=0.05, sustain=0.55, release=0.04 if i < len(names) - 1 else 0.35)
        place(out, 0.075 * i, tone, 0.55)
    return echo(out, 0.12, 0.3)


def powerup():
    """«پاورآپ»: a rising pulse sweep that wobbles as it climbs."""
    length = 0.7
    x = t(length)
    sweep = note("C5") * 2 ** (2 * x / length)
    wobble = 1 + 0.04 * np.sin(2 * np.pi * 18 * x)
    tone = square(sweep * wobble, length, 0.3) * env(length, attack=0.01, decay=0.1, sustain=0.7, release=0.12)
    return tone * 0.5


def lotus():
    """«نیلوفر»: a soft chime, three notes rolled like a kalimba, with a long gentle ring."""
    out = np.zeros(int(1.6 * RATE))
    for i, name in enumerate(["A5", "C#6", "E6", "A6"]):
        f = note(name)
        x = t(1.3)
        bell = (np.sin(2 * np.pi * f * x) + 0.25 * np.sin(2 * np.pi * f * 2.76 * x) * np.exp(-x / 0.08)
                + 0.1 * np.sin(2 * np.pi * f * 5.4 * x) * np.exp(-x / 0.03))
        bell *= np.exp(-x / 0.45) * np.minimum(1, x / 0.004)
        place(out, 0.07 * i, bell, 0.35 if i < 3 else 0.25)
    return out


def write(path, out):
    fade = int(0.03 * RATE)
    out[-fade:] *= np.linspace(1, 0, fade)
    out *= 0.6 / np.max(np.abs(out))
    with wave.open(str(path), "wb") as w:
        w.setnchannels(1)
        w.setsampwidth(2)
        w.setframerate(RATE)
        w.writeframes((out * 32767).astype("<i2").tobytes())
    print(f"{path}: {len(out) / RATE:.2f} s")


if __name__ == "__main__":
    dir = Path(sys.argv[1] if len(sys.argv) > 1 else ".")
    for name, make in [("coin", coin), ("alert", alert), ("secret", secret),
                       ("powerup", powerup), ("lotus", lotus)]:
        write(dir / f"{name}.wav", make())

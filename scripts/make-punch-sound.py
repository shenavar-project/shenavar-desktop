#!/usr/bin/env python3
"""Synthesizes the notification sound: an old punch clock taking a card.

A ratchet tick as the card goes in, the heavy "ka-CHUNK" of the stamp, and a small bell.
Generated rather than recorded, so there is no licence to track and it can be tuned here.

    python3 -I scripts/make-punch-sound.py crates/sound/punch.wav
"""

import sys
import wave

import numpy as np

RATE = 22050
rng = np.random.default_rng(1405)


def t(seconds):
    return np.arange(int(seconds * RATE)) / RATE


def lowpass(x, cutoff):
    """One-pole low-pass."""
    a = np.exp(-2 * np.pi * cutoff / RATE)
    y = np.empty_like(x)
    acc = 0.0
    for i, v in enumerate(x):
        acc = (1 - a) * v + a * acc
        y[i] = acc
    return y


def highpass(x, cutoff):
    return x - lowpass(x, cutoff)


def click(length, bright, decay):
    """A short noise burst: something hard hitting something hard."""
    n = rng.standard_normal(int(length * RATE))
    n = highpass(lowpass(n, bright), 400)
    return n * np.exp(-t(length) / decay)


def ring(length, partials, decay):
    """Metal ringing: inharmonic partials, the higher ones dying faster."""
    x = t(length)
    out = np.zeros_like(x)
    for f, amp in partials:
        out += amp * np.sin(2 * np.pi * f * x) * np.exp(-x / (decay * 800 / f))
    return out


def thunk(length):
    """The stamp landing: a low body that drops in pitch, plus felt-dulled noise."""
    x = t(length)
    freq = 70 + 60 * np.exp(-x / 0.02)
    body = np.sin(2 * np.pi * np.cumsum(freq) / RATE) * np.exp(-x / 0.06)
    dull = lowpass(rng.standard_normal(len(x)), 1200) * np.exp(-x / 0.025)
    return body + 1.5 * dull


def place(buf, at, sound, gain):
    i = int(at * RATE)
    buf[i:i + len(sound)] += gain * sound[: len(buf) - i]


out = np.zeros(int(0.85 * RATE))
# The card going in: two ratchet ticks.
for at in (0.0, 0.045):
    place(out, at, click(0.02, 6000, 0.003), 0.35)
    place(out, at, ring(0.05, [(2900, 1), (4300, 0.5)], 0.01), 0.08)
# "ka-": the lever.
place(out, 0.13, click(0.03, 4500, 0.006), 0.6)
place(out, 0.13, ring(0.08, [(1800, 1), (2650, 0.6)], 0.02), 0.12)
# "CHUNK": the stamp.
place(out, 0.19, thunk(0.25), 0.9)
place(out, 0.19, click(0.04, 3000, 0.008), 0.5)
place(out, 0.19, ring(0.2, [(1150, 1), (1730, 0.7), (2510, 0.5), (3380, 0.3)], 0.05), 0.15)
# The bell.
place(out, 0.24, ring(0.6, [(2093, 1), (4186, 0.25), (5640, 0.15)], 0.5), 0.12)

# Gentle fade at the very end, then a modest peak level (−4 dBFS).
fade = int(0.05 * RATE)
out[-fade:] *= np.linspace(1, 0, fade)
out *= 0.63 / np.max(np.abs(out))

path = sys.argv[1] if len(sys.argv) > 1 else "punch.wav"
with wave.open(path, "wb") as w:
    w.setnchannels(1)
    w.setsampwidth(2)
    w.setframerate(RATE)
    w.writeframes((out * 32767).astype("<i2").tobytes())
print(f"{path}: {len(out) / RATE:.2f} s, peak {np.max(np.abs(out)):.2f}")

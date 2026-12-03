#!/usr/bin/env python3
"""Synthesize the promo's music bed on the edit's beat grid.

Usage: music.py <sections.json> <out.wav> [hits.json]

`sections.json` lists `{"name": ..., "bars": N}` in order; the names choose
the arrangement (intro, sting, drop, drop2, rapid, breakdown, build, final,
outro). Everything is generated from oscillators and noise, so the bed has no
licensing strings attached.
"""

import json
import sys
import wave

import numpy as np
from scipy import signal

SR = 48000
BPM = 150.0
BEAT = 60.0 / BPM
BAR = 4 * BEAT
RNG = np.random.default_rng(7)

# F minor: i - VI - III - VII, one bar each.
CHORDS = [
    ("F", [41, 53, 56, 60, 65]),  # Fm
    ("Db", [37, 53, 56, 61, 65]),  # Db
    ("Ab", [44, 51, 56, 60, 63]),  # Ab
    ("Eb", [39, 51, 55, 58, 63]),  # Eb
]
ARP = [0, 2, 3, 2, 4, 3, 2, 3]
LEAD = [  # (bar offset in a 4-bar phrase, beat, midi, beats long)
    (0, 0.0, 72, 1.0),
    (0, 1.5, 68, 0.5),
    (0, 2.0, 70, 1.0),
    (0, 3.0, 72, 1.0),
    (1, 0.0, 77, 1.5),
    (1, 1.5, 75, 0.5),
    (1, 2.0, 72, 2.0),
    (2, 0.0, 75, 1.0),
    (2, 1.5, 72, 0.5),
    (2, 2.0, 70, 1.0),
    (2, 3.0, 68, 1.0),
    (3, 0.0, 70, 1.5),
    (3, 1.5, 67, 0.5),
    (3, 2.0, 70, 2.0),
]


def hz(midi):
    return 440.0 * 2 ** ((midi - 69) / 12)


def samples(seconds):
    return int(round(seconds * SR))


def env_exp(n, decay):
    return np.exp(-np.arange(n) / (decay * SR))


def lowpass(x, cutoff, order=2):
    sos = signal.butter(order, min(cutoff, SR * 0.45), "low", fs=SR, output="sos")
    return signal.sosfilt(sos, x, axis=0)


def highpass(x, cutoff, order=2):
    sos = signal.butter(order, cutoff, "high", fs=SR, output="sos")
    return signal.sosfilt(sos, x, axis=0)


def bandpass(x, lo, hi):
    sos = signal.butter(2, [lo, hi], "band", fs=SR, output="sos")
    return signal.sosfilt(sos, x, axis=0)


class Track:
    def __init__(self, seconds):
        self.data = np.zeros((samples(seconds) + SR * 4, 2))

    def add(self, start, mono_or_stereo, gain=1.0, pan=0.0):
        x = np.asarray(mono_or_stereo)
        if x.ndim == 1:
            left = np.cos((pan + 1) * np.pi / 4)
            right = np.sin((pan + 1) * np.pi / 4)
            x = np.stack([x * left, x * right], axis=1) * np.sqrt(2) / 1.0
        begin = samples(start)
        if begin >= len(self.data):
            return
        end = min(len(self.data), begin + len(x))
        self.data[begin:end] += x[: end - begin] * gain


def kick(punch=1.0):
    n = samples(0.42)
    t = np.arange(n) / SR
    freq = 54 + 150 * np.exp(-t / 0.03)
    phase = 2 * np.pi * np.cumsum(freq) / SR
    body = np.sin(phase) * np.exp(-t / 0.12)
    click = highpass(RNG.standard_normal(n), 2500) * np.exp(-t / 0.004) * 0.35
    return np.tanh((body + click) * 1.6 * punch)


def snare():
    n = samples(0.32)
    t = np.arange(n) / SR
    noise = bandpass(RNG.standard_normal(n), 900, 9000) * np.exp(-t / 0.085)
    tone = (np.sin(2 * np.pi * 190 * t) + 0.6 * np.sin(2 * np.pi * 285 * t)) * np.exp(-t / 0.05)
    return np.tanh(noise * 0.9 + tone * 0.55)


def clap():
    n = samples(0.3)
    t = np.arange(n) / SR
    noise = bandpass(RNG.standard_normal(n), 1100, 6500)
    envelope = sum(np.exp(-np.maximum(t - d, 0) / 0.012) * (t >= d) for d in (0.0, 0.011, 0.023))
    return noise * (envelope * 0.5 + np.exp(-t / 0.09) * 0.5) * 0.8


def hat(open_=False):
    n = samples(0.28 if open_ else 0.06)
    t = np.arange(n) / SR
    noise = highpass(RNG.standard_normal(n), 7500, 4)
    return noise * np.exp(-t / (0.085 if open_ else 0.014)) * 0.5


def saw(freq, n, detune=0.0, voices=1):
    t = np.arange(n) / SR
    out = np.zeros(n)
    for voice in range(voices):
        spread = 0.0 if voices == 1 else (voice / (voices - 1) - 0.5) * 2 * detune
        out += signal.sawtooth(2 * np.pi * freq * (1 + spread) * t + RNG.uniform(0, 2 * np.pi))
    return out / voices


def bass_note(midi, beats, drive=1.0):
    n = samples(beats * BEAT)
    t = np.arange(n) / SR
    f = hz(midi)
    # Most of the weight sits an octave up, where small speakers can still play it.
    tone = (
        0.5 * np.sin(2 * np.pi * f * t)
        + 0.8 * np.sin(4 * np.pi * f * t)
        + 0.6 * lowpass(saw(2 * f, n), 900)
    )
    envelope = np.minimum(t / 0.006, 1) * np.exp(-t / (beats * BEAT * 0.9))
    release = np.minimum((n - np.arange(n)) / (0.012 * SR), 1)
    return np.tanh(tone * envelope * release * 1.4 * drive)


def pluck(midi, beats, bright=2600):
    n = samples(beats * BEAT + 0.25)
    t = np.arange(n) / SR
    raw = saw(hz(midi), n, detune=0.006, voices=5)
    # A falling filter, approximated by crossfading a bright and a dark copy.
    mix = np.exp(-t / 0.07)
    tone = lowpass(raw, bright) * mix + lowpass(raw, 700) * (1 - mix)
    return tone * np.minimum(t / 0.003, 1) * np.exp(-t / 0.16)


def pad(midis, bars, cutoff=1400):
    n = samples(bars * BAR + 0.6)
    t = np.arange(n) / SR
    left = np.zeros(n)
    right = np.zeros(n)
    for midi in midis:
        left += saw(hz(midi), n, detune=0.008, voices=4)
        right += saw(hz(midi), n, detune=0.008, voices=4)
    stereo = np.stack([left, right], axis=1) / len(midis)
    stereo = lowpass(stereo, cutoff)
    envelope = np.minimum(t / 0.25, 1) * np.minimum((n - np.arange(n)) / (0.5 * SR), 1)
    return stereo * envelope[:, None]


def stab(midis, beats, cutoff=5200):
    n = samples(beats * BEAT + 0.3)
    t = np.arange(n) / SR
    left = sum(saw(hz(m), n, detune=0.010, voices=6) for m in midis)
    right = sum(saw(hz(m), n, detune=0.010, voices=6) for m in midis)
    stereo = lowpass(np.stack([left, right], axis=1) / len(midis), cutoff)
    gate = np.minimum(t / 0.004, 1) * np.where(
        t < beats * BEAT, 1.0, np.exp(-(t - beats * BEAT) / 0.06)
    )
    return stereo * gate[:, None]


def riser(bars):
    n = samples(bars * BAR)
    p = np.arange(n) / n
    noise = RNG.standard_normal(n)
    out = np.zeros(n)
    # Sweep a band upward in a few stages.
    stages = 24
    for stage in range(stages):
        lo = 300 * (36 ** (stage / stages))
        window = np.clip(1 - np.abs(p * stages - stage - 0.5) / 1.2, 0, 1)
        out += bandpass(noise, lo, lo * 1.9) * window
    tone = np.sin(2 * np.pi * np.cumsum(180 * 4**p) / SR) * 0.25
    return (out * 0.6 + tone) * p**2.2


def impact():
    n = samples(3.2)
    t = np.arange(n) / SR
    boom = np.sin(2 * np.pi * np.cumsum(38 + 60 * np.exp(-t / 0.08)) / SR) * np.exp(-t / 0.7)
    crash = highpass(RNG.standard_normal(n), 2800) * np.exp(-t / 0.55) * 0.35
    thud = lowpass(RNG.standard_normal(n), 220) * np.exp(-t / 0.12) * 1.2
    return np.tanh(boom * 1.6 + thud) + crash


def goal_hit():
    """A shorter impact for a goal landing mid-phrase."""
    n = samples(1.6)
    t = np.arange(n) / SR
    boom = np.sin(2 * np.pi * np.cumsum(48 + 90 * np.exp(-t / 0.05)) / SR) * np.exp(-t / 0.22)
    crash = highpass(RNG.standard_normal(n), 3200) * np.exp(-t / 0.3) * 0.5
    thud = lowpass(RNG.standard_normal(n), 260) * np.exp(-t / 0.09) * 1.0
    return np.tanh(boom * 1.4 + thud) + crash


def reverb(x, seconds=2.4, wet=0.25):
    n = samples(seconds)
    t = np.arange(n) / SR
    ir = RNG.standard_normal((n, 2)) * np.exp(-t / (seconds / 5.5))[:, None]
    ir = lowpass(highpass(ir, 220), 6500)
    ir /= np.sqrt((ir**2).sum(axis=0))
    wet_signal = np.stack(
        [signal.fftconvolve(x[:, ch], ir[:, ch])[: len(x)] for ch in range(2)], axis=1
    )
    return x + wet_signal * wet


def render(sections, goals=()):
    total_bars = sum(section["bars"] for section in sections)
    seconds = total_bars * BAR
    drums = Track(seconds)
    low = Track(seconds)
    music = Track(seconds)
    fx = Track(seconds)
    kicks = []

    def add_kick(time, gain=1.0):
        drums.add(time, kick(), 0.95 * gain)
        kicks.append(time)

    bar_index = 0
    for number, section in enumerate(sections):
        name = section["name"]
        following = sections[number + 1]["name"] if number + 1 < len(sections) else None
        for local in range(section["bars"]):
            start = bar_index * BAR
            root, chord = CHORDS[local % 4]
            last_bar = local == section["bars"] - 1
            progress = local / max(1, section["bars"])

            if name == "intro":
                music.add(start, pad(chord[1:], 1, cutoff=500 + 900 * progress), 0.16)
                add_kick(start, 0.75)
                if local >= 2:
                    add_kick(start + 2.5 * BEAT, 0.6)
                for step in range(8):
                    level = (0.05 + 0.10 * progress) * (1.0 if step % 2 == 0 else 0.6)
                    music.add(
                        start + step * BEAT / 2,
                        pluck(chord[1 + ARP[step] % 4] + 12, 0.5, bright=900 + 2200 * progress),
                        level,
                        pan=0.5 * (-1) ** step,
                    )
                low.add(start, bass_note(chord[0] - 12, 4), 0.5)
                if local >= 2:
                    for step in range(8):
                        drums.add(start + step * BEAT / 2, hat(), 0.12 + 0.12 * progress)

            elif name == "sting":
                if local == 0:
                    fx.add(start, impact(), 0.95)
                    low.add(start, bass_note(29, 6), 0.75)
                    music.add(start, pad([53, 56, 60, 65, 72], section["bars"], cutoff=2600), 0.22)

            elif name in ("drop", "drop2", "rapid", "final"):
                rapid = name == "rapid"
                if rapid:
                    for beat in range(4):
                        add_kick(start + beat * BEAT)
                    for beat in (1, 3):
                        drums.add(start + beat * BEAT, snare(), 0.6)
                        drums.add(start + beat * BEAT, clap(), 0.4)
                else:
                    add_kick(start)
                    add_kick(start + 1.5 * BEAT, 0.85)
                    if local % 2 == 1:
                        add_kick(start + 3.5 * BEAT, 0.7)
                    drums.add(start + 2 * BEAT, snare(), 0.72)
                    drums.add(start + 2 * BEAT, clap(), 0.5)
                for step in range(16):
                    accent = 1.0 if step % 4 == 0 else (0.75 if step % 2 == 0 else 0.45)
                    if step % 2 == 0 or rapid or (local % 4 == 3 and step >= 12):
                        drums.add(
                            start + step * BEAT / 4, hat(), 0.26 * accent, pan=0.3 * (-1) ** step
                        )
                drums.add(start + 2.5 * BEAT, hat(open_=True), 0.2, pan=-0.2)
                if local % 4 == 0:
                    fx.add(start, impact(), 0.42 if local else 0.8)

                # Bass: eighths that leave room for the kick.
                pattern = [0, 1, 1, 0, 1, 1, 1, 1] if not rapid else [0, 1, 0, 1, 0, 1, 0, 1]
                for step, on in enumerate(pattern):
                    if on:
                        octave = 12 if step in (3, 6) and not rapid else 0
                        low.add(
                            start + step * BEAT / 2, bass_note(chord[0] - 12 + octave, 0.5), 0.62
                        )
                    else:
                        low.add(start + step * BEAT / 2, bass_note(chord[0] - 12, 0.5), 0.3)

                # Chord stabs on a syncopated rhythm.
                hits = (
                    [(0.0, 0.75), (1.5, 0.5), (3.0, 0.5)]
                    if not rapid
                    else [(0.0, 0.4), (1.0, 0.4), (2.0, 0.4), (3.0, 0.4)]
                )
                for beat, length in hits:
                    music.add(start + beat * BEAT, stab(chord[1:], length), 0.2)
                for step in range(16):
                    note = chord[1 + ARP[step % 8] % 4] + (24 if step % 8 >= 4 else 12)
                    music.add(
                        start + step * BEAT / 4, pluck(note, 0.25), 0.085, pan=0.6 * (-1) ** step
                    )
                if name in ("drop2", "final", "rapid"):
                    for phrase_bar, beat, midi, length in LEAD:
                        if phrase_bar == local % 4:
                            music.add(
                                start + beat * BEAT, pluck(midi + 12, length, bright=4200), 0.17
                            )
                            music.add(start + beat * BEAT, stab([midi], length, cutoff=3200), 0.09)

            elif name == "breakdown":
                music.add(start, pad(chord[1:], 1, cutoff=1500), 0.24)
                low.add(start, bass_note(chord[0] - 12, 4), 0.45)
                for step in range(8):
                    music.add(
                        start + step * BEAT / 2,
                        pluck(chord[1 + ARP[step] % 4] + 12, 0.5, bright=1800),
                        0.11,
                        pan=0.5 * (-1) ** step,
                    )
                if local % 2 == 0:
                    add_kick(start, 0.7)

            elif name == "build":
                music.add(start, pad(chord[1:], 1, cutoff=1200 + 2600 * progress), 0.22)
                low.add(start, bass_note(chord[0] - 12, 4), 0.5)
                # The snare roll doubles every other bar.
                division = [2, 2, 4, 8][min(3, int(progress * 4))]
                for step in range(division * 2):
                    drums.add(
                        start + step * BAR / (division * 2),
                        snare(),
                        0.22 + 0.4 * progress * (step / (division * 2) * 0.5 + 0.5),
                    )
                add_kick(start, 0.8)
                for step in range(8):
                    music.add(
                        start + step * BEAT / 2,
                        pluck(chord[1 + ARP[step] % 4] + 12, 0.5, bright=1500 + 3000 * progress),
                        0.11,
                        pan=0.5 * (-1) ** step,
                    )

            elif name == "outro":
                if local == 0:
                    fx.add(start, impact(), 0.95)
                    music.add(
                        start, pad([41, 53, 56, 60, 65, 72], section["bars"], cutoff=2200), 0.3
                    )
                    low.add(start, bass_note(29, 8), 0.7)
                    for step, midi in enumerate([72, 68, 65, 60]):
                        music.add(
                            start + step * BEAT * 1.5,
                            pluck(midi + 12, 2, bright=3000),
                            0.14 / (1 + step * 0.4),
                        )

            # Risers and drum fills into the next section.
            if last_bar and following in ("drop", "drop2", "rapid", "final", "sting", "outro"):
                bars = min(section["bars"], 2 if name != "sting" else 1)
                fx.add(start + BAR - bars * BAR, riser(bars), 0.3)
                if name in ("drop", "drop2", "rapid"):
                    for step in range(8):
                        drums.add(start + 2 * BEAT + step * BEAT / 4, snare(), 0.3 + 0.05 * step)
            bar_index += 1

    for time in goals:
        fx.add(time, goal_hit(), 0.6)

    # Sidechain the bass and music to the kick.
    duck = np.ones(len(music.data))
    t = np.arange(samples(0.3)) / SR
    shape = 1 - 0.72 * np.exp(-t / 0.085)
    for time in kicks:
        begin = samples(time)
        end = min(len(duck), begin + len(shape))
        duck[begin:end] = np.minimum(duck[begin:end], shape[: end - begin])
    low.data *= duck[:, None]
    music.data *= (0.35 + 0.65 * duck)[:, None]

    mix = (
        drums.data * 0.72
        + low.data * 0.4
        + reverb(music.data, wet=0.3) * 4.6
        + reverb(fx.data, 3.0, wet=0.35)
    )
    mix = reverb(mix, 1.2, wet=0.06)
    mix = highpass(mix, 36)
    mix = np.tanh(mix * 1.15)
    mix = mix[: samples(seconds + 3.0)]
    # Let the outro ring, then fade the tail.
    tail = samples(2.5)
    mix[-tail:] *= np.linspace(1, 0, tail)[:, None] ** 2
    peak = np.abs(mix).max()
    return mix / peak * 0.89


def main():
    sections = json.load(open(sys.argv[1]))
    hits = json.load(open(sys.argv[3])) if len(sys.argv) > 3 else ()
    mix = render(sections, hits)
    with wave.open(sys.argv[2], "wb") as out:
        out.setnchannels(2)
        out.setsampwidth(2)
        out.setframerate(SR)
        out.writeframes((mix * 32767).astype("<i2").tobytes())
    rms = np.sqrt((mix**2).mean())
    print(f"{len(mix) / SR:.2f}s peak={np.abs(mix).max():.2f} rms={20 * np.log10(rms):.1f} dBFS")


if __name__ == "__main__":
    main()

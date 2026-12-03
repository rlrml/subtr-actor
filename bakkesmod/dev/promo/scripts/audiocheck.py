#!/usr/bin/env python3
"""Band energies of a wav between two times: audiocheck.py <wav> [start] [end]."""

import sys
import wave

import numpy as np
from scipy import signal

w = wave.open(sys.argv[1])
sr = w.getframerate()
x = (
    np.frombuffer(w.readframes(w.getnframes()), "<i2").reshape(-1, w.getnchannels()).mean(axis=1)
    / 32768
)
start = float(sys.argv[2]) if len(sys.argv) > 2 else 0
end = float(sys.argv[3]) if len(sys.argv) > 3 else len(x) / sr
f, p = signal.welch(x[int(start * sr) : int(end * sr)], sr, nperseg=8192)
for lo, hi in ((20, 60), (60, 120), (120, 300), (300, 1000), (1000, 4000), (4000, 12000)):
    m = (f >= lo) & (f < hi)
    print(f"{lo:5d}-{hi:<5d} {10 * np.log10(p[m].sum()):6.1f} dB")

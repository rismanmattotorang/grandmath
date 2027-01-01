#!/usr/bin/env python3
"""A quiet pad under the film, made from sine waves, so that there is no licence to ask for.
usage: make_sound.py <seconds> <out.wav>"""
import sys, wave
import numpy as np

RATE = 44100
CHORDS = [(110, 164.81, 220, 277.18, 329.63), (92.5, 138.59, 220, 277.18, 369.99), (73.42, 146.83, 220, 293.66, 369.99), (82.41, 164.81, 207.65, 246.94, 329.63)]

def main():
    seconds = float(sys.argv[1]); time = np.arange(int(seconds * RATE)) / RATE; both = np.zeros((2, time.size)); bar = 6.0
    for at in range(int(seconds / bar) + 1):
        start = at * bar; local = time - start; loud = np.clip(local / 2.2, 0, 1) * np.clip((bar + 2.5 - local) / 2.5, 0, 1)
        for voice, pitch in enumerate(CHORDS[at % 4]):
            for side in (0, 1):
                drift = 1 + (0.0012 if side else -0.0012) * (voice % 2 * 2 - 1)
                wave_ = np.sin(2 * np.pi * pitch * drift * time) + 0.25 * np.sin(4 * np.pi * pitch * drift * time)
                both[side] += loud * wave_ * 0.5 / (voice + 2)
        # One soft bell in each bar, a fifth apart between the ears.
        for side, pitch in enumerate((CHORDS[at % 4][3] * 2, CHORDS[at % 4][4] * 2)):
            bell = local - 1.5 - 1.5 * side
            both[side] += np.where(bell > 0, np.exp(-np.clip(bell, 0, None) * 1.1) * np.sin(2 * np.pi * pitch * bell), 0) * 0.16
    both *= np.clip(time / 2, 0, 1) * np.clip((seconds - time) / 3.5, 0, 1); both *= 0.32 / np.abs(both).max()
    with wave.open(sys.argv[2], "wb") as out:
        out.setnchannels(2); out.setsampwidth(2); out.setframerate(RATE); out.writeframes((both.T * 32767).astype("<i2").tobytes())

if __name__ == "__main__": main()

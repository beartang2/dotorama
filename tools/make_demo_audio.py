#!/usr/bin/env python3
"""데모 게임의 음악과 효과음을 합성합니다.

남의 녹음을 쓰지 않아 저작권 걱정 없이 나눠 줄 수 있습니다. numpy와 ffmpeg가 필요합니다.
반복되는 소리는 끝을 넘어간 여운을 처음에 더해, 이어지는 곳이 들리지 않습니다.

    python3 tools/make_demo_audio.py games/lantern/assets/sounds
"""

import subprocess
import sys
from pathlib import Path

import numpy as np

RATE = 44_100
rng = np.random.default_rng(7)


# ── 도구 ──────────────────────────────────────────────


def seconds(n):
    return np.arange(int(n * RATE)) / RATE


def add(track, sound, at, pan=0.0):
    """`at`초 자리에 더합니다. 끝을 넘으면 처음으로 돌아갑니다."""
    where = (int(at * RATE) + np.arange(len(sound))) % len(track)
    angle = (pan + 1) * np.pi / 4
    np.add.at(track[:, 0], where, sound * np.cos(angle))
    np.add.at(track[:, 1], where, sound * np.sin(angle))


def looping_noise(length, shape):
    """처음과 끝이 이어지는 잡음. `shape(주파수)`가 세기를 정합니다."""
    n = int(length * RATE)
    freq = np.fft.rfftfreq(n, 1 / RATE)
    phase = rng.uniform(0, 2 * np.pi, len(freq))
    wave = np.fft.irfft(shape(np.maximum(freq, 1)) * np.exp(1j * phase), n)
    return wave / np.abs(wave).max()


def band(low, high, slope=2):
    return lambda f: 1 / ((1 + (low / f) ** slope) * (1 + (f / high) ** slope))


def slow(length, depth, cycles):
    """처음과 끝이 이어지는 느린 출렁임"""
    t = seconds(length) / length
    waves = sum(np.sin(2 * np.pi * (c * t + rng.random())) for c in cycles) / len(cycles)
    return 1 + depth * waves


def reverb(track, length, amount):
    """잔향. 반복되는 소리이므로 원형으로 겹칩니다."""
    t = seconds(length)
    n = len(track)
    out = track.copy()
    for side in range(2):
        tail = rng.normal(size=len(t)) * np.exp(-6.0 * t / length) * np.minimum(t / 0.02, 1)
        spectrum = np.fft.rfft(tail, n)
        freq = np.fft.rfftfreq(n, 1 / RATE)
        spectrum *= band(180, 4200)(np.maximum(freq, 1))
        wet = np.fft.irfft(np.fft.rfft(track[:, side]) * spectrum, n)
        out[:, side] += amount * wet / np.sqrt(np.sum(tail**2))
    return out


def save(folder, name, wave, peak, quality=4):
    wave = np.asarray(wave, dtype=np.float64)
    if wave.ndim == 1:
        wave = wave[:, None]
    wave = wave * peak / np.abs(wave).max()
    raw = (wave * 32767).astype("<i2").tobytes()
    out = folder / f"{name}.ogg"
    subprocess.run(
        ["ffmpeg", "-y", "-loglevel", "error", "-f", "s16le", "-ar", str(RATE)]
        + ["-ac", str(wave.shape[1]), "-i", "-", "-c:a", "libvorbis", "-q:a", str(quality)]
        + ["-map_metadata", "-1", "-fflags", "+bitexact", "-flags:a", "+bitexact", str(out)],
        input=raw,
        check=True,
    )
    rms = 20 * np.log10(np.sqrt(np.mean(wave**2)))
    print(f"{out.name:18} {len(wave) / RATE:5.2f}초  평균 {rms:6.1f}dB  {out.stat().st_size // 1024}KB")


# ── 악기 ──────────────────────────────────────────────

NAMES = {"C": 0, "C#": 1, "D": 2, "D#": 3, "E": 4, "F": 5, "F#": 6, "G": 7, "G#": 8, "A": 9, "A#": 10, "B": 11}


def pitch(name):
    return 440.0 * 2 ** ((NAMES[name[:-1]] + 12 * int(name[-1]) - 57) / 12)


def harp(freq, volume):
    t = seconds(2.6)
    wave = sum(
        np.sin(2 * np.pi * freq * k * t * (1 + 0.0003 * k * k)) * np.exp(-t * (1.6 + 1.1 * k)) / k**1.4
        for k in range(1, 8)
    )
    return volume * wave * np.minimum(t / 0.004, 1)


def music_box(freq, volume):
    t = seconds(2.8)
    partials = [(1, 1.0, 2.0), (2.0, 0.22, 3.2), (3.01, 0.10, 5.0), (5.4, 0.07, 9.0)]
    wave = sum(a * np.sin(2 * np.pi * freq * r * t) * np.exp(-t * d) for r, a, d in partials)
    return volume * wave * np.minimum(t / 0.002, 1)


def ocarina(freq, length, volume):
    t = seconds(length + 0.25)
    vibrato = 0.004 * np.sin(2 * np.pi * 5.1 * t) * np.clip((t - 0.25) / 0.4, 0, 1)
    phase = 2 * np.pi * np.cumsum(freq * (1 + vibrato)) / RATE
    wave = np.sin(phase) + 0.14 * np.sin(2 * phase) + 0.05 * np.sin(3 * phase)
    breath = np.convolve(rng.normal(size=len(t)), np.ones(6) / 6, "same") * 0.02
    envelope = np.minimum(t / 0.07, 1) * np.clip((length + 0.25 - t) / 0.25, 0, 1)
    return volume * (wave + breath) * envelope


def pad(freq, length, volume):
    t = seconds(length + 1.6)
    wave = 0
    for detune in (-0.0025, 0.0, 0.0028):
        base = 2 * np.pi * freq * (1 + detune) * t + rng.uniform(0, 6)
        wave = wave + sum(np.sin(k * base) / k**2.2 for k in range(1, 6))
    envelope = np.minimum(t / 1.1, 1) * np.clip((length + 1.6 - t) / 1.6, 0, 1)
    return volume * wave * envelope**1.5


def bass(freq, length, volume):
    t = seconds(length)
    wave = np.sin(2 * np.pi * freq * t) + 0.25 * np.sin(4 * np.pi * freq * t)
    return volume * wave * np.minimum(t / 0.02, 1) * np.exp(-1.1 * t) * np.clip((length - t) / 0.1, 0, 1)


# ── 음악 ──────────────────────────────────────────────

BEAT = 60 / 76
# (베이스, 화음). 한 줄이 한 마디입니다.
BARS = [
    ("D2", "D3 A3 E4 F#4"), ("C#2", "C#3 A3 E4 A4"), ("B1", "B2 F#3 D4 A4"), ("F#2", "F#3 A3 C#4 E4"),
    ("G2", "G3 B3 D4 F#4"), ("F#2", "F#3 A3 D4 A4"), ("E2", "E3 B3 D4 G4"), ("A2", "A3 D4 E4 A4"),
    ("G2", "G3 B3 D4 F#4"), ("G2", "G3 A3 C#4 E4"), ("F#2", "F#3 A3 C#4 E4"), ("B1", "B2 F#3 A3 D4"),
    ("E2", "E3 G3 B3 D4"), ("F#2", "F#3 A3 C#4 E4"), ("G2", "G3 B3 D4 A4"), ("A2", "A3 D4 G4 A4"),
]
# (음, 박). `-`는 쉼표
MELODY = [
    "F#5:2 A5:1 B5:1", "A5:3 E5:1", "D5:1.5 E5:.5 F#5:1 A5:1", "E5:3 -:1",
    "G5:1.5 F#5:.5 E5:1 D5:1", "F#5:2 D5:1 A4:1", "B4:1 D5:1 E5:1 G5:1", "E5:3 -:1",
    "B5:2 A5:1 G5:1", "A5:2 E5:1 C#5:1", "F#5:1.5 E5:.5 C#5:2", "D5:1 F#5:1 B5:2",
    "G5:1.5 F#5:.5 E5:2", "A5:1.5 E5:.5 C#5:1 E5:1", "D5:1 G5:1 B5:1 A5:1", "A5:2 E5:1 -:1",
]
PATTERN = [0, 2, 1, 3, 2, 1, 3, 2]


def music():
    track = np.zeros((int(len(BARS) * 4 * BEAT * RATE), 2))
    human = lambda: rng.normal(0, 0.006)
    for bar, ((low, chord), line) in enumerate(zip(BARS, MELODY)):
        start = bar * 4 * BEAT
        notes = chord.split()
        add(track, bass(pitch(low), 4 * BEAT, 0.34), start)
        for i, note in enumerate(notes):
            add(track, pad(pitch(note), 4 * BEAT - 0.6, 0.045), start, pan=(i - 1.5) * 0.35)
        for step, index in enumerate(PATTERN):
            volume = 0.17 if step % 4 == 0 else 0.11 + 0.02 * rng.random()
            add(track, harp(pitch(notes[index]), volume), start + step * BEAT / 2 + human(), pan=-0.35 + index * 0.18)
        at = start
        for item in line.split():
            note, beats = item.split(":")
            length = float(beats) * BEAT
            if note != "-":
                # 앞 절반은 오르골, 뒤 절반은 오카리나가 노래하고 오르골이 옥타브 위에서 받칩니다.
                if bar < 8:
                    add(track, music_box(pitch(note), 0.30), at + human(), pan=0.18)
                else:
                    add(track, ocarina(pitch(note), length * 0.92, 0.16), at + human(), pan=-0.12)
                    add(track, music_box(pitch(note) * 2, 0.05), at + human(), pan=0.3)
            at += length
    return reverb(track, 2.4, 0.34)


# ── 배경 소리 ──────────────────────────────────────────


def night(length=16.0):
    track = np.zeros((int(length * RATE), 2))
    for side in range(2):
        wind = looping_noise(length, band(90, 420)) * slow(length, 0.5, (1, 2, 3))
        track[:, side] += 0.10 * wind
    # 귀뚜라미 세 마리. 저마다 높이와 박자가 다릅니다.
    for freq, period, pan, volume in [(4300, 0.8, -0.7, 0.055), (3900, 1.0, 0.6, 0.040), (4750, 1.6, 0.1, 0.022)]:
        for i in range(round(length / period)):
            if rng.random() < 0.12:
                continue
            t = seconds(0.24)
            pulses = np.maximum(np.sin(2 * np.pi * 16.6 * t), 0) ** 1.5
            chirp = np.sin(2 * np.pi * freq * t) * pulses * np.sin(np.pi * t / 0.24)
            add(track, volume * chirp * rng.uniform(0.7, 1), i * period + rng.normal(0, 0.02), pan)
    return track


def campfire(length=9.0):
    out = 0.35 * looping_noise(length, band(60, 260)) * slow(length, 0.35, (3, 5, 7))
    out += 0.05 * looping_noise(length, band(900, 5000)) * slow(length, 0.5, (4, 9))
    track = np.stack([out, out], axis=1)
    for _ in range(95):
        t = seconds(rng.uniform(0.006, 0.035))
        snap = rng.normal(size=len(t)) * np.exp(-t * rng.uniform(150, 420))
        snap = np.diff(snap, prepend=0)
        add(track, min(rng.pareto(2.2) * 0.10, 0.75) * snap, rng.uniform(0, length))
    return track.mean(axis=1)


def waterfall(length=8.0):
    deep = looping_noise(length, band(120, 700)) * slow(length, 0.12, (3, 5, 8))
    spray = looping_noise(length, band(900, 5200)) * slow(length, 0.18, (4, 7, 11))
    return deep + 0.45 * spray


def stream(length=10.0):
    out = 0.25 * looping_noise(length, band(300, 1600)) * slow(length, 0.3, (3, 4, 9))
    track = np.stack([out, out], axis=1)
    # 물방울: 짧게 올라가는 휘파람 같은 소리가 겹치면 졸졸 흐르는 느낌이 납니다.
    for _ in range(260):
        t = seconds(rng.uniform(0.02, 0.07))
        freq = rng.uniform(380, 1300)
        rise = freq * (1 + rng.uniform(1, 6) * t)
        blip = np.sin(2 * np.pi * np.cumsum(rise) / RATE) * np.sin(np.pi * t / t[-1]) ** 2
        add(track, rng.uniform(0.02, 0.11) * blip, rng.uniform(0, length))
    return track.mean(axis=1)


# ── 짧은 소리 ──────────────────────────────────────────


def step(low, high, noise, thump, decay):
    """발소리: 바닥을 스치는 잡음과 발이 닿는 울림"""
    t = seconds(0.16)
    scrape = looping_noise(0.16, band(low, high)) * np.exp(-t * decay)
    body = np.sin(2 * np.pi * thump * t * (1 - 0.8 * t)) * np.exp(-t * 55)
    return (noise * scrape + (1 - noise) * body) * np.minimum(t / 0.003, 1) * np.clip((0.16 - t) / 0.02, 0, 1)


def letter():
    t = seconds(0.05)
    wave = np.sin(2 * np.pi * 540 * t) + 0.3 * np.sin(2 * np.pi * 1080 * t)
    return wave * np.minimum(t / 0.003, 1) * np.exp(-t * 60) * np.clip((0.05 - t) / 0.01, 0, 1)


def lamp():
    t = seconds(0.9)
    click = rng.normal(size=len(t)) * np.exp(-t * 300) * 0.5
    bell = sum(np.sin(2 * np.pi * f * t) * np.exp(-t * d) * a for f, a, d in [(1175, 0.5, 6), (1760, 0.3, 8), (2960, 0.1, 14)])
    return (click + bell) * np.clip((0.9 - t) / 0.1, 0, 1)


def door():
    """걸쇠가 풀리는 소리, 짧은 삐걱, 닫히는 울림"""
    t = seconds(0.7)
    out = np.zeros(len(t))
    for at, freq, volume in [(0.0, 900, 0.5), (0.06, 640, 0.7), (0.42, 110, 1.0)]:
        late = np.maximum(t - at, 0)
        hit = np.sin(2 * np.pi * freq * late) + 0.6 * rng.normal(size=len(t)) * np.exp(-late * 160)
        out += volume * hit * np.exp(-late * (26 if freq < 200 else 90)) * (t >= at)
    # 삐걱: 끊겼다 붙었다 하는 마찰을 높이가 오르는 톱니로 흉내 냅니다.
    creak = (t > 0.12) & (t < 0.40)
    phase = np.cumsum((210 + 190 * t) / RATE)
    out += 0.16 * creak * (2 * (phase % 1) - 1) * np.sin(np.pi * np.clip((t - 0.12) / 0.28, 0, 1)) ** 2
    return out * np.clip((0.7 - t) / 0.08, 0, 1)


def main():
    folder = Path(sys.argv[1])
    folder.mkdir(parents=True, exist_ok=True)
    save(folder, "music_village", music(), 0.62)
    save(folder, "night", night(), 0.30)
    save(folder, "campfire", campfire(), 0.6)
    save(folder, "waterfall", waterfall(), 0.6)
    save(folder, "stream", stream(), 0.5)
    save(folder, "step_grass", step(700, 3800, 0.8, 95, 32), 0.35)
    save(folder, "step_stone", step(1400, 6000, 0.45, 210, 70), 0.42)
    save(folder, "step_wood", step(500, 2200, 0.3, 150, 60), 0.5)
    save(folder, "step_dirt", step(300, 1800, 0.65, 85, 42), 0.42)
    save(folder, "letter", letter(), 0.35)
    save(folder, "lamp", lamp(), 0.4)
    save(folder, "door", door(), 0.45)


main()

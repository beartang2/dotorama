#!/usr/bin/env python3
"""실험: 마을의 벽에서 반사된 빛이 화면을 얼마나 바꾸는가?

hrc.c와 함께 씁니다. 벽이 등불을 받아 내는 빛을 2D 장면으로 만들고(prepare),
계산된 반사광을 땅이 이미 받는 빛과 비교합니다(compare).

    python3 tools/experiments/hrc_map.py prepare /tmp/village.txt
    (cd /tmp && ./hrc map village.txt village)
    python3 tools/experiments/hrc_map.py compare /tmp/village_hrc.raw
"""

import json
import sys
from pathlib import Path

import numpy as np
from PIL import Image

ASSETS = Path(__file__).parents[2] / "games/lantern/assets"
SIDE = 256
UNIT = 7  # 한 칸이 몇 픽셀인지
OFFSET = np.array([9, 30])  # 지도를 가운데에 놓습니다


def linear(value):
    c = np.array([int(value[i : i + 2], 16) for i in (1, 3, 5)]) / 255
    return np.where(c <= 0.04045, c / 12.92, ((c + 0.055) / 1.055) ** 2.4)


scene = json.loads((ASSETS / "scenes/village.json").read_text())
tiles = json.loads((ASSETS / "tiles/village.json").read_text())
sheet = np.asarray(Image.open(ASSETS / "tiles/village.png").convert("RGB")) / 255
sheet = np.where(sheet <= 0.04045, sheet / 12.92, ((sheet + 0.055) / 1.055) ** 2.4)


def tile_color(index):
    row, col = divmod(index, sheet.shape[1] // 16)
    return sheet[row * 16 : row * 16 + 16, col * 16 : col * 16 + 16].mean((0, 1))


legend = scene["terrain"]["legend"]
height = np.zeros((SIDE, SIDE))
albedo = np.zeros((SIDE, SIDE, 3))
for z, (names, levels) in enumerate(zip(scene["terrain"]["tiles"], scene["terrain"]["heights"])):
    for x, (glyph, level) in enumerate(zip(names, levels)):
        left, top = OFFSET + np.array([x, z]) * UNIT
        cell = np.s_[top : top + UNIT, left : left + UNIT]
        height[cell] = int(level, 36) / 2
        albedo[cell] = tile_color(tiles["tiles"][legend[glyph]]["side"][0])
walls = height >= 1.0
lamps = [e for e in scene["entities"] if "light" in e]


def lamp_light(points, up):
    """셰이더의 falloff와 같은 식. `up`이면 땅, 아니면 등불을 마주 보는 벽이 받는 빛"""
    total = np.zeros((len(points), 3))
    for lamp in lamps:
        light = lamp["light"]
        at = np.array(lamp["pos"]) * UNIT + OFFSET
        gap = (at - points) / UNIT
        flat = np.hypot(*gap.T)
        rise = light.get("height", 1.0)
        d2 = flat**2 + rise**2
        radius = light.get("radius", 6.0)
        window = np.clip(1 - (d2 / radius**2) ** 2, 0, 1)
        facing = (rise if up else flat) / np.sqrt(d2)
        steps = np.linspace(0, 1, 60)[None, :, None]
        path = points[:, None] + (at - points)[:, None] * steps * 0.97
        xs, ys = np.clip(np.rint(path).astype(int), 0, SIDE - 1).transpose(2, 0, 1)
        clear = ~walls[ys, xs][:, 3:].any(1)
        amount = window**2 / (d2 + 1) * facing * clear
        total += amount[:, None] * linear(light["color"]) * light.get("intensity", 5.0)
    return total


def prepare(path):
    edge = np.zeros_like(walls)
    outside = np.zeros((SIDE, SIDE, 2))
    for dy, dx in [(0, 1), (0, -1), (1, 0), (-1, 0)]:
        touches = walls & ~np.roll(walls, (-dy, -dx), (0, 1))
        edge |= touches
        outside[touches] += (dx, dy)
    ys, xs = np.nonzero(edge)
    points = np.stack([xs, ys], 1) + outside[ys, xs]
    light = np.zeros((SIDE, SIDE, 3))
    light[ys, xs] = lamp_light(points.astype(float), up=False) * albedo[ys, xs]
    out = np.concatenate([light, np.where(walls, 4.0, 0.0)[..., None]], 2)
    np.savetxt(path, out.reshape(-1, 4), fmt="%.6g")
    print(f"벽 {edge.sum()}픽셀, 가장 밝은 벽 {light.max():.2f}")


def compare(path):
    fluence = np.fromfile(path, "<f4").reshape(SIDE, SIDE, 3)
    # 땅은 위쪽 반구만 받으므로 평균 밝기의 절반입니다. 벽이 무한히 높다고 본 값이라 실제보다 큽니다.
    bounce = fluence / (2 * np.pi) * 0.5
    ys, xs = np.nonzero(~walls)
    env = scene["environment"]
    ambient = linear(env["ambient"]["sky"]) * env["ambient"]["intensity"]
    moon = linear(env["sun"]["color"]) * env["sun"]["intensity"] * np.sin(np.radians(env["sun"]["elevation"]))
    direct = np.zeros((SIDE, SIDE, 3))
    direct[ys, xs] = lamp_light(np.stack([xs, ys], 1).astype(float), up=True)
    base = direct + ambient + moon
    ratio = bounce.sum(2) / base.sum(2)
    near = np.zeros_like(walls)
    for dy in range(-UNIT, UNIT + 1):
        for dx in range(-UNIT, UNIT + 1):
            near |= np.roll(walls, (dy, dx), (0, 1))
    inside = (xs >= OFFSET[0]) & (xs < OFFSET[0] + 34 * UNIT) & (ys >= OFFSET[1]) & (ys < OFFSET[1] + 28 * UNIT)
    ground = np.zeros_like(walls)
    ground[ys[inside], xs[inside]] = True
    for name, mask in [("땅 전체", ground), ("벽에서 한 칸 안", ground & near)]:
        r = 100 * ratio[mask]
        print(f"{name:10} 반사광 / 이미 받는 빛:  중앙값 {np.median(r):.1f}%  상위 5% {np.percentile(r, 95):.1f}%  최대 {r.max():.1f}%")


{"prepare": prepare, "compare": compare}[sys.argv[1]](sys.argv[2])

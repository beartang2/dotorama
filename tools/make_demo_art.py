#!/usr/bin/env python3
"""데모 게임의 도트 그림을 만듭니다. 결과 PNG는 저장소에 들어 있으므로 보통은 실행할 필요가 없습니다.

    python3 tools/make_demo_art.py

모든 그림은 이 스크립트가 처음부터 그린 원본입니다.
"""
import json
import math
import random
from pathlib import Path

from PIL import Image

OUT = Path(__file__).resolve().parent.parent / "games/lantern/assets"


def rgb(text):
    return tuple(int(text[i : i + 2], 16) for i in (1, 3, 5)) + (255,)


def ramp(*colors):
    return [rgb(c) for c in colors]


GRASS = ramp("#2c4535", "#3b5f3b", "#507a41", "#6b964a", "#8fb35a")
DIRT = ramp("#3a2a2b", "#543a33", "#705040", "#8d6b50", "#a98763")
STONE = ramp("#3b3d4d", "#54586a", "#727888", "#949bab", "#b7bec9")
WOOD = ramp("#38242a", "#573830", "#7a523b", "#9e724b", "#c29a66")
PLASTER = ramp("#8c8079", "#b5a695", "#d3c5ab", "#e8dcc2")
ROOF = ramp("#43243a", "#6b3040", "#964343", "#bd604b", "#d9875d")
WATER = ramp("#1f3a57", "#285072", "#336a8c", "#4689a4")
LEAF = ramp("#1f3a3b", "#2b5445", "#3f714b", "#5f9150", "#8fb55e")
PINE = ramp("#182f38", "#214741", "#2f6049", "#477b50", "#6b9a5a")
AUTUMN = ramp("#4a2a35", "#7a3b37", "#ab5839", "#d4823f", "#eeb35a")
FLAME = ["#fff4c4", "#ffd97a", "#ffa94d"]
WINDOW = "#ffdf94"
CLEAR = (0, 0, 0, 0)


class Canvas:
    def __init__(self, w, h, fill=CLEAR):
        self.w, self.h = w, h
        self.img = Image.new("RGBA", (w, h), fill)
        self.px = self.img.load()

    def set(self, x, y, c):
        if 0 <= x < self.w and 0 <= y < self.h:
            self.px[x, y] = c

    def get(self, x, y):
        return self.px[x, y] if 0 <= x < self.w and 0 <= y < self.h else CLEAR

    def rect(self, x0, y0, x1, y1, c):
        for y in range(y0, y1 + 1):
            for x in range(x0, x1 + 1):
                self.set(x, y, c)

    def rows(self, rows, colors, x0=0, y0=0):
        for y, row in enumerate(rows):
            for x, ch in enumerate(row):
                if ch not in ". ":
                    self.set(x0 + x, y0 + y, colors[ch])

    def outline(self, color):
        """실루엣 바깥이 아니라 안쪽 가장자리를 어둡게 해 크기를 유지합니다."""
        edge = []
        for y in range(self.h):
            for x in range(self.w):
                if self.get(x, y)[3] and any(
                    not self.get(x + dx, y + dy)[3] for dx, dy in ((1, 0), (-1, 0), (0, 1), (0, -1))
                ):
                    edge.append((x, y))
        for x, y in edge:
            self.set(x, y, color)


def wrap_noise(rng, size, cell):
    """가장자리가 이어지는 부드러운 잡음 0~1"""
    n = size // cell
    grid = [[rng.random() for _ in range(n)] for _ in range(n)]

    def at(x, y):
        gx, gy = x / cell, y / cell
        ix, iy = int(gx), int(gy)
        fx, fy = gx - ix, gy - iy
        fx, fy = fx * fx * (3 - 2 * fx), fy * fy * (3 - 2 * fy)
        a = grid[iy % n][ix % n] * (1 - fx) + grid[iy % n][(ix + 1) % n] * fx
        b = grid[(iy + 1) % n][ix % n] * (1 - fx) + grid[(iy + 1) % n][(ix + 1) % n] * fx
        return a * (1 - fy) + b * fy

    return at


# ---------------------------------------------------------------- 타일


def grass_top(extra):
    """바탕은 모두 같고 장식만 다릅니다. 그래야 다른 장이 나란히 놓여도 이음새가 보이지 않습니다."""
    c = Canvas(16, 16, GRASS[2])
    rng = random.Random(11)
    blades = [(x, y) for y in range(1, 16, 3) for x in range((y * 5) % 4, 16, 5)]
    for x, y in blades:
        x = (x + rng.randrange(3)) % 16
        c.set(x, y, GRASS[3])
        c.set((x + 1) % 16, (y + 1) % 16, GRASS[1])
    if extra == "tuft":
        for x, y in ((4, 9), (11, 4), (10, 12)):
            c.set(x, y, GRASS[4]), c.set(x + 1, y - 1, GRASS[4]), c.set(x + 2, y, GRASS[3])
            c.set(x, y + 1, GRASS[1]), c.set(x + 1, y + 1, GRASS[1]), c.set(x + 2, y + 1, GRASS[1])
    if extra == "clover":
        for x, y in ((3, 4), (8, 11), (13, 7)):
            for dx, dy in ((0, 0), (1, 0), (0, 1), (2, 1), (1, 2)):
                c.set(x + dx, y + dy, GRASS[1 if dy == 2 else 3])
    if extra == "flower":
        for x, y, tint in ((4, 5, "#f2e6c9"), (11, 10, "#e9a8b8")):
            for dx, dy in ((0, -1), (1, 0), (0, 1), (-1, 0)):
                c.set(x + dx, y + dy, rgb(tint))
            c.set(x, y, rgb("#e8b04a"))
    return c


def dirt_side(seed, grassy):
    rng = random.Random(seed)
    c = Canvas(16, 16, DIRT[1])
    noise = wrap_noise(rng, 16, 4)
    for y in range(16):
        for x in range(16):
            v = noise(x, y)
            c.set(x, y, DIRT[2] if v > 0.6 else DIRT[0] if v < 0.2 else DIRT[1])
    for x, y, w in ((2, 6, 3), (9, 3, 2), (11, 11, 4), (4, 13, 2)):
        c.rect(x, y, x + w - 1, y + 1, DIRT[3])
        c.rect(x, y + 1, x + w - 1, y + 1, DIRT[2])
    if grassy:
        lengths = [4, 5, 5, 3, 4, 6, 6, 4, 3, 4, 5, 7, 6, 4, 3, 4]
        for x, length in enumerate(lengths):
            for y in range(length):
                c.set(x, y, GRASS[3] if y == 0 else GRASS[2] if y < length - 1 else GRASS[1])
            c.set(x, length, DIRT[0])
    return c


def path_top(extra):
    c = Canvas(16, 16, DIRT[3])
    rng = random.Random(6)
    for _ in range(16):
        x, y = rng.randrange(16), rng.randrange(16)
        c.set(x, y, DIRT[4]), c.set((x + 1) % 16, y, DIRT[4])
    for _ in range(9):
        x, y = rng.randrange(16), rng.randrange(16)
        c.set(x, y, DIRT[2])
    if extra:
        for x, y, w in ((3, 4, 3), (10, 10, 2), (12, 3, 2), (4, 12, 2)):
            c.rect(x, y, x + w - 1, y, STONE[3]), c.rect(x, y + 1, x + w - 1, y + 1, DIRT[2])
    return c


def cobble_top(seed):
    rng = random.Random(seed)
    c = Canvas(16, 16, STONE[1])
    # 이어지는 돌 배치: 줄마다 반 칸씩 어긋남
    for row, y in enumerate((0, 4, 8, 12)):
        x = -((row % 2) * 3 + seed % 2)
        while x < 16:
            w = rng.choice((4, 5, 6))
            tone = rng.choice((2, 2, 3))
            for yy in range(y, y + 3):
                for xx in range(x, min(x + w - 1, 17)):
                    corner = (xx in (x, x + w - 2)) and yy in (y, y + 2)
                    if not corner:
                        c.set(xx % 16, yy, STONE[tone])
            for xx in range(x + 1, min(x + w - 2, 17)):
                c.set(xx % 16, y, STONE[min(tone + 1, 4)])
            x += w
    return c


def brick_side(seed, mossy):
    rng = random.Random(seed)
    c = Canvas(16, 16, STONE[0])
    for row, y in enumerate((0, 4, 8, 12)):
        for x in range(-4 * (row % 2), 16, 8):
            tone = rng.choice((1, 2, 2))
            c.rect(max(x, 0), y, min(x + 6, 15), y + 2, STONE[tone])
            c.rect(max(x, 0), y, min(x + 6, 15), y, STONE[tone + 1])
    if mossy:
        for x, length in enumerate((3, 2, 1, 1, 2, 4, 3, 1, 0, 1, 2, 3, 2, 1, 1, 2)):
            for y in range(length):
                c.set(x, y, GRASS[2] if y < length - 1 else GRASS[1])
    return c


def water_top():
    rng = random.Random(5)
    c = Canvas(16, 16, WATER[1])
    noise = wrap_noise(rng, 16, 8)
    for y in range(16):
        for x in range(16):
            v = noise(x, y)
            c.set(x, y, WATER[2] if v > 0.62 else WATER[0] if v < 0.3 else WATER[1])
    return c


def plaster(c):
    rng = random.Random(9)
    for y in range(16):
        for x in range(16):
            c.set(x, y, PLASTER[3] if rng.random() > 0.9 else PLASTER[2] if rng.random() > 0.08 else PLASTER[1])


def beam_h(c, y, h):
    c.rect(0, y, 15, y + h - 1, WOOD[1])
    c.rect(0, y, 15, y, WOOD[2])
    c.rect(0, y + h - 1, 15, y + h - 1, WOOD[0])


def house(kind):
    """(윗줄, 아랫줄) 벽 한 쌍"""
    up, low = Canvas(16, 16), Canvas(16, 16)
    plaster(up), plaster(low)
    beam_h(up, 0, 3)
    beam_h(low, 3, 2)
    low.rect(0, 11, 15, 15, STONE[1])
    for x in range(0, 16, 5):
        low.rect(x, 11, x + 3, 14, STONE[2])
        low.rect(x, 11, x + 3, 11, STONE[3])
    if kind == "wall":
        for c in (up, low):
            c.rect(0, 0, 1, 15 if c is up else 10, WOOD[1])
            c.rect(0, 0, 0, 15 if c is up else 10, WOOD[2])
        beam_h(up, 0, 3)
    if kind == "window":
        up.rect(3, 6, 12, 15, WOOD[0])
        up.rect(4, 7, 11, 15, rgb(WINDOW))
        up.rect(7, 7, 8, 15, WOOD[1])
        up.rect(4, 11, 11, 11, WOOD[1])
        low.rect(3, 0, 12, 0, WOOD[1])
        low.rect(2, 1, 13, 2, WOOD[3])
        low.rect(2, 3, 13, 3, WOOD[0])
        for x, tint in ((3, "#d96a6a"), (6, "#f0d9a0"), (9, "#d96a6a"), (12, "#f0d9a0")):
            low.set(x, 0, rgb(tint)), low.set(x, 1, GRASS[3])
    if kind == "door":
        up.rect(2, 5, 13, 15, WOOD[0])
        low.rect(2, 0, 13, 15, WOOD[0])
        for c, y0, y1 in ((up, 6, 15), (low, 0, 14)):
            c.rect(3, y0, 12, y1, WOOD[2])
            for x in (5, 8, 11):
                c.rect(x, y0, x, y1, WOOD[1])
        up.rect(3, 6, 12, 6, WOOD[3])
        up.rect(6, 8, 9, 11, rgb(WINDOW))
        low.rect(3, 5, 12, 6, WOOD[0])
        low.set(11, 2, rgb("#e8c46a")), low.set(11, 3, rgb("#a8803a"))
        low.rect(2, 15, 13, 15, STONE[3])
    return up, low


def roof_tiles():
    c = Canvas(16, 16, ROOF[2])
    rng = random.Random(3)
    for row, y in enumerate((0, 4, 8, 12)):
        for x in range(0, 16, 4):
            x0 = (x + (row % 2) * 2) % 16
            tone = rng.choice((2, 2, 3))
            for i in range(4):
                xx = (x0 + i) % 16
                c.set(xx, y, ROOF[1])
                c.set(xx, y + 1, ROOF[tone])
                c.set(xx, y + 2, ROOF[tone])
                c.set(xx, y + 3, ROOF[min(tone + 1, 4)] if i in (1, 2) else ROOF[tone])
            c.set(x0, y + 2, ROOF[1]), c.set(x0, y + 3, ROOF[1])
    return c


def roof_edge():
    c = Canvas(16, 16, WOOD[2])
    c.rect(0, 0, 15, 0, WOOD[3])
    c.rect(0, 2, 15, 15, WOOD[1])
    return c


def gable():
    c = Canvas(16, 16)
    plaster(c)
    for x in (0, 8):
        c.rect(x, 0, x + 1, 15, WOOD[1])
        c.rect(x, 0, x, 15, WOOD[2])
    return c


def planks(side):
    c = Canvas(16, 16, WOOD[2])
    if side:
        c.rect(0, 0, 15, 2, WOOD[3])
        c.rect(0, 3, 15, 15, WOOD[0])
        for x in (2, 13):
            c.rect(x, 3, x + 1, 15, WOOD[1])
        return c
    for x in range(0, 16, 4):
        c.rect(x, 0, x, 15, WOOD[0])
        c.rect(x + 1, 0, x + 1, 15, WOOD[3])
        c.set(x + 2, (x * 3 + 2) % 16, WOOD[0]), c.set(x + 2, (x * 3 + 9) % 16, WOOD[1])
    return c


def soil_top():
    c = Canvas(16, 16, DIRT[1])
    for y in range(0, 16, 4):
        c.rect(0, y, 15, y, DIRT[0])
        c.rect(0, y + 1, 15, y + 1, DIRT[2])
    for x in range(2, 16, 5):
        for y in (1, 9):
            c.set(x, y, GRASS[4]), c.set(x + 1, y - 1, GRASS[3]), c.set(x - 1, y - 1, GRASS[3])
    return c


def make_tiles():
    wall, window, door = house("wall"), house("window"), house("door")
    tiles = [
        grass_top(None), grass_top("tuft"), grass_top("flower"), dirt_side(1, False),
        dirt_side(2, True), path_top(False), path_top(True), cobble_top(1),
        cobble_top(2), brick_side(1, False), brick_side(2, True), water_top(),
        wall[0], wall[1], window[0], window[1],
        door[0], door[1], roof_tiles(), roof_edge(),
        gable(), planks(False), planks(True), soil_top(),
        grass_top("clover"),
    ]
    sheet = Image.new("RGBA", (16 * 8, 16 * math.ceil(len(tiles) / 8)), (0, 0, 0, 255))
    for i, tile in enumerate(tiles):
        sheet.paste(tile.img, (i % 8 * 16, i // 8 * 16))
    sheet.save(OUT / "tiles/village.png")
    write_json("tiles/village.json", {
        "image": "village.png",
        "tile_size": 16,
        "glow": [WINDOW],
        "tiles": {
            "grass": {"top": [0, 1, 24, 1, 24, 2], "side": [3], "side_top": [4], "step": "sounds/step_grass.ogg"},
            "path": {"top": [5, 6], "side": [3], "step": "sounds/step_dirt.ogg"},
            "cobble": {"top": [7, 8], "side": [9], "step": "sounds/step_stone.ogg"},
            "brick": {"top": [7, 8], "side": [9], "side_top": [10], "step": "sounds/step_stone.ogg"},
            "soil": {"top": [23], "side": [3], "step": "sounds/step_dirt.ogg"},
            "water": {"top": [11], "side": [11], "kind": "water"},
            "planks": {"top": [21], "side": [22], "step": "sounds/step_wood.ogg"},
            "wall": {"top": [13], "side": [13], "side_top": [12]},
            "window": {"top": [13], "side": [15], "side_top": [14]},
            "door": {"top": [13], "side": [17], "side_top": [16]},
            "roof": {"top": [18], "side": [19]},
            "gable": {"top": [20], "side": [20]},
        },
    })


# ---------------------------------------------------------------- 실내 타일

RUG = ramp("#4a2438", "#7a3344", "#a54a4c", "#d9a25f")
NIGHT = "#5c7bd0"


def floor_top(shift):
    c = Canvas(16, 16, WOOD[2])
    for row, y in enumerate((0, 4, 8, 12)):
        c.rect(0, y, 15, y, WOOD[1])
        c.rect(0, y + 1, 15, y + 1, WOOD[3])
        seam = (row * 7 + shift * 5 + 3) % 16
        c.rect(seam, y, seam, y + 3, WOOD[1])
        c.set((seam + 1) % 16, y + 2, WOOD[1]), c.set((seam + 9) % 16, y + 3, WOOD[1])
    return c


def rug_top():
    c = Canvas(16, 16, RUG[2])
    for y in range(16):
        for x in range(16):
            d = (abs(x % 8 - 3.5) + abs(y % 8 - 3.5))
            c.set(x, y, RUG[3] if d < 1.5 else RUG[1] if 3 <= d < 4.5 else RUG[2])
    return c


def mat_top():
    c = Canvas(16, 16, DIRT[3])
    for y in range(1, 15):
        for x in range(16):
            c.set(x, y, DIRT[4] if (x + y) % 3 == 0 else DIRT[3])
    c.rect(0, 0, 15, 0, DIRT[1]), c.rect(0, 15, 15, 15, DIRT[1])
    c.rect(0, 2, 15, 2, RUG[1]), c.rect(0, 13, 15, 13, RUG[1])
    return c


def inside_wall(kind):
    """(윗줄, 아랫줄). 위는 회벽, 아래는 나무판입니다."""
    up, low = Canvas(16, 16), Canvas(16, 16)
    plaster(up), plaster(low)
    beam_h(up, 0, 4)
    up.rect(0, 4, 15, 4, PLASTER[0]), up.rect(0, 5, 15, 5, PLASTER[1])
    low.rect(0, 3, 15, 15, WOOD[1])
    for x in range(0, 16, 5):
        low.rect(x, 6, x, 13, WOOD[0]), low.rect(x + 1, 6, x + 1, 13, WOOD[2])
    low.rect(0, 3, 15, 3, WOOD[4]), low.rect(0, 4, 15, 4, WOOD[3]), low.rect(0, 5, 15, 5, WOOD[0])
    low.rect(0, 14, 15, 14, WOOD[2]), low.rect(0, 15, 15, 15, WOOD[0])
    if kind == "window":
        up.rect(2, 5, 13, 15, WOOD[0]), low.rect(2, 0, 13, 0, WOOD[0])
        up.rect(3, 6, 12, 14, rgb(NIGHT))
        up.rect(7, 6, 8, 14, WOOD[1]), up.rect(3, 10, 12, 10, WOOD[1])
        up.rect(1, 15, 14, 15, WOOD[4]), low.rect(1, 0, 14, 0, WOOD[2])
    return up, low


def bed(part):
    c = Canvas(16, 16, rgb("#5a78a8"))
    for y in range(0, 16, 5):
        c.rect(0, y, 15, y, rgb("#496592"))
    c.rect(0, 0, 0, 15, rgb("#496592")), c.rect(15, 0, 15, 15, rgb("#3d5480"))
    if part == "pillow":
        c.rect(0, 0, 15, 11, PLASTER[3]), c.rect(0, 11, 15, 12, rgb("#8fa6cc"))
        c.rect(3, 2, 12, 8, rgb("#f7efdd")), c.rect(3, 8, 12, 8, PLASTER[1]), c.rect(12, 3, 12, 8, PLASTER[2])
    return c


def bed_side():
    c = Canvas(16, 16, WOOD[1])
    c.rect(0, 0, 15, 3, rgb("#496592")), c.rect(0, 4, 15, 4, WOOD[3]), c.rect(0, 8, 15, 15, WOOD[0])
    return c


def make_house_tiles():
    wall, window = inside_wall("wall"), inside_wall("window")
    black = Canvas(16, 16, rgb("#05040a"))
    tiles = [
        floor_top(0), floor_top(1), rug_top(), mat_top(),
        *wall, black, *window, bed("pillow"), bed("blanket"), bed_side(),
    ]
    sheet = Image.new("RGBA", (16 * 8, 16 * math.ceil(len(tiles) / 8)), (0, 0, 0, 255))
    for i, tile in enumerate(tiles):
        sheet.paste(tile.img, (i % 8 * 16, i // 8 * 16))
    sheet.save(OUT / "tiles/house.png")
    wood = "sounds/step_wood.ogg"
    write_json("tiles/house.json", {
        "image": "house.png",
        "tile_size": 16,
        "glow": [NIGHT],
        "tiles": {
            "floor": {"top": [0, 1], "side": [5], "step": wood},
            "rug": {"top": [2], "side": [5], "step": "sounds/step_grass.ogg"},
            "mat": {"top": [3], "side": [5], "step": "sounds/step_grass.ogg"},
            "wall": {"top": [6], "side": [5], "side_top": [4]},
            "window": {"top": [6], "side": [8], "side_top": [7]},
            "dark": {"top": [6], "side": [6]},
            "pillow": {"top": [9], "side": [11]},
            "blanket": {"top": [10], "side": [11]},
        },
    })


# ---------------------------------------------------------------- 캐릭터

HEAD_DOWN = """
................
.....oooooo.....
....ohhhhhho....
...ohHHhhhhho...
..ohHHhhhhhhho..
..ohhhhhhhhhho..
..ohsshhhhssho..
..ohssssssssho..
..ohsessssesho..
...osessssesо...
...oSssssssSo...
....oSSSSSSo....
"""
HEAD_UP = """
................
.....oooooo.....
....ohhhhhho....
...ohHHhhhhho...
..ohHHhhhhhhho..
..ohhhhhhhhhho..
..ohhhhhhhhhho..
..ohhhhhhhhhho..
..ohhhhhhhhhho..
...ohhhhhhhho...
...oqhhhhhhqo...
....oqqqqqqo....
"""
HEAD_SIDE = """
................
.....oooooo.....
....ohhhhhho....
...ohHHhhhhho...
...ohHhhhhhho...
...ohhhhhhhho...
...ohhhhhssho...
...ohhhhsssso...
...ohhhssseso...
....ohhssseso...
....ohSsssso....
.....oSSSSo.....
"""
BODY_DOWN = """
...owwwwwwwwo...
..oclwwwwwwlco..
..occlccccccco..
..occcccccccco..
..osccccccCCso..
...obbbbbbbbo...
...occccccCCo...
...oCccccCCCo...
...oppppppppo...
"""
BODY_UP = """
...owwwwwwwwo...
..occccccccCco..
..occcccccccCo..
..occcccccccCo..
..osccccccCCso..
...obbbbbbbbo...
...occccccCCo...
...oCccccCCCo...
...oppppppppo...
"""
BODY_SIDE = """
....owwwwwwo....
....ocwwwwwo....
....occllcco....
....occcccco....
....occssCco....
....obbbbbbo....
....occccCCo....
....oCcccCCo....
....oppppppo....
"""
LEGS = {
    "stand": ["....oppooppo....", "....offooffo....", "....ooo..ooo...."],
    "left": ["....oppooppo....", "....offo.ooo....", "....ooo........."],
    "right": ["....oppooppo....", "....ooo.offo....", ".........ooo...."],
    "side": [".....oppppo.....", ".....offffo.....", ".....oooooo....."],
    "stride": ["....oppooppo....", "...offo.offo....", "...ooo...ooo...."],
}


def lines(text):
    rows = [r.replace("о", "o") for r in text.strip("\n").split("\n")]
    assert all(len(r) == 16 for r in rows), [r for r in rows if len(r) != 16]
    return rows


def person_frame(head, body, legs, lift):
    """lift가 1이면 몸이 한 픽셀 올라가고 다리가 그만큼 길어집니다."""
    rows = lines(head) + lines(body)
    if lift:
        rows = rows[1:] + [rows[-1]]
    return rows + LEGS[legs]


def person_sheet(name, colors, hat=None):
    views = {
        "down": (HEAD_DOWN, BODY_DOWN, "stand", ["left", "stand", "right", "stand"]),
        "up": (HEAD_UP, BODY_UP, "stand", ["right", "stand", "left", "stand"]),
        "side": (HEAD_SIDE, BODY_SIDE, "side", ["stride", "side", "stride", "side"]),
    }
    frames, anims = [], {}
    for view, (head, body, still, steps) in views.items():
        start = len(frames)
        frames.append(person_frame(head, body, still, 0))
        # 숨쉬기: 머리와 어깨가 한 픽셀 내려감
        rows = person_frame(head, body, still, 0)
        frames.append([rows[0]] + rows[:14] + rows[15:])
        anims[f"idle_{view}"] = {"frames": [start, start, start + 1, start + 1], "fps": 3}
        for i, legs in enumerate(steps):
            lift = 1 if (legs in ("left", "right") or (view == "side" and legs == "side")) else 0
            frames.append(person_frame(head, body, legs, lift))
        anims[f"walk_{view}"] = {"frames": list(range(start + 2, start + 6)), "fps": 8}
    sheet = Canvas(18 * 6, 26 * 3)
    for i, rows in enumerate(frames):
        x0, y0 = i % 6 * 18 + 1, i // 6 * 26 + 2
        sheet.rows(rows, colors, x0, y0)
        if hat:
            top = next(j for j, r in enumerate(rows) if "o" in r)
            hat(sheet, x0, y0 + top, i // 6)
    sheet.img.save(OUT / f"sprites/{name}.png")
    write_json(f"sprites/{name}.json", {
        "image": f"{name}.png", "frame": [18, 26], "pixels_per_unit": 16, "anims": anims,
    })


def outfit(hair, cloth, scarf, pants="#4a4560", skin=("#f3c9a2", "#d39b7d"), belt="#8a5a3a"):
    return {
        "o": rgb("#2a1f33"), "h": rgb(hair[0]), "H": rgb(hair[1]), "q": rgb(hair[2]),
        "s": rgb(skin[0]), "S": rgb(skin[1]), "e": rgb("#2f2438"), "c": rgb(cloth[0]),
        "C": rgb(cloth[1]), "l": rgb(cloth[2]), "w": rgb(scarf), "b": rgb(belt),
        "p": rgb(pants), "f": rgb("#5a3a30"),
    }


def straw_hat(sheet, x0, y0, view):
    brim, light, dark = rgb("#c9a25c"), rgb("#e4c985"), rgb("#8c6a3c")
    for x in range(1, 15):
        sheet.set(x0 + x, y0 + 4, brim if x < 11 else dark)
        sheet.set(x0 + x, y0 + 5, dark)
    for y, (a, b) in enumerate(((5, 10), (4, 11), (4, 11), (4, 11))):
        for x in range(a, b + 1):
            sheet.set(x0 + x, y0 + y, light if x < 7 and y < 3 else brim)
    for x in range(4, 12):
        sheet.set(x0 + x, y0 + 3, rgb("#a04a4a"))


def make_people():
    person_sheet("hero", outfit(("#5b3a4a", "#83566a", "#432a3a"), ("#2f7a80", "#235a68", "#56a39c"), "#e8d9b0"))
    person_sheet("girl", outfit(("#b5553e", "#d97c52", "#8c3d38"), ("#c9b28a", "#a58a68", "#e2d2ac"), "#7fa36b"))
    person_sheet("elder", outfit(("#a9a7b5", "#cfcdd8", "#83819a"), ("#6a5a8c", "#4e4270", "#8b7cae"), "#d8c7a0"))
    person_sheet("keeper", outfit(("#d9d4c8", "#f3efe4", "#aca595"), ("#4f6b4a", "#3a5140", "#6f8c5e"), "#d98a4a", pants="#4b3d3a"))
    person_sheet("farmer", outfit(("#6b4a35", "#8c6646", "#4f352b"), ("#8f6f4a", "#6b5038", "#b08f62"), "#b85a4a"), straw_hat)


CAT_WALK = [
    """
..........o..o..
oo........offo..
.oo......offffo.
..o......ofefeo.
..offffffoffpfo.
..offfffffffoo..
..offFfffffo....
..offFFfffo.....
..ofo.ofoofo....
..oo..oo..oo....
""",
    """
..........o..o..
.oo.......offo..
.o.......offffo.
.oo......ofefeo.
..offffffoffpfo.
..offfffffffoo..
..offFfffffo....
..offFFfffo.....
...ofoofofo.....
...oo..oo.......
""",
]
CAT_SIT = """
....o..o........
....offo........
...offffo.......
...ofefeo.......
...offpfo.......
....offfo.......
...offfffo...o..
...offFffo..oo..
...offFFfoooo...
...ooooooooo....
"""


def make_cat():
    colors = {"o": rgb("#33273a"), "f": rgb("#e0a060"), "F": rgb("#f2d3a2"), "e": rgb("#2f2438"), "p": rgb("#d97c7c")}
    sheet = Canvas(18 * 4, 12)
    sit = lines(CAT_SIT)
    blink = [r.replace("e", "o") for r in sit]
    for i, rows in enumerate((lines(CAT_WALK[0]), lines(CAT_WALK[1]), sit, blink)):
        sheet.rows(rows, colors, i * 18 + 1, 2)
    sheet.img.save(OUT / "sprites/cat.png")
    write_json("sprites/cat.json", {
        "image": "cat.png", "frame": [18, 12], "pixels_per_unit": 16,
        "anims": {"walk": {"frames": [0, 1], "fps": 6}, "idle": {"frames": [2, 2, 2, 2, 2, 3], "fps": 3}},
    })


# ---------------------------------------------------------------- 나무와 소품


def foliage(c, blobs, tones, seed, dark):
    """겹친 공 모양 잎 덩어리. 왼쪽 위에서 빛을 받습니다."""
    rng = random.Random(seed)
    speck = [[rng.random() for _ in range(c.w)] for _ in range(c.h)]
    for y in range(c.h):
        for x in range(c.w):
            best, shade = None, 0
            for bx, by, r in blobs:
                dx, dy = (x + 0.5 - bx) / r, (y + 0.5 - by) / r
                d = dx * dx + dy * dy
                rough = 1.0 - 0.22 * speck[(y // 2) % c.h][(x // 2) % c.w]
                if d < rough:
                    # 앞에 있는(아래쪽) 덩어리가 위에 그려집니다.
                    z = by + math.sqrt(1 - min(d, 1)) * r * 0.6
                    if best is None or z > best:
                        best = z
                        nz = math.sqrt(1 - min(d, 1))
                        shade = -dx * 0.45 - dy * 0.7 + nz * 0.35
            if best is not None:
                value = 2.0 + shade * 2.3 + (speck[y][x] - 0.5) * 1.1
                c.set(x, y, tones[max(0, min(4, round(value)))])
    c.outline(dark)


def trunk(c, x0, x1, y0, y1):
    for y in range(y0, y1 + 1):
        flare = 1 if y >= y1 - 1 else 0
        for x in range(x0 - flare, x1 + flare + 1):
            t = (x - x0) / max(1, x1 - x0)
            c.set(x, y, WOOD[3] if t < 0.25 else WOOD[2] if t < 0.6 else WOOD[1])
        c.set(x0 - flare, y, WOOD[0]), c.set(x1 + flare, y, WOOD[0])


def tree(tones, seed):
    c = Canvas(44, 58)
    trunk(c, 19, 24, 36, 56)
    crown = Canvas(44, 58)
    rng = random.Random(seed)
    blobs = [(22, 15, 13), (12, 23, 10), (32, 23, 10), (22, 28, 12), (15, 33, 8), (29, 33, 8)]
    blobs = [(x + rng.uniform(-1.5, 1.5), y + rng.uniform(-1.5, 1.5), r) for x, y, r in blobs]
    foliage(crown, blobs, tones, seed, tones[0])
    c.img.alpha_composite(crown.img)
    return c


def pine(seed):
    c = Canvas(34, 60)
    trunk(c, 15, 18, 48, 58)
    rng = random.Random(seed)
    for layer, (top, height, half) in enumerate(((2, 18, 8), (12, 20, 11), (24, 20, 14), (36, 15, 15))):
        for y in range(height):
            w = half * (y + 1) / height
            for x in range(34):
                dx = x + 0.5 - 17
                jag = 1.2 * math.sin(x * 2.1 + layer) if y > height - 4 else 0
                if abs(dx) <= w + jag * 0.6:
                    v = 2.3 - dx / half * 1.1 - (y / height) * 1.6 + rng.uniform(-0.6, 0.6)
                    c.set(x, top + y, PINE[max(0, min(4, round(v)))])
    # 가지 끝에서 떨어져 나온 점은 지웁니다.
    for y in range(c.h):
        for x in range(c.w):
            if c.get(x, y)[3] and not (c.get(x - 1, y)[3] or c.get(x + 1, y)[3]):
                c.set(x, y, CLEAR)
    c.outline(PINE[0])
    return c


def bush(tones, seed):
    c = Canvas(26, 18)
    foliage(c, [(8, 11, 7), (17, 11, 7), (13, 8, 7)], tones, seed, tones[0])
    return c


def lamp_post(lit):
    c = Canvas(14, 42)
    glass = [rgb(f) for f in FLAME] if lit else ramp("#5b6480", "#4a5170", "#3c4160")
    iron, light, dark = rgb("#4a4a63"), rgb("#6d6f8c"), rgb("#2c2a3f")
    c.rect(6, 14, 7, 39, iron), c.rect(6, 14, 6, 39, light)
    c.rect(4, 38, 9, 39, iron), c.rect(3, 40, 10, 41, dark), c.rect(4, 38, 9, 38, light)
    c.rect(5, 13, 8, 14, dark)
    c.rect(4, 1, 9, 1, dark), c.rect(3, 2, 10, 3, iron), c.rect(3, 2, 10, 2, light), c.rect(6, 0, 7, 0, dark)
    c.rect(3, 4, 10, 12, dark)
    c.rect(4, 4, 9, 11, glass[1])
    c.rect(5, 6, 8, 10, glass[0])
    c.rect(4, 4, 9, 4, glass[2]), c.rect(4, 11, 9, 11, glass[2])
    return c


def campfire(i):
    c = Canvas(20, 22)
    for x, y in ((3, 19), (6, 20), (10, 20), (14, 20), (16, 19)):
        c.rect(x - 1, y, x + 1, y + 1, STONE[2]), c.rect(x - 1, y, x + 1, y, STONE[3])
    c.rect(5, 18, 14, 19, WOOD[1]), c.rect(7, 17, 12, 17, WOOD[2])
    heights = [(3, 7, 11, 14, 12, 8, 4), (4, 9, 13, 12, 10, 9, 3), (3, 8, 10, 13, 14, 7, 4), (5, 7, 12, 15, 11, 6, 3)][i]
    for k, h in enumerate(heights):
        x = 4 + k * 2 - (k > 3)
        for y in range(h):
            t = y / h
            tint = FLAME[0] if t < 0.35 and 1 < k < 5 else FLAME[1] if t < 0.65 else FLAME[2]
            c.rect(x, 17 - y, x + 1, 17 - y, rgb(tint))
    return c


def well():
    c = Canvas(34, 40)
    for x in (5, 27):
        c.rect(x, 10, x + 1, 26, WOOD[2]), c.rect(x + 1, 10, x + 1, 26, WOOD[0])
    for y in range(9):
        c.rect(12 - y - 1, 2 + y, 21 + y + 1, 2 + y, ROOF[1] if y % 3 == 0 else ROOF[3] if y % 3 == 2 else ROOF[2])
    c.rect(2, 11, 31, 11, WOOD[0])
    c.rect(7, 14, 26, 15, WOOD[1]), c.rect(16, 16, 16, 21, rgb("#c9b28a"))
    c.rect(14, 21, 19, 25, WOOD[2]), c.rect(14, 21, 19, 21, STONE[3])
    c.rect(3, 26, 30, 39, STONE[0])
    for row, y in enumerate((27, 31, 35)):
        for x in range(3 - (row % 2) * 3, 31, 6):
            c.rect(max(x, 3), y, min(x + 4, 30), y + 2, STONE[2 if (x + row) % 4 else 1])
            c.rect(max(x, 3), y, min(x + 4, 30), y, STONE[3])
    c.rect(2, 25, 31, 26, STONE[3]), c.rect(2, 25, 31, 25, STONE[4])
    c.outline(rgb("#2a2436"))
    return c


def barrel():
    c = Canvas(16, 20)
    for y in range(18):
        inset = 2 if y in (0, 17) else 1
        for x in range(inset, 16 - inset):
            t = x / 15
            c.set(x, y + 1, WOOD[3] if t < 0.3 else WOOD[2] if t < 0.65 else WOOD[1])
    for y in (4, 14):
        c.rect(1, y, 14, y + 1, STONE[1]), c.rect(2, y, 5, y, STONE[3])
    c.rect(3, 1, 12, 2, WOOD[4])
    c.outline(WOOD[0])
    return c


def crate():
    c = Canvas(18, 18, CLEAR)
    c.rect(0, 1, 17, 17, WOOD[2])
    for y in (5, 9, 13):
        c.rect(1, y, 16, y, WOOD[1])
    for i in range(14):
        c.set(2 + i, 3 + i, WOOD[3]), c.set(3 + i, 3 + i, WOOD[4])
    c.rect(1, 2, 16, 3, WOOD[4]), c.rect(1, 15, 16, 16, WOOD[3])
    c.rect(1, 2, 2, 16, WOOD[3]), c.rect(15, 2, 16, 16, WOOD[3])
    c.outline(WOOD[0])
    return c


def sign():
    c = Canvas(20, 24)
    c.rect(9, 12, 10, 23, WOOD[1]), c.rect(9, 12, 9, 23, WOOD[3])
    c.rect(1, 3, 18, 12, WOOD[3]), c.rect(1, 3, 18, 3, WOOD[4]), c.rect(1, 12, 18, 12, WOOD[1])
    for y, (a, b) in ((6, (4, 15)), (9, (4, 12))):
        c.rect(a, y, b, y, WOOD[0])
    c.outline(WOOD[0])
    return c


def fence():
    c = Canvas(16, 16)
    for x in (2, 11):
        c.rect(x, 2, x + 2, 15, WOOD[2]), c.rect(x, 2, x, 15, WOOD[4]), c.rect(x + 2, 3, x + 2, 15, WOOD[0])
        c.set(x + 1, 1, WOOD[3])
    for y in (5, 10):
        c.rect(0, y, 15, y + 1, WOOD[3]), c.rect(0, y + 2, 15, y + 2, WOOD[0])
    return c


def flowers(seed, tint):
    rng = random.Random(seed)
    c = Canvas(18, 12)
    for i in range(6):
        x, top = 2 + i * 2 + rng.randrange(2), rng.randrange(2, 7)
        c.rect(x, top + 2, x, 11, GRASS[2 + i % 2])
        c.set(x + 1, 9, GRASS[3])
        for dx, dy in ((0, 0), (1, 1), (-1, 1), (0, 2)):
            c.set(x + dx, top + dy, rgb(tint))
        c.set(x, top + 1, rgb("#f6e3a1"))
    return c


def reeds(seed):
    rng = random.Random(seed)
    c = Canvas(18, 24)
    for i in range(7):
        x, top = 2 + i * 2, rng.randrange(3, 13)
        c.rect(x, top, x, 23, LEAF[2 + i % 2])
        if i % 2:
            c.rect(x, top - 2, x + 1, top + 3, WOOD[1]), c.rect(x, top - 2, x, top + 3, WOOD[2])
    return c


def rock(seed):
    c = Canvas(22, 15)
    foliage(c, [(8, 10, 7), (14, 9, 6)], STONE, seed, STONE[0])
    c.rect(0, 14, 21, 14, CLEAR)
    return c


def chimney():
    c = Canvas(12, 26)
    c.rect(1, 2, 10, 25, STONE[0])
    for row, y in enumerate(range(2, 26, 3)):
        for x in range(1 - (row % 2) * 2, 11, 4):
            c.rect(max(x, 1), y, min(x + 2, 10), y + 1, STONE[2 if (x + row) % 3 else 1])
    c.rect(0, 0, 11, 2, STONE[3]), c.rect(0, 2, 11, 2, STONE[0])
    return c


def stall():
    c = Canvas(48, 44)
    for x in (4, 42):
        c.rect(x, 12, x + 1, 42, WOOD[2]), c.rect(x + 1, 12, x + 1, 42, WOOD[0])
    for x in range(48):
        stripe = (x // 6) % 2
        tones = ("#c25a50", "#8f3f48") if stripe else ("#eadbb8", "#bfae90")
        for y in range(2, 15):
            c.set(x, y, rgb(tones[0] if y < 10 else tones[1]))
        if x % 6 not in (0, 5):
            c.set(x, 15, rgb(tones[1]))
    c.rect(2, 28, 45, 42, WOOD[2])
    for x in range(2, 46, 6):
        c.rect(x, 30, x, 42, WOOD[0])
    c.rect(1, 26, 46, 29, WOOD[3]), c.rect(1, 26, 46, 26, WOOD[4]), c.rect(1, 29, 46, 29, WOOD[0])
    for x, tint in ((6, "#d9534a"), (11, "#e8a23e"), (16, "#d9534a"), (24, "#8fb55e"), (29, "#e8a23e"), (34, "#b56bb0"), (39, "#8fb55e")):
        c.rect(x, 23, x + 3, 25, rgb(tint)), c.rect(x, 23, x + 1, 23, rgb("#f6e9c8"))
    c.outline(rgb("#2a1f33"))
    return c


def candle(c, x, bottom):
    """가늘어서 외곽선을 두르면 새카매지므로 맨 나중에 그립니다."""
    c.rect(x - 1, bottom, x + 2, bottom, rgb("#a8803a"))
    c.rect(x, bottom - 3, x + 1, bottom - 1, rgb("#f0e6cc"))
    c.rect(x, bottom - 6, x + 1, bottom - 4, rgb(FLAME[1])), c.set(x, bottom - 5, rgb(FLAME[0]))


def fireplace(i):
    c = Canvas(38, 34)
    c.rect(2, 8, 35, 33, STONE[1])
    for row, y in enumerate(range(9, 33, 4)):
        for x in range(2 - (row % 2) * 3, 36, 7):
            c.rect(max(x, 2), y, min(x + 5, 35), min(y + 2, 33), STONE[2 if (x + row) % 3 else 1])
            c.rect(max(x, 2), y, min(x + 5, 35), y, STONE[3])
    c.rect(0, 5, 37, 8, WOOD[2]), c.rect(0, 5, 37, 5, WOOD[4]), c.rect(0, 8, 37, 8, WOOD[0])
    c.rect(9, 14, 28, 33, rgb("#1d1420")), c.rect(10, 13, 27, 13, rgb("#1d1420"))
    c.rect(8, 12, 29, 12, STONE[4])
    # 선반 위의 접시와 촛대
    c.rect(5, 1, 9, 4, rgb("#c9b28a")), c.rect(6, 2, 8, 3, rgb("#e8dcc2"))
    c.rect(12, 30, 25, 31, WOOD[1]), c.rect(14, 28, 23, 29, WOOD[2])
    c.img.alpha_composite(campfire(i).img.crop((3, 2, 17, 17)), (12, 14))
    c.outline(rgb("#2a2436"))
    candle(c, 29, 4)
    return c


def bookshelf():
    c = Canvas(28, 32)
    c.rect(0, 0, 27, 31, WOOD[1]), c.rect(0, 0, 27, 1, WOOD[3])
    rng = random.Random(8)
    spines = ["#a54a4c", "#5a78a8", "#6f8c5e", "#c9a25c", "#6a5a8c", "#8f6f4a"]
    for y in (2, 11, 20):
        c.rect(2, y, 25, y + 7, WOOD[0])
        x = 3
        while x < 24:
            w, h = rng.choice((2, 2, 3)), rng.randrange(5, 8)
            if rng.random() > 0.12 and x + w <= 25:
                tint = rgb(rng.choice(spines))
                c.rect(x, y + 8 - h, x + w - 1, y + 7, tint)
                c.set(x, y + 10 - h, rgb("#e8d9b0"))
            x += w
        c.rect(1, y + 8, 26, y + 8, WOOD[3])
    c.outline(WOOD[0])
    return c


def table():
    c = Canvas(34, 25)
    # 다리, 상판, 식탁보
    for x in (4, 27):
        c.rect(x, 14, x + 2, 24, WOOD[1]), c.rect(x, 14, x, 24, WOOD[2])
    c.rect(0, 9, 33, 13, WOOD[3]), c.rect(0, 9, 33, 9, WOOD[4]), c.rect(0, 13, 33, 14, WOOD[1])
    c.rect(9, 9, 24, 15, RUG[2]), c.rect(9, 9, 24, 9, RUG[3]), c.rect(9, 15, 24, 15, RUG[1])
    # 빵과 컵
    c.rect(5, 6, 11, 8, rgb("#c98a4a")), c.rect(6, 5, 10, 6, rgb("#e0ab68"))
    c.rect(26, 5, 29, 8, rgb("#7f9cc4")), c.rect(26, 5, 29, 5, rgb("#c4d4ea"))
    c.outline(rgb("#2a1f33"))
    candle(c, 19, 8)
    return c


def stool():
    c = Canvas(14, 13)
    for x in (2, 10):
        c.rect(x, 5, x + 1, 12, WOOD[1])
    c.rect(1, 2, 12, 5, WOOD[3]), c.rect(1, 2, 12, 2, WOOD[4]), c.rect(1, 5, 12, 5, WOOD[1])
    c.outline(WOOD[0])
    return c


def plant():
    c = Canvas(20, 28)
    foliage(c, [(10, 8, 7), (6, 12, 5), (14, 12, 5)], LEAF, 5, LEAF[0])
    c.rect(5, 17, 14, 19, rgb("#c2714c")), c.rect(5, 17, 14, 17, rgb("#e09a6c"))
    c.rect(6, 20, 13, 27, rgb("#a85a40")), c.rect(6, 20, 7, 27, rgb("#c2714c")), c.rect(13, 20, 13, 27, rgb("#7a3b37"))
    return c


def prop(name, frames, glow=(), fps=8, anims=None):
    """투명 여백 한 줄을 두른 뒤 저장합니다. 발밑은 여백 없이 바닥에 닿습니다."""
    w, h = frames[0].w + 2, frames[0].h + 1
    sheet = Image.new("RGBA", (w * len(frames), h), CLEAR)
    for i, frame in enumerate(frames):
        sheet.paste(frame.img, (i * w + 1, 1))
    sheet.save(OUT / f"sprites/{name}.png")
    data = {"image": f"{name}.png", "frame": [w, h], "pixels_per_unit": 16}
    if glow:
        data["glow"] = list(glow)
    anims = anims or {"idle": list(range(len(frames)))}
    data["anims"] = {key: {"frames": value, "fps": fps} for key, value in anims.items()}
    write_json(f"sprites/{name}.json", data)


def make_props():
    prop("tree", [tree(LEAF, 1)])
    prop("tree_autumn", [tree(AUTUMN, 4)])
    prop("pine", [pine(2)])
    prop("bush", [bush(LEAF, 3)])
    prop("lamp", [lamp_post(True), lamp_post(False)], glow=FLAME, anims={"idle": [0], "off": [1]})
    prop("campfire", [campfire(i) for i in range(4)], glow=FLAME)
    prop("well", [well()])
    prop("barrel", [barrel()])
    prop("crate", [crate()])
    prop("sign", [sign()])
    prop("fence", [fence()])
    prop("flowers", [flowers(1, "#e9a8b8")])
    prop("flowers_blue", [flowers(2, "#9db4ec")])
    prop("reeds", [reeds(1)])
    prop("rock", [rock(1)])
    prop("chimney", [chimney()])
    prop("stall", [stall()])
    prop("fireplace", [fireplace(i) for i in range(4)], glow=FLAME)
    prop("bookshelf", [bookshelf()])
    prop("table", [table()], glow=FLAME)
    prop("stool", [stool()])
    prop("plant", [plant()])


def icon(path, sprite):
    """1024픽셀 앱 아이콘. 밤하늘 바탕에 도트 하나를 크게 놓습니다."""
    c = Canvas(64, 64)
    sky = ramp("#1b1f3f", "#232850", "#2f3565", "#434a80")
    for y in range(64):
        for x in range(64):
            d = math.hypot(x - 31.5, y - 26)
            glow = 3 if d < 13 else 2 if d < 19 else 1 if d < 27 else 0
            if glow and d > (13, 19, 27)[3 - glow] - 1.5 and (x + y) % 2:
                glow -= 1
            c.set(x, y, sky[glow])
    c.rect(0, 53, 63, 63, GRASS[1]), c.rect(0, 53, 63, 53, GRASS[3])
    for x in range(1, 64, 5):
        c.set(x, 56 + x % 3 * 2, GRASS[3])
    c.img.alpha_composite(sprite.img, (32 - sprite.w // 2, 57 - sprite.h))
    c.img.resize((1024, 1024), Image.NEAREST).convert("RGB").save(path)


def write_json(path, data):
    text = json.dumps(data, ensure_ascii=False, indent=2)
    import re

    text = re.sub(r"\[\s+([\d\s,.\-]+?)\s+\]", lambda m: "[" + re.sub(r"\s+", " ", m.group(1)) + "]", text)
    (OUT / path).write_text(text + "\n", encoding="utf-8")


if __name__ == "__main__":
    for folder in ("tiles", "sprites"):
        (OUT / folder).mkdir(parents=True, exist_ok=True)
    make_tiles()
    make_house_tiles()
    make_people()
    make_cat()
    make_props()
    icon(OUT.parent / "icon.png", lamp_post(True))
    icon(OUT.parent.parent.parent / "crates/studio/icon.png", tree(AUTUMN, 4))
    print("완료:", OUT)

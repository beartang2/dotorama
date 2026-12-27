#!/usr/bin/env python3
"""두 화면이 대체로 같은 그림인지 봅니다. CI가 iOS 화면을 데스크톱 렌더링과 비교할 때 씁니다.

    python3 tools/compare_screens.py 기준.png 확인할.png

캐릭터 위치와 불꽃은 순간마다 다르므로, 화면을 칸으로 나눠 칸마다 평균 색만 비교합니다.
"""
import sys

from PIL import Image

GRID = (12, 6)
LIMIT = 16.0


def grid(image):
    small = image.convert("RGB").resize(GRID, Image.BOX)
    return [small.getpixel((x, y)) for y in range(GRID[1]) for x in range(GRID[0])]


def gap(a, b):
    return sum(abs(p - q) for x, y in zip(a, b) for p, q in zip(x, y)) / (len(a) * 3)


reference = grid(Image.open(sys.argv[1]))
shot = Image.open(sys.argv[2])
# 시뮬레이터는 가로 화면도 세로 이미지로 저장할 때가 있습니다.
turns = (90, 270) if shot.height > shot.width else (0,)
best = min(gap(reference, grid(shot.rotate(turn, expand=True))) for turn in turns)
blank = gap(reference, [(0, 0, 0)] * len(reference))
print(f"화면 {shot.width}x{shot.height}, 칸별 평균 색 차이 {best:.1f} (한도 {LIMIT}, 빈 화면이면 {blank:.1f})")
sys.exit(0 if best < LIMIT < blank else 1)

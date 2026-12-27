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
scores = {turn: gap(reference, grid(shot.rotate(turn, expand=True))) for turn in turns}
turn = min(scores, key=scores.get)
best = scores[turn]
blank = gap(reference, [(0, 0, 0)] * len(reference))
print(f"화면 {shot.width}x{shot.height}, 칸별 평균 색 차이 {best:.1f} (한도 {LIMIT}, 빈 화면이면 {blank:.1f})")
passed = best < LIMIT < blank
if not passed:
    # 무엇이 다른지 기록만 보고도 알 수 있게 칸별 평균 색을 남깁니다.
    print("돌린 각도별 차이:", {k: round(v, 1) for k, v in scores.items()})
    for name, cells in (("기준", reference), ("확인", grid(shot.rotate(turn, expand=True)))):
        print(f"{name}:")
        for y in range(GRID[1]):
            row = cells[y * GRID[0] : (y + 1) * GRID[0]]
            print("  " + " ".join("%02x%02x%02x" % c for c in row))
sys.exit(0 if passed else 1)

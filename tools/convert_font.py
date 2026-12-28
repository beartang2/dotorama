#!/usr/bin/env python3
"""BDF 도트 글꼴을 엔진이 바로 읽는 작은 형식(.dotfont)으로 바꿉니다.

    npm pack galmuri && tar xzf galmuri-*.tgz
    python3 tools/convert_font.py package/dist/Galmuri11.bdf crates/ui/fonts/galmuri11.dotfont

형식 (모두 리틀 엔디언):
    "DOTF" | 글자 수 u32 | 위 높이 u8 | 아래 높이 u8 | 예약 u16
    글자마다: 코드 u32 | 비트 시작 u32 | 전진 폭 u8 | 너비 u8 | 높이 u8 | x i8 | 위에서부터 y i8 | 예약 3
    비트: 줄마다 왼쪽부터, 줄 사이를 바이트로 맞추지 않고 이어 붙임
"""
import struct
import sys


def wanted(code):
    # 게임 대사에 쓰는 범위만 넣어 크기를 줄입니다. 한자는 뺍니다.
    ranges = [(0x20, 0x17F), (0x391, 0x3C9), (0x2010, 0x2049), (0x20A9, 0x20AC), (0x2100, 0x2193),
              (0x2200, 0x2265), (0x2460, 0x2473), (0x2500, 0x266F), (0x3000, 0x30FF), (0x3131, 0x318E),
              (0xAC00, 0xD7A3), (0xFF01, 0xFF5E)]
    return any(a <= code <= b for a, b in ranges)


def read(path):
    glyphs, ascent, descent, glyph, rows = [], 0, 0, {}, None
    for line in open(path, encoding="utf-8"):
        key, _, rest = line.rstrip("\n").partition(" ")
        if key == "FONT_ASCENT":
            ascent = int(rest)
        elif key == "FONT_DESCENT":
            descent = int(rest)
        elif key == "ENCODING":
            glyph = {"code": int(rest.split()[0])}
        elif key == "DWIDTH":
            glyph["advance"] = int(rest.split()[0])
        elif key == "BBX":
            glyph["box"] = tuple(map(int, rest.split()))
        elif key == "BITMAP":
            rows = []
        elif key == "ENDCHAR":
            if wanted(glyph["code"]):
                glyphs.append({**glyph, "rows": rows})
            rows = None
        elif rows is not None:
            rows.append(key)
    return sorted(glyphs, key=lambda g: g["code"]), ascent, descent


def main(source, target):
    glyphs, ascent, descent = read(source)
    table, bits = bytearray(), []
    for g in glyphs:
        w, h, x, y = g["box"]
        table += struct.pack("<IIBBBbbxxx", g["code"], len(bits), g["advance"], w, h, x, ascent - y - h)
        for row in g["rows"]:
            value = int(row, 16) if row else 0
            total = len(row) * 4
            bits.extend((value >> (total - 1 - i)) & 1 for i in range(w))
    packed = bytearray((len(bits) + 7) // 8)
    for i, bit in enumerate(bits):
        packed[i // 8] |= bit << (7 - i % 8)
    with open(target, "wb") as out:
        out.write(b"DOTF" + struct.pack("<IBBxx", len(glyphs), ascent, descent) + table + packed)
    print(f"{len(glyphs)}자, {(12 + len(table) + len(packed)) // 1024}KB, 높이 {ascent}+{descent}")


if __name__ == "__main__":
    main(*sys.argv[1:3])

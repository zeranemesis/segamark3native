"""python tests/demo.py <file.sms>
Makes a small program for the console, entirely ours: a scrolling landscape with a dithered lake and mist, sprites that button 1 stops, two notes.
It stands for a game wherever none can be: automatic tests and pictures of the filters."""
import sys

code, marks, holes = bytearray(0x8000), {}, []
at = 0
def put(*b):
    global at
    for v in b:
        # A name stands for its address.
        if isinstance(v, str): holes.append((at, v)); code[at:at + 2] = b"\0\0"; at += 2
        elif isinstance(v, (bytes, bytearray, list)): code[at:at + len(v)] = bytes(v); at += len(v)
        else: code[at] = v; at += 1
def mark(name, where=None):
    global at
    if where is not None: at = where
    marks[name] = at
def back(op, name): put(op, (marks[name] - at - 2) & 255)

def tile(rows):
    """Eight rows of eight colours, as four planes."""
    return bytes(sum((c >> p & 1) << (7 - x) for x, c in enumerate(r)) for r in rows for p in range(4))
SKY, CLOUD, GRASS, DARK, EARTH, LAKE, WHITE, SUN = 1, 2, 3, 4, 5, 6, 7, 8
flat = lambda c: tile([[c] * 8] * 8)
checks = lambda a, b: tile([[(a, b)[(x + y) & 1] for x in range(8)] for y in range(8)])
bars = lambda a, b: tile([[(a, b)[x & 1] for x in range(8)] for _ in range(8)])
hill = tile([[GRASS if x + y >= 7 else SKY for x in range(8)] for y in range(8)])
slope = tile([[GRASS if y >= x else SKY for x in range(8)] for y in range(8)])
tuft = tile([[DARK if (x * 5 + y * 3) % 11 == 0 else GRASS for x in range(8)] for y in range(8)])
stone = tile([[DARK if y == 7 or x == (7 if y < 4 else 3) else EARTH for x in range(8)] for y in range(8)])
ball = tile([[SUN if (2 * x - 7) ** 2 + (2 * y - 7) ** 2 < 50 else 0 for x in range(8)] for y in range(8)])
tiles = flat(0) + flat(SKY) + checks(SKY, CLOUD) + bars(SKY, LAKE) + hill + slope + tuft + stone + flat(GRASS) + checks(GRASS, LAKE) + ball + flat(CLOUD)
def cell(x, y):
    if y in (4, 5) and 3 < x < 12: return 2
    if y == 4 and 18 < x < 26: return 11
    if 8 <= y < 12 and 20 < x < 30: return 3
    if y == 13: return {6: 4, 7: 5}.get(x % 16, 1)
    if y == 14: return {5: 4, 6: 8, 7: 8, 8: 5}.get(x % 16, 1)
    if y < 15: return 1
    if y < 20: return 9 if 10 < x < 22 else 6 if (x + y) % 3 else 8
    return 7
names = b"".join(bytes([cell(x, y), 0]) for y in range(28) for x in range(32))
rgb = lambda r, g, b: r | g << 2 | b << 4
colours = [0, rgb(1, 2, 3), rgb(3, 3, 3), rgb(0, 2, 0), rgb(0, 1, 0), rgb(2, 1, 0), rgb(0, 1, 3), rgb(3, 3, 3), rgb(3, 2, 0)] + [0] * 7
places = bytes([60 + k * 9 for k in range(12)] + [0xD0] + [0] * 51) + bytes(64) + b"".join(bytes([40 + k * 14, 10]) for k in range(12)) + bytes(104)

put(0xF3, 0xED, 0x56, 0x31, 0xF0, 0xDF, 0xC3, "main")
mark("line", 0x38); put(0xF5, 0xDB, 0xBF, 0x3E, 1, 0x32, 0x00, 0xC0, 0xF1, 0xFB, 0xC9)
mark("pause", 0x66); put(0xED, 0x45)
# HL: from, DE: how many, BC: address and command.
mark("copy", 0x80); put(0x79, 0xD3, 0xBF, 0x78, 0xD3, 0xBF)
mark("more"); put(0x7E, 0xD3, 0xBE, 0x23, 0x1B, 0x7A, 0xB3); back(0x20, "more"); put(0xC9)
mark("main")
put(0xAF, 0x32, 0x01, 0xC0, 0x21, "registers", 0x01, 0xBF, 22, 0xED, 0xB3)
for data, n, to in (("colours", 32, 0xC000), ("tiles", len(tiles), 0x4000), ("names", len(names), 0x7800), ("places", 256, 0x7F00)):
    put(0x21, data, 0x11, n & 255, n >> 8, 0x01, to & 255, to >> 8, 0xCD, "copy")
put(0x21, "notes", 0x01, 0x7F, 8, 0xED, 0xB3, 0x3E, 0xE0, 0xD3, 0xBF, 0x3E, 0x81, 0xD3, 0xBF, 0xFB)
mark("wait"); put(0x3A, 0x00, 0xC0, 0xB7); back(0x28, "wait")
put(0xAF, 0x32, 0x00, 0xC0)
# One dot to the left for each picture.
put(0x21, 0x01, 0xC0, 0x35, 0x7E, 0xD3, 0xBF, 0x3E, 0x88, 0xD3, 0xBF)
# Button 1 down: the balls stay. Otherwise they all go down by one.
put(0xDB, 0xDC, 0xE6, 0x10); back(0x28, "wait")
put(0x21, 0x02, 0xC0, 0x34, 0x7E, 0xE6, 0x7F, 0x4F, 0xAF, 0xD3, 0xBF, 0x3E, 0x7F, 0xD3, 0xBF, 0x06, 12, 0x79)
mark("ball"); put(0xD3, 0xBE, 0xC6, 7); back(0x10, "ball"); back(0x18, "wait")
mark("registers"); put([0x06, 0x80, 0xA0, 0x81, 0xFF, 0x82, 0xFF, 0x83, 0xFF, 0x84, 0xFF, 0x85, 0xFB, 0x86, 0x00, 0x87, 0x00, 0x88, 0x00, 0x89, 0xFF, 0x8A])
mark("colours"); put(colours * 2)
mark("tiles"); put(tiles)
mark("names"); put(names)
mark("places"); put(places)
mark("notes"); put([0x8E, 0x0F, 0x94, 0xAA, 0x0A, 0xB6, 0xDF, 0xFF])
for where, name in holes: code[where:where + 2] = marks[name].to_bytes(2, "little")
code[0x7FF0:0x7FF8] = b"TMR SEGA"
code[0x7FFF] = 0x4C
open(sys.argv[1], "wb").write(code)

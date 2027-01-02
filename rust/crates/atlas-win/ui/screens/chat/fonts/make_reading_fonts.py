"""Makes "Atlas Reading": Onest with the reply's line spacing built in.

Why: Atlas's replies are Onest at 17 px with lines 1.6 apart (style.css `.reply`, `--lead-read`). Slint's `StyledText`
(the element that draws bold, inline code and links) has no line-height property: it spaces lines by the font's own
"natural" line height, which for Onest is 1.275 em (ascent 970 + descent 305 on a 1000-unit em, no line gap). Replies
would read cramped. So this script copies the two faces a reply uses and sets their line gap to make up 1.6 em; Slint's
text layout (parley) then gives every line that, split half above and half below the letters as CSS does. The glyphs are
untouched. Onest has no italic; the text layout slants the regular face, as the browser does.

The terminal's lines are the same story in Geist Mono (13 px, lines 1.55 apart in hud.css `.hud-term-out`; its natural
height is 1.3 em): "Atlas Reading Mono" is Geist Mono with that spacing.

The copies are renamed "Atlas Reading", as the SIL Open Font License asks of modified fonts, and keep that licence.
The semibold face is declared as weight 700 so that **bold** in a reply (which asks for 700) picks it exactly instead of
having Skia thicken it further: the Electron app draws `strong` at 600.

Run from this folder: python3 make_reading_fonts.py (nothing to install: it changes a handful of numbers in the font's
own tables). Inputs: ../../../fonts/.
"""

import struct
from pathlib import Path

HERE = Path(__file__).resolve().parent
SRC = HERE.parents[2] / "fonts"
FACES = [
    # (source, output, family, subfamily, weight class, line height in em)
    ("onest_regular.ttf", "atlas_reading_regular.ttf", "Atlas Reading", "Regular", 400, 1.6),
    ("onest_semibold.ttf", "atlas_reading_bold.ttf", "Atlas Reading", "Bold", 700, 1.6),
    ("geist_mono.ttf", "atlas_reading_mono.ttf", "Atlas Reading Mono", "Regular", 400, 1.55),
]


def read(data: bytes) -> dict[bytes, bytearray]:
    """The font's tables, by name."""
    count = struct.unpack(">H", data[4:6])[0]
    tables = {}
    for i in range(count):
        tag, _, at, size = struct.unpack(">4sIII", data[12 + 16 * i : 28 + 16 * i])
        tables[tag] = bytearray(data[at : at + size])
    return tables


def checksum(table: bytes) -> int:
    padded = bytes(table) + b"\0" * (-len(table) % 4)
    return sum(struct.unpack(f">{len(padded) // 4}I", padded)) & 0xFFFFFFFF


def write(version: bytes, tables: dict[bytes, bytearray]) -> bytes:
    """A whole font again, with every checksum right."""
    struct.pack_into(">I", tables[b"head"], 8, 0)
    power = 1
    while power * 2 <= len(tables):
        power *= 2
    search = power * 16
    head = version + struct.pack(">4H", len(tables), search, power.bit_length() - 1, len(tables) * 16 - search)
    at, directory, body = 12 + 16 * len(tables), b"", b""
    for tag in sorted(tables):
        table = bytes(tables[tag])
        directory += struct.pack(">4sIII", tag, checksum(table), at + len(body), len(table))
        body += table + b"\0" * (-len(table) % 4)
    font = bytearray(head + directory + body)
    where = next(o for t, _, o, _ in struct.iter_unpack(">4sIII", directory) if t == b"head")
    struct.pack_into(">I", font, where + 8, (0xB1B0AFBA - checksum(font)) & 0xFFFFFFFF)
    return bytes(font)


def renamed(name: bytes, new: dict[int, str]) -> bytearray:
    """The name table with these names (by number) replaced, wherever they occur."""
    _, count, strings = struct.unpack(">3H", name[:6])
    records, pool = b"", b""
    for i in range(count):
        platform, encoding, language, number, size, at = struct.unpack(">6H", name[6 + 12 * i : 18 + 12 * i])
        text = bytes(name[strings + at : strings + at + size])
        if number in new:
            text = new[number].encode("latin-1" if platform == 1 else "utf-16-be")
        records += struct.pack(">6H", platform, encoding, language, number, len(text), len(pool))
        pool += text
    return bytearray(struct.pack(">3H", 0, count, 6 + len(records)) + records + pool)


def main() -> None:
    for src, out, family, sub, weight, lead in FACES:
        data = (SRC / src).read_bytes()
        tables = read(data)
        head, hhea, os2 = tables[b"head"], tables[b"hhea"], tables[b"OS/2"]
        upm = struct.unpack_from(">H", head, 18)[0]
        ascent, descent = struct.unpack_from(">hh", hhea, 4)
        gap = round(upm * lead) - (ascent - descent)
        struct.pack_into(">h", hhea, 8, gap)
        struct.pack_into(">h", os2, 72, gap)  # sTypoLineGap
        struct.pack_into(">H", os2, 4, weight)
        # fsSelection: bit 0 italic, bit 5 bold, bit 6 regular; the rest (bit 7: use the typo metrics) stays
        bold = weight >= 700
        selection = struct.unpack_from(">H", os2, 62)[0] & ~0b1100001 | (1 << 5 if bold else 1 << 6)
        struct.pack_into(">H", os2, 62, selection)
        struct.pack_into(">H", head, 44, 1 if bold else 0)  # macStyle
        ps = family.replace(" ", "") + "-" + sub
        names = {1: family, 2: sub, 3: f"{ps};Atlas", 4: f"{family} {sub}", 6: ps, 16: family, 17: sub}
        tables[b"name"] = renamed(bytes(tables[b"name"]), names)
        (HERE / out).write_bytes(write(data[:4], tables))
        print(f"{out}: line gap {gap} of {upm} (lines {lead} em apart), weight {weight}")


if __name__ == "__main__":
    main()

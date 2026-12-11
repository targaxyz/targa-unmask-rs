#!/usr/bin/env python3
"""Refresh the bundled data: data/data.json and the generated src/tables.rs.

Usage:
    python3 scripts/update_data.py                      # rebuild src/tables.rs from data/data.json
    python3 scripts/update_data.py ../targa-unmask      # first copy data.json from the Python package

data/data.json is the file the Python package `targa-unmask` builds from the
Unicode Character Database and UTS #39 (its scripts/update_unicode.py). This
script never edits it; it only copies it and turns it into Rust tables.

The Python package also reads general categories from the interpreter
(`unicodedata`). Rust has no such table in the standard library, so this script
writes the few categories the crate needs from the Python that runs it. Use the
newest Python you have: its Unicode version is recorded in src/tables.rs.
"""

from __future__ import annotations

import json
import shutil
import sys
import unicodedata
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
DATA = ROOT / "data" / "data.json"
OUT = ROOT / "src" / "tables.rs"

# Scripts whose ordinary spelling puts a zero-width (non-)joiner inside words.
JOINER_SCRIPTS = [
    "Arabic", "Syriac", "Thaana", "Nko", "Mongolian", "Devanagari", "Bengali",
    "Gurmukhi", "Gujarati", "Oriya", "Tamil", "Telugu", "Kannada", "Malayalam",
    "Sinhala", "Khmer", "Myanmar", "Tibetan",
]  # fmt: skip

# Category classes the crate tells apart. Everything else is 0.
CLASSES = {"L": 1, "Mn": 2, "Mc": 3, "Me": 4, "Nd": 5, "Nl": 6, "No": 6, "So": 7}


def ranges(packed: str) -> list[tuple[int, int, str]]:
    out = []
    for entry in packed.split(","):
        span, _, v = entry.partition(":")
        lo, _, hi = span.partition("-")
        out.append((int(lo, 16), int(hi or lo, 16), v))
    return out


def char_map(packed: str) -> dict[str, str]:
    out = {}
    for entry in packed.split(","):
        src, dst = entry.split(":")
        out[chr(int(src, 16))] = chr(int(dst, 16))
    return out


def category_class(cp: int) -> int:
    cat = unicodedata.category(chr(cp))
    cls = CLASSES.get(cat, CLASSES.get(cat[0], 0))
    ch = chr(cp)
    # The crate reads "letter" and "letter or number" off the class, where the
    # Python package calls str.isalpha() and matches \w. Make sure they agree.
    assert ch.isalpha() == (cls == 1), hex(cp)
    assert ch.isalnum() == (cls in (1, 5, 6)), hex(cp)
    assert ch.isdecimal() == (cls == 5), hex(cp)
    return cls


def rows(items: list[str], per_line: int = 6) -> str:
    lines = []
    for i in range(0, len(items), per_line):
        lines.append("    " + " ".join(items[i : i + per_line]))
    return "\n".join(lines)


def main() -> None:
    if len(sys.argv) > 1:
        src = Path(sys.argv[1]) / "src" / "targa_unmask" / "data.json"
        shutil.copyfile(src, DATA)
        print(f"copied {src}")
    data = json.loads(DATA.read_text(encoding="utf-8"))

    names: list[str] = data["script_names"]
    script_ranges = [(lo, hi, int(v, 16)) for lo, hi, v in ranges(data["scripts"])]
    assert len(names) < 255

    def script(ch: str) -> str:
        cp = ord(ch)
        for lo, hi, v in script_ranges:  # slow, but only used for a few hundred characters
            if lo <= cp <= hi:
                return names[v]
        return "Unknown"

    lookalike: list[str] = data["lookalike_scripts"]
    protos = char_map(data["protos"])
    small_caps = char_map(data["small_caps"])

    # The same derived tables as the Python package builds on first use.
    latin_letter: dict[str, str] = {}
    for src_ch, proto in protos.items():
        if "a" <= proto.lower() <= "z" and src_ch == src_ch.lower():
            latin_letter[src_ch] = proto.lower()
    latin_letter.update(small_caps)
    assert all(len(v) == 1 and "a" <= v <= "z" for v in latin_letter.values())

    by_proto: dict[tuple[str, str], str] = {}
    pairs = list(protos.items())
    pairs += [(p, p) for p in set(protos.values())]
    for src_ch, proto in sorted(pairs, key=lambda p: ord(p[0])):
        if src_ch != src_ch.lower():
            continue
        by_proto.setdefault((proto.lower(), script(src_ch)), src_ch)
    # Only folds into a look-alike alphabet other than Latin are looked up here.
    by_proto_rows = sorted(
        (ord(proto), names.index(sc), ord(dst))
        for (proto, sc), dst in by_proto.items()
        if sc in lookalike and sc != "Latin" and len(proto) == 1
    )
    assert all(len(proto) == 1 for (proto, _), _ in by_proto.items())

    categories: list[tuple[int, int, int]] = []
    for cp in range(0x110000):
        if 0xD800 <= cp <= 0xDFFF:
            continue
        cls = category_class(cp)
        if cls == 0:
            continue
        if categories and categories[-1][1] + 1 == cp and categories[-1][2] == cls:
            categories[-1] = (categories[-1][0], cp, cls)
        else:
            categories.append((cp, cp, cls))

    spaces = [cp for cp in range(0x110000) if not 0xD800 <= cp <= 0xDFFF and chr(cp).isspace()]

    def triples(items) -> str:
        return rows([f"(0x{a:X}, 0x{b:X}, {c})," for a, b, c in items])

    def pairs_rs(items) -> str:
        return rows([f"(0x{a:X}, 0x{b:X})," for a, b in items], 8)

    def chars_rs(items) -> str:
        return rows([f"('\\u{{{a:X}}}', '\\u{{{b:X}}}')," for a, b in items], 5)

    joiner = sorted(names.index(n) for n in JOINER_SCRIPTS)
    out = f"""// Generated by scripts/update_data.py from data/data.json. Do not edit.

/// Unicode version of data/data.json (scripts, ignorables, confusables).
pub(crate) const UNICODE_VERSION: &str = "{data["unicode"]}";

/// Unicode version of the general categories below (Python {sys.version.split()[0]}).
#[allow(dead_code)]
pub(crate) const CATEGORY_UNICODE_VERSION: &str = "{unicodedata.unidata_version}";

pub(crate) const SCRIPT_COMMON: u8 = {names.index("Common")};
pub(crate) const SCRIPT_LATIN: u8 = {names.index("Latin")};
pub(crate) const SCRIPT_UNKNOWN: u8 = 255;

/// Alphabets whose letters pass for one another, in tie-break order.
pub(crate) const LOOKALIKE: [u8; {len(lookalike)}] = [{", ".join(str(names.index(n)) for n in lookalike)}];

/// Scripts whose ordinary spelling uses zero-width joiners. Sorted.
pub(crate) const JOINER_SCRIPTS: [u8; {len(joiner)}] = [{", ".join(map(str, joiner))}];

/// (first, last, script). Sorted, not overlapping.
#[rustfmt::skip]
pub(crate) static SCRIPTS: [(u32, u32, u8); {len(script_ranges)}] = [
{triples(script_ranges)}
];

/// Default-ignorable code points: (first, last). Sorted.
#[rustfmt::skip]
pub(crate) static IGNORABLE: [(u32, u32); {len(ranges(data["ignorable"]))}] = [
{pairs_rs((lo, hi) for lo, hi, _ in ranges(data["ignorable"]))}
];

/// (first, last, class): 1 letter, 2 Mn, 3 Mc, 4 Me, 5 Nd, 6 Nl or No, 7 So. Sorted.
#[rustfmt::skip]
pub(crate) static CATEGORIES: [(u32, u32, u8); {len(categories)}] = [
{triples(categories)}
];

/// What Python's str.isspace() accepts.
#[rustfmt::skip]
pub(crate) static SPACES: [u32; {len(spaces)}] = [
{rows([f"0x{cp:X}," for cp in spaces], 10)}
];

/// Letter of a look-alike alphabet -> its UTS #39 prototype. Sorted by letter.
#[rustfmt::skip]
pub(crate) static PROTOS: [(char, char); {len(protos)}] = [
{chars_rs(sorted((ord(k), ord(v)) for k, v in protos.items()))}
];

/// Lower-case letter of a look-alike alphabet -> the plain Latin letter it reads as. Sorted.
#[rustfmt::skip]
pub(crate) static LATIN_LETTER: [(char, char); {len(latin_letter)}] = [
{chars_rs(sorted((ord(k), ord(v)) for k, v in latin_letter.items()))}
];

/// (lower-case prototype, script, the lower-case letter of that script drawn that way). Sorted.
#[rustfmt::skip]
pub(crate) static BY_PROTO: [(char, u8, char); {len(by_proto_rows)}] = [
{rows([f"('\\u{{{a:X}}}', {b}, '\\u{{{c:X}}}')," for a, b, c in by_proto_rows], 4)}
];
"""
    OUT.write_text(out, encoding="utf-8")
    print(
        f"wrote {OUT}: {len(script_ranges)} script ranges, {len(categories)} category ranges, "
        f"{len(protos)} prototypes, {len(latin_letter)} Latin look-alikes, {len(by_proto_rows)} folds"
    )


if __name__ == "__main__":
    main()

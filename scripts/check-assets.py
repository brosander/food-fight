"""Verify runtime-loaded assets without launching a renderer."""
from pathlib import Path
import re
import struct
import zlib

ROOT = Path(__file__).resolve().parents[1]
ATLAS_DIMENSIONS = {
    **{f"sprites/players/player_{color}.png": (512, 256)
       for color in ("blue", "red", "green", "yellow")},
    "sprites/npcs/teacher.png": (448, 256),
    "sprites/npcs/principal.png": (448, 256),
    "sprites/npcs/lunch_lady.png": (384, 192),
    "sprites/food/food_items.png": (384, 384),
    "sprites/effects/effects.png": (384, 192),
    "sprites/map/cafeteria_bg.png": (1440, 960),
    "sprites/map/lunch_cart.png": (116, 68),
    "sprites/launchers/seed_storm.png": (96, 72),
    "sprites/effects/melon_warning.png": (224, 64),
    "sprites/map/cafeteria_table.png": (576, 108),
    "sprites/map/cafeteria_counter.png": (888, 54),
    "sprites/map/detention_bench.png": (400, 96),
}
paths = set()
for source in (ROOT / "src").rglob("*.rs"):
    paths.update(re.findall(r'\.load\("([^"]+\.(?:png|ogg))"\)', source.read_text()))
if not ATLAS_DIMENSIONS.keys() <= paths:
    raise SystemExit("At least one painted asset is no longer loaded by the game")
if not paths:
    raise SystemExit("No runtime asset paths were found")
for path in sorted(paths):
    p = ROOT / "assets" / path
    data = p.read_bytes()
    if p.suffix == ".png":
        if not data.startswith(b"\x89PNG\r\n\x1a\n"):
            raise SystemExit(f"{path}: invalid PNG signature")
        pos, size, done = 8, None, False
        while pos + 12 <= len(data):
            count = int.from_bytes(data[pos:pos+4], "big")
            stop = pos + 12 + count
            if stop > len(data):
                break
            kind, payload = data[pos+4:pos+8], data[pos+8:stop-4]
            if zlib.crc32(kind + payload) != int.from_bytes(data[stop-4:stop], "big"):
                raise SystemExit(f"{path}: invalid PNG chunk checksum")
            if kind == b"IHDR":
                if pos != 8 or count != 13:
                    raise SystemExit(f"{path}: malformed PNG header")
                size = struct.unpack(">II", payload[:8])
            pos = stop
            if kind == b"IEND":
                done = count == 0
                break
        if not size or not all(size) or not done or pos != len(data):
            raise SystemExit(f"{path}: incomplete PNG")
        if path in ATLAS_DIMENSIONS and size != ATLAS_DIMENSIONS[path]:
            raise SystemExit(f"{path}: sprite atlas dimensions {size} != {ATLAS_DIMENSIONS[path]}")
    elif not data.startswith(b"OggS") or len(data) < 27:
        raise SystemExit(f"{path}: invalid Ogg header")
    print(f"Verified: {path}")

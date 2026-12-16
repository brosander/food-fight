"""Verify runtime-loaded assets without launching a renderer."""
from pathlib import Path
import re
import struct
import zlib

ROOT = Path(__file__).resolve().parents[1]
paths = set()
for source in (ROOT / "src").rglob("*.rs"):
    paths.update(re.findall(r'\.load\("([^"]+\.(?:png|ogg))"\)', source.read_text()))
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
    elif not data.startswith(b"OggS") or len(data) < 27:
        raise SystemExit(f"{path}: invalid Ogg header")
    print(f"Verified: {path}")

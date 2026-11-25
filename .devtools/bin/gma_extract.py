#!/usr/bin/env python3
"""Unpack a Garry's Mod addon (.gma) into a new, empty directory.

    python3 -I gma_extract.py ADDON.gma OUTDIR

OUTDIR must not exist or be empty. An entry whose path would leave OUTDIR is refused.
The archive is untrusted: nothing in it is run.
"""
import struct
import sys
from pathlib import Path


class GmaError(Exception):
    """The archive is not a well-formed GMA (the caller's fault)."""


def cstring(data: bytes, at: int) -> tuple[str, int]:
    end = data.index(b"\0", at)
    return data[at:end].decode("utf-8", "replace"), end + 1


def parse(data: bytes):
    if data[:4] != b"GMAD":
        raise GmaError("not a GMA: missing GMAD magic")
    version = data[4]
    at = 5 + 8 + 8  # steamid, timestamp
    if version > 1:
        _, at = cstring(data, at)
        while True:  # required content, ended by an empty string
            item, at = cstring(data, at)
            if not item:
                break
    name, at = cstring(data, at)
    desc, at = cstring(data, at)
    author, at = cstring(data, at)
    at += 4  # addon version
    entries = []
    while True:
        (index,) = struct.unpack_from("<I", data, at)
        at += 4
        if index == 0:
            break
        path, at = cstring(data, at)
        size, _crc = struct.unpack_from("<qI", data, at)
        at += 12
        entries.append((path, size))
    return name, desc, author, entries, at


def extract(gma: Path, out: Path) -> None:
    if out.exists() and any(out.iterdir()):
        raise GmaError(f"{out} is not empty")
    out.mkdir(parents=True, exist_ok=True)
    data = gma.read_bytes()
    name, desc, author, entries, at = parse(data)
    print(f"name={name!r} author={author!r}\ndescription={desc}")
    root = out.resolve()
    for path, size in entries:
        target = (root / path).resolve()
        if root not in target.parents:
            raise GmaError(f"entry escapes the output directory: {path!r}")
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_bytes(data[at : at + size])
        at += size
        print(f"{size:8d}  {path}")


if __name__ == "__main__":
    if len(sys.argv) != 3:
        sys.exit(__doc__)
    try:
        extract(Path(sys.argv[1]), Path(sys.argv[2]))
    except GmaError as e:
        sys.exit(f"error: {e}")

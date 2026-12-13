#!/usr/bin/env python3
"""Where a running srcds registered a Lua method: live.py PID NAME... -> name, table entry, function (server.so offsets)."""
import struct
import sys


def mappings(pid, library):
    rows = []
    with open(f"/proc/{pid}/maps") as maps:
        for line in maps:
            parts = line.split()
            if len(parts) >= 6 and parts[5].endswith(library):
                low, high = (int(x, 16) for x in parts[0].split("-"))
                rows.append((low, high, parts[1]))
    return rows


def main():
    pid, names = sys.argv[1], sys.argv[2:]
    rows = mappings(pid, "/server.so")
    base = rows[0][0]
    with open(f"/proc/{pid}/mem", "rb", 0) as mem:
        def read(low, high):
            mem.seek(low)
            return mem.read(high - low)
        readable = [(low, read(low, high)) for low, high, perms in rows if "r" in perms]
        writable = [(low, read(low, high)) for low, high, perms in rows if "w" in perms]
        # the .bss past the file's last mapping
        with open(f"/proc/{pid}/maps") as maps:
            lines = maps.read().splitlines()
        for at, line in enumerate(lines):
            if line.split()[0].endswith(f"-{rows[-1][1]:x}"[1:]) and at + 1 < len(lines):
                low, high = (int(x, 16) for x in lines[at + 1].split()[0].split("-"))
                if low == rows[-1][1] and len(lines[at + 1].split()) == 5:
                    writable.append((low, read(low, high)))
        for name in names:
            needle = name.encode() + b"\0"
            for low, data in readable:
                at = data.find(needle)
                while at >= 0:
                    pointer = struct.pack("<Q", low + at)
                    for wlow, wdata in writable:
                        hit = wdata.find(pointer)
                        while hit >= 0:
                            if hit % 8 == 0 and hit + 24 <= len(wdata):
                                function = struct.unpack_from("<Q", wdata, hit + 16)[0]
                                print(f"{name} string {low + at - base:#x} entry {wlow + hit - base:#x} function {function - base:#x}")
                            hit = wdata.find(pointer, hit + 1)
                    at = data.find(needle, at + 1)


main()

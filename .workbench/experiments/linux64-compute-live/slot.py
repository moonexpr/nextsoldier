#!/usr/bin/env python3
"""Watch one word of a running server.so and print whose code it points at, each time it changes.

    slot.py PID RVA [SECONDS]

RVA is the word's address in server.so (the path cost's vtable slot: 0x19e1910 in build
27328237). Each line: seconds since the start, the word, and the mapping it points into with its
offset there. Ends with the process or after SECONDS.
"""
import sys
import time


def mappings(pid):
    rows = []
    with open(f"/proc/{pid}/maps") as maps:
        for line in maps:
            parts = line.split()
            low, high = (int(x, 16) for x in parts[0].split("-"))
            rows.append((low, high, parts[5] if len(parts) > 5 else ""))
    return rows


def owner(rows, address):
    for low, high, name in rows:
        if low <= address < high:
            base = min(l for l, _, n in rows if n == name) if name else low
            return f"{name.rsplit('/', 1)[-1] or 'anonymous'}+{address - base:#x}"
    return "unmapped"


def main():
    pid, rva = int(sys.argv[1]), int(sys.argv[2], 16)
    seconds = float(sys.argv[3]) if len(sys.argv) > 3 else 120.0
    start, last = time.time(), None
    while time.time() - start < seconds:
        try:
            rows = mappings(pid)
            base = min(low for low, _, name in rows if name.endswith("/server.so"))
            with open(f"/proc/{pid}/mem", "rb") as memory:
                memory.seek(base + rva)
                word = int.from_bytes(memory.read(8), "little")
        except (OSError, ValueError):
            break
        if word != last:
            print(f"{time.time() - start:7.2f}s  {word:#x}  {owner(rows, word)}", flush=True)
            last = word
        time.sleep(0.02)


if __name__ == "__main__":
    main()

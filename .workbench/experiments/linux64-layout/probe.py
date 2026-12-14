#!/usr/bin/env python3
"""Disassemble what the linux64 binding must know of server.so: a class's slots, a Lua method.

    probe.py SERVER_SO slot CLASS[:OFFSET] N [COUNT]   # objdump of slot N's function
    probe.py SERVER_SO lua NAME [COUNT]                # where code registers the Lua method NAME
    probe.py SERVER_SO luafn NAME [COUNT]              # objdump of each Lua method NAME's function
    probe.py SERVER_SO at ADDR [COUNT]                 # objdump at an address
    probe.py SERVER_SO tables CLASS                    # the class's vtables: offset, address, slots
"""
import subprocess
import sys
from pathlib import Path

sys.path.insert(0, str(Path.home() / "claude-config2/app/sourcetools"))
sys.path.insert(0, "/home/user/claude-config2/app/sourcetools")
import elf_vtables  # noqa: E402


def dump(path, addr, count):
    out = subprocess.run(
        ["objdump", "-d", "-M", "intel", "--no-show-raw-insn",
         f"--start-address={addr:#x}", f"--stop-address={addr + count * 8:#x}", path],
        capture_output=True, text=True, check=True).stdout
    lines = [l for l in out.splitlines() if l.startswith("  ")]
    print("\n".join(lines[:count]))


def tables(elf, name):
    return elf_vtables.rtti_vtable(elf, name)[1]


def rip_references(elf, target):
    """Each address in .text where a 4-byte rip-relative displacement lands on target."""
    import numpy
    text = next(s for s in elf.sections if s.name == ".text")
    blob = numpy.frombuffer(elf.data, dtype=numpy.uint8, count=text.size, offset=text.offset)
    windows = numpy.lib.stride_tricks.sliding_window_view(blob, 4)
    disp = windows.view(numpy.int32) if False else (
        windows[:, 0].astype(numpy.int64) | windows[:, 1].astype(numpy.int64) << 8
        | windows[:, 2].astype(numpy.int64) << 16 | windows[:, 3].astype(numpy.int64) << 24)
    disp = numpy.where(disp >= 1 << 31, disp - (1 << 32), disp)
    at = numpy.arange(len(disp), dtype=numpy.int64) + text.addr
    return [int(a) for a in at[at + 4 + disp == target]]


def string_addresses(elf, name):
    wanted = name.encode() + b"\0"
    found = []
    for sec in elf.sections:
        if sec.kind != 1 or not sec.addr or sec.name == ".text":
            continue
        blob = elf.data[sec.offset:sec.offset + sec.size]
        at = blob.find(wanted)
        while at >= 0:
            found.append(sec.addr + at)
            at = blob.find(wanted, at + 1)
    return found


def lua_methods(elf, name):
    """Where code loads the string `name`: a method's registration, by GCC."""
    return [ref for s in string_addresses(elf, name) for ref in rip_references(elf, s)]


def method_functions(path, elf, name):
    """The C function each registration of `name` stores after it: the next lea into .text."""
    import re
    found = []
    for ref in lua_methods(elf, name):
        out = subprocess.run(
            ["objdump", "-d", "-M", "intel", "--no-show-raw-insn",
             f"--start-address={ref + 4:#x}", f"--stop-address={ref + 60:#x}", path],
            capture_output=True, text=True, check=True).stdout
        for target in re.findall(r"lea\s+\w+,\[rip\+0x[0-9a-f]+\]\s+# ([0-9a-f]+)", out):
            if elf_vtables.in_code(elf, int(target, 16)):
                found.append(int(target, 16))
                break
    return found


def main():
    path, what, *rest = sys.argv[1:]
    data = Path(path).read_bytes()
    elf = elf_vtables.Elf(data)
    if what == "tables":
        for table in tables(elf, rest[0]):
            print(hex(table.offset), len(table.slots))
    elif what == "slot":
        name, _, offset = rest[0].partition(":")
        offset = int(offset or "0", 0)
        table = next(t for t in tables(elf, name) if t.offset == offset)
        function = table.slots[int(rest[1])][0]
        print(f"{rest[0]} slot {rest[1]} -> {function:#x}")
        dump(path, function, int(rest[2]) if len(rest) > 2 else 12)
    elif what == "at":
        dump(path, int(rest[0], 0), int(rest[1]) if len(rest) > 1 else 12)
    elif what == "luafn":
        for function in method_functions(path, elf, rest[0]):
            print(f"{rest[0]} -> {function:#x}")
            dump(path, function, int(rest[1]) if len(rest) > 1 else 40)
    elif what == "lua":
        for ref in lua_methods(elf, rest[0]):
            print(f"{rest[0]} loaded at {ref:#x}")
            dump(path, ref - 3, int(rest[1]) if len(rest) > 1 else 8)


if __name__ == "__main__":
    main()

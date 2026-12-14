#!/usr/bin/env python3
"""Each event of Action<CLuaNextBot> in a linux64 server.so: the responder slot, the event's
name its code loads (the SDK's PROCESS_EVENT stringizes it) and the Action slot it calls.

    events.py SERVER_SO
"""
import re
import subprocess
import sys

sys.path.insert(0, "/home/user/claude-config2/app/sourcetools")
import elf_vtables  # noqa: E402


def main():
    path = sys.argv[1]
    data = open(path, "rb").read()
    elf = elf_vtables.Elf(data)
    tables = elf_vtables.rtti_vtable(elf, "6ActionI11CLuaNextBotE")[1]
    root = elf_vtables.rtti_vtable(elf, "13CLuaBehaviour")[1]
    primary = [s[0] for s in tables[0].slots]
    overridden = [i for i, s in enumerate(root[0].slots) if s[0] != primary[i]]
    print("CLuaBehaviour overrides", overridden)
    for slot in range(2, 43):
        addr = primary[slot]
        out = subprocess.run(
            ["objdump", "-d", "-M", "intel", "--no-show-raw-insn",
             f"--start-address={addr:#x}", f"--stop-address={addr + 0x400:#x}", path],
            capture_output=True, text=True, check=True).stdout
        body = out.split("\tret")[0]
        names = []
        for target in re.findall(r"lea\s+\w+,\[rip\+0x[0-9a-f]+\]\s+# ([0-9a-f]+)", body):
            at = elf.file_offset(int(target, 16))
            text = data[at:data.index(b"\0", at)]
            if text.isalnum() and text[:2] == b"On":
                names.append(text.decode())
        calls = sorted({int(d, 16) // 8 for d in re.findall(r"call\s+QWORD PTR \[\w+\+0x([0-9a-f]+)\]", body)
                        if int(d, 16) // 8 > 43})
        print(slot, names, calls)


if __name__ == "__main__":
    main()

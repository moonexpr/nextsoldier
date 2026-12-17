"""Census for A-13: every name ws_bot_soldier's folder defines, and every caller of each across the checkouts."""
import re
import subprocess
import sys
from pathlib import Path

HOME = Path("/home/user")
FOLDER = HOME / "sandcastle/gamemodes/wetsands/entities/nextbots/ws_bot_soldier"
TREES = [HOME / "sandcastle", HOME / "nextsoldier/lua", HOME / "wartactics", HOME / "jaycemod/tests"]
DEFINITION = re.compile(r"^\s*function\s+(BOT|BotSoldier|DebugSubject)[:.]([A-Za-z_]\w*)", re.M)


def definitions():
    found = {}
    for path in sorted(FOLDER.glob("*.lua")):
        for owner, name in DEFINITION.findall(path.read_text()):
            found.setdefault((owner, name), path.name)
    return found


def callers(name):
    pattern = rf"[:.]{name}\s*\("
    out = subprocess.run(["grep", "-rlE", "--include=*.lua", pattern] + [str(t) for t in TREES],
                         capture_output=True, text=True).stdout.split()
    return sorted(set(out))


def main():
    defs = definitions()
    print(f"{len(defs)} names defined in {FOLDER.name}/")
    for (owner, name), file in sorted(defs.items(), key=lambda kv: (kv[1], kv[0])):
        files = callers(name)
        outside = [f for f in files if "/ws_bot_soldier/" not in f]
        print(f"{file:15} {owner}:{name:22} callers {len(files):3}  outside the folder {len(outside):3}")
    return 0


if __name__ == "__main__":
    sys.exit(main())

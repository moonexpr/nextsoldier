#!/usr/bin/env python3
"""Whether a range of commits changes only comments in Lua: each Lua file it touches, comments stripped, is the same on both sides."""
# docs/api-authoring-plan.md, section 7: a documentation commit changes comments in lua/ and
# markers and prose in docs/reference, and nothing else of the code. This holds a range to it.
#
#   comment_only.py BASE..HEAD   prints `comments only` and exits 0 when every Lua file the range
#                                touches is the same once its comments (`--` lines, `---` blocks,
#                                long comments) and blank lines are stripped and the spacing between
#                                its tokens set aside; else names each file whose code differs and
#                                exits 1
#
# Files that are not Lua are not judged. A file added or deleted is judged against the empty file,
# so one that holds any code fails.
import argparse
import re
import subprocess
import sys
from pathlib import Path

__all__ = ["main", "strip_lua"]

LONG_OPEN = re.compile(r"\[(=*)\[")


def _skip_short_string(text, index):
    """The index past the quoted string that opens at `index`, its escapes kept inside it."""
    quote, at = text[index], index + 1
    while at < len(text) and text[at] != "\n":
        if text[at] == "\\":
            at += 2
            continue
        if text[at] == quote:
            return at + 1
        at += 1
    return at


def _skip_long_bracket(text, opening):
    """The index past the long bracket whose opening `[=*[` matched at `opening`."""
    close = "]%s]" % opening.group(1)
    end = text.find(close, opening.end())
    return len(text) if end < 0 else end + len(close)


def strip_lua(text):
    """Lua's code with its comments and blank lines left out, each run of spaces and tabs outside a string one space
    and each line trimmed: realigning a run of `=` is not a change of code."""
    out, index = [], 0
    while index < len(text):
        if text.startswith("--", index):
            opening = LONG_OPEN.match(text, index + 2)
            if opening:
                index = _skip_long_bracket(text, opening)
            else:
                end = text.find("\n", index)
                index = len(text) if end < 0 else end
            continue
        if text[index] in " \t":
            end = index + 1
            while end < len(text) and text[end] in " \t":
                end += 1
            out.append(" ")
            index = end
            continue
        opening = LONG_OPEN.match(text, index)
        if opening:
            end = _skip_long_bracket(text, opening)
        elif text[index] in "\"'":
            end = _skip_short_string(text, index)
        else:
            end = index + 1
        out.append(text[index:end])
        index = end
    lines = (line.strip() for line in "".join(out).splitlines())
    return "\n".join(line for line in lines if line.strip())


def _git(root, *args):
    return subprocess.run(["git", "-C", str(root)] + list(args), check=True, capture_output=True,
                          text=True).stdout


def _read_at(root, revision, path):
    """A file's text at a revision; empty where it does not exist there."""
    done = subprocess.run(["git", "-C", str(root), "show", "%s:%s" % (revision, path)], capture_output=True, text=True)
    return done.stdout if done.returncode == 0 else ""


def list_code_changes(root, base, head):
    """The Lua files the range touches whose code differs, comments stripped."""
    changed = _git(root, "diff", "--name-only", base, head, "--", "*.lua").split()
    return [path for path in changed
            if strip_lua(_read_at(root, base, path)) != strip_lua(_read_at(root, head, path))]


def main(argv):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--root", type=Path, default=Path(__file__).resolve().parents[2])
    parser.add_argument("revisions", metavar="BASE..HEAD")
    options = parser.parse_args(argv)
    base, dots, head = options.revisions.partition("..")
    if not dots or not base or not head:
        parser.error("a range is BASE..HEAD")
    found = list_code_changes(options.root, base, head)
    for path in found:
        print("%s: its code changes, beyond its comments" % path)
    if found:
        return 1
    print("comments only")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))

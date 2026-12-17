#!/usr/bin/env python3
"""Holds docs/reference to the source: every exported name has an entry, and every entry a name."""
# A page says what it documents with a marker comment, and everything after it, up to the next
# marker, is that section:
#
#   <!-- reference: module nextbot2.host lua/nextbot2/host.lua -->
#       a Lua file declaring module ("nextbot2.host"): its globals must each have an entry
#   <!-- reference: methods ENT lua/entities/base_nextbot2 -->
#       a file or folder whose `function ENT:Name` and `ENT.Name =` must each have an entry
#       (`methods path=Path FILE`: the source's `path.Name`, shown and entered as `Path.Name`)
#   <!-- reference: rust nextbot2.engine FUNCTIONS native/src/engine/binding.rs -->
#       a Rust table `const FUNCTIONS: &[(&CStr, CFunction)]` whose names must each have one
#   <!-- reference: console lua -->
#       the console commands and convars made under a folder: those named by a literal, and
#       the keys of a COMMANDS table a file registers in a loop
#   <!-- reference: quote examples/nextbot2_haunted_doll/lua/entities/npc_haunted_doll/init.lua -->
#       the fenced code block that follows is quoted from that file: whole lines, as they are
#       written there, in one run. It opens and closes no section
#   <!-- reference: none -->
#       ends a section: what follows is checked against nothing
#
# An entry is the first code span of a heading, or of a row's first cell in a table whose first
# column is headed Name (a table of parameters or of a port's methods is headed otherwise, and
# lists no entries), and its name is the identifier it begins with (`nextbot2.host.Install (host)` is Install; `ENT:Hop (p)` is
# ENT.Hop). A name the source exports with no entry is missing; an entry whose name the source
# has neither as an export nor as a method of anything in that file is stale. Either fails.
#
#   reference_check.py                         check, list every problem, exit 1 on any
#   reference_check.py --skeleton FILE         print a module section to start a page from
#   reference_check.py --skeleton-methods PREFIX PATH   the same for an entity or class
import argparse
import re
import sys
from dataclasses import dataclass
from pathlib import Path
from typing import Iterable, List, Optional, Sequence, Tuple

__all__ = [
    "Definition", "Entry", "Exports", "Layout", "Problem", "Quote", "ReferenceFault", "Section",
    "check_reference", "parse_entry_name", "read_console_exports", "read_method_exports",
    "read_module_exports", "read_page_quotes", "read_page_sections", "read_rust_exports", "render_method_skeleton",
    "render_module_skeleton",
]

KINDS = {"module": 2, "methods": 2, "rust": 3, "console": 1, "none": 0}
QUOTE = "quote"
FENCE = re.compile(r"^(\s*)```")

MODULE_LINE = re.compile(r'^module\s*\(\s*"([^"]+)"')
GLOBAL_FUNCTION = re.compile(r"^function\s+([A-Za-z_]\w*)\s*(\(.*?\))")
MEMBER_FUNCTION = re.compile(r"^(\s*)function\s+([A-Za-z_]\w*)([.:])([A-Za-z_]\w*)\s*(\(.*?\))")
GLOBAL_ASSIGNMENT = re.compile(r"^([A-Za-z_]\w*(?:\s*,\s*[A-Za-z_]\w*)*)\s*=(?!=)")
MEMBER = r"[A-Za-z_]\w*\.[A-Za-z_]\w*"
MEMBER_ASSIGNMENT = re.compile(r"^(%s(?:\s*,\s*%s)*)\s*=(?!=)" % (MEMBER, MEMBER))
COMMENT_LINE = re.compile(r"^\s*--\s?(.*)$")
RUST_NAME = re.compile(r'c"([A-Za-z_]\w*)"')
CONSOLE_NAME = re.compile(
    r'\b(?:concommand\.Add|CreateConVar|CreateClientConVar)\s*\(\s*"([^"]+)"'
    r"|^(?:function\s+)?COMMANDS\.([a-z]\w*)", re.MULTILINE)
MARKER = re.compile(r"^<!--\s*reference:\s*(.*?)\s*-->\s*$")
HEADING_ENTRY = re.compile(r"^#{1,6}\s+`([^`]+)`")
ROW_ENTRY = re.compile(r"^\|\s*`([^`]+)`")
TABLE_OF_NAMES = re.compile(r"^\|\s*Name\s*\|")
ENTRY_NAME = re.compile(r"^([A-Za-z_]\w*)(?:[.:]([A-Za-z_]\w*))?")


class ReferenceFault(Exception):
    """A page or a source the check cannot read as it is written."""


@dataclass(frozen=True)
class Definition:
    """One name a source file defines, as a page would list it."""
    name: str
    signature: str
    comment: str
    required: bool


@dataclass(frozen=True)
class Exports:
    """What a source exports: the names a page must list, and the others it may."""
    module: str
    definitions: Tuple[Definition, ...]

    @property
    def required(self):
        return frozenset(d.name for d in self.definitions if d.required)

    @property
    def allowed(self):
        return frozenset(d.name for d in self.definitions if not d.required)


@dataclass(frozen=True)
class Entry:
    name: str
    line: int


@dataclass(frozen=True)
class Section:
    page: str
    kind: str
    args: Tuple[str, ...]
    entries: Tuple[Entry, ...]


@dataclass(frozen=True)
class Layout:
    """Where the source and the pages are, from the repository's root."""
    root: Path
    pages: Path
    module_roots: Tuple[str, ...]
    folder_roots: Tuple[str, ...]

    @classmethod
    def for_repository(cls, root):
        return cls(
            root=root,
            pages=root / "docs/reference",
            module_roots=("lua/nextbot2", "lua/nextsoldier", "lua/includes/modules"),
            folder_roots=("lua/entities", "lua/nextbots"),
        )


@dataclass(frozen=True)
class Problem:
    where: str
    what: str

    def render(self):
        return "%s: %s" % (self.where, self.what)


def _is_public(name):
    return not name.split(".")[-1].startswith("_")


def _read_comment_above(lines, index):
    """The comment block above a line: directly above it, else the nearest one above within its
    paragraph (definitions written as a run share the comment that opens the run)."""
    index -= 1
    while index >= 0 and lines[index].strip() and not COMMENT_LINE.match(lines[index]):
        if lines[index][0].isspace():
            return ""
        index -= 1
    found = []
    while index >= 0:
        match = COMMENT_LINE.match(lines[index])
        if not match:
            break
        found.append(match.group(1).strip())
        index -= 1
    return " ".join(reversed(found)).strip()


def _read_lua_definitions(text, prefix=None):
    """Every definition of a Lua file. With a prefix, its members at column 0 are the required
    ones; without, the globals after the module line are."""
    lines = text.splitlines()
    definitions = []
    module = ""
    for index, line in enumerate(lines):
        declared = MODULE_LINE.match(line)
        if declared:
            module = declared.group(1)
            continue
        comment = _read_comment_above(lines, index)
        member = MEMBER_FUNCTION.match(line)
        if member:
            indent, owner, sep, name, params = member.groups()
            required = prefix is not None and owner == prefix and not indent
            definitions.append(Definition("%s.%s" % (owner, name), "%s%s%s %s" % (owner, sep, name, params), comment, required))
            continue
        field = MEMBER_ASSIGNMENT.match(line)
        if field:
            for member in re.split(r"\s*,\s*", field.group(1)):
                definitions.append(Definition(member, member, comment, member.split(".")[0] == prefix))
            continue
        if prefix is not None or not module:
            continue
        function = GLOBAL_FUNCTION.match(line)
        if function:
            definitions.append(Definition(function.group(1), "%s %s" % function.groups(), comment, True))
            continue
        assigned = GLOBAL_ASSIGNMENT.match(line)
        if assigned:
            for name in re.split(r"\s*,\s*", assigned.group(1)):
                definitions.append(Definition(name, name, comment, True))
    public = tuple(d for d in definitions if _is_public(d.name))
    return module, public


def read_module_exports(text):
    """The exports of a file declaring `module ("name")`, or None for a file that declares none."""
    module, definitions = _read_lua_definitions(text)
    if not module:
        return None
    return Exports(module, definitions)


def read_method_exports(texts, prefix):
    """The members of `prefix` (ENT, BOT, a metatable) the files define at column 0."""
    definitions = []
    for text in texts:
        definitions.extend(_read_lua_definitions(text, prefix)[1])
    return Exports(prefix, tuple(definitions))


def read_rust_exports(text, table):
    """The names of one `const TABLE: &[(&CStr, CFunction)]` of a Rust file."""
    opening = re.search(r"const\s+%s\s*:[^=]*=\s*&\[" % re.escape(table), text)
    if not opening:
        raise ReferenceFault("no table %s" % table)
    body = text[opening.end():text.index("];", opening.end())]
    return Exports(table, tuple(Definition(name, name, "", True) for name in RUST_NAME.findall(body)))


def read_console_exports(texts):
    """The console commands and convars made with a literal name."""
    names = []
    for text in texts:
        names.extend(literal or keyed for literal, keyed in CONSOLE_NAME.findall(text))
    return Exports("console", tuple(Definition(name, name, "", True) for name in dict.fromkeys(names)))


def parse_entry_name(code, prefix):
    """The name an entry's code span is about, or None when it begins with no identifier."""
    if prefix and code.startswith(prefix + "."):
        code = code[len(prefix) + 1:]
    match = ENTRY_NAME.match(code)
    if not match:
        return None
    return ".".join(part for part in match.groups() if part)


def _section_prefix(kind, args):
    if kind in ("module", "rust"):
        return args[0]
    return ""


def read_page_sections(page, text):
    """A page's sections, each with the entries between its marker and the next."""
    sections = []
    kind, args, entries = "none", (), []
    in_table, listing = False, False

    def close_section():
        if kind != "none":
            sections.append(Section(page, kind, args, tuple(entries)))

    for number, line in enumerate(text.splitlines(), 1):
        marker = MARKER.match(line)
        if marker:
            words = marker.group(1).split()
            if words and words[0] == QUOTE:
                continue
            close_section()
            if not words or words[0] not in KINDS or len(words) - 1 != KINDS[words[0]]:
                raise ReferenceFault("%s:%d: not a reference marker: %s" % (page, number, line.strip()))
            kind, args, entries = words[0], tuple(words[1:]), []
            continue
        if kind == "none":
            continue
        if line.startswith("|"):
            if not in_table:
                listing = TABLE_OF_NAMES.match(line) is not None
            in_table = True
            found = listing and ROW_ENTRY.match(line)
        else:
            in_table = False
            found = HEADING_ENTRY.match(line)
        if found:
            name = parse_entry_name(found.group(1), _section_prefix(kind, args))
            if name:
                entries.append(Entry(name, number))
    close_section()
    return sections


@dataclass(frozen=True)
class Quote:
    """A code block a page quotes from a file of the repository."""
    page: str
    line: int
    path: str
    code: str


def read_page_quotes(page, text):
    """A page's quotes: each `quote FILE` marker with the fenced code block that follows it."""
    quotes = []
    lines = text.splitlines()
    for index, line in enumerate(lines):
        marker = MARKER.match(line)
        words = marker.group(1).split() if marker else []
        if not words or words[0] != QUOTE:
            continue
        if len(words) != 2:
            raise ReferenceFault("%s:%d: a quote names one file: %s" % (page, index + 1, line.strip()))
        start = index + 1
        while start < len(lines) and not lines[start].strip():
            start += 1
        if start >= len(lines) or not FENCE.match(lines[start]):
            raise ReferenceFault("%s:%d: no code block follows the quote of %s" % (page, index + 1, words[1]))
        end = start + 1
        while end < len(lines) and not FENCE.match(lines[end]):
            end += 1
        quotes.append(Quote(page, start + 1, words[1], "\n".join(lines[start + 1:end]) + "\n"))
    return quotes


def _compare_quote(layout, quote):
    source = layout.root / quote.path
    if not source.is_file():
        return [Problem("%s:%d" % (quote.page, quote.line), "quotes %s, which is no file" % quote.path)]
    text = "\n" + source.read_text(encoding="utf-8")
    if "\n" + quote.code in text:
        return []
    return [Problem("%s:%d" % (quote.page, quote.line),
                    "the quoted code is not in %s as it is written there" % quote.path)]


def _list_lua_files(path):
    if path.is_file():
        return [path]
    return sorted(path.rglob("*.lua"))


def _read_texts(path):
    return [file.read_text(encoding="utf-8") for file in _list_lua_files(path)]


def _read_section_exports(layout, section):
    """A section's source as Exports, and the path it names."""
    path = section.args[-1]
    source = layout.root / path
    if not source.exists():
        raise ReferenceFault("%s: no such source: %s" % (section.page, path))
    if section.kind == "module":
        exports = read_module_exports(source.read_text(encoding="utf-8"))
        if exports is None:
            raise ReferenceFault("%s: %s declares no module" % (section.page, path))
        return exports
    if section.kind == "methods":
        return read_method_exports(_read_texts(source), section.args[0].split("=")[0])
    if section.kind == "rust":
        return read_rust_exports(source.read_text(encoding="utf-8"), section.args[1])
    return read_console_exports(_read_texts(source))


def _source_name(section, name):
    """An entry's name as the source has it: a methods section written `source=shown` (the
    local `path` published as the global `Path`) shows the prefix its readers call it by."""
    if section.kind == "methods" and "=" in section.args[0]:
        source, shown = section.args[0].split("=", 1)
        if name.startswith(shown + "."):
            return source + name[len(shown):]
    return name


def _compare_section(layout, section):
    exports = _read_section_exports(layout, section)
    path = section.args[-1]
    label = section.args[0] if section.kind != "console" else "console"
    where = "%s: %s" % (section.page, label)
    problems = []
    if section.kind == "module" and exports.module != section.args[0]:
        problems.append(Problem(section.page, "section says %s but %s is module %s" % (section.args[0], path, exports.module)))
    documented = {_source_name(section, entry.name) for entry in section.entries}
    for name in sorted(exports.required - documented):
        problems.append(Problem(where, "`%s` is exported by %s but has no entry" % (name, path)))
    for name in sorted(documented - exports.required - exports.allowed):
        problems.append(Problem(where, "`%s` is documented but not in %s" % (name, path)))
    return problems


def _relative(layout, path):
    return path.relative_to(layout.root).as_posix()


def _find_uncovered(layout, sections):
    """Modules, entities and bot classes of the source that no section is about."""
    covered = {(section.kind, section.args[-1]) for section in sections}
    problems = []
    for root in layout.module_roots:
        for file in _list_lua_files(layout.root / root):
            exports = read_module_exports(file.read_text(encoding="utf-8"))
            path = _relative(layout, file)
            if exports is not None and ("module", path) not in covered:
                problems.append(Problem(path, "module %s has no section in the reference" % exports.module))
    for root in layout.folder_roots:
        for child in sorted((layout.root / root).iterdir()):
            path = _relative(layout, child)
            if ("methods", path) not in covered:
                problems.append(Problem(path, "has no section in the reference"))
    return problems


def check_reference(layout):
    """Every problem between the pages and the source, none when they agree."""
    sections, quotes = [], []
    for page in sorted(layout.pages.rglob("*.md")):
        text = page.read_text(encoding="utf-8")
        sections.extend(read_page_sections(_relative(layout, page), text))
        quotes.extend(read_page_quotes(_relative(layout, page), text))
    problems = []
    for quote in quotes:
        problems.extend(_compare_quote(layout, quote))
    seen = {}
    for section in sections:
        key = (section.kind, section.args)
        if key in seen:
            problems.append(Problem(section.page, "%s is also a section of %s" % (" ".join(section.args), seen[key])))
            continue
        seen[key] = section.page
        problems.extend(_compare_section(layout, section))
    problems.extend(_find_uncovered(layout, sections))
    return problems


def _render_rows(definitions):
    rows = ["| Name | What |", "|---|---|"]
    for definition in definitions:
        if definition.required:
            rows.append("| `%s` | %s |" % (definition.signature, definition.comment.replace("|", "\\|")))
    return rows


def render_module_skeleton(text, path):
    """A module's section to start a page from: each export with the comment above it."""
    exports = read_module_exports(text)
    if exports is None:
        raise ReferenceFault("%s declares no module" % path)
    marker = "<!-- reference: module %s %s -->" % (exports.module, path)
    return "\n".join([marker, ""] + _render_rows(exports.definitions)) + "\n"


def render_method_skeleton(texts, prefix, path):
    """The same for the members of a prefix across a file or folder."""
    exports = read_method_exports(texts, prefix)
    marker = "<!-- reference: methods %s %s -->" % (prefix, path)
    return "\n".join([marker, ""] + _render_rows(exports.definitions)) + "\n"


def main(argv):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--root", type=Path, default=Path(__file__).resolve().parents[2])
    parser.add_argument("--skeleton", metavar="FILE")
    parser.add_argument("--skeleton-methods", nargs=2, metavar=("PREFIX", "PATH"))
    options = parser.parse_args(argv)
    layout = Layout.for_repository(options.root)
    try:
        if options.skeleton:
            text = (layout.root / options.skeleton).read_text(encoding="utf-8")
            sys.stdout.write(render_module_skeleton(text, options.skeleton))
            return 0
        if options.skeleton_methods:
            prefix, path = options.skeleton_methods
            sys.stdout.write(render_method_skeleton(_read_texts(layout.root / path), prefix, path))
            return 0
        problems = check_reference(layout)
    except ReferenceFault as fault:
        print("reference_check: %s" % fault, file=sys.stderr)
        return 2
    for problem in problems:
        print(problem.render())
    if problems:
        print("reference_check: %d problem(s)" % len(problems), file=sys.stderr)
        return 1
    print("reference_check: the reference and the source agree")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))

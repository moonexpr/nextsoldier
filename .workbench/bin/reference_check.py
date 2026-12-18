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
#   <!-- reference: rust-fn nextsoldier.engine native/nextsoldier/src -->
#       the names a Rust file, or the files under a folder, register one by one (set_function,
#       a row of an array that is no const table, an `impl Act` kind) and its refusal fields
#   <!-- reference: handle CLuaVision native/src/engine/actor_bind.rs -->
#       the METHODS table of the Rust handle whose NAME is CLuaVision
#   <!-- reference: port nextbot2.host.NEXTBOT lua/nextbot2/host.lua -->
#       the method names the code of a Port.New lists, the port named by its variable or class
#   <!-- reference: class nextbot2.behavior.battery.Battery lua/nextbot2/behavior/battery.lua -->
#       the methods of the table a `---@class` stands above
#   <!-- reference: console lua -->
#       the console commands and convars made under a folder: those named by a literal, and
#       the keys of a COMMANDS table a file registers in a loop
#   <!-- reference: quote examples/nextbot2_haunted_doll/lua/entities/npc_haunted_doll/init.lua -->
#       the fenced code block that follows is quoted from that file: whole lines, as they are
#       written there, in one run. It opens and closes no section
#   <!-- reference: none -->
#       ends a section: what follows is checked against nothing
#   <!-- reference: pages -->   <!-- reference: guides -->
#       the build lists the pages there, or the guides and the example folders they quote, from
#       what --report counts (measure_pages). Neither opens or closes a section
#
# An entry is the first code span of a heading, or of a row's first cell in a table whose first
# column is headed Name (a table of parameters or of a port's methods is headed otherwise, and
# lists no entries), and its name is the identifier it begins with (`nextbot2.host.Install (host)` is Install; `ENT:Hop (p)` is
# ENT.Hop). A name the source exports with no entry is missing; an entry whose name the source
# has neither as an export nor as a method of anything in that file is stale. Either fails.
#
# A section holding a fill marker is contracted (docs/api-authoring-plan.md, sections 2.3 and 2.4):
#
#   <!-- reference: entry nextbot2.world.doors.BlockedTeam -->
#   <!-- reference: rest nextbot2.world.doors -->
#
# Its exports are reached by an entry marker each or by the section's rest, each export reached
# carries its contract in the source (a description, a @param for each parameter in the code's
# order, a @return; a value's description and type; types from the closed vocabulary), a module
# section owes an example (a `lua` block or a quote), and a hand-written table of entries is
# refused: the build fills the contract in. A section without a fill marker is a fault. Markers
# inside a fenced block are text. Everything the check reads is the source and the raw pages.
#
#   <!-- reference: lacks ENT lua/entities/base_nextbot2 -->
#       in a methods section: the build lists the public members of ENT under that path that the
#       section's own source does not define for its class (B1's NPC-only list, on the bot
#       player's page), less GMod's registration fields and what only clients define; the check
#       holds its source to exist and to define members of ENT
#
# D3, the examples (plan section 2.4, point 3), is held only under --examples until D-14 turns it on:
# every fenced `lua` block of every page compiles under `luajit -b`, and every nextbot2.* and
# nextsoldier.* name it uses (directly, or through a local bound to one) is an export some section
# reads, called with as many arguments as its parameters admit (an optional one is `name?`, a
# trailing call or `...` is not counted against the least). `ENT:Name` and `BOT:Name` calls and
# definitions, and `BaseClass.Name (self, ...)` calls, are resolved on the methods sections of
# ENT and BOT the same way; a definition naming no export is the class's own method, counted. A
# method call on any other receiver is untyped: counted, not failed. A `text` block is skipped.
#
#   reference_check.py                         check, list every problem, exit 1 on any
#   reference_check.py --examples              the same, and D3 over every `lua` block, with its counts
#   reference_check.py --report                each page and section, and the counts of plan section 2.4
#   reference_check.py --skeleton FILE         print a module section to start a page from
#   reference_check.py --skeleton-methods PREFIX PATH   the same for an entity or class
# The source is read by reference_source.py alone: its readers and the names they give are handed on
# here, so what stood on this module's own readers still finds them.
import argparse
import os
import re
import shutil
import subprocess
import sys
from dataclasses import dataclass, replace
from pathlib import Path
from typing import Dict, FrozenSet, Optional, Tuple

from reference_source import (
    Contract, Definition, Exports, Kind, ReferenceFault, Visibility, read_console_contracts, read_console_exports,
    read_lua_source, read_method_exports, read_module_exports, read_rust_exports, read_rust_handle,
    read_rust_registered, read_rust_table,
)

__all__ = [
    "Block", "Definition", "Entry", "ExampleIndex", "ExampleVerdict", "Exports", "Fill", "Layout", "Measures", "PageMeasure", "Problem",
    "Quote", "ReferenceFault", "Section", "SectionSource", "check_examples", "check_reference", "judge_contract",
    "measure_pages", "measure_reference", "parse_entry_name", "read_console_exports", "read_example_index", "read_method_exports",
    "read_module_exports", "read_page_blocks", "read_page_quotes", "read_page_sections", "read_rust_exports",
    "read_vocabulary", "render_examples", "render_method_skeleton", "render_module_skeleton", "render_report",
]

KINDS = {"module": 2, "methods": 2, "rust": 3, "rust-fn": 2, "handle": 2, "port": 2, "class": 2, "console": 1, "none": 0}
FILLS = ("entry", "rest")
LACKS = "lacks"
QUOTE = "quote"
LISTS = ("pages", "guides")
STANDALONE = (QUOTE,) + LISTS  # markers that open and close no section
FENCE = re.compile(r"^(\s*)```")
LUA_FENCE = re.compile(r"^\s*```\s*lua(\s|$)", re.IGNORECASE)  # its first word is lua; attributes may follow

COMMENT_LINE = re.compile(r"^\s*--\s?(.*)$")
MARKER = re.compile(r"^<!--\s*reference:\s*(.*?)\s*-->\s*$")
HEADING_ENTRY = re.compile(r"^#{1,6}\s+`([^`]+)`")
ROW_ENTRY = re.compile(r"^\|\s*`([^`]+)`")
TABLE_OF_NAMES = re.compile(r"^\|\s*Name\s*\|")
TABLE_RULE = re.compile(r"^\|[\s:|-]+\|\s*$")
ENTRY_NAME = re.compile(r"^([A-Za-z_]\w*)(?:[.:]([A-Za-z_]\w*))?")
RECEIVER = re.compile(r"^([\w.]+):")
METHOD_CALL = re.compile(r"([A-Za-z_][\w.]*)\s*:\s*[A-Za-z_]\w*\s*\(")
TYPE_STRING = re.compile(r'"[^"]*"|\'[^\']*\'')
TYPE_LABEL = re.compile(r"((?:[(,{]|\):)\s*)(?:\.\.\.|[A-Za-z_]\w*)\??\s*:(?!:)")  # a parameter's, a field's, a return's
TYPE_NAME = re.compile(r"[A-Za-z_][\w.]*")

PRIMITIVES = frozenset({
    "nil", "any", "boolean", "number", "integer", "string", "table", "function", "userdata", "thread", "self", "fun",
})
GMOD_CLASSES = frozenset({
    "Entity", "Player", "NextBot", "NPC", "Weapon", "Vector", "Angle", "Color", "CNavArea", "CNavLadder", "PathFollower",
    "CUserCmd", "CMoveData", "CTakeDamageInfo", "CLuaLocomotion", "ConVar", "PhysObj", "VMatrix", "CEffectData",
    "CRecipientFilter", "CSoundPatch", "IMaterial", "Panel",
})
STUB = "reference_tool.py --stub %s prints its block"
RESOLVED_RECEIVERS = frozenset({"ENT", "BOT"})


@dataclass(frozen=True)
class Entry:
    name: str
    line: int


@dataclass(frozen=True)
class Fill:
    """A fill marker as written: `entry` or `rest`, the name it gives, its line."""
    kind: str
    name: str
    line: int


@dataclass(frozen=True)
class Lack:
    """A `lacks` marker as written: the class whose members it lists (`ENT`), the source they are
    read from, its line. It stands in a methods section, and lists what that section's source does
    not define (plan section 1, B1: what a bot player does not answer of base_nextbot2)."""
    prefix: str
    path: str
    line: int


@dataclass(frozen=True)
class Section:
    """A section of a page: its marker's kind, arguments and line, the entries written in it,
    and what makes it contracted or holds it to that: its fill markers, the first line of each
    table of entries written by hand, the examples it gives (`lua` blocks and quotes) and the
    method calls written in them, by receiver."""
    page: str
    kind: str
    args: Tuple[str, ...]
    entries: Tuple[Entry, ...]
    line: int = 0
    fills: Tuple[Fill, ...] = ()
    tables: Tuple[int, ...] = ()
    examples: int = 0
    receivers: Tuple[str, ...] = ()
    lacks: Tuple[Lack, ...] = ()

    @property
    def contracted(self):
        return bool(self.fills)

    @property
    def label(self):
        """The name a rest marker gives the section and its exports are qualified by."""
        if self.kind == "methods":
            return self.args[0].partition("=")[2] or self.args[0]
        return "console" if self.kind == "console" else self.args[0]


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


def _name_member_entry(code, kind, args):
    """An entry's name in a section of members (rust-fn, handle, port, class): the member alone,
    its owner written in full, by its last part, or with `:` before a method taking its receiver."""
    receiver = RECEIVER.match(code)
    if receiver:
        code = receiver.group(1) + "." + code[receiver.end():]
    for prefix in (args[0], args[0].rpartition(".")[2]):
        if code.startswith(prefix + "."):
            return parse_entry_name(code[len(prefix) + 1:], "")
    return parse_entry_name(code, "")


def _name_entry(code, kind, args):
    if kind in ("rust-fn", "handle", "port", "class"):
        return _name_member_entry(code, kind, args)
    shown = args[0].partition("=")[2] if kind == "methods" else ""
    if "." in shown and code.startswith(shown + "."):
        # a prefix shown as a dotted collection (`Player=nextbot2.player`): the name after it, as shown
        rest = parse_entry_name(code[len(shown) + 1:], "")
        return rest and "%s.%s" % (shown, rest)
    return parse_entry_name(code, _section_prefix(kind, args))


class _SectionReader:
    """What read_page_sections gathers for the section it is in."""

    def __init__(self, page, kind, args, line):
        self.page, self.kind, self.args, self.line = page, kind, args, line
        self.entries, self.fills, self.tables, self.receivers, self.lacks = [], [], [], [], []
        self.examples = 0

    def close(self):
        return Section(self.page, self.kind, self.args, tuple(self.entries), self.line, tuple(self.fills),
                       tuple(self.tables), self.examples, tuple(self.receivers), tuple(self.lacks))


def read_page_sections(page, text):
    """A page's sections, each with the entries between its marker and the next."""
    sections = []
    current = _SectionReader(page, "none", (), 0)
    in_table, listing, fenced, example = False, False, False, False

    def close_section():
        if current.kind != "none":
            sections.append(current.close())

    for number, line in enumerate(text.splitlines(), 1):
        if FENCE.match(line):
            if not fenced:
                example = LUA_FENCE.match(line) is not None
                current.examples += example
            fenced, in_table = not fenced, False
            continue
        if fenced:
            if example:
                current.receivers.extend(METHOD_CALL.findall(line))
            continue
        marker = MARKER.match(line)
        if marker:
            words = marker.group(1).split()
            if words and words[0] == QUOTE:
                current.examples += 1
                continue
            if words and words[0] in LISTS:
                if len(words) != 1:
                    raise ReferenceFault("%s:%d: a %s marker names nothing: %s" % (page, number, words[0], line.strip()))
                continue
            if words and words[0] in FILLS:
                if len(words) != 2:
                    raise ReferenceFault("%s:%d: a fill marker names one export or section: %s" % (page, number, line.strip()))
                if current.kind == "none":
                    raise ReferenceFault("%s:%d: %s stands in no section" % (page, number, line.strip()))
                current.fills.append(Fill(words[0], words[1].replace(":", "."), number))
                continue
            if words and words[0] == LACKS:
                if len(words) != 3 or current.kind != "methods":
                    raise ReferenceFault("%s:%d: a lacks marker names a class and its source, in a methods section: %s"
                                         % (page, number, line.strip()))
                current.lacks.append(Lack(words[1], words[2], number))
                continue
            close_section()
            if not words or words[0] not in KINDS or len(words) - 1 != KINDS[words[0]]:
                raise ReferenceFault("%s:%d: not a reference marker: %s" % (page, number, line.strip()))
            current = _SectionReader(page, words[0], tuple(words[1:]), number)
            continue
        if current.kind == "none":
            continue
        found = None
        if line.startswith("|"):
            if not in_table:
                listing = TABLE_OF_NAMES.match(line) is not None
                current.tables.append((number, False))
            in_table = True
            row = ROW_ENTRY.match(line)
            if row and not TABLE_RULE.match(line) and not current.tables[-1][1]:
                current.tables[-1] = (current.tables[-1][0], True)
            found = listing and row
        else:
            in_table = False
            found = HEADING_ENTRY.match(line)
        if found:
            name = _name_entry(found.group(1), current.kind, current.args)
            if name:
                current.entries.append(Entry(name, number))
    close_section()
    return [_keep_entry_tables(section) for section in sections]


def _keep_entry_tables(section):
    """A section with only the first lines of its tables that list entries."""
    return replace(section, tables=tuple(line for line, entries in section.tables if entries))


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


def _read_sources(layout, path):
    """Each Lua file of a path as the reader takes it: its name from the repository's root, and its text."""
    return [(_relative(layout, file), file.read_text(encoding="utf-8")) for file in _list_lua_files(layout.root / path)]


# A section's source, as contracts.

@dataclass(frozen=True)
class SectionSource:
    """What a section's source exports: the contracts a page owes an entry, by the name an entry
    gives them (`Install`, `ENT.Hop`, `GetKnown`), those it may give an entry besides, and the
    port's fields that name no method it lists."""
    module: str
    required: Dict[str, Contract]
    allowed: Dict[str, Contract]
    strays: Tuple[Contract, ...] = ()


def _keep_first_described(contracts):
    """Each name once: the first definition with a description, else the first."""
    found: Dict[str, Contract] = {}
    for name, contract in contracts:
        if name not in found or (contract.description and not found[name].description):
            found[name] = contract
    return found


def _split_visible(pairs):
    """(name, contract) pairs as the public ones by name and the others by name."""
    pairs = list(pairs)
    required = _keep_first_described((name, c) for name, c in pairs if c.visibility is Visibility.PUBLIC)
    return required, _keep_first_described((name, c) for name, c in pairs if c.visibility is not Visibility.PUBLIC)


def _find_lua_class(source, section, kind):
    short = section.args[0].rpartition(".")[2]
    for declared in source.classes:
        if declared.kind is kind and (declared.name == section.args[0] or (kind is Kind.PORT and declared.table == short)):
            return declared
    raise ReferenceFault("%s: %s declares no %s %s" % (section.page, section.args[-1], section.kind, section.args[0]))


def _read_port(section, source):
    port = _find_lua_class(source, section, Kind.PORT)
    if port.listed is None:
        raise ReferenceFault("%s: the methods %s lists cannot be read" % (section.page, section.args[0]))
    fields = {field.name: field for field in port.fields}
    required = {name: fields.get(name) or Contract(name, Kind.METHOD, port.file, port.line, owner=port.name)
                for name in port.listed}
    return SectionSource(section.args[0], required, {},
                         tuple(field for field in port.fields if field.name not in port.listed))


def _read_class(section, source):
    declared = _find_lua_class(source, section, Kind.CLASS)
    if not declared.table:
        raise ReferenceFault("%s: class %s is bound to no table" % (section.page, section.args[0]))
    members = [(c.name.rpartition(".")[2], c) for c in source.list_members(declared.table)]
    required, allowed = _split_visible(members)
    return SectionSource(section.args[0], required, allowed)


def _read_section_source(layout, section):
    """A section's exports as contracts, read from the source it names."""
    path = section.args[-1]
    if not (layout.root / path).exists():
        raise ReferenceFault("%s: no such source: %s" % (section.page, path))
    if section.kind in ("module", "port", "class"):
        source = read_lua_source(path, (layout.root / path).read_text(encoding="utf-8"))
        if section.kind == "port":
            return _read_port(section, source)
        if section.kind == "class":
            return _read_class(section, source)
        globals_ = [(c.name, c) for c in source.contracts if not c.owner]
        members = [(c.name, c) for c in source.contracts if c.owner and c.visibility is not Visibility.PRIVATE]
        required, _ = _split_visible(globals_)
        return SectionSource(source.module, required, _keep_first_described(members))
    if section.kind == "methods":
        prefix = section.args[0].split("=")[0]
        members = [(c.name, c) for file, text in _read_sources(layout, path)
                   for c in read_lua_source(file, text).contracts if c.owner]
        required, _ = _split_visible((name, c) for name, c in members if c.owner == prefix)
        return SectionSource(prefix, required, _keep_first_described(
            (name, c) for name, c in members if c.visibility is not Visibility.PRIVATE))
    if section.kind == "rust":
        return SectionSource(section.args[1], _keep_first_described(
            (c.name, c) for c in read_rust_table(layout.root, path, section.args[1])), {})
    if section.kind == "rust-fn":
        required, allowed = _split_visible([(c.name, c) for c in read_rust_registered(layout.root, path)])
        return SectionSource(section.args[0], required, allowed)
    if section.kind == "handle":
        required, allowed = _split_visible([(c.name, c) for c in read_rust_handle(layout.root, path, section.args[0])])
        return SectionSource(section.args[0], required, allowed)
    contracts = [(c.name, c) for file, text in _read_sources(layout, path) for c in read_console_contracts(file, text)]
    return SectionSource("console", _keep_first_described(contracts), {})


def _read_section_exports(layout, section):
    """A section's source as Exports, and the path it names."""
    path = section.args[-1]
    source = layout.root / path
    if not source.exists():
        raise ReferenceFault("%s: no such source: %s" % (section.page, path))
    if section.kind == "module":
        exports = read_module_exports(path, source.read_text(encoding="utf-8"))
        if exports is None:
            raise ReferenceFault("%s: %s declares no module" % (section.page, path))
        return exports
    if section.kind == "methods":
        return read_method_exports(_read_sources(layout, path), section.args[0].split("=")[0])
    if section.kind == "rust":
        return read_rust_exports(path, source.read_text(encoding="utf-8"), section.args[1])
    if section.kind == "console":
        return read_console_exports(_read_sources(layout, path))
    read = _read_section_source(layout, section)
    return Exports(read.module, tuple(Definition(name, name, "", True) for name in read.required)
                   + tuple(Definition(name, name, "", False) for name in read.allowed))


def _source_name(section, name):
    """An entry's name as the source has it: a methods section written `source=shown` (the
    local `path` published as the global `Path`) shows the prefix its readers call it by."""
    if section.kind == "methods" and "=" in section.args[0]:
        source, shown = section.args[0].split("=", 1)
        if name.startswith(shown + "."):
            return source + name[len(shown):]
    return name


def _qualify(section, name):
    """An export's name as a fill marker and the build give it (`nextbot2.host.Install`, `ENT.Hop`)."""
    if section.kind == "methods":
        source, _, shown = section.args[0].partition("=")
        return (shown or source) + name[len(source):] if shown else name
    if section.kind == "console":
        return name
    return "%s.%s" % (section.args[0], name)


def _unqualify(section, name):
    """A fill marker's name as the export it names, or None where it names none of the section."""
    if section.kind == "methods":
        return _source_name(section, name)
    if section.kind == "console":
        return name
    prefix = section.args[0] + "."
    return name[len(prefix):] if name.startswith(prefix) else None


def _find_stale_entries(section, exports, path):
    """The entries written on the page (a heading's code span) that name nothing the source has."""
    label = section.args[0] if section.kind != "console" else "console"
    where = "%s: %s" % (section.page, label)
    documented = {_source_name(section, entry.name) for entry in section.entries}
    return [Problem(where, "`%s` is documented but not in %s" % (name, path))
            for name in sorted(documented - exports.required - exports.allowed)]


# The fields of GMod's scripted entity structure (the wiki's Structures/ENT): what registers an
# entity class with the game, not what a behaviour asks of a body. A bot class has its own (its Base).
ENTITY_STRUCTURE = frozenset({
    "AdminOnly", "Author", "AutomaticFrameAdvance", "Base", "Category", "ClassName", "ClassNameOverride",
    "Contact", "DisableDuplicator", "DoNotDuplicate", "Editable", "Folder", "IconOverride", "Instructions",
    "PhysicsSolidMask", "PhysicsSounds", "PrintName", "Purpose", "RenderGroup", "ScriptedEntityType",
    "Spawnable", "Type", "WantsTranslucency"})


def _client_only(file):
    """Whether a source file runs on clients alone, by GMod's naming (`cl_init.lua`, `cl_*.lua`)."""
    return Path(file).name.startswith("cl_")


def list_lacking(layout, section, lack):
    """The public members of `lack.prefix` in its source that the methods section's own source does
    not define for its prefix, each once, by name: what one body answers and the other does not.
    GMod's registration fields (ENTITY_STRUCTURE) are left out, and so is a member only clients
    define, since a behaviour runs on the server."""
    prefix = section.args[0].split("=")[0]
    own = {c.name.rpartition(".")[2] for file, text in _read_sources(layout, section.args[-1])
           for c in read_lua_source(file, text).contracts if c.owner == prefix}
    found = _keep_first_described(
        (c.name, c) for file, text in _read_sources(layout, lack.path) if not _client_only(file)
        for c in read_lua_source(file, text).contracts if c.owner == lack.prefix and c.visibility is Visibility.PUBLIC)
    return tuple(found[name] for name in sorted(found)
                 if name.rpartition(".")[2] not in own | ENTITY_STRUCTURE)


def _check_lacks(layout, section):
    """Each lacks marker names a source that defines members of its class."""
    problems = []
    for lack in section.lacks:
        at = "%s:%d" % (section.page, lack.line)
        if not (layout.root / lack.path).exists():
            problems.append(Problem(at, "no such source: %s" % lack.path))
        elif not any(c.owner == lack.prefix for file, text in _read_sources(layout, lack.path)
                     for c in read_lua_source(file, text).contracts):
            problems.append(Problem(at, "%s defines no member of %s" % (lack.path, lack.prefix)))
    return problems


def _compare_section(layout, section, vocabulary):
    if not section.contracted:
        return [Problem("%s:%d" % (section.page, section.line),
                        "%s: a section without an entry or rest marker; the build fills a section from its markers"
                        % section.label)]
    exports = _read_section_exports(layout, section)
    path = section.args[-1]
    problems = _check_lacks(layout, section)
    if section.kind == "module" and exports.module != section.args[0]:
        problems.append(Problem(section.page, "section says %s but %s is module %s" % (section.args[0], path, exports.module)))
    read = _read_section_source(layout, section)
    return problems + _find_stale_entries(section, exports, path) + _check_fills(section, read) + \
        _check_contracts(section, read, vocabulary)


# A contracted section.

def _check_fills(section, read):
    """Plan section 2.4, point 2, and what section 2.3 refuses: every entry marker names an export
    of the section, once; every export is reached by one or by the section's rest; no table of
    entries is written by hand; and a module section gives an example."""
    problems, placed = [], {}
    for fill in section.fills:
        at = "%s:%d" % (section.page, fill.line)
        if fill.kind == "rest":
            if fill.name != section.label:
                problems.append(Problem(at, "the rest of %s stands in the section of %s" % (fill.name, section.label)))
            continue
        name = _unqualify(section, fill.name)
        if name not in read.required and name not in read.allowed:
            problems.append(Problem(at, "the entry marker names `%s`, no export of %s" % (fill.name, section.args[-1])))
        elif name in placed:
            problems.append(Problem(at, "`%s` has an entry marker already, at line %d" % (fill.name, placed[name])))
        else:
            placed[name] = fill.line
    if not any(fill.kind == "rest" for fill in section.fills):
        for name in sorted(set(read.required) - set(placed)):
            problems.append(Problem("%s: %s" % (section.page, section.label),
                                    "`%s` is reached by no entry marker, and the section has no rest marker"
                                    % _qualify(section, name)))
    for line in section.tables:
        problems.append(Problem("%s:%d" % (section.page, line), "a hand-written table of entries in a contracted "
                                                                "section: the contract is filled from the source"))
    if section.kind == "module" and not section.examples:
        problems.append(Problem("%s:%d" % (section.page, section.line),
                                "%s: a contracted module section owes an example, a `lua` block or a quote" % section.label))
    return problems


def _list_type_names(type_):
    """The names a type is made of: what a function type's labels (its parameters' and its returns') or a
    table's name left out."""
    text = TYPE_LABEL.sub(r"\1", TYPE_STRING.sub(" ", type_))
    return [name for name in TYPE_NAME.findall(text) if name != "fun"]


def _find_unknown_type(type_, vocabulary):
    return next((name for name in _list_type_names(type_) if name not in vocabulary), None)


def _judge_types(contract, vocabulary):
    lacking = []
    typed = [(p.name, p.type) for p in contract.parameters] + [("its return", r.type) for r in contract.returns]
    if contract.kind in (Kind.FIELD, Kind.CONSTANT) and contract.type:
        typed.append(("its type", contract.type))
    if contract.kind is Kind.METHOD and contract.type.startswith("fun("):
        typed = [("its type", contract.type)]
    for name, type_ in typed:
        unknown = _find_unknown_type(type_, vocabulary)
        if unknown is not None:
            lacking.append("a known type for %s (`%s`)" % (name, unknown))
    return lacking


def _judge_parameters(contract):
    """What a function's @param tags lack against the code's parameters, and what they say wrongly."""
    if contract.arguments is None:
        return ["a first line that is the Lua call"], []
    arguments = [argument.rstrip("?") for argument in contract.arguments]
    tagged = [parameter.name for parameter in contract.parameters]
    lacking = ["@param %s" % name for name in arguments if name not in tagged]
    wrong = ["@param %s names no parameter of the code" % name for name in tagged if name not in arguments]
    kept = [name for name in tagged if name in arguments]
    if not lacking and kept != arguments:
        lacking.append("its @params in the code's order (%s)" % ", ".join(arguments))
    return lacking, wrong


def judge_contract(contract, vocabulary):
    """What a contract lacks of plan section 2.2's grammar (D4), and what it says wrongly."""
    lacking, wrong = [], []
    if contract.kind in (Kind.COMMAND, Kind.CONVAR):
        return (["a help string"] if not contract.description else []), []
    if not contract.description:
        lacking.append("a description")
    if contract.kind in (Kind.FUNCTION, Kind.METHOD):
        missing, wrong = _judge_parameters(contract)
        lacking.extend(missing)
        if not contract.returns:
            lacking.append("@return")
    elif contract.value is None and not contract.type and not contract.file.endswith(".rs"):
        lacking.append("a ---@type")
    return lacking + _judge_types(contract, vocabulary), wrong


def _judge_port_field(contract, vocabulary):
    """What a port's method lacks: its `---@field`, with a description and known types."""
    if not contract.type:
        return ["a ---@field"], []
    return (["a description"] if not contract.description else []) + _judge_types(contract, vocabulary), []


def _check_contracts(section, read, vocabulary):
    """Plan section 2.4, point 1: every export of a contracted section carries its contract; a
    port's, a field for each method its code lists and none besides."""
    judge = _judge_port_field if section.kind == "port" else judge_contract
    found = []
    for name, contract in read.required.items():
        lacking, wrong = judge(contract, vocabulary)
        if lacking or wrong:
            qualified = _qualify(section, name)
            said = (["lacks " + ", ".join(lacking)] if lacking else []) + wrong
            found.append((contract, "`%s` %s; %s" % (qualified, "; ".join(said), STUB % qualified)))
    for stray in read.strays:
        found.append((stray, "`%s.%s` is a ---@field of a method the port does not list" % (section.args[0], stray.name)))
    found.sort(key=lambda pair: (pair[0].file, pair[0].line))
    return [Problem("%s:%d" % (contract.file, contract.line), what) for contract, what in found]


def read_vocabulary(layout):
    """The closed vocabulary of types: Lua's, the GMod classes the code uses, and every class,
    port and action the source declares."""
    names = set(PRIMITIVES | GMOD_CLASSES)
    for root in layout.module_roots + layout.folder_roots:
        for file in _list_lua_files(layout.root / root):
            path = _relative(layout, file)
            names.update(declared.name for declared in read_lua_source(path, file.read_text(encoding="utf-8")).classes)
    return frozenset(names)


def _relative(layout, path):
    return path.relative_to(layout.root).as_posix()


def _find_uncovered(layout, sections):
    """Modules, entities and bot classes of the source that no section is about."""
    covered = {(section.kind, section.args[-1]) for section in sections}
    problems = []
    for root in layout.module_roots:
        for file in _list_lua_files(layout.root / root):
            path = _relative(layout, file)
            exports = read_module_exports(path, file.read_text(encoding="utf-8"))
            if exports is not None and ("module", path) not in covered:
                problems.append(Problem(path, "module %s has no section in the reference" % exports.module))
    for root in layout.folder_roots:
        for child in sorted((layout.root / root).iterdir()):
            path = _relative(layout, child)
            if ("methods", path) not in covered:
                problems.append(Problem(path, "has no section in the reference"))
    return problems


def _read_pages(layout):
    sections, quotes = [], []
    for page in sorted(layout.pages.rglob("*.md")):
        text = page.read_text(encoding="utf-8")
        sections.extend(read_page_sections(_relative(layout, page), text))
        quotes.extend(read_page_quotes(_relative(layout, page), text))
    return sections, quotes


def check_reference(layout):
    """Every problem between the pages and the source, none when they agree."""
    sections, quotes = _read_pages(layout)
    vocabulary = read_vocabulary(layout)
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
        problems.extend(_compare_section(layout, section, vocabulary))
    problems.extend(_find_uncovered(layout, sections))
    return problems


# D3: the examples.

NAMESPACES = ("nextbot2", "nextsoldier")
CLASSES = ("ENT", "BOT")
QUALIFIED_NAME = re.compile(r"(?<![\w.:])((?:nextbot2|nextsoldier)(?:\.[A-Za-z_]\w*)+)")
LOCAL_BINDING = re.compile(r"\blocal\s+([A-Za-z_]\w*)\s*=\s*((?:nextbot2|nextsoldier)(?:\.[A-Za-z_]\w*)*)[ \t]*$", re.M)
CLASS_DEFINITION = re.compile(r"\bfunction\s+(ENT|BOT):([A-Za-z_]\w*)\s*(?=\()")
CLASS_CALL = re.compile(r"(?<![\w.:])(ENT|BOT):([A-Za-z_]\w*)")
BASECLASS_CALL = re.compile(r"(?<![\w:])(?:self\.)?BaseClass\.([A-Za-z_]\w*)")
BLOCK_NAMES_BOT = re.compile(r"\bBOT\b")
METHOD_USE = re.compile(r"(\bfunction\s+)?([A-Za-z_][\w.]*)\s*:\s*[A-Za-z_]\w*\s*\(")
LONG_BRACKET = re.compile(r"\[(=*)\[")
LUAJIT_ERROR = re.compile(r"^[^:\n]*:\s*stdin:(\d+):\s*(.*?)\s*$")
OPEN_ENDED = re.compile(r"^(?:\.\.\.|.*[\w\])]\s*\(.*\))$", re.S)


@dataclass(frozen=True)
class Block:
    """A fenced `lua` block of a page: the page's line of its first line of code, and the code."""
    page: str
    line: int
    code: str


@dataclass(frozen=True)
class ExampleIndex:
    """What an example may name: each qualified export (`nextbot2.doors.Open`) with its contract
    (None where a section gives the name alone), the modules and namespaces a name may stop at,
    and the methods of ENT and BOT by name."""
    names: Dict[str, Optional[Contract]]
    modules: FrozenSet[str]
    classes: Dict[str, Dict[str, Optional[Contract]]]


@dataclass(frozen=True)
class ExampleVerdict:
    """D3 over every page: its problems, the `lua` blocks checked, the method calls whose receiver
    is untyped, and the ENT and BOT methods the examples define that no section exports."""
    problems: Tuple[Problem, ...]
    blocks: int
    untyped: int
    own: Tuple[str, ...]


def read_page_blocks(page, text):
    """A page's fenced `lua` blocks; a block tagged otherwise is skipped."""
    blocks, lines, start = [], text.splitlines(), None
    for number, line in enumerate(lines, 1):
        if not FENCE.match(line):
            continue
        if start is None:
            start = number if LUA_FENCE.match(line) else -number
            continue
        if start > 0:
            blocks.append(Block(page, start + 1, "\n".join(lines[start:number - 1]) + "\n"))
        start = None
    return blocks


def _blank(text):
    return re.sub(r"[^\n]", " ", text)


def _end_of_short_string(code, index):
    at = index + 1
    while at < len(code) and code[at] != "\n":
        if code[at] == "\\":
            at += 2
            continue
        if code[at] == code[index]:
            return at + 1
        at += 1
    return at


def _scrub_lua(code):
    """The code with every comment blanked and every string's inside blanked, its quotes kept, so
    names and commas are read from code alone and every index keeps its line."""
    out, index = [], 0
    while index < len(code):
        long = LONG_BRACKET.match(code, index + 2 if code.startswith("--", index) else index)
        if code.startswith("--", index):
            if long:
                close = code.find("]%s]" % long.group(1), long.end())
                end = len(code) if close < 0 else close + len(long.group(1)) + 2
            else:
                end = code.find("\n", index)
                end = len(code) if end < 0 else end
            out.append(_blank(code[index:end]))
        elif long and long.start() == index:
            close = code.find("]%s]" % long.group(1), long.end())
            end = len(code) if close < 0 else close + len(long.group(1)) + 2
            out.append('"' + _blank(code[index + 1:end - 1]) + '"')
        elif code[index] in "\"'":
            end = _end_of_short_string(code, index)
            out.append(code[index] + _blank(code[index + 1:end - 1]) + code[index])
        else:
            end = index + 1
            out.append(code[index])
        index = end
    return "".join(out)


def _read_call(code, index):
    """The arguments of a call whose callee ends at `index` in scrubbed code, as their texts; None
    where no call follows. A string or a table called with is one argument."""
    while index < len(code) and code[index] in " \t":
        index += 1
    if index >= len(code) or code[index] not in "(\"'{":
        return None
    if code[index] != "(":
        return ["_"]
    arguments, part, depth = [], [], 0
    for char in code[index + 1:]:
        if char in ")]}" and depth == 0:
            arguments.append("".join(part).strip())
            return [] if arguments == [""] else arguments
        if char == "," and depth == 0:
            arguments.append("".join(part).strip())
            part = []
            continue
        depth += (char in "([{") - (char in ")]}")
        part.append(char)
    return None


def _arity(contract):
    """The least and the most arguments a function or method takes (most None: any), or None
    where its contract says nothing of them."""
    if contract is None or contract.arguments is None or contract.kind not in (Kind.FUNCTION, Kind.METHOD):
        return None
    optional = {parameter.name for parameter in contract.parameters if parameter.optional}
    names = [name for name in contract.arguments if name != "..."]
    required = max((place + 1 for place, name in enumerate(names)
                    if not name.endswith("?") and name not in optional), default=0)
    return required, None if "..." in contract.arguments else len(names)


def _judge_count(arguments, arity, shown, verb):
    """What is wrong with a call's (or a definition's) count against an arity; None for nothing."""
    least, most = arity
    count = len(arguments)
    if arguments and OPEN_ENDED.match(arguments[-1]):
        if most is None or count - 1 <= most:
            return None
    elif least <= count and (most is None or count <= most):
        return None
    takes = ("at least %d" % least if most is None else "%d" % least if least == most else "%d to %d" % (least, most))
    return "`%s` is %s with %d %s; it takes %s" % (
        shown, verb, count, "parameters" if verb == "defined" else "arguments", takes)


def read_example_index(layout):
    """Every name the pages' sections export, read from the source as the check reads it."""
    sections, _ = _read_pages(layout)
    names: Dict[str, Optional[Contract]] = {}
    modules = set(NAMESPACES)
    classes: Dict[str, Dict[str, Optional[Contract]]] = {owner: {} for owner in CLASSES}
    for section in sections:
        if section.kind in ("console", "none"):
            continue
        read = _read_section_source(layout, section)
        if section.kind == "methods":
            owner = section.args[0].split("=")[0]
            if owner in classes:
                for name, contract in read.required.items():
                    classes[owner].setdefault(name[len(owner) + 1:], contract)
                for name in sorted(read.allowed):
                    if name.startswith(owner + "."):
                        classes[owner].setdefault(name[len(owner) + 1:], None)
            continue
        module = section.args[0]
        if module.startswith(NAMESPACES):
            parts = module.split(".")
            modules.update(".".join(parts[:end]) for end in range(1, len(parts) + 1))
        for name, contract in list(read.required.items()) + [(name, None) for name in sorted(read.allowed)]:
            names.setdefault(name if name.startswith(tuple(n + "." for n in NAMESPACES)) else module + "." + name,
                             contract)
    return ExampleIndex(names, frozenset(modules), classes)


def _resolve(index, name):
    """A qualified name's contract (None for a module, a namespace or a value reached through an
    export), or the problem with it."""
    if name in index.names:
        return index.names[name], None
    if name in index.modules:
        return None, None
    parts = name.split(".")
    for end in range(len(parts) - 1, 0, -1):
        prefix = ".".join(parts[:end])
        if prefix in index.names:
            return None, None
        if prefix in index.modules:
            owner = "any module" if prefix in NAMESPACES else prefix
            return None, "`%s` is no export of %s" % (name, owner)
    return None, "`%s` is no export of any module" % name


def _compile(block, luajit):
    """LuaJIT's complaint at the block, as (its line on the page, what it says), or None."""
    done = subprocess.run([luajit, "-b", "-", os.devnull], input=block.code, capture_output=True, text=True)
    if done.returncode == 0:
        return None
    said = done.stderr.strip().splitlines()[0] if done.stderr.strip() else "luajit exited %d" % done.returncode
    found = LUAJIT_ERROR.match(said)
    if not found:
        return block.line, "the `lua` block does not compile: " + said
    return block.line + int(found.group(1)) - 1, "the `lua` block does not compile: " + found.group(2)


def _check_class_member(index, owner, method, arguments, verb):
    methods = index.classes[owner]
    shown = "%s:%s" % (owner, method)
    if method not in methods:
        return "`%s` is no export of %s" % (shown, owner)
    arity = _arity(methods[method])
    if arguments is None or arity is None:
        return None
    return _judge_count(arguments, arity, shown, verb)


def _check_block_names(block, index):
    """D3's names over one block: (its problems as (line, what), the untyped method calls it makes,
    the ENT and BOT methods it defines that are no export)."""
    code = _scrub_lua(block.code)
    found, own = [], []

    def at(position):
        return block.line + code.count("\n", 0, position)

    def judge_name(name, end, position):
        contract, problem = _resolve(index, name)
        if problem is None:
            arguments, arity = _read_call(code, end), _arity(contract)
            problem = arguments is not None and arity is not None and _judge_count(arguments, arity, name, "called")
        if problem:
            found.append((at(position), problem))

    for used in QUALIFIED_NAME.finditer(code):
        judge_name(used.group(1), used.end(), used.start())
    for alias, target in LOCAL_BINDING.findall(code):
        if alias in NAMESPACES:
            continue
        for used in re.finditer(r"(?<![\w.:])%s((?:\.[A-Za-z_]\w*)+)" % re.escape(alias), code):
            judge_name(target + used.group(1), used.end(), used.start())
    definitions = set()
    for defined in CLASS_DEFINITION.finditer(code):
        owner, method = defined.groups()
        definitions.add(defined.start(1))
        if method not in index.classes[owner]:
            own.append("%s:%s" % (owner, method))
            continue
        problem = _check_class_member(index, owner, method, _read_call(code, defined.end()), "defined")
        if problem:
            found.append((at(defined.start()), problem))
    for called in CLASS_CALL.finditer(code):
        if called.start() in definitions:
            continue
        problem = _check_class_member(index, called.group(1), called.group(2), _read_call(code, called.end()), "called")
        if problem:
            found.append((at(called.start()), problem))
    owner = "BOT" if BLOCK_NAMES_BOT.search(code) else "ENT"
    for called in BASECLASS_CALL.finditer(code):
        arguments = _read_call(code, called.end())
        problem = _check_class_member(index, owner, called.group(1), arguments and arguments[1:], "called")
        if problem:
            found.append((at(called.start()), problem))
    untyped = sum(1 for use in METHOD_USE.finditer(code) if not use.group(1) and use.group(2) not in CLASSES)
    return found, untyped, own


def check_examples(layout, luajit="luajit"):
    """D3 over every fenced `lua` block of every page."""
    index = read_example_index(layout)
    blocks = [block for page in sorted(layout.pages.rglob("*.md"))
              for block in read_page_blocks(_relative(layout, page), page.read_text(encoding="utf-8"))]
    problems, untyped, own = [], 0, []
    compiles = shutil.which(luajit) is not None
    if not compiles:
        problems.append(Problem(luajit, "LuaJIT is not on the path, and every `lua` block is compiled by it "
                                        "(apt-get install luajit)"))
    for block in blocks:
        found, calls, defined = _check_block_names(block, index)
        complaint = _compile(block, luajit) if compiles else None
        if complaint:
            found.append(complaint)
        found.sort(key=lambda pair: pair[0])
        problems.extend(Problem("%s:%d" % (block.page, line), what) for line, what in found)
        untyped += calls
        own.extend(name for name in defined if name not in own)
    return ExampleVerdict(tuple(problems), len(blocks), untyped, tuple(own))


def render_examples(verdict):
    return ("reference_check: examples: %d `lua` block(s), %d method call(s) on an untyped receiver, "
            "%d ENT or BOT method(s) of the class's own\n" % (verdict.blocks, verdict.untyped, len(verdict.own)))


# The report.

@dataclass(frozen=True)
class PageMeasure:
    """A page as the report and the status page list it: its path from the repository's root, its
    path from the pages' folder, its title, its sections, its examples (`lua` blocks and quotes) and
    the example folders it quotes from (`examples/<name>/`)."""
    path: str
    link: str
    title: str
    sections: int
    examples: int
    folders: Tuple[str, ...]


@dataclass(frozen=True)
class Measures:
    """Plan section 2.4, point 6: each page and section, and the counts the reference is followed by."""
    pages: Tuple[PageMeasure, ...]
    states: Tuple[Tuple[str, str, str], ...]
    functions: int
    annotated: int
    typed_any: int
    unresolved: int
    prose_returns: Tuple[Tuple[Contract, str, str], ...]


def _is_rust(contract):
    return contract.file.endswith(".rs")


PAGE_TITLE = re.compile(r"^# (.+?)\s*$", re.MULTILINE)


def _quoted_folder(path):
    """The example folder a quoted file is in (`examples/<name>/`), or its own folder outside one."""
    parts = path.split("/")
    return "/".join(parts[:2]) + "/" if len(parts) > 2 else "/".join(parts[:-1]) + "/"


def measure_pages(layout):
    """Every page by its path: its title, its sections, its examples and the folders it quotes."""
    pages = []
    for file in sorted(layout.pages.rglob("*.md")):
        path, text = _relative(layout, file), file.read_text(encoding="utf-8")
        title = PAGE_TITLE.search(text)
        quotes = read_page_quotes(path, text)
        pages.append(PageMeasure(path, file.relative_to(layout.pages).as_posix(),
                                 title.group(1) if title else file.stem, len(read_page_sections(path, text)),
                                 len(read_page_blocks(path, text)) + len(quotes),
                                 tuple(sorted({_quoted_folder(quote.path) for quote in quotes}))))
    return tuple(pages)


def measure_reference(layout):
    """The report's counts over every page and section. A function is annotated
    where it lacks nothing D4 asks; a Rust return whose type names no known type is prose its
    first line had read as one."""
    sections, _ = _read_pages(layout)
    vocabulary = read_vocabulary(layout)
    states, seen, functions, unresolved = [], {}, {}, 0
    prose: Dict[Tuple[str, int, str], Tuple[Contract, str, str]] = {}
    for section in sections:
        states.append((section.page, section.kind, section.label))
        unresolved += sum(1 for receiver in section.receivers if receiver not in RESOLVED_RECEIVERS)
        if (section.kind, section.args) in seen:
            continue
        seen[(section.kind, section.args)] = True
        for name, contract in _read_section_source(layout, section).required.items():
            qualified = _qualify(section, name)
            if contract.kind in (Kind.FUNCTION, Kind.METHOD) and section.kind != "port":
                functions[(contract.file, contract.line, qualified)] = contract
            if _is_rust(contract):
                for returned in contract.returns:
                    unknown = _find_unknown_type(returned.type, vocabulary)
                    if unknown is not None:
                        prose[(contract.file, contract.line, qualified)] = (contract, qualified, returned.type)
                        break
    annotated = sum(1 for contract in functions.values() if judge_contract(contract, vocabulary) == ([], []))
    typed_any = sum(1 for contract in functions.values() for p in contract.parameters if p.type == "any")
    return Measures(measure_pages(layout), tuple(states), len(functions), annotated, typed_any, unresolved,
                    tuple(prose[key] for key in sorted(prose)))


def render_report(measures):
    lines = ["%s: %s; %d section(s), %d example(s)%s" % (
        page.path, page.title, page.sections, page.examples,
        "; quotes " + ", ".join(page.folders) if page.folders else "") for page in measures.pages]
    lines += ["%s: %s %s" % state for state in measures.states]
    lines += [
        "pages: %d" % len(measures.pages),
        "sections: %d" % len(measures.states),
        "functions annotated: %d of %d" % (measures.annotated, measures.functions),
        "parameters typed any: %d" % measures.typed_any,
        "method calls in examples whose receiver is not resolved: %d" % measures.unresolved,
        "Rust returns whose type is no known type, prose read as a type: %d" % len(measures.prose_returns),
    ]
    lines += ["  %s:%d: `%s` returns `%s`" % (contract.file, contract.line, qualified, type_)
              for contract, qualified, type_ in measures.prose_returns]
    return "\n".join(lines) + "\n"


def _render_rows(texts, definitions):
    rows = ["| Name | What |", "|---|---|"]
    for text, definition in zip(texts, definitions):
        if definition.required:
            comment = _read_comment_above(text.splitlines(), definition.line - 1)
            rows.append("| `%s` | %s |" % (definition.signature, comment.replace("|", "\\|")))
    return rows


def render_module_skeleton(text, path):
    """A module's section to start a page from: each export with the comment above it."""
    exports = read_module_exports(path, text)
    if exports is None:
        raise ReferenceFault("%s declares no module" % path)
    marker = "<!-- reference: module %s %s -->" % (exports.module, path)
    return "\n".join([marker, ""] + _render_rows([text] * len(exports.definitions), exports.definitions)) + "\n"


def render_method_skeleton(sources, prefix, path):
    """The same for the members of a prefix across a file or folder, its sources each (file, text)."""
    rows = []
    for file, text in sources:
        definitions = read_method_exports([(file, text)], prefix).definitions
        rows.extend(_render_rows([text] * len(definitions), definitions)[2 if rows else 0:])
    marker = "<!-- reference: methods %s %s -->" % (prefix, path)
    return "\n".join([marker, ""] + (rows or _render_rows([], []))) + "\n"


def main(argv):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--root", type=Path, default=Path(__file__).resolve().parents[2])
    parser.add_argument("--skeleton", metavar="FILE")
    parser.add_argument("--skeleton-methods", nargs=2, metavar=("PREFIX", "PATH"))
    parser.add_argument("--report", action="store_true", help="each section's state, and the counts")
    parser.add_argument("--examples", action="store_true",
                        help="also D3: every `lua` block compiles, and the names it uses are exports of their arity")
    options = parser.parse_args(argv)
    layout = Layout.for_repository(options.root)
    try:
        if options.skeleton:
            text = (layout.root / options.skeleton).read_text(encoding="utf-8")
            sys.stdout.write(render_module_skeleton(text, options.skeleton))
            return 0
        if options.skeleton_methods:
            prefix, path = options.skeleton_methods
            sys.stdout.write(render_method_skeleton(_read_sources(layout, path), prefix, path))
            return 0
        if options.report:
            sys.stdout.write(render_report(measure_reference(layout)))
            return 0
        problems = check_reference(layout)
        verdict = check_examples(layout) if options.examples else None
    except ReferenceFault as fault:
        print("reference_check: %s" % fault, file=sys.stderr)
        return 2
    if verdict is not None:
        problems = problems + list(verdict.problems)
    for problem in problems:
        print(problem.render())
    if verdict is not None:
        sys.stdout.write(render_examples(verdict))
    if problems:
        print("reference_check: %d problem(s)" % len(problems), file=sys.stderr)
        return 1
    print("reference_check: the reference and the source agree")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))

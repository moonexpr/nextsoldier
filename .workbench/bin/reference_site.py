#!/usr/bin/env python3
"""MkDocs hook that draws docs/reference as GMod's wiki does: each entry with its realm's block."""
# An entry's realm is read from the source, never written on the page: a module's from the line
# its sh_init.lua loads it by (Load, LoadServer, LoadClient), an entity's method from the files
# that define it (sv_, init.lua, cl_, shared.lua), a console command's from the file that makes
# it, a port's or class's from its file, and a binary's (rust, rust-fn, handle) is the server's.
# The member sections (rust-fn, handle, port, class) fill from reference_check.py's own reading of
# them, so a section the check holds to D4 is the section the build fills. A source file whose realm cannot be told fails the build. Only a name on a page that no
# section holds to a source (a binary's functions) takes the realm its page states at its top.
#
# mkdocs.yml names this file under `hooks`. Three steps: fill_page replaces each `entry` and
# `rest` marker with what reference_render.py makes of the section's contracts (nothing generated
# is written to docs/reference), mark_page writes what is known of each entry (reference_check.py
# says what an entry is) beside its code span as attributes, and draw_page turns the code spans
# so marked into signatures, once the page is HTML. Once the site is built, on_post_build writes
# lua-language-server's meta of the contracted sections into site/meta/ (reference_tool.py --meta).
#
#   <!-- reference: entry nextbot2.world.doors.BlockedTeam -->
#       under the page's own heading: the export's description, parameters and returns; it may
#       name what the check lets a page name besides the exports (a binary's field that is no
#       refusal, `nextbot2.locomotion.path_cost.Direct`), which no rest shows
#   <!-- reference: rest nextbot2.world.doors -->
#       every export of the section with no entry marker, functions under headings a level
#       below the heading that opens the section, then a table of the values
#   <!-- reference: lacks ENT lua/entities/base_nextbot2 -->
#       in a methods section: the members of ENT under that path which the section's source does
#       not define for its class, one sentence of names (reference_check.py's list_lacking)
#   <!-- reference: pages -->   <!-- reference: guides -->
#       a table of every other page, with its sections and examples, or of the pages that quote an
#       example folder, with the folders: what reference_check.py --report lists (measure_pages)
import html as html_text
import posixpath
import re
import sys
from dataclasses import dataclass, replace
from pathlib import Path
from typing import Dict, List, Tuple

sys.path.insert(0, str(Path(__file__).resolve().parent))
import reference_check as rc  # noqa: E402
import reference_render  # noqa: E402
from reference_check import ReferenceFault  # noqa: E402
from reference_source import (  # noqa: E402
    Contract, Visibility, read_console_contracts, read_lua_source, read_rust_table,
)

SERVER, CLIENT, SHARED = "server", "client", "shared"
TITLES = {SERVER: "Server", CLIENT: "Client", SHARED: "Shared (server and client)"}

LOAD_LINE = re.compile(r'\b(Load|LoadServer|LoadClient)\s*\(\s*"([^"]+\.lua)"')
LOADERS = {"Load": SHARED, "LoadServer": SERVER, "LoadClient": CLIENT}
REQUIRE_LINE = re.compile(r'^(.*)\brequire\s*\(\s*"([^"]+)"', re.MULTILINE)
SERVER_GUARD = re.compile(r"\bif\s+(?:not\s+CLIENT|SERVER)\b")
SERVER_ENTITY = re.compile(r'^ENT\.Type\s*=\s*"(?:point|brush)"', re.MULTILINE)

CODE_SPAN = re.compile(r"`([^`]+)`")
HEADING = re.compile(r"^(#{1,6})\s")
FILL_MARKERS = ("entry", "rest")
PAGE_TITLE = re.compile(r"^# ([\w.]+)$", re.MULTILINE)
TABLE_OF_FUNCTIONS = re.compile(r"^\|\s*Function\s*\|")
TABLE_OF_METHODS = re.compile(r"^\|\s*Method of ")
TABLE_OF_PARAMETERS = re.compile(r"^\|\s*Parameter\s*\|\s*Type\s*\|")
PARAMETER_ROW = re.compile(r"^\|\s*`(\w+)`\s*\|\s*([^|]+?)\s*\|")
LINK = re.compile(r"\[([^\]]+)\]\([^)]*\)")
PAGE_REALM = re.compile(r"\*\*Realm:\*\* (server|client|shared)\b")
PAGE_REALM_LINE = re.compile("^" + PAGE_REALM.pattern, re.MULTILINE)
LONGEST_TYPE = 24
BINARY_KINDS = ("rust", "rust-fn", "handle")
BINARY_TABLE_KINDS = ("rust", "rust-fn")  # a table of functions a binary publishes, named as its page shows it
FILE_KINDS = ("module", "port", "class")
MEMBER_KINDS = ("rust-fn", "handle", "port", "class")

SIGNATURE = re.compile(r"^((?:\w+[.:])*)(\w+)(.*)$", re.DOTALL)
DRAWN = re.compile(r'<h[1-6][^>]*\bid="(?P<heading>[^"]+)"|<code(?P<attrs>[^>]*\bclass="sig"[^>]*)>(?P<code>[^<]*)</code>')
ATTRIBUTE = re.compile(r'([\w-]+)="([^"]*)"')
TABLE = re.compile(r"<table>(.*?)</table>", re.DOTALL)


def _join_realms(realms):
    realms = set(realms)
    return realms.pop() if len(realms) == 1 else SHARED


@dataclass(frozen=True)
class Realms:
    """Which realm each Lua file of the repository runs in."""
    root: Path
    loaded: Dict[str, str]
    required: Dict[str, str]

    @classmethod
    def read(cls, root):
        loaded, required = {}, {}
        for index in sorted((root / "lua").glob("*/sh_init.lua")):
            text = index.read_text(encoding="utf-8")
            for loader, path in LOAD_LINE.findall(text):
                loaded["lua/" + path] = LOADERS[loader]
            for before, name in REQUIRE_LINE.findall(text):
                required[name] = SERVER if SERVER_GUARD.search(before) else SHARED
        for script in sorted((root / "lua/autorun/server").glob("*.lua")):
            for _, name in REQUIRE_LINE.findall(script.read_text(encoding="utf-8")):
                required.setdefault(name, SERVER)
        return cls(root, loaded, required)

    def of_file(self, path):
        if path in self.loaded:
            return self.loaded[path]
        file = Path(path)
        if path.startswith("lua/includes/modules/") and file.stem in self.required:
            return self.required[file.stem]
        if path.startswith(("lua/nextbots/", "lua/autorun/server/")):
            return SERVER
        if file.name == "init.lua" or file.name.startswith("sv_"):
            return SERVER
        if file.name.startswith("cl_"):
            return CLIENT
        if file.name == "shared.lua" or file.name.startswith("sh_"):
            return SHARED
        if file.parent.as_posix() == "lua/entities":
            text = (self.root / path).read_text(encoding="utf-8")
            return SERVER if SERVER_ENTITY.search(text) else SHARED
        raise ReferenceFault("%s: nothing says which realm loads it" % path)

    def of_section(self, kind, args):
        """Each name a section's source exports, with its realm."""
        if kind in BINARY_KINDS:
            return _Whole(SERVER)
        if kind in FILE_KINDS:
            return _Whole(self.of_file(args[-1]))
        found = {}
        for file in rc._list_lua_files(self.root / args[-1]):
            source = (file.relative_to(self.root).as_posix(), file.read_text(encoding="utf-8"))
            exports = rc.read_console_exports([source]) if kind == "console" else rc.read_method_exports([source], args[0].split("=")[0])
            if not exports.required:
                continue
            realm = self.of_file(source[0])
            for name in exports.required:
                found.setdefault(name, set()).add(realm)
        return {name: _join_realms(realms) for name, realms in found.items()}


class _Whole(dict):
    """A section of one realm, whatever the name."""
    def __init__(self, realm):
        super().__init__()
        self.realm = realm

    def __missing__(self, name):
        return self.realm


def _draw_block(realm):
    return '<span class="realm realm-%s" title="%s" role="img" aria-label="%s"></span>' % (
        realm, TITLES[realm], TITLES[realm])


def _read_parameter_types(lines, start):
    """The types a heading's own table of parameters gives: `name=type;...`, the long ones left out."""
    listing, types = False, []
    for line in lines[start + 1:]:
        if HEADING.match(line):
            break
        if not line.startswith("|"):
            if listing:
                break
            continue
        if TABLE_OF_PARAMETERS.match(line):
            listing = True
            continue
        row = listing and PARAMETER_ROW.match(line)
        if row:
            kind = LINK.sub(r"\1", row.group(2)).replace("`", "").replace('"', "").replace(";", ",")
            if len(kind) <= LONGEST_TYPE:
                types.append("%s=%s" % (row.group(1), kind))
    return ";".join(types)


def mark_page(page, text, realms):
    """A page's Markdown with each entry's code span carrying its realm, types, owner and id."""
    lines = text.splitlines()
    out = []
    kind, args, known = "none", (), {}
    in_table, listing, made_objects, functions, fenced = False, False, False, False, False
    title, stated = PAGE_TITLE.search(text), PAGE_REALM_LINE.search(text)
    own = title.group(1) + "." if title and stated else None
    taken = set()
    for index, line in enumerate(lines):
        if rc.FENCE.match(line):
            fenced = not fenced
        if fenced:
            out.append(line)
            continue
        marker = rc.MARKER.match(line)
        if marker and (marker.group(1).split() or [""])[0] not in rc.STANDALONE:
            words = marker.group(1).split()
            kind, args = words[0], tuple(words[1:])
            known = {} if kind == "none" else realms.of_section(kind, args)
            out.append(line)
            continue
        row = line.startswith("|")
        if row and not in_table:
            listing = rc.TABLE_OF_NAMES.match(line) is not None
            functions = TABLE_OF_FUNCTIONS.match(line) is not None
            made_objects = TABLE_OF_METHODS.match(line) is not None and kind == "module"
        in_table = row
        entry = None
        if kind != "none":
            entry = (listing or made_objects) and rc.ROW_ENTRY.match(line) if row else rc.HEADING_ENTRY.match(line)
        elif own:
            entry = functions and rc.ROW_ENTRY.match(line) if row else rc.HEADING_ENTRY.match(line)
            if entry and (entry.group(1).startswith(own) or not row and "(" in entry.group(1)):
                anchor = ' id="%s"' % SIGNATURE.match(entry.group(1)).expand(r"\1\2") if row else ""
                line = CODE_SPAN.sub(lambda m: '%s{ .sig realm="%s"%s }' % (m.group(0), stated.group(1), anchor), line, count=1)
            entry = None
        if entry:
            prefix = args[0] if kind in ("module", "rust") else ""
            name = rc._name_entry(entry.group(1), kind, args)
            source = rc._source_name(rc.Section(page, kind, args, ()), name) if name else None
            if name:
                try:
                    realm = known[source]
                except KeyError:
                    raise ReferenceFault("%s:%d: no realm found for `%s`" % (page, index + 1, name)) from None
                marks = ['.sig realm="%s"' % realm]
                if row:
                    owner = prefix + "." if prefix and not made_objects else ""
                    named_by = args[0] if kind in MEMBER_KINDS else prefix
                    anchor = (named_by + "." if named_by else "") + name
                    if owner and not entry.group(1).startswith(owner):
                        marks.append('owner="%s"' % owner)
                    if anchor not in taken:
                        marks.append('id="%s"' % anchor)
                        taken.add(anchor)
                else:
                    types = _read_parameter_types(lines, index)
                    if types:
                        marks.append('types="%s"' % types)
                line = CODE_SPAN.sub(lambda m: "%s{ %s }" % (m.group(0), " ".join(marks)), line, count=1)
        line = PAGE_REALM.sub(lambda m: "**Realm:** %s%s" % (_draw_block(m.group(1)), m.group(1)), line)
        out.append(line)
    return "\n".join(out) + ("\n" if text.endswith("\n") else "")


# Filling a page from the source.

def _name_contracts(contracts, name_of):
    return tuple(replace(contract, name=name_of(contract)) for contract in contracts)


def _keep_first_described(contracts):
    """Each name once: the first definition with a description, else the first."""
    found: Dict[str, Contract] = {}
    for contract in contracts:
        if contract.name not in found or (contract.description and not found[contract.name].description):
            found[contract.name] = contract
    return tuple(found.values())


@dataclass(frozen=True)
class SourceTree:
    """A repository's source, read into the contracts of a page's sections."""
    root: Path

    def _read_files(self, path):
        return [(file.relative_to(self.root).as_posix(), file.read_text(encoding="utf-8"))
                for file in rc._list_lua_files(self.root / path)]

    def read_definitions(self, kind, args):
        """Every definition a section reads, named as the page shows it: a member defined in
        several files (an entity's `Think` on both realms) once for each."""
        if not (self.root / args[-1]).exists():
            raise ReferenceFault("no such source: %s" % args[-1])
        if kind == "module":
            source = read_lua_source(args[-1], (self.root / args[-1]).read_text(encoding="utf-8"))
            if source.module != args[0]:
                raise ReferenceFault("%s is module %s, not %s" % (args[-1], source.module or "nothing", args[0]))
            return _name_contracts(
                (c for c in source.contracts if not c.owner and c.visibility is Visibility.PUBLIC),
                lambda contract: "%s.%s" % (args[0], contract.name))
        if kind == "methods":
            prefix, _, shown = args[0].partition("=")
            members = [c for file, text in self._read_files(args[-1]) for c in read_lua_source(file, text).contracts
                       if c.owner == prefix and c.visibility is Visibility.PUBLIC]
            return _name_contracts(members, lambda contract: (shown or prefix) + contract.name[len(prefix):])
        if kind == "rust":
            return _name_contracts(read_rust_table(self.root, args[-1], args[1]),
                                   lambda contract: "%s.%s" % (args[0], contract.name))
        if kind == "console":
            return tuple(c for file, text in self._read_files(args[-1]) for c in read_console_contracts(file, text))
        if kind in MEMBER_KINDS:
            # The check's own reading of the section, so the page fills from what it holds to D4.
            section = rc.Section("", kind, tuple(args), ())
            read = rc._read_section_source(rc.Layout.for_repository(self.root), section)
            return tuple(replace(contract, name=rc._qualify(section, name)) for name, contract in read.required.items())
        raise ReferenceFault("a %s section has no exports to fill from" % kind)

    def read_contracts(self, kind, args):
        """A section's exports, each name once, as the page shows them."""
        return _keep_first_described(self.read_definitions(kind, args))

    def read_entries(self, kind, args):
        """What a section's entries may name, by name: its exports, and what else the check lets a
        page name in an entry of its own (a binary's field that is no refusal), which no rest
        shows."""
        exports = {c.name: c for c in self.read_contracts(kind, args)}
        if kind not in MEMBER_KINDS + ("methods",):
            return exports
        section = rc.Section("", kind, tuple(args), ())
        read = rc._read_section_source(rc.Layout.for_repository(self.root), section)
        besides = {rc._qualify(section, name): contract for name, contract in read.allowed.items()}
        return {**{name: replace(contract, name=name) for name, contract in besides.items()}, **exports}

    def read_lacking(self, kind, args, lack):
        """What a `lacks` marker in a methods section lists: the members of the class it names (`lack`,
        "ENT lua/entities/base_nextbot2") that the section's source does not define, as the check reads them."""
        prefix, path = lack.split(" ", 1)
        if not (self.root / path).exists():
            raise ReferenceFault("no such source: %s" % path)
        section = rc.Section("", kind, tuple(args), ())
        return rc.list_lacking(rc.Layout.for_repository(self.root), section, rc.Lack(prefix, path, 0))


def _label_section(kind, args):
    """The name a `rest` marker gives its section, which is also what its values are named under."""
    if kind == "methods":
        return args[0].partition("=")[2] or args[0]
    return "console" if kind == "console" else args[0]


def _value_prefix(kind, args):
    """What a rest's table of values leaves off its names: the section's name, but for a methods
    section, whose entries are named in full (`BOT.MOVING`), so its values are too."""
    return "" if kind == "methods" else _label_section(kind, args)


@dataclass(frozen=True)
class _Fill:
    """A fill marker as read: its line, the section it stands in, and what it names."""
    index: int
    section: int
    kind: str
    name: str


def read_page_markers(page, lines):
    """A page's sections, each (kind, args, the level of its rest's headings), and its fill markers."""
    sections: List[Tuple[str, Tuple[str, ...], int]] = []
    fills: List[_Fill] = []
    fenced, level = False, 1
    for index, line in enumerate(lines):
        if rc.FENCE.match(line):
            fenced = not fenced
        heading = not fenced and HEADING.match(line)
        marker = not fenced and rc.MARKER.match(line)
        if heading:
            level = len(heading.group(1))
        if not marker:
            continue
        words = marker.group(1).split()
        if words and words[0] == rc.LACKS:
            if len(words) != 3 or not sections or sections[-1][0] != "methods":
                raise ReferenceFault("%s:%d: a lacks marker names a class and its source, in a methods section: %s"
                                     % (page, index + 1, line.strip()))
            fills.append(_Fill(index, len(sections) - 1, words[0], " ".join(words[1:])))
        elif words and words[0] in FILL_MARKERS:
            if len(words) != 2:
                raise ReferenceFault("%s:%d: a fill marker names one export or section: %s" % (page, index + 1, line.strip()))
            if not sections or sections[-1][0] == "none":
                raise ReferenceFault("%s:%d: %s stands in no section" % (page, index + 1, line.strip()))
            fills.append(_Fill(index, len(sections) - 1, words[0], words[1].replace(":", ".")))
        elif words and words[0] not in rc.STANDALONE:
            sections.append((words[0], tuple(words[1:]), min(level + 1, 6)))
    return sections, fills


def fill_page(page, text, sources):
    """A page's Markdown with its `entry` and `rest` markers replaced by the contracts of their
    section, and its `lacks` markers by the members they list, read from `sources` (a SourceTree);
    a page with none is returned as it is."""
    lines = text.splitlines()
    sections, fills = read_page_markers(page, lines)
    if not fills:
        return text
    contracts, entries = {}, {}
    for number in sorted({fill.section for fill in fills}):
        try:
            contracts[number] = {c.name: c for c in sources.read_contracts(*sections[number][:2])}
            entries[number] = sources.read_entries(*sections[number][:2])
        except ReferenceFault as fault:
            raise ReferenceFault("%s: %s" % (page, fault)) from fault
    placed: Dict[int, set] = {}
    for fill in fills:
        kind, args, _ = sections[fill.section]
        if fill.kind == "entry" and fill.name not in entries[fill.section]:
            raise ReferenceFault("%s:%d: `%s` is no export of %s" % (page, fill.index + 1, fill.name, args[-1]))
        if fill.kind == "rest" and fill.name != _label_section(kind, args):
            raise ReferenceFault("%s:%d: the rest of %s stands in the section of %s" % (
                page, fill.index + 1, fill.name, _label_section(kind, args)))
        if fill.kind == "entry":
            placed.setdefault(fill.section, set()).add(fill.name)
    rendered = {}
    for fill in fills:
        kind, args, level = sections[fill.section]
        if fill.kind == rc.LACKS:
            try:
                lacking = sources.read_lacking(kind, args, fill.name)
            except ReferenceFault as fault:
                raise ReferenceFault("%s:%d: %s" % (page, fill.index + 1, fault)) from fault
            rendered[fill.index] = reference_render.render_lacking(lacking)
        elif fill.kind == "entry":
            rendered[fill.index] = reference_render.render_entry(entries[fill.section][fill.name])
        else:
            rendered[fill.index] = reference_render.render_rest(
                contracts[fill.section].values(), frozenset(placed.get(fill.section, ())), level,
                _value_prefix(kind, args))
    out = []
    for index, line in enumerate(lines):
        if index not in rendered:
            out.append(line)
        elif rendered[index]:
            out.extend(rendered[index].rstrip("\n").split("\n") + [""])
    return "\n".join(out) + ("\n" if text.endswith("\n") else "")



# The page lists: what reference_check.py --report measures of each page.

def _link_page(origin, page):
    return "[%s](%s)" % (page.title.replace("|", "\\|"), posixpath.relpath(page.link, posixpath.dirname(origin) or "."))


def _group_page(page):
    return page.link.partition("/")[0] if "/" in page.link else ""


def render_page_list(origin, pages):
    """The table a `pages` marker becomes: every page but the one it stands on, by path."""
    rows = ["| Page | Folder | Sections | Examples |", "|---|---|---|---|"]
    rows += ["| %s | %s | %d | %d |" % (_link_page(origin, page), _group_page(page), page.sections, page.examples)
             for page in pages if page.link != origin]
    return "\n".join(rows) + "\n"


def render_guide_list(origin, pages):
    """The table a `guides` marker becomes: each page that quotes an example folder, and the folders."""
    rows = ["| Page | Example |", "|---|---|"]
    rows += ["| %s | %s |" % (_link_page(origin, page), ", ".join("`%s`" % folder for folder in page.folders))
             for page in pages if page.folders and page.link != origin]
    return "\n".join(rows) + "\n"


LIST_RENDERERS = {"pages": render_page_list, "guides": render_guide_list}


def fill_lists(page, text, pages):
    """A page's Markdown with its `pages` and `guides` markers replaced by their tables, made from
    `pages` (reference_check.measure_pages); a marker inside a code block is text."""
    out, fenced = [], False
    for line in text.splitlines():
        if rc.FENCE.match(line):
            fenced = not fenced
        marker = not fenced and rc.MARKER.match(line)
        words = marker.group(1).split() if marker else []
        if words and words[0] in LIST_RENDERERS:
            out.extend(LIST_RENDERERS[words[0]](page, pages).rstrip("\n").split("\n"))
        else:
            out.append(line)
    return "\n".join(out) + ("\n" if text.endswith("\n") else "")


# The meta: what lua-language-server reads of the contracted sections.

def list_contracted_sections(pages):
    """Each section of the pages under `pages` that holds a fill marker, as (page, (kind, args)),
    each section once, pages by name."""
    found, seen = [], set()
    for path in sorted(pages.rglob("*.md")):
        page = path.relative_to(pages).as_posix()
        sections, fills = read_page_markers(page, path.read_text(encoding="utf-8").splitlines())
        for number in sorted({fill.section for fill in fills if fill.kind in FILL_MARKERS}):
            kind, args, _ = sections[number]
            if (kind, args) not in seen:
                seen.add((kind, args))
                found.append((page, (kind, args)))
    return found


def _read_class_description(sources, kind, args):
    """A class's or port's own description, from its `---@class`; "" for a binary's handle."""
    if kind not in ("class", "port"):
        return ""
    declared = read_lua_source(args[-1], (sources.root / args[-1]).read_text(encoding="utf-8")).find_class(args[0])
    return declared.description if declared else ""


def _read_extended_class(sources, kind, args):
    """The GMod class a `methods` section's table is the metatable of (`local Area = FindMetaTable
    ("CNavArea")`), or "" for a table of its own."""
    if kind != "methods":
        return ""
    found = re.compile(r"\b%s\s*=\s*FindMetaTable\s*\(\s*\"(\w+)\"\s*\)" % re.escape(args[0].partition("=")[0]))
    for _, text in sources._read_files(args[-1]):
        match = found.search(text)
        if match:
            return match.group(1)
    return ""


def _qualify_binary_table(library, name, contracts):
    """A binary's table as the meta declares it: under its page's library, as the binary publishes it
    (`engine` on nextbot2's page is `nextbot2.engine`), never a global of its own, which would stand
    over GMod's (`engine`)."""
    prefix = library + "."
    return prefix + name, [replace(contract, name=prefix + contract.name) for contract in contracts]


def read_meta_sections(sources, pages):
    """The contracted sections of the pages under `pages` as the meta declares them."""
    found = []
    for page, (kind, args) in list_contracted_sections(pages):
        try:
            contracts = sources.read_contracts(kind, args)
        except ReferenceFault as fault:
            raise ReferenceFault("%s: %s" % (page, fault)) from fault
        name = _label_section(kind, args)
        library = page.split("/")[0] if "/" in page else ""
        if kind in BINARY_TABLE_KINDS and name.split(".")[0] != library:
            if not library:
                raise ReferenceFault("%s: %s %s is a binary's table, which the meta writes under its page's "
                                     "library, and the page is in no library's folder" % (page, kind, name))
            name, contracts = _qualify_binary_table(library, name, contracts)
        section = reference_render.MetaSection(
            kind, name, _read_class_description(sources, kind, args), tuple(contracts),
            library=library, extends=_read_extended_class(sources, kind, args))
        if section.is_extension and not section.library:
            raise ReferenceFault("%s: %s extends GMod's %s, which the meta writes to its library's file, "
                                 "and the page is in no library's folder" % (page, kind, name))
        found.append(section)
    return found


def write_meta(sources, pages, folder):
    """The meta files of the contracted sections written into `folder`, made if absent; the paths."""
    folder.mkdir(parents=True, exist_ok=True)
    written = []
    for name, text in reference_render.render_meta(read_meta_sections(sources, pages)).items():
        (folder / name).write_text(text, encoding="utf-8")
        written.append(folder / name)
    return written


def write_witness(sources, pages, path):
    """The type witness's calls of the contracted sections written to `path` (its folder made if
    absent); how many functions and methods it holds."""
    sections = read_meta_sections(sources, pages)
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(reference_render.render_witness(sections), encoding="utf-8")
    return sum(1 for section in sections if section.kind != "console"
               for contract in section.contracts if contract.kind.value in ("function", "method"))


@dataclass(frozen=True)
class Drawn:
    """An entry as drawn on a page: the heading it is, or stands under, and what links to it."""
    heading: str
    anchor: str
    name: str
    realm: str
    is_function: bool


def _draw_signature(code, owner, types):
    """A signature's parts: what it is on, its name, and each parameter after its type."""
    match = SIGNATURE.match(code)
    if not match:
        return code
    on, name, rest = match.groups()
    known = dict(pair.split("=", 1) for pair in types.split(";") if pair)
    rest = re.sub(r"&\w+;|\w+", lambda m: '<span class="sig-type">%s</span> %s' % (known[m.group(0)], m.group(0))
                  if m.group(0) in known else m.group(0), rest)
    return '<span class="sig-owner">%s</span><span class="sig-name">%s</span>%s' % (owner + on, name, rest)


def draw_page(html):
    """A page's HTML with its marked entries drawn, and the entries in order."""
    entries, heading = [], ""

    def draw(match):
        nonlocal heading
        if match.group("heading"):
            heading = match.group("heading")
            return match.group(0)
        attrs = dict(ATTRIBUTE.findall(match.group("attrs")))
        code, anchor = match.group("code"), attrs.get("id", "")
        named = SIGNATURE.match(code)
        entries.append(Drawn(heading, anchor, named.group(2) if named else code, attrs["realm"], "(" in code))
        return '%s<code class="sig"%s>%s</code>' % (
            _draw_block(attrs["realm"]), ' id="%s"' % anchor if anchor else "",
            _draw_signature(code, attrs.get("owner", ""), attrs.get("types", "")))

    def draw_table(match):
        body = match.group(1)
        first = re.search(r"<tbody>\s*<tr>(.*?)</tr>", body, re.DOTALL)
        if 'class="sig"' in body and first and first.group(1).count("<td") == 2:
            return '<table class="methods">%s</table>' % body
        return match.group(0)

    return TABLE.sub(draw_table, DRAWN.sub(draw, html)), entries


# What MkDocs calls.

_realms: Tuple[Realms, ...] = ()
_sources: Tuple[SourceTree, ...] = ()
_pages: Tuple[rc.PageMeasure, ...] = ()


def on_config(config):
    global _realms, _sources, _pages
    root = Path(config["config_file_path"]).resolve().parent
    _realms, _sources = (Realms.read(root),), (SourceTree(root),)
    _pages = rc.measure_pages(rc.Layout.for_repository(root))
    return config


def on_page_markdown(markdown, page, config, files):
    from mkdocs.exceptions import PluginError
    try:
        filled = fill_page(page.file.src_uri, fill_lists(page.file.src_uri, markdown, _pages), _sources[0])
        return mark_page(page.file.src_uri, filled, _realms[0])
    except ReferenceFault as fault:
        raise PluginError(str(fault)) from fault


def on_page_content(html, page, config, files):
    """The page drawn, and its functions in its table of contents, which the sidebar shows."""
    from mkdocs.structure.toc import AnchorLink
    html, entries = draw_page(html)
    links = {}

    def collect(items):
        for item in items:
            links[item.id] = item
            collect(item.children)

    collect(page.toc.items)
    for entry in entries:
        title = _draw_block(entry.realm) + html_text.escape(html_text.unescape(entry.name))
        above = links.get(entry.heading)
        if not entry.anchor:
            if above and ("." in above.title or ":" in above.title or "(" in above.title):
                above.title = title
        elif above and entry.is_function:
            above.children.append(AnchorLink(title, entry.anchor, above.level + 1))
    return html


def on_post_build(config):
    """The meta of the contracted sections, written into the built site's `meta/`."""
    from mkdocs.exceptions import PluginError
    try:
        write_meta(_sources[0], _sources[0].root / "docs/reference", Path(config["site_dir"]) / "meta")
    except ReferenceFault as fault:
        raise PluginError(str(fault)) from fault

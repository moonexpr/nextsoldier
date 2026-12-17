#!/usr/bin/env python3
"""MkDocs hook that draws docs/reference as GMod's wiki does: each entry with its realm's block."""
# An entry's realm is read from the source, never written on the page: a module's from the line
# its sh_init.lua loads it by (Load, LoadServer, LoadClient), an entity's method from the files
# that define it (sv_, init.lua, cl_, shared.lua), a console command's from the file that makes
# it. A source file whose realm cannot be told fails the build. Only a name on a page that no
# section holds to a source (a binary's functions) takes the realm its page states at its top.
#
# mkdocs.yml names this file under `hooks`. Two steps: mark_page writes what is known of each
# entry (reference_check.py says what an entry is) beside its code span as attributes, and
# draw_page turns the code spans so marked into signatures, once the page is HTML.
import html as html_text
import re
import sys
from dataclasses import dataclass
from pathlib import Path
from typing import Dict, Tuple

sys.path.insert(0, str(Path(__file__).resolve().parent))
import reference_check as rc  # noqa: E402
from reference_check import ReferenceFault  # noqa: E402

SERVER, CLIENT, SHARED = "server", "client", "shared"
TITLES = {SERVER: "Server", CLIENT: "Client", SHARED: "Shared (server and client)"}

LOAD_LINE = re.compile(r'\b(Load|LoadServer|LoadClient)\s*\(\s*"([^"]+\.lua)"')
LOADERS = {"Load": SHARED, "LoadServer": SERVER, "LoadClient": CLIENT}
REQUIRE_LINE = re.compile(r'^(.*)\brequire\s*\(\s*"([^"]+)"', re.MULTILINE)
SERVER_GUARD = re.compile(r"\bif\s+(?:not\s+CLIENT|SERVER)\b")
SERVER_ENTITY = re.compile(r'^ENT\.Type\s*=\s*"(?:point|brush)"', re.MULTILINE)

CODE_SPAN = re.compile(r"`([^`]+)`")
HEADING = re.compile(r"^#{1,6}\s")
PAGE_TITLE = re.compile(r"^# ([\w.]+)$", re.MULTILINE)
TABLE_OF_FUNCTIONS = re.compile(r"^\|\s*Function\s*\|")
TABLE_OF_METHODS = re.compile(r"^\|\s*Method of ")
TABLE_OF_PARAMETERS = re.compile(r"^\|\s*Parameter\s*\|\s*Type\s*\|")
PARAMETER_ROW = re.compile(r"^\|\s*`(\w+)`\s*\|\s*([^|]+?)\s*\|")
LINK = re.compile(r"\[([^\]]+)\]\([^)]*\)")
PAGE_REALM = re.compile(r"\*\*Realm:\*\* (server|client|shared)\b")
PAGE_REALM_LINE = re.compile("^" + PAGE_REALM.pattern, re.MULTILINE)
LONGEST_TYPE = 24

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
        if kind == "rust":
            return _Whole(SERVER)
        if kind == "module":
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
        if marker and not marker.group(1).startswith(rc.QUOTE):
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
            name = rc.parse_entry_name(entry.group(1), prefix)
            source = rc._source_name(rc.Section(page, kind, args, ()), name) if name else None
            if name:
                try:
                    realm = known[source]
                except KeyError:
                    raise ReferenceFault("%s:%d: no realm found for `%s`" % (page, index + 1, name)) from None
                marks = ['.sig realm="%s"' % realm]
                if row:
                    owner = prefix + "." if prefix and not made_objects else ""
                    anchor = (prefix + "." if prefix else "") + name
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


def on_config(config):
    global _realms
    _realms = (Realms.read(Path(config["config_file_path"]).resolve().parent),)
    return config


def on_page_markdown(markdown, page, config, files):
    from mkdocs.exceptions import PluginError
    try:
        return mark_page(page.file.src_uri, markdown, _realms[0])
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

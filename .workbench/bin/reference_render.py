#!/usr/bin/env python3
"""Renders contracts as the reference's Markdown (an entry's description, parameters and returns, and a section's rest) and as lua-language-server's meta."""
# Pure: it is handed contracts (reference_source.py) and gives text. Contracts reach it with their
# names qualified as a page shows them (`nextbot2.world.doors.BlockedTeam`, `ENT.Hop`).
#
#   render_entry   what an `entry` marker becomes: the description, a table headed
#                  `Parameter | Type` (the shape reference_site.py reads types from; its third column,
#                  what each is, only where one is described), the returns
#   render_rest    what a `rest` marker becomes: every function the page placed no entry for, each
#                  under a heading of its own, then one table headed `Name` of the values
#   render_lacking what a `lacks` marker becomes: the members of another class the section's source
#                  does not define, one sentence of names, a method named with its receiver
#   render_meta    the `---@meta` files of the contracted sections, a file a root (`nextbot2.lua`,
#                  `nextsoldier.lua`; `entities.lua` for ENT and BOT): each module's table and its
#                  functions and values, each class or port in a `do` block of its own, annotated as
#                  the source is, so an author's editor completes and checks what `module (...)` hides.
#                  What a library adds to GMod's own goes to its page's library's file and leaves
#                  GMod's declaration standing: a metatable (`CNavArea`) as GMod's class, a library
#                  (`navmesh`) its functions on GMod's table. A binary's table is its library's
#                  (`nextbot2.engine`, which reference_site.py names so), never a global of its own.
#                  An argument written as no Lua name (`"OnSound" | "OnWeaponFired"`, a table's shape)
#                  is declared by its place (`arg2`) and described as written. The console names no
#                  Lua name: no file
#   render_witness the calls of the contracted sections as a Lua file returning a table, for
#                  jaycemod's type witness (tests/witness.lua): each module's and binary table's
#                  functions by their global path, each class's methods under its name, every
#                  parameter (by its place in the call) and return as the values of type () its tag
#                  admits (list_lua_types; none listed for `any`), a return naming a class with
#                  methods saying so, so the witness follows the objects a function makes
#
# Order is the source's: by file and line, and a run on one line as the reader gives it.
import re
from dataclasses import dataclass
from typing import Dict, FrozenSet, Iterable, List, Optional, Sequence, Tuple

from reference_source import Contract, Kind

__all__ = ["MetaSection", "list_lua_types", "list_tags", "render_entry", "render_heading", "render_lacking",
           "render_meta", "render_rest", "render_type", "render_witness"]

CALLABLE = frozenset({Kind.FUNCTION, Kind.METHOD})


def _escape_cell(text):
    return text.replace("|", "\\|")


def _split_union(type_):
    """A type's alternatives, split at each `|` no bracket holds."""
    parts, depth, start = [], 0, 0
    for index, char in enumerate(type_):
        depth += (char in "([{<") - (char in ")]}>")
        if char == "|" and depth == 0:
            parts.append(type_[start:index])
            start = index + 1
    parts.append(type_[start:])
    return [part.strip() for part in parts]


def render_type(type_, optional=False):
    """A type as a cell shows it: its alternatives joined by `or`, `nil` last where it is optional."""
    parts = _split_union(type_)
    if optional and "nil" not in parts:
        parts.append("nil")
    return " or ".join(_escape_cell(part) for part in parts)


def _render_parameters(parameters):
    """A table of the parameters; the column of what each is left out where none is described (a port
    method's, whose function type can name and type a parameter but say nothing of it)."""
    described = any(parameter.description for parameter in parameters)
    rows = ["| Parameter | Type | |", "|---|---|---|"] if described else ["| Parameter | Type |", "|---|---|"]
    for parameter in parameters:
        cells = ("`%s`" % parameter.name, render_type(parameter.type, parameter.optional))
        rows.append(_render_row(cells + (_escape_cell(parameter.description),) if described else cells))
    return "\n".join(rows) + "\n"


def _render_return(returned):
    kind = render_type(returned.type)
    said = ("`%s`, %s" % (returned.name, kind)) if returned.name else kind
    return "%s: %s" % (said, returned.description) if returned.description else said


def _render_returns(returns):
    if len(returns) == 1 and returns[0].type == "nil" and not returns[0].name:
        return "**Returns** nothing.\n"
    if len(returns) == 1:
        return "**Returns** %s\n" % _render_return(returns[0])
    return "**Returns**\n\n" + "".join("- %s\n" % _render_return(returned) for returned in returns)


def render_entry(contract: Contract) -> str:
    """An entry's body, under the heading the page gives it: what is not annotated is left out."""
    blocks = []
    if contract.description:
        blocks.append(contract.description + "\n")
    if contract.parameters:
        blocks.append(_render_parameters(contract.parameters))
    if contract.returns:
        blocks.append(_render_returns(contract.returns))
    return "\n".join(blocks)


def render_heading(contract: Contract, level: int) -> str:
    """A function's heading: its name, `:` before a method taking its receiver, and its parameters."""
    name = contract.name
    if contract.receiver:
        owner, _, member = name.rpartition(".")
        name = "%s:%s" % (owner, member)
    arguments = contract.arguments if contract.arguments is not None else tuple(p.name for p in contract.parameters)
    return "%s `%s (%s)`\n" % ("#" * level, name, ", ".join(arguments))


def _render_values(contracts, prefix):
    rows = ["| Name | Value | What |", "|---|---|---|"]
    for contract in contracts:
        name = contract.name[len(prefix) + 1:] if prefix and contract.name.startswith(prefix + ".") else contract.name
        value = "`%s`" % _escape_cell(contract.value) if contract.value is not None else ""
        rows.append(_render_row(("`%s`" % name, value, _escape_cell(contract.description))))
    return "\n".join(rows) + "\n"


def _render_row(cells):
    """A table row, an empty cell written `| |`."""
    return "|" + "|".join(" %s " % cell if cell else " " for cell in cells) + "|"


def render_rest(contracts: Iterable[Contract], placed: FrozenSet[str], level: int, prefix: str) -> str:
    """A section's exports that have no entry of their own: each function under a heading of
    `level`, then one table of the values, named without the section's `prefix`."""
    left = sorted((c for c in contracts if c.name not in placed), key=lambda c: (c.file, c.line))
    blocks: List[str] = []
    for contract in left:
        if contract.kind in CALLABLE:
            body = render_entry(contract)
            blocks.append(render_heading(contract, level) + ("\n" + body if body else ""))
    values = [contract for contract in left if contract.kind not in CALLABLE]
    if values:
        blocks.append(_render_values(values, prefix))
    return "\n".join(blocks)


def render_lacking(contracts: Iterable[Contract]) -> str:
    """The members a `lacks` marker lists, in the order given, as one sentence of names: `ENT:Hop`
    for a method taking its receiver, `ENT.Type` for anything else; nothing for none."""
    names = []
    for contract in contracts:
        owner, _, member = contract.name.rpartition(".")
        names.append("`%s%s%s`" % (owner, ":" if contract.receiver else ".", member))
    return ", ".join(names) + ".\n" if names else ""


# The meta: lua-language-server's `---@meta` files.

CLASS_KINDS = frozenset({"class", "port", "handle"})
ENTITY_TABLES = frozenset({"ENT", "BOT"})
META_HEADER = (
    "---@meta\n"
    "-- The contracted sections of the reference, as their source annotates them, for lua-language-server.\n"
    "-- Written by .workbench/bin/reference_tool.py --meta (and the site's build, site/meta/): edit the source.\n"
)


@dataclass(frozen=True)
class MetaSection:
    """A contracted section as the meta declares it: `kind` its page marker's, `name` the module's
    table or the class (`nextbot2.world`, `nextbot2.world.travel.Queries`, `ENT`), `description` a
    class's own, and its exports, named as the page shows them. `library` is the folder of the
    page it stands on (`nextbot2`), `extends` the GMod class a `methods` section's metatable is
    (`CNavArea`, `CLuaLocomotion`), "" for a table."""
    kind: str
    name: str
    description: str
    contracts: Tuple[Contract, ...]
    library: str = ""
    extends: str = ""

    @property
    def is_class(self):
        return self.kind in CLASS_KINDS or bool(self.extends)

    @property
    def is_extension(self):
        """Whether it adds to a table or class GMod declares (`navmesh`, `CNavArea`), which the meta
        leaves GMod's to declare."""
        return self.kind == "methods" and self.name not in ENTITY_TABLES

    @property
    def declares_tables(self):
        """Whether the meta makes the tables its name stands in."""
        return not self.is_class and not self.is_extension

    @property
    def file(self):
        """The meta file it is written to: an entity's `entities.lua`, an extension its library's,
        anything else its root's; None for the console, whose names are no Lua names."""
        if self.kind == "console":
            return None
        if self.is_extension:
            return self.library + ".lua"
        root = self.name.split(".")[0]
        return "entities.lua" if self.kind == "methods" or root in ENTITY_TABLES else root + ".lua"


def _join_said(*parts):
    return " ".join(part for part in parts if part)


def _flatten(text):
    return " ".join(text.split())


LUA_KEYWORDS = frozenset((
    "and break do else elseif end false for function goto if in local nil not or repeat return then true "
    "until while").split())
LUA_NAME = re.compile(r"[A-Za-z_][A-Za-z0-9_]*\Z")


def _is_lua_name(text):
    """Whether a parameter can be declared by this name: a Lua name, or `...`."""
    return text == "..." or (bool(LUA_NAME.match(text)) and text not in LUA_KEYWORDS)


def _name_argument(place, argument):
    """An argument as the meta declares it: its own name, or, written as no Lua name (a literal, a
    table's shape: `"OnSound" | "OnWeaponFired"`), `arg` and its place."""
    name = argument.rstrip("?")
    return name if _is_lua_name(name) else "arg%d" % place


def list_tags(contract: Contract) -> List[Tuple[str, str]]:
    """A contract's tags as (tag, text): its parameters by the code's names, each the code names and
    no tag types `any`, one written as no Lua name declared by its place and described as written,
    then its returns, `any` where none is tagged."""
    tagged = {parameter.name: parameter for parameter in contract.parameters}
    arguments = contract.arguments if contract.arguments is not None else tuple(tagged)
    tags = []
    for place, argument in enumerate(arguments, 1):
        name = argument.rstrip("?")
        parameter = tagged.get(name)
        if not _is_lua_name(name):
            tags.append(("param", "%s any %s" % (_name_argument(place, argument), _flatten(argument))))
        elif parameter is None:
            tags.append(("param", "%s any" % argument))
        else:
            tags.append(("param", _join_said(name + ("?" if parameter.optional else ""), parameter.type,
                                             _flatten(parameter.description))))
    for returned in contract.returns or ():
        tags.append(("return", _join_said(returned.type, returned.name, _flatten(returned.description))))
    if not contract.returns:
        tags.append(("return", "any"))
    return tags


def _describe(description, indent):
    return "".join(("%s--- %s" % (indent, line)).rstrip() + "\n" for line in description.splitlines())


def _call_arguments(contract):
    if contract.arguments is not None:
        return ", ".join(_name_argument(place, argument) for place, argument in enumerate(contract.arguments, 1))
    return ", ".join(parameter.name for parameter in contract.parameters)


def _render_function(contract, name, indent=""):
    tags = "".join("%s---@%s %s\n" % (indent, tag, text) for tag, text in list_tags(contract))
    return "%s%s%sfunction %s (%s) end\n" % (
        _describe(contract.description, indent), tags, indent, name, _call_arguments(contract))


def _render_value(contract):
    return "%s---@type %s\n%s = %s\n" % (
        _describe(contract.description, ""), contract.type or "any", contract.name,
        contract.value if contract.value is not None else "nil")


def _member_of(section, contract):
    return contract.name[len(section.name) + 1:] if contract.name.startswith(section.name + ".") else contract.name


def _render_class(section):
    local = section.name.split(".")[-1]
    declared = section.extends or section.name
    fields, functions = [], []
    for contract in section.contracts:
        member = _member_of(section, contract)
        if section.kind == "port" or contract.kind not in CALLABLE:
            fields.append("\t---@field %s %s\n" % (
                member, _join_said(contract.type or "any", _flatten(contract.summary))))
        else:
            functions.append(_render_function(contract, "%s%s%s" % (
                local, ":" if contract.receiver else ".", member), "\t"))
    head = "do\n%s\t---@class %s\n%s\tlocal %s = {}\n" % (
        _describe(section.description, "\t"), declared, "".join(fields), local)
    return "\n".join([head] + functions) + "end\n"


def _list_tables(sections):
    """Every table a module's names stand in, each once, a table before those inside it."""
    names = set()
    for section in sections:
        if section.declares_tables:
            parts = section.name.split(".")
            names.update(".".join(parts[:end]) for end in range(1, len(parts) + 1))
    return sorted(names, key=lambda name: (name.count("."), name))


def _render_file(sections):
    blocks = [META_HEADER, "".join("%s = {}\n" % table for table in _list_tables(sections))]
    for section in sections:
        if section.is_class:
            blocks.append(_render_class(section))
            continue
        for contract in sorted(section.contracts, key=lambda c: (c.file, c.line)):
            if contract.kind in CALLABLE:
                name = contract.name
                if contract.receiver:
                    owner, _, member = name.rpartition(".")
                    name = "%s:%s" % (owner, member)
                blocks.append(_render_function(contract, name))
            else:
                blocks.append(_render_value(contract))
    return "\n".join(block for block in blocks if block)


def render_meta(sections: Sequence[MetaSection]) -> Dict[str, str]:
    """The meta files of the contracted sections, by file name: modules first, then classes, each in
    the order given."""
    files: Dict[str, List[MetaSection]] = {}
    for section in sections:
        if section.file is not None:
            files.setdefault(section.file, []).append(section)
    return {name: _render_file(sorted(found, key=lambda s: s.is_class)) for name, found in sorted(files.items())}


# The type witness's calls.

WITNESS_HEADER = (
    "-- The calls of the reference's contracted sections, for jaycemod's type witness (tests/witness.lua).\n"
    "-- Written by .workbench/bin/reference_tool.py --witness: edit the source.\n"
)
LUA_TYPES = frozenset({"nil", "boolean", "number", "string", "table", "function", "userdata", "thread"})
ANY_TYPES = frozenset({"any", "self", "unknown"})
NUMBER_LITERAL = re.compile(r"-?\d+(\.\d+)?\Z")
OBJECT_TYPES = ("table", "userdata")  # a GMod class or a class the source declares: a fake is a table


def _list_alternative_types(part):
    """The values of type () one alternative of a tag admits; None for any value."""
    if part.endswith("?"):
        found = _list_alternative_types(part[:-1].strip())
        return None if found is None else found | {"nil"}
    if part.startswith("(") and part.endswith(")"):
        found = list_lua_types(part[1:-1])
        return None if found is None else set(found)
    if part in ANY_TYPES:
        return None
    if part in LUA_TYPES:
        return {part}
    if part == "integer" or NUMBER_LITERAL.match(part):
        return {"number"}
    if part in ("true", "false"):
        return {"boolean"}
    if part[:1] in "\"'":
        return {"string"}
    if part == "fun" or part.startswith("fun("):
        return {"function"}
    if part.endswith("[]") or part.startswith(("{", "table<")):
        return {"table"}
    return set(OBJECT_TYPES)


def list_lua_types(type_: str, optional: bool = False) -> Optional[Tuple[str, ...]]:
    """The values of Lua's type () a tag's type admits, sorted, `nil` among them where it is
    optional; None where it admits any value (`any` among its alternatives)."""
    found = {"nil"} if optional else set()
    for part in _split_union(type_):
        admitted = _list_alternative_types(part)
        if admitted is None:
            return None
        found |= admitted
    return tuple(sorted(found))


def _quote(text):
    return '"%s"' % text.replace("\\", "\\\\").replace('"', '\\"').replace("\n", "\\n")


def _render_types(types):
    return "" if types is None else ", types = { %s }" % ", ".join(_quote(name) for name in types)


def _list_places(contract):
    """Each tagged parameter with its place in the call: the code's order, the tags' where the code
    names none."""
    arguments = [argument.rstrip("?") for argument in contract.arguments or ()]
    places = []
    for order, parameter in enumerate(contract.parameters, 1):
        place = arguments.index(parameter.name) + 1 if parameter.name in arguments else order
        places.append((place, parameter))
    return places


def _render_witnessed_return(returned, classes):
    """A return as the witness reads it: the types it admits, and the class it names where that class
    has methods to follow."""
    types = list_lua_types(returned.type)
    made = [part for part in _split_union(returned.type) if part != "nil"]
    said = [] if types is None else ["types = { %s }" % ", ".join(_quote(name) for name in types)]
    if len(made) == 1 and made[0] in classes:
        said.append("class = %s" % _quote(made[0]))
    return "{ %s }" % ", ".join(said) if said else "{}"


def _render_call(contract, name, classes, indent):
    # a vararg may be left out: its tag says what each value given is
    parameters = ", ".join("{ name = %s, at = %d%s }" % (
        _quote(parameter.name), place,
        _render_types(list_lua_types(parameter.type, parameter.optional or parameter.name == "...")))
        for place, parameter in _list_places(contract))
    returns = ", ".join(_render_witnessed_return(returned, classes) for returned in contract.returns)
    inner = indent + "\t"
    return "%s{\n%sname = %s, place = %s, receiver = %s,\n%sparameters = %s,\n%sreturns = %s\n%s}" % (
        indent, inner, _quote(name), _quote("%s:%d" % (contract.file, contract.line)),
        "true" if contract.receiver else "false", inner, _render_list(parameters), inner, _render_list(returns),
        indent)


def _render_list(text):
    return "{ %s }" % text if text else "{}"


def _render_block(items, indent):
    return "{\n%s\n%s}" % (",\n".join(items), indent) if items else "{}"


def _witnessed_class(section):
    """The class name a section's methods stand under, or None for a section of global functions."""
    if section.is_class or section.kind == "methods":
        return section.name
    return None


def render_witness(sections: Sequence[MetaSection]) -> str:
    """The Lua file of the contracted sections' calls the type witness loads: `functions`, a list of
    calls named by their global path, and `classes`, each class's methods by name."""
    callable_sections = [s for s in sections if s.kind != "console"]
    classes = {_witnessed_class(s) for s in callable_sections} - {None}
    functions, methods = [], {}
    for section in callable_sections:
        owner = _witnessed_class(section)
        for contract in sorted(section.contracts, key=lambda c: (c.file, c.line)):
            if contract.kind not in CALLABLE:
                continue
            if owner is None:
                functions.append(_render_call(contract, contract.name, classes, "\t\t"))
            else:
                methods.setdefault(owner, []).append(
                    _render_call(contract, _member_of(section, contract), classes, "\t\t\t"))
    blocks = ["\t\t[%s] =\n\t\t%s" % (_quote(name), _render_block(found, "\t\t"))
              for name, found in sorted(methods.items())]
    return "%sreturn\n{\n\tfunctions =\n\t%s,\n\tclasses =\n\t%s\n}\n" % (
        WITNESS_HEADER, _render_block(functions, "\t"), _render_block(blocks, "\t"))

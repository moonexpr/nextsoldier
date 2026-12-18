#!/usr/bin/env python3
"""Reads the source, Lua and Rust, into immutable contracts: the one reader the reference's tools stand on."""
# A `---` comment is a contract and a `--` comment an implementation note, which is never read
# (docs/api-authoring-plan.md, section 2.2). What is read, by kind:
#
#   module function    `---` block above `function Name (...)`: a description, then
#                      `---@param name[?] type [text]` and `---@return type [name] [text]`
#   constant or field  `---` above the assignment; the assignments that follow it without a blank
#                      line share its description; the value is the literal, `---@type` otherwise
#   ENT or BOT member  as a function, its owner the table it is defined on
#   port               `---@class name` and a `---@field Name fun(...)` each, above `X = Port.New (...)`;
#                      a return may be named as LuaLS names one, `fun(self): stepHeight: number`
#   returned object    `---@class name` above `local X = {}`, a `---` block above each method
#   action             `---@class name` above `X = Action.Extend ("X"[, "Base"])`
#   Rust function      `///` whose first line is the Lua call (`engine.SetupLook(bot, config)`), optionally
#                      `-> type` (a comma, then the next return), then `: ` and prose, then
#                      `/// @param` and `/// @return`; a first line whose brackets are open goes on at
#                      the next; a macro invoked at column 0 whose last argument is a string is read
#                      as a first line
#   console            the help string of `concommand.Add`, `CreateConVar` and `CreateClientConVar`,
#                      a convar's default and range; a `COMMANDS` key takes the `---` above it
#   alias or late      a `---` block above an assignment no reader above reads (indented, after
#   assignment         `if ... then`, or three names deep): an export named as assigned, a local
#                      holding a dotted name (`local engine = nextbot2.engine`) read as that name
#   Rust, one by one   read_rust_registered: `set_function`, a row of an array that is no `const`
#                      table, an `impl Act` kind by its NAME (its doc above its `struct`), and the
#                      fields set by a literal name, a refusal public, their `//` comment said;
#                      `set_function(l, &button.press_name(), press)` in a `for` over a table (or a
#                      `let` holding one) is a name an element, read in the table's file: each
#                      element's constructor argument for the field the method's helper formats
#                      (`lua_name("Press", self.name)`, `format!("{verb}{name}Button")`); a table
#                      row's `#[cfg(...)]` is kept as its condition
#   Rust handle        read_rust_handle: the METHODS table of the `impl` whose NAME it is given
#
# A tag that cannot be read is refused with its file and line (SourceFault), so every reader takes
# the file's name with its text. A tag gives one value: a type that ends in a comma, or lists values
# with one (`number,string`), is refused; a comma a bracket holds, or that lists a function type's
# returns, is kept. A Rust first line whose call never closes before its tags is refused. What
# a contract lacks (a description, a tag for a parameter) is the check's to report, not this
# reader's to refuse. A Rust table holds to the grammar only the functions it registers: the `///`
# of a function Lua never calls is Rust's own.
# This module reads text it is handed; only the Rust table, registration and handle readers open
# files, to follow a function across its crate.
import re
from dataclasses import dataclass, replace
from enum import Enum
from pathlib import Path
from typing import Dict, List, Optional, Tuple

__all__ = [
    "ClassContract", "Contract", "Definition", "Exports", "Kind", "LuaSource", "Parameter", "ReferenceFault",
    "Registration", "Return", "RustSource", "SourceFault", "Visibility", "read_console_contracts",
    "read_console_exports", "read_lua_source", "read_method_exports", "read_module_exports",
    "read_rust_exports", "read_rust_handle", "read_rust_registered", "read_rust_registrations", "read_rust_source",
    "read_rust_table",
]

MODULE_LINE = re.compile(r'^module\s*\(\s*"([^"]+)"')
GLOBAL_FUNCTION = re.compile(r"^function\s+([A-Za-z_]\w*)\s*(\(.*?\))")
MEMBER_FUNCTION = re.compile(r"^(\s*)function\s+([A-Za-z_]\w*)([.:])([A-Za-z_]\w*)\s*(\(.*?\))")
GLOBAL_ASSIGNMENT = re.compile(r"^([A-Za-z_]\w*(?:\s*,\s*[A-Za-z_]\w*)*)\s*=(?!=)")
MEMBER = r"[A-Za-z_]\w*\.[A-Za-z_]\w*"
MEMBER_ASSIGNMENT = re.compile(r"^(%s(?:\s*,\s*%s)*)\s*=(?!=)" % (MEMBER, MEMBER))
LATE_ASSIGNMENT = re.compile(r"^\s*(?:if\s.*?\sthen\s+)?(?!local\b)([A-Za-z_]\w*(?:\.[A-Za-z_]\w*)*)\s*=(?!=)")
LOCAL_ALIAS = re.compile(r"^\s*local\s+([A-Za-z_]\w*)\s*=\s*([A-Za-z_]\w*(?:\.[A-Za-z_]\w*)+)\s*$")
TABLE_LINE = re.compile(r"^(?:local\s+)?([A-Za-z_]\w*)\s*=(?!=)")
PORT_CALL = re.compile(r"\bPort\.New\s*\(")
ACTION_CALL = re.compile(r'\bExtend\s*\(\s*"([^"]+)"(?:\s*,\s*"([^"]+)")?')
DOC_LINE = re.compile(r"^\s*---(?!-)(.*)$")
PLAIN_COMMENT = re.compile(r"^\s*--")
TAG = re.compile(r"^@(\w*)\s*(.*)$")
IDENTIFIER = re.compile(r"^[A-Za-z_]\w*$")
CLASS_TAG = re.compile(r"^([A-Za-z_][\w.]*)\s*(:\s*(\S.*)?)?$")
NAMED_RETURN = re.compile(r"^([A-Za-z_]\w*)\s*:\s*(\S.*)$")
TYPED_NAME = re.compile(r"^(\.\.\.|[A-Za-z_]\w*)(\?)?\s*(?::\s*(\S.*))?$")
NUMBER = re.compile(r"^-?(?:0[xX][0-9a-fA-F]+|(?:\d+\.?\d*|\.\d+)(?:[eE][+-]?\d+)?)$")
STRING = r'"(?:[^"\\\n]|\\.)*"|\'(?:[^\'\\\n]|\\.)*\''
STRING_ONLY = re.compile(r"^(?:%s)$" % STRING)
STRINGS_JOINED = re.compile(r"^(?:%s)(?:\s*\.\.\s*(?:%s))*$" % (STRING, STRING))
CONSOLE_CALL = re.compile(r'\b(concommand\.Add|CreateConVar|CreateClientConVar)\s*\(\s*(?=")')
COMMANDS_KEY = re.compile(r"^(?:function\s+)?COMMANDS\.([a-z]\w*)", re.MULTILINE)
HELP_ARGUMENT = {"concommand.Add": 3, "CreateConVar": 3, "CreateClientConVar": 4}
RUST_TABLE_ENTRY = re.compile(r'c"([A-Za-z_]\w*)"\s*,\s*([A-Za-z_][\w:]*)')
RUST_DOC = re.compile(r"^\s*///(.*)$")
RUST_ATTRIBUTE = re.compile(r"^\s*#\[")
RUST_FUNCTION = re.compile(r'^\s*(?:pub(?:\([^)]*\))?\s+)?(?:unsafe\s+)?(?:extern\s+"[^"]*"\s+)?fn\s+([A-Za-z_]\w*)')
RUST_STRUCT = re.compile(r"^\s*(?:pub(?:\([^)]*\))?\s+)?struct\s+([A-Za-z_]\w*)")
RUST_COMMENT = re.compile(r"^\s*//+\s?(.*)$")
RUST_CONST_TABLE = re.compile(r"\bconst\s+[A-Za-z_]\w*\s*:[^=;]*=\s*&\[")
RUST_METHODS = re.compile(r"\bconst\s+METHODS\s*:[^=;]*=\s*&\[")
RUST_ROW = re.compile(r'\(\s*c"([A-Za-z_]\w*)"\s*,\s*([A-Za-z_][\w:]*)\s*,?\s*\)')
RUST_SET_FUNCTION = re.compile(r'\bset_function\s*\(\s*\w+\s*,\s*c"([A-Za-z_]\w*)"\s*,\s*([A-Za-z_][\w:]*)\s*\)')
RUST_CFG = re.compile(r"#\[cfg\((.*)\)\]")
RUST_SET_LOOP_NAME = re.compile(r"\bset_function\s*\(\s*\w+\s*,\s*&([A-Za-z_]\w*)\.([A-Za-z_]\w*)\(\)\s*,\s*([A-Za-z_][\w:]*)\s*\)")
RUST_FOR = re.compile(r"\bfor\s+\(?\s*([A-Za-z_]\w*)[^{]*?\bin\s+([^{]+)\{")
RUST_TABLE_PATH = re.compile(r"\b((?:[A-Za-z_]\w*::)*[A-Z][A-Z0-9_]*)\b")
RUST_FORMAT = re.compile(r'\bformat!\s*\(\s*"((?:[^"\\]|\\.)*)"\s*\)')
RUST_SET_FIELD = re.compile(r'\bsetfield\)?\s*\([^;]*?c"([A-Za-z_]\w*)"')
RUST_GLOBAL_FETCH = re.compile(r'\bgetfield\)?\s*\(\s*\w+\s*,\s*GLOBALSINDEX\s*,\s*c"[A-Za-z_]\w*"[^;]*;\s*$')
RUST_CONSTANT_PATH = re.compile(r"^(?:[A-Za-z_]\w*::)*[A-Z][A-Z0-9_]*$")
RUST_PATTERN_CALL = re.compile(r"^[A-Za-z_][\w.]*[.:]\w*<\w+>\w*\s*\(")
RUST_ACT = re.compile(r'\bimpl\s+Act\s+for\s+([A-Za-z_]\w*)\s*\{[^}]*?\bconst\s+NAME\s*:[^=]*=\s*c"([A-Za-z_]\w*)"')
RUST_MACRO = re.compile(r"^[A-Za-z_]\w*!\s*\(", re.MULTILINE)
LUA_CALL = re.compile(r"^([A-Za-z_][\w.]*)([.:])([A-Za-z_]\w*)\s*\(")
FIRST_SENTENCE = re.compile(r"(.+?[.])(?=\s|$)", re.DOTALL)

LUA_TAGS = frozenset({"param", "return", "class", "field", "type"})
RUST_TAGS = frozenset({"param", "return"})


class ReferenceFault(Exception):
    """A page or a source the reference's tools cannot read as it is written."""


class SourceFault(ReferenceFault):
    """An annotation the reader refuses, with the file and line it is written at."""

    def __init__(self, file, line, what):
        super().__init__("%s:%d: %s" % (file, line, what))
        self.file = file
        self.line = line
        self.what = what


class _Malformed(Exception):
    """What is wrong with a tag, before the place it was read at is known."""


class _Unclosed(_Malformed):
    """A first line's Lua call whose arguments never close."""


class Kind(Enum):
    FUNCTION = "function"
    CONSTANT = "constant"
    METHOD = "method"
    FIELD = "field"
    CLASS = "class"
    PORT = "port"
    ACTION = "action"
    COMMAND = "command"
    CONVAR = "convar"


class Visibility(Enum):
    """PUBLIC: a page may owe it an entry. NESTED: defined inside another body. PRIVATE: underscored."""
    PUBLIC = "public"
    NESTED = "nested"
    PRIVATE = "private"


def _summarize_description(description):
    found = FIRST_SENTENCE.match(description)
    return found.group(1) if found else description


@dataclass(frozen=True)
class Parameter:
    name: str
    type: str
    description: str
    optional: bool


@dataclass(frozen=True)
class Return:
    type: str
    name: str
    description: str


@dataclass(frozen=True)
class Contract:
    """One function, method, value, command or convar of the source, with what its annotation says.

    `arguments` are the names the code itself gives (None where it gives none that can be read: a
    Rust function whose doc begins with no call), `parameters` and `returns` what the tags say; the
    check compares them. `value` is the literal as it is written, None for an expression. `bounds`
    are a convar's minimum and maximum, as many as its call gives. `condition` is the `#[cfg(...)]` a
    Rust table's row is registered under, as written (`feature = "probe"`), "" for every build."""
    name: str
    kind: Kind
    file: str
    line: int
    description: str = ""
    owner: str = ""
    signature: str = ""
    arguments: Optional[Tuple[str, ...]] = None
    receiver: bool = False
    parameters: Tuple[Parameter, ...] = ()
    returns: Tuple[Return, ...] = ()
    type: str = ""
    value: Optional[str] = None
    bounds: Tuple[str, ...] = ()
    visibility: Visibility = Visibility.PUBLIC
    condition: str = ""

    @property
    def summary(self):
        return _summarize_description(self.description)


@dataclass(frozen=True)
class ClassContract:
    """A `---@class`, or a port or an action the code makes whether or not it is annotated.

    `table` is the variable the class is bound to ("" for one declared standing alone, as an
    entity's is), whose members LuaSource.list_members gives. `listed` are the method names a
    port's code lists (None where they cannot be read), `fields` its `---@field` tags.
    `registered` and `base` are an action's two names at its Extend line."""
    name: str
    kind: Kind
    file: str
    line: int
    description: str = ""
    table: str = ""
    parent: str = ""
    registered: str = ""
    base: str = ""
    listed: Optional[Tuple[str, ...]] = None
    fields: Tuple[Contract, ...] = ()

    @property
    def summary(self):
        return _summarize_description(self.description)


@dataclass(frozen=True)
class LuaSource:
    """A Lua file as read: the module it declares ("" for none), its contracts in line order, its classes."""
    file: str
    module: str
    contracts: Tuple[Contract, ...]
    classes: Tuple[ClassContract, ...]

    def find_contract(self, name):
        return next((contract for contract in self.contracts if contract.name == name), None)

    def find_class(self, name):
        return next((declared for declared in self.classes if declared.name == name), None)

    def list_members(self, owner):
        return tuple(contract for contract in self.contracts if contract.owner == owner)


@dataclass(frozen=True)
class RustSource:
    """A Rust file as read: each documented function by the symbol it is defined as."""
    file: str
    functions: Tuple[Tuple[str, Contract], ...]

    def find_function(self, symbol):
        return next((contract for name, contract in self.functions if name == symbol), None)


@dataclass(frozen=True)
class Registration:
    """One row of a Rust table of Lua functions: the name Lua calls, the path of the function, and
    the `#[cfg(...)]` it is registered under ("" for every build)."""
    name: str
    symbol: str
    line: int
    condition: str = ""


@dataclass(frozen=True)
class Definition:
    """One name a source file defines, as a page would list it."""
    name: str
    signature: str
    comment: str
    required: bool
    line: int = 0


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


# Text: arguments, strings, types.

def _skip_string(text, index):
    """The index past the string that opens at `index`; past its quote alone when it never closes."""
    quote = text[index]
    at = index + 1
    while at < len(text) and text[at] != "\n":
        if text[at] == "\\":
            at += 2
            continue
        if text[at] == quote:
            return at + 1
        at += 1
    return index + 1


def _scan_call(text, start, comment, quotes):
    """The arguments of a call whose `(` ends just before `start`, each with the index it begins
    at, comments left out, and the index of the `)` that closes it; None when it never closes."""
    arguments, parts, depth = [], [], 0
    begin, index = None, start

    def close_argument():
        arguments.append(("".join(parts).strip(), start if begin is None else begin))

    while index < len(text):
        char = text[index]
        if text.startswith(comment, index):
            end = text.find("\n", index)
            index = len(text) if end < 0 else end
            continue
        if begin is None and not char.isspace():
            begin = index
        if char in quotes:
            end = _skip_string(text, index)
            parts.append(text[index:end])
            index = end
            continue
        if char in ")]}" and depth == 0:
            if char != ")":
                return None
            close_argument()
            if len(arguments) == 1 and not arguments[0][0]:
                return [], index
            return arguments, index
        if char == "," and depth == 0:
            close_argument()
            parts, begin = [], None
        else:
            depth += (char in "([{") - (char in ")]}")
            parts.append(char)
        index += 1
    return None


def _scan_arguments(text, start, comment, quotes):
    """A call's arguments alone, or None when it never closes."""
    found = _scan_call(text, start, comment, quotes)
    return None if found is None else found[0]


def _split_list(text):
    """A comma-separated list, split where no bracket or string is open."""
    found = _scan_arguments(text + ")", 0, "\0", "\"'")
    return [] if found is None else [part for part, _ in found]


def _read_string(text):
    """What string literals, joined by `..` or alone, say; None for anything else."""
    if not STRINGS_JOINED.match(text):
        return None
    return "".join(re.sub(r"\\(.)", r"\1", literal[1:-1]) for literal in re.findall(STRING, text))


def _take_type(text):
    """A type from the front of a tag's text, and what follows it."""
    text = text.strip()
    depth, index = 0, 0
    while index < len(text):
        char = text[index]
        if char in "([{<":
            depth += 1
        elif char in ")]}>":
            depth -= 1
            if depth < 0:
                raise _Malformed("a type closes a bracket it never opened: %s" % text)
        elif char.isspace() and depth == 0:
            after = len(text) - len(text[index:].lstrip())
            returning = text[index - 2:index] == "):" or (text[index - 1] in ",:" and "):" in text[:index])
            if returning or text[index - 1] == "|" or text[after] == "|":
                index = after + (text[after] == "|")
                continue
            break
        index += 1
    if depth:
        raise _Malformed("a type's brackets do not close: %s" % text)
    if not text[:index]:
        raise _Malformed("names no type")
    return text[:index], text[index:].strip()


def _take_tag_type(tag, text):
    """A tag's type and the text after it. A tag gives one value, so a comma ends no type."""
    type_, rest = _take_type(text)
    if type_.endswith(","):
        raise _Malformed("@%s's type ends in a comma: %s (a tag gives one value, each on a line of its own)" % (tag, type_))
    if _find_listing_comma(type_) is not None:
        raise _Malformed("@%s's type lists values with a comma: %s (a tag gives one value, each on a line of its own)"
                         % (tag, type_))
    return type_, rest


def _find_listing_comma(type_):
    """The index of a comma no bracket holds and that lists no function type's returns, or None."""
    depth = 0
    for index, char in enumerate(type_):
        depth += (char in "([{<") - (char in ")]}>")
        if char == "," and depth == 0 and "):" not in type_[:index]:
            return index
    return None


def _count_open(text):
    """How many brackets a line leaves open, strings left out."""
    depth, index = 0, 0
    while index < len(text):
        if text[index] == '"':
            index = _skip_string(text, index)
            continue
        depth += (text[index] in "([{") - (text[index] in ")]}")
        index += 1
    return depth


def _parse_typed_name(text):
    found = TYPED_NAME.match(text.strip())
    if not found:
        raise _Malformed("a function type's parameter is no name: %s" % text.strip())
    return found.group(1), found.group(3) or "", found.group(2) is not None


def _parse_function_type(text):
    """A `fun(...)` type as (receiver, parameters, returns); None for any other type."""
    if not text.startswith("fun("):
        return None
    found = _scan_call(text, 4, "\0", "\"'")
    if found is None:
        raise _Malformed("a function type does not close: %s" % text)
    inside, end = found
    typed = [_parse_typed_name(part) for part, _ in inside]
    receiver = bool(typed) and typed[0][0] == "self"
    parameters = tuple(Parameter(name, type_, "", optional) for name, type_, optional in typed[receiver:])
    returned = text[end + 1:].strip()
    returns = ()
    if returned.startswith(":"):
        returns = tuple(_parse_function_return(part) for part in _split_list(returned[1:]))
    return receiver, parameters, returns


def _parse_function_return(text):
    """One of a function type's returns, `type` or LuaLS's named `name: type`, as a Return."""
    named = NAMED_RETURN.match(text.strip())
    return Return(named.group(2), named.group(1), "") if named else Return(text.strip(), "", "")


# Annotation blocks.

@dataclass(frozen=True)
class _Declared:
    name: str
    parent: str
    line: int


@dataclass(frozen=True)
class _Field:
    name: str
    type: str
    line: int


@dataclass(frozen=True)
class _Doc:
    """An annotation block as read. Descriptions are kept by part, joined when a contract is made."""
    description: Tuple[str, ...] = ()
    parameters: Tuple[Tuple[Parameter, Tuple[str, ...]], ...] = ()
    returns: Tuple[Tuple[Return, Tuple[str, ...]], ...] = ()
    fields: Tuple[Tuple[_Field, Tuple[str, ...]], ...] = ()
    declared: Optional[_Declared] = None
    type: str = ""


def _join_text(parts):
    return " ".join(part for part in parts if part)


def _parse_tag(tag, rest, line):
    """One tag as (slot of the block it joins, value, the description it opens)."""
    if tag == "param":
        words = rest.split(None, 1)
        if not words:
            raise _Malformed("@param names no parameter")
        name, optional = (words[0][:-1], True) if words[0].endswith("?") else (words[0], False)
        if name != "..." and not IDENTIFIER.match(name):
            raise _Malformed("@param's name is no identifier: %s" % words[0])
        if len(words) < 2:
            raise _Malformed("@param %s names no type" % name)
        type_, text = _take_tag_type(tag, words[1])
        return "parameters", Parameter(name, type_, "", optional), text
    if tag == "return":
        if not rest:
            raise _Malformed("@return names no type")
        type_, text = _take_tag_type(tag, rest)
        words = text.split(None, 1)
        name = ""
        if words and IDENTIFIER.match(words[0]):
            name, text = words[0], (words[1] if len(words) > 1 else "")
        return "returns", Return(type_, name, ""), text.lstrip("# ")
    if tag == "field":
        words = rest.split(None, 1)
        if not words or not IDENTIFIER.match(words[0].rstrip("?")):
            raise _Malformed("@field names no field")
        if len(words) < 2:
            raise _Malformed("@field %s names no type" % words[0])
        type_, text = _take_tag_type(tag, words[1])
        return "fields", _Field(words[0], type_, line), text
    if tag == "class":
        found = CLASS_TAG.match(rest)
        if not found or (found.group(2) and not found.group(3)):
            raise _Malformed("@class names no class" if not found else "@class %s names no parent after its colon" % found.group(1))
        return "declared", _Declared(found.group(1), (found.group(3) or "").strip(), line), ""
    if not rest:
        raise _Malformed("@type names no type")
    type_, text = _take_tag_type(tag, rest)
    return "type", type_, text


def _parse_doc(file, entries, allowed):
    """An annotation block from its lines, each (line number, text after the comment's marker).
    A line that is no tag continues the tag above it, or the description where there is none."""
    description, slots = [], {"parameters": [], "returns": [], "fields": []}
    single = {"declared": None, "type": ""}
    open_text = description
    for line, text in entries:
        tagged = TAG.match(text)
        if not tagged:
            open_text.append(text.strip())
            continue
        tag, rest = tagged.group(1), tagged.group(2).strip()
        if tag not in allowed:
            raise SourceFault(file, line, "unknown tag @%s (one of %s)" % (tag, ", ".join("@" + name for name in sorted(allowed))))
        try:
            slot, value, opening = _parse_tag(tag, rest, line)
            if slot == "fields":
                _parse_function_type(value.type)
        except _Malformed as malformed:
            raise SourceFault(file, line, str(malformed)) from malformed
        if slot in single:
            single[slot] = value
            open_text = description
            open_text.append(opening)
        else:
            open_text = [opening]
            slots[slot].append((value, open_text))
    return _Doc(
        description=tuple(description),
        parameters=tuple((value, tuple(text)) for value, text in slots["parameters"]),
        returns=tuple((value, tuple(text)) for value, text in slots["returns"]),
        fields=tuple((value, tuple(text)) for value, text in slots["fields"]),
        declared=single["declared"],
        type=single["type"],
    )


def _read_lua_docs(file, lines):
    """Each annotation block of a Lua file, by the index of the line that follows its comments."""
    docs, entries = {}, []
    for index, line in enumerate(lines + [""]):
        doc = DOC_LINE.match(line)
        if doc:
            text = doc.group(1)
            if text.strip().startswith("@") and not text.startswith("@"):
                raise SourceFault(file, index + 1, "a tag follows its dashes directly: ---@%s" % text.strip()[1:])
            entries.append((index + 1, text.strip() if not text.startswith("@") else text))
        elif not PLAIN_COMMENT.match(line):
            if entries:
                docs[index] = _parse_doc(file, entries, LUA_TAGS)
            entries = []
    return docs


def _describe_callable(doc):
    """A block's description, parameters and returns as a contract's fields."""
    if doc is None:
        return {}
    return {
        "description": _join_text(doc.description),
        "parameters": tuple(replace(value, description=_join_text(text)) for value, text in doc.parameters),
        "returns": tuple(replace(value, description=_join_text(text)) for value, text in doc.returns),
    }


# Lua.

def _visibility_of(name, nested=False):
    if name.split(".")[-1].startswith("_"):
        return Visibility.PRIVATE
    return Visibility.NESTED if nested else Visibility.PUBLIC


def _strip_comment(text):
    index = 0
    while index < len(text):
        if text[index] in "\"'":
            index = _skip_string(text, index)
        elif text.startswith("--", index):
            return text[:index]
        else:
            index += 1
    return text


def _read_literal(text):
    """A literal as (value as written, its type), or (None, "") for an expression."""
    if NUMBER.match(text):
        return text, "number"
    if STRING_ONLY.match(text):
        return text, "string"
    if text in ("true", "false"):
        return text, "boolean"
    if text == "nil":
        return text, "nil"
    return None, ""


def _read_values(line, count):
    """The literal of each name an assignment line sets, where it gives one a name."""
    written = _split_list(_strip_comment(line.split("=", 1)[1]).strip())
    if len(written) != count:
        return [(None, "")] * count
    return [_read_literal(value) for value in written]


def _read_arguments(params):
    return tuple(part for part in (name.strip() for name in params.strip()[1:-1].split(",")) if part)


def _read_listed(text, lines, start):
    """The method names a Port.New call lists: its table's strings, or those of the table of this
    file it names; None where neither can be read."""
    arguments = _scan_arguments(text, start, "--", "\"'")
    if not arguments or len(arguments) < 2:
        return None
    listing = arguments[1][0]
    if IDENTIFIER.match(listing):
        opening = re.compile(r"^(?:local\s+)?%s\s*=\s*(?:\{|$)" % re.escape(listing))
        index = next((index for index, line in enumerate(lines) if opening.match(line)), None)
        if index is None:
            return None
        table = "\n".join(lines[index:])
        if "{" not in table:
            return None
        inside = _scan_arguments(table.replace("{", "(", 1).replace("}", ")"), table.index("{") + 1, "--", "\"'")
        listing = "{%s}" % ",".join(part for part, _ in inside or [])
    if not listing.startswith("{"):
        return None
    names = [_read_string(part) for part in _split_list(listing[1:-1])]
    return None if None in names else tuple(names)


def _make_field(file, owner, field, text):
    description = _join_text(text)
    name = field.name.rstrip("?")
    function = _parse_function_type(field.type)
    if function is None:
        return Contract(name, Kind.FIELD, file, field.line, description=description, owner=owner, type=field.type)
    receiver, parameters, returns = function
    return Contract(
        name, Kind.METHOD, file, field.line, description=description, owner=owner, receiver=receiver, type=field.type,
        signature="%s%s%s (%s)" % (owner, ":" if receiver else ".", name, ", ".join(p.name for p in parameters)),
        arguments=tuple(p.name for p in parameters), parameters=parameters, returns=returns,
    )


def _make_class(file, doc, line, kind, table="", fallback="", **more):
    declared = doc.declared if doc else None
    name = declared.name if declared else fallback
    return ClassContract(
        name, kind, file, line, table=table,
        description=_join_text(doc.description) if doc else "",
        parent=declared.parent if declared else "",
        fields=tuple(_make_field(file, name, field, text) for field, text in doc.fields) if doc else (),
        **more,
    )


def _resolve_alias(aliases, target):
    """A target named through a local that holds a dotted name (`engine.X`, `local engine =
    nextbot2.engine`) as the name it is reached by everywhere else."""
    head, dot, rest = target.partition(".")
    return aliases[head] + dot + rest if dot and head in aliases else target


def _make_late(file, line, name, assigned, doc):
    """An alias or a late assignment a `---` block stands above: an export where it is assigned."""
    written = re.sub(r"\s+end\s*$", "", _strip_comment(assigned).strip())
    value, literal_type = _read_literal(written)
    owner = name.rpartition(".")[0]
    return Contract(name, Kind.FIELD if owner else Kind.CONSTANT, file, line, description=_join_text(doc.description),
                    owner=owner, signature=name, type=doc.type or literal_type, value=value,
                    visibility=_visibility_of(name))


def read_lua_source(file, text):
    """A Lua file's contracts and classes. Members are read wherever they are defined; globals
    only after a `module ("name")` line, as they are the module's exports."""
    lines = text.splitlines()
    docs = _read_lua_docs(file, lines)
    offsets = [0]
    for line in lines:
        offsets.append(offsets[-1] + len(line) + 1)
    joined = "\n".join(lines)
    aliases = dict(alias.groups() for alias in map(LOCAL_ALIAS.match, lines) if alias)
    module, contracts, classes = "", [], []
    run_at, run_description = -2, ""

    def describe_assignment(index, doc):
        nonlocal run_at, run_description
        if doc is not None:
            run_description = _join_text(doc.description)
        elif run_at != index - 1:
            run_description = ""
        run_at = index
        return run_description

    def add_assignment(index, names, kind, doc):
        description = describe_assignment(index, doc)
        for name, (value, literal_type) in zip(names, _read_values(lines[index], len(names))):
            contracts.append(Contract(
                name, kind, file, index + 1, description=description, owner=name.rpartition(".")[0], signature=name,
                type=(doc.type if doc else "") or literal_type, value=value, visibility=_visibility_of(name),
            ))

    for index, line in enumerate(lines):
        doc = docs.get(index)
        declared = MODULE_LINE.match(line)
        if declared:
            module = declared.group(1)
            continue
        bound = TABLE_LINE.match(line)
        port = bound and PORT_CALL.search(line, bound.end())
        action = bound and ACTION_CALL.search(line, bound.end())
        if port:
            listed = _read_listed(joined, lines, offsets[index] + port.end())
            classes.append(_make_class(file, doc, index + 1, Kind.PORT, bound.group(1), bound.group(1), listed=listed))
        elif action:
            classes.append(_make_class(file, doc, index + 1, Kind.ACTION, bound.group(1), action.group(1),
                                       registered=action.group(1), base=action.group(2) or ""))
        elif doc is not None and doc.declared:
            if bound:
                classes.append(_make_class(file, doc, index + 1, Kind.CLASS, bound.group(1)))
            else:
                classes.append(_make_class(file, doc, doc.declared.line, Kind.CLASS))
        member = MEMBER_FUNCTION.match(line)
        if member:
            indent, owner, separator, name, params = member.groups()
            contracts.append(Contract(
                "%s.%s" % (owner, name), Kind.METHOD, file, index + 1, owner=owner, receiver=separator == ":",
                signature="%s%s%s %s" % (owner, separator, name, params), arguments=_read_arguments(params),
                visibility=_visibility_of(name, bool(indent)), **_describe_callable(doc),
            ))
            continue
        field = MEMBER_ASSIGNMENT.match(line)
        if field:
            add_assignment(index, re.split(r"\s*,\s*", field.group(1)), Kind.FIELD, doc)
            continue
        late = doc is not None and LATE_ASSIGNMENT.match(line)
        if late and (line[:1].isspace() or line.startswith("if") or late.group(1).count(".") > 1):
            contracts.append(_make_late(file, index + 1, _resolve_alias(aliases, late.group(1)),
                                        line[late.end():], doc))
            continue
        if not module:
            continue
        function = GLOBAL_FUNCTION.match(line)
        if function:
            name, params = function.groups()
            contracts.append(Contract(
                name, Kind.FUNCTION, file, index + 1, signature="%s %s" % (name, params),
                arguments=_read_arguments(params), visibility=_visibility_of(name), **_describe_callable(doc),
            ))
            continue
        assigned = GLOBAL_ASSIGNMENT.match(line)
        if assigned:
            add_assignment(index, re.split(r"\s*,\s*", assigned.group(1)), Kind.CONSTANT, doc)
    closing = docs.get(len(lines))
    if closing is not None and closing.declared:
        classes.append(_make_class(file, closing, closing.declared.line, Kind.CLASS))
    return LuaSource(file, module, tuple(contracts), tuple(classes))


# The console.

def _count_line(text, index):
    return text.count("\n", 0, index) + 1


LUA_BLOCK_OPENS = re.compile(r"\b(?:function|if|do|repeat)\b")
LUA_BLOCK_CLOSES = re.compile(r"\b(?:end|until)\b")


def _join_lua_blocks(parts):
    """A call's arguments with each function body whole: the scanner splits at every comma no
    bracket holds, so a part that opens a block (`function`, `if`, `do`, `repeat`) takes the parts
    after it until its `end` or `until`. Strings and comments open and close nothing."""
    joined, depth = [], 0
    for part in parts:
        if depth > 0:
            joined[-1] += "," + part
        else:
            joined.append(part)
        words = re.sub(r"--[^\n]*", "", re.sub(STRING, "", part))
        depth += len(LUA_BLOCK_OPENS.findall(words)) - len(LUA_BLOCK_CLOSES.findall(words))
    return joined


def _read_console_call(file, text, found):
    call = found.group(1)
    arguments = _join_lua_blocks([part for part, _ in _scan_arguments(text, found.end(), "--", "\"'") or []])
    name = _read_string(arguments[0]) if arguments else None
    if name is None:
        name, arguments = re.match(r'"([^"]+)"', text[found.end():]).group(1), []
    line = _count_line(text, found.start())
    at = HELP_ARGUMENT[call]
    description = (_read_string(arguments[at]) if len(arguments) > at else None) or ""
    if call == "concommand.Add":
        return Contract(name, Kind.COMMAND, file, line, description=description, signature=name)
    default = arguments[1] if len(arguments) > 1 else None
    if default is not None:
        default = _read_string(default) if _read_string(default) is not None else " ".join(default.split())
    return Contract(name, Kind.CONVAR, file, line, description=description, signature=name, value=default,
                    bounds=tuple(arguments[at + 1:at + 3]))


def read_console_contracts(file, text):
    """The console commands and convars a Lua file makes with a literal name, in the order
    written, each once: its help string, a convar's default and range, and for a key of a COMMANDS
    table (registered in a loop) the `---` block above it."""
    found = [(match.start(), _read_console_call(file, text, match)) for match in CONSOLE_CALL.finditer(text)]
    docs = None
    for match in COMMANDS_KEY.finditer(text):
        if docs is None:
            docs = _read_lua_docs(file, text.splitlines())
        line = _count_line(text, match.start())
        doc = docs.get(line - 1)
        found.append((match.start(), Contract(match.group(1), Kind.COMMAND, file, line, signature=match.group(1),
                                              description=_join_text(doc.description) if doc else "")))
    contracts: Dict[str, Contract] = {}
    for _, contract in sorted(found, key=lambda pair: pair[0]):
        contracts.setdefault(contract.name, contract)
    return tuple(contracts.values())


# Rust.

def _read_call_arguments(text):
    """A doc's call arguments as names: those after a `[` are optional and end in `?`."""
    names, optional = [], False
    for part in _split_list(text.replace("[", "\1").replace("]", "")):
        before, marker, after = part.partition("\1")
        optional = optional or (bool(marker) and not before.strip())
        name = (before + after).replace("\1", "").strip()
        if name:
            names.append(name + "?" if optional and not name.endswith("?") else name)
        optional = optional or bool(marker)
    return tuple(names)


def _take_first_line_returns(text):
    """What follows a first line's `->` as (returns, prose): each return's type, a comma where
    another follows; the last takes what is said after it, and a colon opens the prose."""
    returns = []
    while True:
        type_, said = _take_type(text)
        if len(type_) > 1 and type_.endswith(","):
            returns.append(Return(type_[:-1], "", ""))
            text = said
            continue
        if len(type_) > 1 and type_.endswith(":"):
            type_, said = type_[:-1], ":" + said
        if said.startswith(":"):
            return tuple(returns) + (Return(type_, "", ""),), said[1:].strip()
        return tuple(returns) + (Return(type_, "", said),), ""


def _parse_first_line(text):
    """A doc's first line as (fields of the contract, its prose), or None where it begins with no
    Lua call (`table.Name(...)` or `object:Name(...)`)."""
    call = LUA_CALL.match(text)
    if not call:
        return None
    found = _scan_call(text, call.end(), "\0", "\"")
    if not found:
        raise _Unclosed("the call's arguments never close before its tags: %s" % text)
    owner, separator, name = call.groups()
    end = found[1]
    rest = text[end + 1:].strip()
    returns = ()
    if rest.startswith("->"):
        returns, rest = _take_first_line_returns(rest[2:])
    elif rest.startswith(":"):
        rest = rest[1:].strip()
    fields = {
        "name": "%s.%s" % (owner, name), "owner": owner, "receiver": separator == ":",
        "kind": Kind.METHOD if separator == ":" else Kind.FUNCTION, "signature": text[:end + 1],
        "arguments": _read_call_arguments(text[call.end():end]), "returns": returns,
    }
    return fields, rest


def _join_first_line(entries):
    """A doc's lines with its first joined to those it goes on at: a first line that is a Lua
    call and leaves a bracket open runs to the line that closes it, or to the first tag."""
    line, first = entries[0]
    used = 1
    if LUA_CALL.match(first):
        while _count_open(first) > 0 and used < len(entries) and not entries[used][1].startswith("@"):
            first = "%s %s" % (first, entries[used][1])
            used += 1
    return [(line, first)] + entries[used:]


def _make_rust_contract(file, symbol, line, entries):
    """A function's contract from its doc lines: the first the call, then prose, then tags."""
    joined = _join_first_line(entries)
    first_line, first = joined[0]
    try:
        parsed = _parse_first_line(first)
    except _Unclosed as unclosed:
        raise SourceFault(file, first_line, str(unclosed)) from unclosed
    except _Malformed as malformed:
        raise SourceFault(file, first_line, "the call's return %s" % malformed) from malformed
    doc = _parse_doc(file, joined[1:] if parsed else entries, RUST_TAGS)
    described = _describe_callable(doc)
    if parsed is None:
        return Contract(symbol, Kind.FUNCTION, file, line, signature=symbol, **described)
    fields, prose = parsed
    described["description"] = _join_text((prose, described["description"]))
    described["returns"] = fields.pop("returns") + described["returns"]
    return Contract(file=file, line=line, **fields, **described)


@dataclass(frozen=True)
class _RustDoc:
    """A function's doc as written, before it is held to the grammar: the symbol it is defined as,
    its line, and its doc lines, each (line number, text)."""
    symbol: str
    line: int
    entries: Tuple[Tuple[int, str], ...]


def _list_rust_item_docs(text, item):
    """Each item an `item` pattern matches at the start of a line, under a `///` block, with the
    block (attributes between them skipped)."""
    lines = text.splitlines()
    docs: List[_RustDoc] = []
    for index, line in enumerate(lines):
        defined = item.match(line)
        if not defined:
            continue
        entries, above = [], index - 1
        while above >= 0 and (RUST_DOC.match(lines[above]) or RUST_ATTRIBUTE.match(lines[above])):
            doc = RUST_DOC.match(lines[above])
            if doc:
                entries.append((above + 1, doc.group(1).strip()))
            above -= 1
        if entries:
            docs.append(_RustDoc(defined.group(1), index + 1, tuple(entries[::-1])))
    return docs


def _list_rust_struct_docs(text):
    """Each `struct` under a `///` block: the doc of a kind an `impl Act` registers by name."""
    return _list_rust_item_docs(text, RUST_STRUCT)


def _list_doc_lines(text, start, end):
    """The `///` lines between two offsets, each (line number, text): a doc block written inside a
    macro's invocation before its first argument, which the macro hands its function."""
    found, at = [], start
    for line in text[start:end].splitlines():
        doc = RUST_DOC.match(line)
        if doc:
            found.append((_count_line(text, at), doc.group(1).strip()))
        at += len(line) + 1
    return tuple(found)


def _list_rust_docs(text):
    """A Rust file's documented functions in line order: each `fn` under a `///` block, and each
    macro invoked at column 0 whose first argument is the function's name and whose last is its
    doc string, or which holds a `///` block before its first argument."""
    docs = _list_rust_item_docs(text, RUST_FUNCTION)
    for invoked in RUST_MACRO.finditer(text):
        arguments = _scan_arguments(text, invoked.end(), "//", "\"")
        if not arguments or len(arguments) < 2 or not IDENTIFIER.match(arguments[0][0]):
            continue
        inside = _list_doc_lines(text, invoked.end(), arguments[0][1])
        if inside:
            docs.append(_RustDoc(arguments[0][0], _count_line(text, invoked.start()), inside))
            continue
        doc = _read_string(arguments[-1][0])
        if doc is None:
            continue
        entry = (_count_line(text, arguments[-1][1]), doc.strip())
        docs.append(_RustDoc(arguments[0][0], _count_line(text, invoked.start()), (entry,)))
    return sorted(docs, key=lambda doc: doc.line)


def read_rust_source(file, text):
    """A Rust file's documented functions, every one held to the grammar: each `fn` under a `///`
    block, and each macro invoked at column 0 whose first argument is the function's name and
    whose last is its doc string, or which holds a `///` block before its first argument."""
    return RustSource(file, tuple(
        (doc.symbol, _make_rust_contract(file, doc.symbol, doc.line, list(doc.entries))) for doc in _list_rust_docs(text)
    ))


def read_rust_registrations(file, text, table):
    """The rows of one `const TABLE: &[(&CStr, CFunction)]` of a Rust file, in order."""
    opening = re.search(r"const\s+%s\s*:[^=]*=\s*&\[" % re.escape(table), text)
    if not opening:
        raise ReferenceFault("%s: no table %s" % (file, table))
    end = text.index("];", opening.end())
    registrations, after = [], opening.end()
    for row in RUST_TABLE_ENTRY.finditer(text, opening.end(), end):
        conditions = RUST_CFG.findall(text, after, row.start())
        registrations.append(Registration(row.group(1), row.group(2), _count_line(text, row.start()),
                                          conditions[-1] if conditions else ""))
        after = row.end()
    return tuple(registrations)


def _find_crate_file(root, path, registration):
    """The file a `crate::a::b::name` path of a table is defined in, from the repository's root."""
    parts = registration.symbol.split("::")
    crate = Path(path)
    while crate.name != "src" and crate != crate.parent:
        crate = crate.parent
    if parts[0] != "crate" or crate.name != "src":
        raise SourceFault(path, registration.line, "cannot follow %s to its file: not a path from its crate" % registration.symbol)
    module = crate.joinpath(*parts[1:-1])
    for candidate in (module.with_suffix(".rs"), module / "mod.rs"):
        if (root / candidate).is_file():
            return candidate.as_posix()
    raise SourceFault(path, registration.line, "cannot follow %s to its file: no %s.rs" % (registration.symbol, module.as_posix()))


def read_rust_table(root, path, table):
    """A Rust table's contracts under the names Lua calls, each joined to its function's doc,
    which may be in another file of the crate. A function with no doc is a contract with none,
    at its row. Only the functions the table registers are held to the grammar."""
    registrations = read_rust_registrations(path, (root / path).read_text(encoding="utf-8"), table)
    return _join_registrations(root, path, registrations)


def _join_registrations(root, path, registrations):
    """Each registration of a file as a contract under the name Lua calls, joined to its
    function's doc (a `crate::` path followed to its file); one with no doc has none, at its row.
    A name Lua reads as a metamethod (`__gc`) is private."""
    listed: Dict[str, Dict[str, _RustDoc]] = {}

    def find_doc(file, symbol):
        if file not in listed:
            docs = _list_rust_docs((root / file).read_text(encoding="utf-8"))
            listed[file] = {doc.symbol: doc for doc in reversed(docs)}
        return listed[file].get(symbol)

    contracts = []
    for registration in registrations:
        file = path if "::" not in registration.symbol else _find_crate_file(root, path, registration)
        doc = find_doc(file, registration.symbol.split("::")[-1])
        if doc is None:
            found = Contract(registration.name, Kind.FUNCTION, path, registration.line, signature=registration.name)
        else:
            found = _make_rust_contract(file, doc.symbol, doc.line, list(doc.entries))
        contracts.append(replace(found, name=registration.name, visibility=_visibility_of(registration.name),
                                 condition=registration.condition))
    return tuple(contracts)


def _find_const_tables(text):
    """The spans of a file's `const NAME: ... = &[ ... ];` tables, which register by table."""
    spans = []
    for opening in RUST_CONST_TABLE.finditer(text):
        end = text.find("];", opening.end())
        spans.append((opening.start(), len(text) if end < 0 else end))
    return spans


def _describe_rust_field(lines, index):
    """The `//` comment of a field set at a line: the block directly above the statement that
    sets it, or above the one opening the block it is set in (`if let Err(why) = ...`)."""
    def indent_of(line):
        return len(line) - len(line.lstrip())

    def comment_above(at):
        found, above = [], at - 1
        while above >= 0 and RUST_COMMENT.match(lines[above]):
            found.append(RUST_COMMENT.match(lines[above]).group(1).strip())
            above -= 1
        return _join_text(reversed(found)) if found else None

    statements = [index]
    if index >= 1 and lines[index - 1].strip():
        statements.append(index - 1)
        if index >= 2 and lines[index - 2].strip() and indent_of(lines[index - 2]) < indent_of(lines[index]):
            statements.append(index - 2)
    for at in statements:
        said = comment_above(at)
        if said is not None:
            return said
    return ""


class _LoopNames:
    """What a loop registering by name (`set_function(l, &button.press_name(), press)`) is read
    through: the table it walks, and in that table's file the elements, their constructor, the
    method naming each and the helper the method formats the name with. Each step's text is
    Rust's, read as the binding writes it; any step not written so is refused at the call."""

    def __init__(self, root, path, text, registered):
        self.root, self.path, self.text, self.registered = root, path, text, registered
        self.line = _count_line(text, registered.start())
        self.variable, self.method = registered.group(1), registered.group(2)

    def refuse(self, why):
        raise SourceFault(self.path, self.line, "cannot read the name &%s.%s(): %s" % (self.variable, self.method, why))

    def find_loop(self):
        """The `for` whose first binding is the call's variable, nearest above it."""
        loops = [found for found in RUST_FOR.finditer(self.text, 0, self.registered.start())
                 if found.group(1) == self.variable]
        if not loops:
            self.refuse("no `for %s in` loop above it" % self.variable)
        return loops[-1]

    def find_table(self, loop):
        """The table's path: the first SCREAMING_CASE path of what the loop walks, through a `let`."""
        walked = loop.group(2).strip()
        if IDENTIFIER.match(walked):
            bound = list(re.compile(r"\blet\s+%s\s*=\s*([^;]+);" % re.escape(walked)).finditer(self.text, 0, loop.start()))
            walked = bound[-1].group(1) if bound else walked
        path = RUST_TABLE_PATH.search(walked)
        if not path:
            self.refuse("the loop walks no table (%s)" % walked)
        return path.group(1)

    def read_table_file(self, table):
        if "::" not in table:
            return self.path, self.text
        file = _find_crate_file(self.root, self.path, Registration(table, table, self.line))
        return file, (self.root / file).read_text(encoding="utf-8")

    def read_call(self, text, opening, what):
        """The arguments of the call whose `(` the match `opening` ends on."""
        arguments = opening and _scan_arguments(text, opening.end(), "//", '"')
        if arguments is None:
            self.refuse(what)
        return arguments

    def read_string(self, text, what):
        said = _read_string(text.strip())
        if said is None:
            self.refuse("%s is no string literal (%s)" % (what, text.strip()))
        return said

    def list_names(self):
        """Each element's name, in the table's order."""
        table = self.find_table(self.find_loop())
        file, text = self.read_table_file(table)
        name = table.split("::")[-1]
        declared = re.search(r"\bconst\s+%s\s*:\s*\[\s*([A-Za-z_]\w*)\s*;[^\]]*\]\s*=\s*\[([^\]]*)\]" % name, text)
        if not declared:
            self.refuse("%s declares no array %s" % (file, name))
        kind = declared.group(1)
        template = self.read_template(text, file)
        names = []
        for element in [part for part in _split_list(declared.group(2)) if part]:
            made = re.search(r"\bconst\s+%s\s*:\s*%s\s*=\s*([A-Za-z_]\w*)\s*\(" % (re.escape(element), kind), text)
            arguments = self.read_call(text, made, "%s makes no %s %s by a call" % (file, kind, element))
            constructor = made.group(1)
            fields = self.list_parameters(text, constructor, file)
            names.append(template(lambda field: self.read_string(
                arguments[self.index_field(fields, field, constructor)][0], "%s's %s" % (element, field))))
        return names

    def list_parameters(self, text, function, file):
        declared = re.search(r"\bfn\s+%s\s*\(([^)]*)\)" % re.escape(function), text)
        if not declared:
            self.refuse("%s defines no fn %s" % (file, function))
        return [part.split(":")[0].strip() for part in _split_list(declared.group(1)) if part]

    def index_field(self, fields, field, constructor):
        if field not in fields:
            self.refuse("%s takes no %s" % (constructor, field))
        return fields.index(field)

    def read_template(self, text, file):
        """The method as a function of an element's fields: its helper's `format!` with each
        placeholder the method's argument for it, a string literal or a `self.` field."""
        method = re.search(r"\bfn\s+%s\s*\(\s*&self\s*\)[^{]*\{\s*([A-Za-z_]\w*)\s*\(" % re.escape(self.method), text)
        arguments = self.read_call(text, method, "%s's %s is not one call of a helper" % (file, self.method))
        helper = method.group(1)
        parameters = self.list_parameters(text, helper, file)
        body = re.search(r"\bfn\s+%s\s*\([^)]*\)[^{]*\{" % re.escape(helper), text)
        formatted = RUST_FORMAT.search(text, body.end(), text.find("\n}", body.end()))
        if not formatted or len(arguments) != len(parameters):
            self.refuse("%s's %s formats no name from its arguments" % (file, helper))
        said = {}
        for parameter, (argument, _) in zip(parameters, arguments):
            field = re.fullmatch(r"self\.([A-Za-z_]\w*)", argument)
            # a field is read of each element, a literal once
            said[parameter] = (field.group(1),) if field else self.read_string(
                argument, "%s's argument %s" % (self.method, parameter))

        def fill(read_field):
            def place(placeholder):
                value = said.get(placeholder.group(1))
                if value is None:
                    self.refuse("%s's placeholder {%s} is none of its parameters" % (helper, placeholder.group(1)))
                return read_field(value[0]) if isinstance(value, tuple) else value
            return re.sub(r"\{([^{}]*)\}", place, formatted.group(1))
        return fill


def _list_pattern_docs(text):
    """A file's docs whose first line is a call named by a pattern (`engine.Press<X>Button(ply)`),
    each (the pattern as a regular expression of a name, the doc): the doc of every name a loop
    registers that the pattern matches, which no `///` of its own can reach."""
    found = []
    for doc in _list_rust_docs(text):
        call = RUST_PATTERN_CALL.match(doc.entries[0][1])
        if call:
            named = re.match(r"^[A-Za-z_][\w.]*[.:](\w*<\w+>\w*)", call.group(0)).group(1)
            pattern = re.compile("^%s$" % re.sub(r"<\w+>", r"\\w+", named))
            found.append((named, pattern, doc))
    return found


def _make_loop_contract(path, line, name, patterns):
    """A name a loop registers, as a contract: the doc of the first pattern matching it, its
    pattern written as the name, else a contract with no doc, at its call."""
    for named, pattern, doc in patterns:
        if pattern.match(name):
            entries = [(doc.entries[0][0], doc.entries[0][1].replace(named, name, 1))] + list(doc.entries[1:])
            made = _make_rust_contract(path, doc.symbol, doc.line, entries)
            return replace(made, name=name, file=path, line=line, visibility=_visibility_of(name))
    return Contract(name, Kind.FUNCTION, path, line, signature=name, visibility=_visibility_of(name))


def _read_loop_rows(root, path, text):
    """The names a file registers in loops, each ((loop, element, offset), contract): an element's
    names in the order the loop body registers them, element by element. Lua calls a function no
    `///` of which the reader can reach, so each takes the doc whose first line names a pattern it
    matches (`engine.Press<X>Button(ply)`), at its call, or none."""
    rows = []
    patterns = _list_pattern_docs(text)
    for registered in RUST_SET_LOOP_NAME.finditer(text):
        reading = _LoopNames(root, path, text, registered)
        loop = reading.find_loop()
        for index, name in enumerate(reading.list_names()):
            rows.append(((loop.start(), index, registered.start()), _make_loop_contract(path, reading.line, name, patterns)))
    return rows


def _is_row(text, row):
    """Whether a `(c"Name", symbol)` is a row of an array registering a function: it opens an
    element (after `[` or `,`), not a call's arguments, and its symbol is no constant."""
    before = text[:row.start()].rstrip()
    return before.endswith(("[", ",")) and not RUST_CONSTANT_PATH.match(row.group(2))


def _sets_a_global(text, registered):
    """Whether a `set_function` sets a field of a global the statement before it fetched
    (`getfield(l, GLOBALSINDEX, c"player")`), which is that global's and not the table's."""
    return RUST_GLOBAL_FETCH.search(text[:registered.start()]) is not None


def _read_registered_file(root, path, text):
    """One file's names registered one by one, each (key, contract), the key ordering them as
    they are registered: (offset, 0, 0), or a loop's (loop, element, offset)."""
    tables = _find_const_tables(text)
    lines = text.splitlines()
    found, rows = [], []
    for kind in RUST_ACT.finditer(text):
        docs = [doc for doc in _list_rust_struct_docs(text) if doc.symbol == kind.group(1)]
        line = _count_line(text, kind.start(2))
        if docs:
            contract = replace(_make_rust_contract(path, kind.group(1), docs[0].line, list(docs[0].entries)), line=line)
        else:
            contract = Contract(kind.group(2), Kind.FUNCTION, path, line, signature=kind.group(2))
        found.append(((kind.start(2), 0, 0), replace(contract, name=kind.group(2), file=path)))
    for registered in RUST_SET_FUNCTION.finditer(text):
        if _sets_a_global(text, registered):
            continue
        rows.append((registered.start(), Registration(registered.group(1), registered.group(2), _count_line(text, registered.start()))))
    for row in RUST_ROW.finditer(text):
        if _is_row(text, row) and not any(start <= row.start() < end for start, end in tables):
            rows.append((row.start(), Registration(row.group(1), row.group(2), _count_line(text, row.start()))))
    rows.sort(key=lambda pair: pair[0])
    joined = _join_registrations(root, path, [registration for _, registration in rows])
    found.extend(((offset, 0, 0), contract) for (offset, _), contract in zip(rows, joined))
    found.extend(_read_loop_rows(root, path, text))
    for field in RUST_SET_FIELD.finditer(text):
        name, line = field.group(1), _count_line(text, field.start())
        refusal = name == "refused" or name.endswith("Refused")
        found.append(((field.start(), 0, 0), Contract(
            name, Kind.FIELD, path, line, description=_describe_rust_field(lines, line - 1), signature=name,
            visibility=Visibility.PUBLIC if refusal else Visibility.NESTED)))
    return sorted(found, key=lambda pair: pair[0])


def read_rust_registered(root, path):
    """The names a Rust file, or every `.rs` file under a folder, registers one by one: a
    `set_function(l, c"Name", function)` (but one setting a global's field, fetched just before),
    a row `(c"Name", function)` of an array that is no `const` table (but a call's arguments, or a
    row naming a constant), each name a loop registers (`_read_loop_rows`), a kind an `impl Act for T` names (`const NAME: &CStr = c"Name"`, its doc the
    `///` above `struct T`), each joined to its doc; and the fields set by a literal name
    (`setfield(l, at, c"Name")`), their `//` comment their description, a refusal (`refused`,
    `<Name>Refused`) public and any other allowed only (NESTED). In file order."""
    source = root / path
    files = [source] if source.is_file() else sorted(source.rglob("*.rs"))
    contracts = []
    for file in files:
        relative = file.relative_to(root).as_posix()
        contracts.extend(contract for _, contract in _read_registered_file(root, relative, file.read_text(encoding="utf-8")))
    return tuple(contracts)


def read_rust_handle(root, path, name):
    """A handle's methods: the `METHODS` table of the `impl` whose `NAME` is `name`, each row
    joined to its function's doc and named as Lua calls it; a metamethod private."""
    text = (root / path).read_text(encoding="utf-8")
    named = re.search(r'const\s+NAME\s*:[^=]*=\s*c"%s"\s*;' % re.escape(name), text)
    methods = named and RUST_METHODS.search(text, named.end())
    if not methods or text.rfind("impl", 0, methods.start()) > named.start():
        raise ReferenceFault("%s: no handle %s with a METHODS table" % (path, name))
    end = text.index("];", methods.end())
    registrations = [Registration(row.group(1), row.group(2), _count_line(text, row.start()))
                     for row in RUST_TABLE_ENTRY.finditer(text, methods.end(), end)]
    return _join_registrations(root, path, registrations)


# The names alone, as the check compares them with a page's entries.

def _list_definitions(contracts, is_required):
    return tuple(
        Definition(contract.name, contract.signature, contract.description, is_required(contract), contract.line)
        for contract in contracts if contract.visibility is not Visibility.PRIVATE
    )


def read_module_exports(file, text):
    """The exports of a file declaring `module ("name")`, or None for a file that declares none:
    its globals are required of a page, the members of its tables allowed."""
    source = read_lua_source(file, text)
    if not source.module:
        return None
    return Exports(source.module, _list_definitions(source.contracts, lambda contract: not contract.owner))


def read_method_exports(sources, prefix):
    """The members of `prefix` (ENT, BOT, a metatable) that the sources, each (file, text),
    define at column 0."""
    definitions = []
    for file, text in sources:
        members = [contract for contract in read_lua_source(file, text).contracts if contract.owner]
        definitions.extend(_list_definitions(
            members, lambda contract: contract.owner == prefix and contract.visibility is Visibility.PUBLIC))
    return Exports(prefix, tuple(definitions))


def read_rust_exports(file, text, table):
    """The names of one `const TABLE: &[(&CStr, CFunction)]` of a Rust file."""
    rows = read_rust_registrations(file, text, table)
    return Exports(table, tuple(Definition(row.name, row.name, "", True, row.line) for row in rows))


def read_console_exports(sources):
    """The console commands and convars the sources, each (file, text), make with a literal name."""
    names = []
    for file, text in sources:
        names.extend(contract.name for contract in read_console_contracts(file, text))
    return Exports("console", tuple(Definition(name, name, "", True) for name in dict.fromkeys(names)))

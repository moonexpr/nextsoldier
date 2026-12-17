#!/usr/bin/env python3
"""Renders contracts as the reference's Markdown: an entry's description, parameters and returns, and a section's rest."""
# Pure: it is handed contracts (reference_source.py) and gives text. Contracts reach it with their
# names qualified as a page shows them (`nextbot2.world.doors.BlockedTeam`, `ENT.Hop`).
#
#   render_entry   what an `entry` marker becomes: the description, a table headed
#                  `Parameter | Type` (the shape reference_site.py reads types from; its third column,
#                  what each is, only where one is described), the returns
#   render_rest    what a `rest` marker becomes: every function the page placed no entry for, each
#                  under a heading of its own, then one table headed `Name` of the values
#
# Order is the source's: by file and line, and a run on one line as the reader gives it.
from typing import FrozenSet, Iterable, List

from reference_source import Contract, Kind

__all__ = ["render_entry", "render_heading", "render_rest", "render_type"]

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

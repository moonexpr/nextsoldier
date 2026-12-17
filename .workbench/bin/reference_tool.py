#!/usr/bin/env python3
"""The reference's command line: the annotation block to paste, the file-to-page table, a page as the build fills it, the names a Rust file registers."""
# It reads the source through reference_source.py and fills pages as the MkDocs hook does
# (reference_site.py's fill_page), so what it prints is what the build makes. It writes nothing.
#
#   reference_tool.py --stub NAME      the `---` block (`///` for Rust) of an export, as named on a
#                                      page (`nextbot2.world.doors.BlockedTeam`, `ENT:Hop`): what is
#                                      annotated kept, every parameter and return not yet typed `any`
#   reference_tool.py --owners         each source file a section reads, with the pages it feeds
#   reference_tool.py --preview PAGE   a page of docs/reference with its fill markers filled
#   reference_tool.py --names PATH [TABLE]
#                                      the Lua names a Rust file registers, `kind name` a line: a
#                                      table's rows with TABLE, else those registered one by one
#                                      (read_rust_registered), a row under a `#[cfg(...)]` followed
#                                      by it as written; what native/'s cargo test compares
#                                      with the tables the binary registers from
import argparse
import sys
from dataclasses import dataclass
from pathlib import Path
from typing import Dict, List, Tuple

sys.path.insert(0, str(Path(__file__).resolve().parent))
import reference_site  # noqa: E402
from reference_source import Contract, ReferenceFault, read_rust_registered, read_rust_table  # noqa: E402

__all__ = ["Reference", "main", "render_names", "render_stub"]


@dataclass(frozen=True)
class Reference:
    """The pages of a repository and the source their sections read."""
    root: Path

    @property
    def pages(self):
        return self.root / "docs/reference"

    @property
    def sources(self):
        return reference_site.SourceTree(self.root)

    def list_sections(self) -> List[Tuple[str, Tuple[str, Tuple[str, ...]]]]:
        """Each section of each page, as (page, (kind, args)), pages by name."""
        found = []
        for page in sorted(self.pages.rglob("*.md")):
            name = page.relative_to(self.pages).as_posix()
            sections, _ = reference_site.read_page_markers(name, page.read_text(encoding="utf-8").splitlines())
            found.extend((name, (kind, args)) for kind, args, _ in sections if kind != "none")
        return found

    def read_definitions(self, page, kind, args):
        try:
            return self.sources.read_definitions(kind, args)
        except ReferenceFault as fault:
            raise ReferenceFault("%s: %s" % (page, fault)) from fault

    def find_contracts(self, name) -> List[Contract]:
        """Every definition of a name some section exports, each place once, by file and line."""
        wanted = name.replace(":", ".")
        found = {}
        for page, (kind, args) in self.list_sections():
            for contract in self.read_definitions(page, kind, args):
                if contract.name == wanted:
                    found[(contract.file, contract.line)] = contract
        return [found[place] for place in sorted(found)]

    def map_owners(self) -> Dict[str, List[str]]:
        """Each source file a section reads, with the pages whose sections read it."""
        owners: Dict[str, set] = {}
        for page, (kind, args) in self.list_sections():
            files = {contract.file for contract in self.read_definitions(page, kind, args)}
            if kind == "module":
                files.add(args[-1])
            for file in files:
                owners.setdefault(file, set()).add(page)
        return {file: sorted(pages) for file, pages in sorted(owners.items())}

    def preview_page(self, page):
        """A page with its fill markers filled, named from docs/reference or from the root."""
        path = next((p for p in (self.pages / page, self.root / page) if p.is_file()), None)
        if path is None:
            raise ReferenceFault("no page %s under %s" % (page, self.pages))
        name = path.resolve().relative_to(self.pages.resolve()).as_posix()
        return reference_site.fill_page(name, path.read_text(encoding="utf-8"), self.sources)


def _join_said(*parts):
    return " ".join(part for part in parts if part)


def _list_stub_tags(contract):
    """A contract's tags as (tag, text): its parameters by the code's names, then its returns."""
    tagged = {parameter.name: parameter for parameter in contract.parameters}
    arguments = contract.arguments if contract.arguments is not None else tuple(tagged)
    tags = []
    for argument in arguments:
        name = argument.rstrip("?")
        parameter = tagged.get(name)
        if parameter is None:
            tags.append(("param", "%s any" % argument))
        else:
            tags.append(("param", _join_said(name + ("?" if parameter.optional else ""), parameter.type,
                                             parameter.description)))
    for returned in contract.returns or ():
        tags.append(("return", _join_said(returned.type, returned.name, returned.description)))
    if not contract.returns:
        tags.append(("return", "any"))
    return tags


def render_stub(contract: Contract) -> str:
    """The annotation block of a contract as its source writes it, `///` for Rust."""
    tags = _list_stub_tags(contract)
    if contract.file.endswith(".rs"):
        call = contract.signature if contract.arguments is not None else "%s()" % contract.name
        first = "/// %s" % _join_said(call + (":" if contract.description else ""), contract.description)
        return "\n".join([first] + ["/// @%s %s" % tag for tag in tags]) + "\n"
    return "\n".join(["--- %s" % contract.description] + ["---@%s %s" % tag for tag in tags]) + "\n"


def render_names(root, path, table=None):
    """The names a Rust file registers, `kind name` a line, in the order it registers them."""
    if table is None:
        contracts = read_rust_registered(root, path)
    else:
        contracts = read_rust_table(root, path, table)
    return "".join("%s %s%s\n" % (contract.kind.value, contract.name,
                                   " cfg(%s)" % contract.condition if contract.condition else "")
                   for contract in contracts)


def main(argv):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--root", type=Path, default=Path(__file__).resolve().parents[2])
    action = parser.add_mutually_exclusive_group(required=True)
    action.add_argument("--stub", metavar="NAME")
    action.add_argument("--owners", action="store_true")
    action.add_argument("--preview", metavar="PAGE")
    action.add_argument("--names", nargs="+", metavar=("PATH", "TABLE"))
    options = parser.parse_args(argv)
    if options.names and len(options.names) > 2:
        parser.error("--names takes a PATH and at most one TABLE")
    reference = Reference(options.root)
    try:
        if options.stub:
            found = reference.find_contracts(options.stub)
            if not found:
                raise ReferenceFault("no section of the reference exports %s" % options.stub)
            for contract in found:
                if len(found) > 1:
                    print("%s %s:%d" % ("//" if contract.file.endswith(".rs") else "--", contract.file, contract.line))
                else:
                    print("%s:%d" % (contract.file, contract.line), file=sys.stderr)
                sys.stdout.write(render_stub(contract))
        elif options.names:
            sys.stdout.write(render_names(options.root, *options.names))
        elif options.owners:
            for file, pages in reference.map_owners().items():
                print("%s: %s" % (file, ", ".join(pages)))
        else:
            sys.stdout.write(reference.preview_page(options.preview))
    except ReferenceFault as fault:
        print("reference_tool: %s" % fault, file=sys.stderr)
        return 2
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))

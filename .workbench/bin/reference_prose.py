#!/usr/bin/env python3
"""Lints the reference's prose, the source's descriptions and docs/reference's own text, for the writing profile's mechanics."""
# Decision D5 holds all documentation prose to the PROMPTER's writing profile (the
# `my-writing-style` skill; docs/api-authoring-plan.md, section 2.7). This lint checks what a
# pattern can, each a Pattern:
#
#   contraction        `don't`, `it's`, `they'll`, `I'm`... (a possessive `bot's` is none)
#   spaced-dash        an em or en dash with a space beside it, or ` -- ` in a dash's role
#   not-but            "not X but Y" within one sentence
#   banned-word        the corporate words of BANNED_WORDS
#   question-mark      `?` in prose
#   exclamation-mark   `!` in prose
#   no-full-stop       an export's description that does not end with a full stop
#
# It cannot check register: whether a sentence is formal and complete, whether a paragraph makes
# one move, whether a word is the PROMPTER's. Those are a reader's to judge (the pilot, D-01, is
# the calibration), and a page this lint passes may still be out of voice.
#
# Prose is read from two places. In docs/reference, every page's paragraphs, less fenced blocks,
# inline code, HTML comments (the reference markers among them), link targets, bare URLs and an
# admonition's `!!! kind` marker. The pages are wrapped by hand, so a paragraph's lines are read as
# one text, and a "not ... but" or a dash split across a line break is found at the line its text
# begins on; a blank line, a fence, a comment, a list item, a heading or a table row ends one. In the source, the description, parameter and return text of
# every export a page's section reads (reference_tool.Reference), each place once; a contract with
# no description is the check's to report, not this lint's. A finding names its file and line: a
# page's line, or the line of the export in the source.
#
# Two kinds of text are not the author's prose and are left alone. Text in double quotes, straight
# or curly, is quoted from elsewhere (a Hammer flag's name, "NPCs Can't"). A console variable's or a
# command's help string, the text a `CreateConVar` or `concommand.Add` call hands the console, is
# not among the prose section 2.7 governs; a `COMMANDS` key's `---` block is, and is linted.
#
#   reference_prose.py            every finding, then the counts by pattern; exits 1 on any
#   reference_prose.py --counts   the counts alone
import argparse
import re
import sys
from collections import Counter
from dataclasses import dataclass
from enum import Enum
from pathlib import Path
from typing import List

sys.path.insert(0, str(Path(__file__).resolve().parent))
import reference_check as rc  # noqa: E402
from reference_source import ClassContract, Contract, Kind, ReferenceFault  # noqa: E402
from reference_tool import Reference  # noqa: E402

__all__ = ["BANNED_WORDS", "Finding", "Pattern", "is_help_string", "lint_contract", "lint_page", "lint_prose", "main"]

BANNED_WORDS = ("leverage", "delve", "circle back", "synergy", "utilize", "seamless", "streamline", "empower",
                "holistic", "paradigm", "game-changer")


class Pattern(Enum):
    CONTRACTION = "contraction"
    SPACED_DASH = "spaced-dash"
    NOT_BUT = "not-but"
    BANNED_WORD = "banned-word"
    QUESTION_MARK = "question-mark"
    EXCLAMATION_MARK = "exclamation-mark"
    NO_FULL_STOP = "no-full-stop"


APOSTROPHE = "['\u2019]"
# `n't`, `'re`, `'ve`, `'ll` and `'d` are contractions after any word (`should've`, `bots'll`); `'s` is one
# only after a pronoun or a wh-word (`it's`, `how's`), since after a noun it is a possessive.
CONTRACTION = re.compile(
    r"\b(?:[A-Za-z]+n{a}t|I{a}m|[A-Za-z]+{a}(?:re|ve|ll|d)"
    r"|(?:he|she|it|that|there|here|what|who|where|when|why|how|let){a}s)\b"
    .format(a=APOSTROPHE), re.IGNORECASE)
SPACED_DASH = re.compile(r"\s[\u2014\u2013]|[\u2014\u2013]\s|\s--\s")
NOT_BUT = re.compile(r"\bnot\b[^.;:?!]*?\bbut\b", re.IGNORECASE)
BANNED = re.compile(r"\b(?:%s)\w*" % "|".join(re.escape(word) for word in BANNED_WORDS), re.IGNORECASE)
PROSE_PATTERNS = (
    (Pattern.CONTRACTION, CONTRACTION),
    (Pattern.SPACED_DASH, SPACED_DASH),
    (Pattern.NOT_BUT, NOT_BUT),
    (Pattern.BANNED_WORD, BANNED),
    (Pattern.QUESTION_MARK, re.compile(r"\?")),
    (Pattern.EXCLAMATION_MARK, re.compile(r"!")),
)

INLINE_CODE = re.compile(r"(`+)(?:(?!\1).)+?\1", re.DOTALL)  # a span may wrap
HTML_COMMENT = re.compile(r"<!--.*?-->")
LINK_TARGET = re.compile(r"\]\([^)]*\)")
IMAGE = re.compile(r"!\[")
URL = re.compile(r"<?https?://[^\s>)]+>?")
ADMONITION = re.compile(r"^\s*(?:!!!|\?\?\?)\+?\s*[\w-]*")
CODE_STANDIN = "code"
# A straight quote opens a quotation only where no word comes before it and closes one only where none comes after it,
# so an inch mark (`5"`) neither opens nor closes one and an unpaired quote hides none of the prose after it.
QUOTATION = re.compile(r'(?<!\w)"[^"]*?"(?!\w)|\u201c[^\u201d]*\u201d')
QUOTE_STANDIN = "quoted"
# The line a convar's or a command's help string is handed to the console on.
HELP_CALL = re.compile(r"\b(?:concommand\.Add|CreateConVar|CreateClientConVar)\s*\(")
# A line that begins a block of its own (a list item, a heading, a table row, a quote) ends the paragraph before it;
# a heading or a table row is a block of one line.
BLOCK_START = re.compile(r"^\s*(?:[-*+]\s|\d+[.)]\s|#|\||>)")
SINGLE_LINE_BLOCK = re.compile(r"^\s*(?:#|\|)")


@dataclass(frozen=True)
class Finding:
    """One place where prose breaks a pattern: the file, its line, and the text that broke it."""
    file: str
    line: int
    pattern: Pattern
    excerpt: str

    def __str__(self):
        return "%s:%d: %s: %s" % (self.file, self.line, self.pattern.value, self.excerpt)


def _blank(regex, standin, text):
    """Text with each match of regex made standin, the match's line breaks kept so lines still count."""
    return regex.sub(lambda match: standin + "\n" * match.group(0).count("\n"), text)


def _strip_code(text):
    """Prose as a reader meets it: inline code a neutral word, links and URLs gone, line breaks kept."""
    text = _blank(INLINE_CODE, CODE_STANDIN, text)
    text = _blank(LINK_TARGET, "]", text)
    text = _blank(IMAGE, "[", text)
    return _blank(URL, "", text)


def _matches(text):
    """Each (Pattern, excerpt, offset) a piece of prose breaks, the offset that of its first visible character;
    quoted text is not the author's."""
    prose = _blank(QUOTATION, QUOTE_STANDIN, _strip_code(text))
    found = []
    for pattern, regex in PROSE_PATTERNS:
        for match in regex.finditer(prose):
            matched = match.group(0)
            offset = match.start() + len(matched) - len(matched.lstrip())
            found.append((pattern, " ".join(matched.split()), prose.count("\n", 0, offset)))
    return found


def lint_prose(text) -> List[tuple]:
    """Each (Pattern, excerpt) a piece of prose breaks, inline code and links left out."""
    return [(pattern, excerpt) for pattern, excerpt, _ in _matches(text)]


def _lint_paragraph(file, paragraph) -> List[Finding]:
    """The findings of a paragraph's lines read as one text, each at the line its text begins on."""
    if not paragraph:
        return []
    text = "\n".join(line for _, line in paragraph)
    return [Finding(file, paragraph[breaks][0], pattern, excerpt) for pattern, excerpt, breaks in _matches(text)]


def lint_page(file, text) -> List[Finding]:
    """The findings of a page's own text, a paragraph's wrapped lines read together: fenced blocks,
    comments and admonition markers left out, each ending a paragraph."""
    findings = []
    paragraph = []
    fenced = commented = False

    def flush():
        findings.extend(_lint_paragraph(file, paragraph))
        paragraph.clear()

    for number, line in enumerate(text.splitlines(), start=1):
        if rc.FENCE.match(line):
            flush()
            fenced = not fenced
            continue
        if fenced:
            continue
        if commented:
            if "-->" not in line:
                continue
            line, commented = line.split("-->", 1)[1], False
        line = HTML_COMMENT.sub("", line)
        if "<!--" in line:
            line, commented = line.split("<!--", 1)[0], True
        if ADMONITION.match(line):
            flush()
            line = ADMONITION.sub("", line)
        if not line.strip():
            flush()
            continue
        if BLOCK_START.match(line):
            flush()
        paragraph.append((number, line))
        if SINGLE_LINE_BLOCK.match(line) or commented:
            flush()
    flush()
    return findings


def lint_contract(contract) -> List[Finding]:
    """The findings of an export's description, parameters and returns, at the export's line; a
    class's own, then each of its fields' at the field's line."""
    findings = _lint_described(contract)
    for field in getattr(contract, "fields", ()):
        findings.extend(lint_contract(field))
    return findings


def _lint_described(contract) -> List[Finding]:
    if not contract.description:
        return []
    texts = [contract.description]
    texts.extend(parameter.description for parameter in getattr(contract, "parameters", ()))
    texts.extend(returned.description for returned in getattr(contract, "returns", ()))
    findings = [Finding(contract.file, contract.line, pattern, "%s: %s" % (contract.name, excerpt))
                for text in texts if text for pattern, excerpt in lint_prose(text)]
    if not _strip_code(contract.description).rstrip().endswith("."):
        findings.append(Finding(contract.file, contract.line, Pattern.NO_FULL_STOP, contract.name))
    return findings


def _collect_contracts(reference):
    """Every contract a section of the reference reads, each place and name once, in file order."""
    found = {}
    for page, (kind, args) in reference.list_sections():
        for contract in reference.read_definitions(page, kind, args):
            if isinstance(contract, (Contract, ClassContract)):
                found.setdefault((contract.file, contract.line, contract.name), contract)
    return [found[key] for key in sorted(found)]


def is_help_string(contract, source_line) -> bool:
    """Whether a contract's description is a help string: a convar or a command made by the console
    call on its own line, `source_line`, which a `COMMANDS` key's line is not."""
    return contract.kind in (Kind.COMMAND, Kind.CONVAR) and HELP_CALL.search(source_line) is not None


def lint_tree(root) -> List[Finding]:
    """The findings of a repository: its pages' text, then its exports' descriptions, help strings left out."""
    reference = Reference(root)
    findings = []
    for page in sorted(reference.pages.rglob("*.md")):
        findings.extend(lint_page(page.relative_to(root).as_posix(), page.read_text(encoding="utf-8")))
    sources = {}
    for contract in _collect_contracts(reference):
        if contract.kind in (Kind.COMMAND, Kind.CONVAR):
            if contract.file not in sources:
                sources[contract.file] = Path(root, contract.file).read_text(encoding="utf-8").splitlines()
            if is_help_string(contract, sources[contract.file][contract.line - 1]):
                continue
        findings.extend(lint_contract(contract))
    return findings


def main(argv):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--root", type=Path, default=Path(__file__).resolve().parents[2])
    parser.add_argument("--counts", action="store_true", help="print the counts by pattern alone")
    options = parser.parse_args(argv)
    try:
        findings = lint_tree(options.root)
    except ReferenceFault as fault:
        print("reference_prose: %s" % fault, file=sys.stderr)
        return 2
    if not options.counts:
        for finding in findings:
            print(finding)
    counts = Counter(finding.pattern for finding in findings)
    for pattern in Pattern:
        print("%s %d" % (pattern.value, counts[pattern]))
    print("total %d" % len(findings))
    return 1 if findings else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))

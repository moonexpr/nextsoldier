#!/usr/bin/env python3
"""Tests of reference_prose.py: one case per pattern of the D5 lint, and what it leaves alone as code."""
import contextlib
import io
import tempfile
import unittest
from pathlib import Path

import reference_prose as rp
from reference_source import ClassContract, Contract, Kind, Parameter, Return


def _patterns(findings):
    return [finding.pattern for finding in findings]


def _lint_line(line):
    return _patterns(rp.lint_page("page.md", line + "\n"))


class Patterns(unittest.TestCase):
    def test_a_contraction_is_found(self):
        self.assertEqual(_lint_line("The bot doesn't walk."), [rp.Pattern.CONTRACTION])
        self.assertEqual(_lint_line("It’s the door it waits for."), [rp.Pattern.CONTRACTION])
        self.assertEqual(_lint_line("They'll wait, and we've seen it."), [rp.Pattern.CONTRACTION] * 2)

    def test_a_modal_or_noun_contraction_is_found(self):
        self.assertEqual(_lint_line("It should've walked."), [rp.Pattern.CONTRACTION])
        self.assertEqual(_lint_line("The bots'll wait, and the door'd open."), [rp.Pattern.CONTRACTION] * 2)
        self.assertEqual(_lint_line("Bots're slow."), [rp.Pattern.CONTRACTION])

    def test_a_wh_word_contraction_is_found(self):
        self.assertEqual(_lint_line("How's it walk."), [rp.Pattern.CONTRACTION])
        self.assertEqual(_lint_line("Why's it wait, and when's it go."), [rp.Pattern.CONTRACTION] * 2)

    def test_a_possessive_is_no_contraction(self):
        self.assertEqual(_lint_line("The bot's path is the engine's own."), [])
        self.assertEqual(_lint_line("The bots' paths are O'Donnell's."), [])

    def test_a_spaced_em_dash_is_found(self):
        self.assertEqual(_lint_line("The path — once laid — is kept."), [rp.Pattern.SPACED_DASH] * 2)
        self.assertEqual(_lint_line("The path -- once laid -- is kept."), [rp.Pattern.SPACED_DASH] * 2)

    def test_a_closed_em_dash_is_kept(self):
        self.assertEqual(_lint_line("The path—once laid—is kept."), [])

    def test_not_x_but_y_is_found(self):
        self.assertEqual(_lint_line("It is not a door but a wall."), [rp.Pattern.NOT_BUT])

    def test_not_and_but_in_two_sentences_are_kept(self):
        self.assertEqual(_lint_line("It is not a door. But it opens."), [])

    def test_a_banned_word_is_found(self):
        self.assertEqual(_lint_line("Bots leverage the mesh to delve into rooms."), [rp.Pattern.BANNED_WORD] * 2)
        self.assertEqual(_lint_line("We circle back to it."), [rp.Pattern.BANNED_WORD])

    def test_a_question_mark_in_prose_is_found(self):
        self.assertEqual(_lint_line("Which door does it open?"), [rp.Pattern.QUESTION_MARK])

    def test_an_exclamation_mark_in_prose_is_found(self):
        self.assertEqual(_lint_line("It walks!"), [rp.Pattern.EXCLAMATION_MARK])

    def test_a_description_with_no_full_stop_is_found(self):
        contract = Contract("fix.doors.Open", Kind.FUNCTION, "lua/fix/doors.lua", 3, description="Opens the door")
        self.assertEqual(_patterns(rp.lint_contract(contract)), [rp.Pattern.NO_FULL_STOP])

    def test_a_description_ending_in_a_full_stop_is_kept(self):
        contract = Contract("fix.doors.Open", Kind.FUNCTION, "lua/fix/doors.lua", 3,
                            description="Opens the door, as `door:Fire (\"Open\")` does.")
        self.assertEqual(rp.lint_contract(contract), [])

    def test_an_undescribed_contract_is_the_checks_to_report(self):
        contract = Contract("fix.doors.Open", Kind.FUNCTION, "lua/fix/doors.lua", 3)
        self.assertEqual(rp.lint_contract(contract), [])


class Code(unittest.TestCase):
    def test_inline_code_is_not_prose(self):
        self.assertEqual(_lint_line("Call `ok ? a : b` and `x != y`, `don't`, `-- note`."), [])

    def test_a_fenced_block_is_not_prose(self):
        page = "Before.\n\n```lua\nif not ok then return \"don't!\" end -- why?\n```\n\nAfter.\n"
        self.assertEqual(rp.lint_page("page.md", page), [])

    def test_markers_links_and_admonitions_are_not_prose(self):
        page = ('<!-- reference: module fix.doors lua/fix/doors.lua -->\n'
                '!!! warning "Stub"\n'
                "See [the page](https://example.com/a?b=1#c) and ![a picture](p.png).\n"
                "<!--\nwhy? because!\n-->\n")
        self.assertEqual(rp.lint_page("page.md", page), [])

    def test_quoted_text_is_not_the_authors_prose(self):
        self.assertEqual(_lint_line('`func_door`\'s spawnflag "NPCs Can\'t".'), [])
        self.assertEqual(_lint_line("The spawnflag \u201cNPCs Can\u2019t\u201d, and the call \"Why?\"."), [])

    def test_prose_beside_a_quotation_is_still_linted(self):
        self.assertEqual(_lint_line('It isn\'t "Use Opens".'), [rp.Pattern.CONTRACTION])

    def test_a_quotation_wrapped_across_lines_is_not_prose(self):
        self.assertEqual(rp.lint_page("page.md", 'The flag "NPCs\nCan\'t" is kept.\nIt isn\'t.\n'),
                         [rp.Finding("page.md", 3, rp.Pattern.CONTRACTION, "isn't")])

    def test_an_inch_mark_opens_no_quotation(self):
        self.assertEqual(_lint_line('The plate is 5" wide. It isn\'t large, the "Big" one is.'),
                         [rp.Pattern.CONTRACTION])

    def test_a_quote_left_open_hides_none_of_the_prose_after_it(self):
        self.assertEqual(_lint_line('The flag "Use Opens is set. It isn\'t large.'), [rp.Pattern.CONTRACTION])

    def test_a_quotation_ends_at_a_quote_closing_a_word(self):
        self.assertEqual(_lint_line('The flag "Use 5"x6" Opens" is set. It isn\'t large.'), [rp.Pattern.CONTRACTION])

class Wrapped(unittest.TestCase):
    def _found(self, page):
        return [(f.line, f.pattern) for f in rp.lint_page("page.md", page)]

    def test_not_x_but_y_wrapped_across_lines_is_found_at_its_first_line(self):
        self.assertEqual(self._found("Intro.\n\nIt is not a door\nbut a wall.\n"), [(3, rp.Pattern.NOT_BUT)])

    def test_a_spaced_dash_at_a_line_break_is_found(self):
        self.assertEqual(self._found("The path\u2014\nonce laid is kept.\n"), [(1, rp.Pattern.SPACED_DASH)])
        self.assertEqual(self._found("The path\n\u2014once laid is kept.\n"), [(2, rp.Pattern.SPACED_DASH)])

    def test_inline_code_wrapped_across_lines_is_not_prose(self):
        self.assertEqual(self._found("Call `ok ?\na : b` now.\n"), [])

    def test_a_finding_on_a_continuation_line_names_that_line(self):
        self.assertEqual(self._found("The bot walks\nand it isn't slow.\n"), [(2, rp.Pattern.CONTRACTION)])

    def test_paragraphs_list_items_headings_and_rows_are_not_joined(self):
        page = ("It is not a door.\n\nbut a wall.\n"
                "- not a door\n- but a wall\n"
                "# not a door\nbut a wall.\n"
                "| not a door |\n| but a wall |\n")
        self.assertEqual(self._found(page), [])

    def test_a_list_items_continuation_is_joined(self):
        self.assertEqual(self._found("- It is not a door\n  but a wall.\n"), [(1, rp.Pattern.NOT_BUT)])

    def test_a_fence_or_comment_ends_a_paragraph(self):
        self.assertEqual(self._found("It is not a door\n```\nx\n```\nbut a wall.\n"), [])
        self.assertEqual(self._found("It is not a door\n<!-- reference: rest x -->\nbut a wall.\n"), [])

    def test_a_finding_names_its_line(self):
        findings = rp.lint_page("page.md", "Fine.\n\n```\nwhy?\n```\nIt isn't.\n")
        self.assertEqual([(f.file, f.line, f.pattern) for f in findings], [("page.md", 6, rp.Pattern.CONTRACTION)])


class Contracts(unittest.TestCase):
    def test_parameters_and_returns_are_prose(self):
        contract = Contract(
            "fix.doors.Open", Kind.FUNCTION, "lua/fix/doors.lua", 3, description="Opens it.",
            parameters=(Parameter("door", "Entity", "The door, isn't it.", False),),
            returns=(Return("boolean", "open", "Whether it opened?"),),
        )
        self.assertEqual(_patterns(rp.lint_contract(contract)), [rp.Pattern.CONTRACTION, rp.Pattern.QUESTION_MARK])

    def test_a_class_and_its_fields_are_prose(self):
        contract = ClassContract(
            "fix.Door", Kind.CLASS, "lua/fix/door.lua", 2, description="A door.",
            fields=(
                Contract("open", Kind.FIELD, "lua/fix/door.lua", 3, description="Whether it's open.", owner="fix.Door"),
                Contract("Shut", Kind.METHOD, "lua/fix/door.lua", 4, description="Shuts it", owner="fix.Door"),
            ),
        )
        findings = rp.lint_contract(contract)
        self.assertEqual([(f.line, f.pattern) for f in findings],
                         [(3, rp.Pattern.CONTRACTION), (4, rp.Pattern.NO_FULL_STOP)])

    def test_a_class_with_no_description_still_has_its_fields_linted(self):
        contract = ClassContract(
            "fix.Door", Kind.CLASS, "lua/fix/door.lua", 2,
            fields=(Contract("open", Kind.FIELD, "lua/fix/door.lua", 3, description="Whether it isn't shut.", owner="fix.Door"),),
        )
        self.assertEqual(_patterns(rp.lint_contract(contract)), [rp.Pattern.CONTRACTION])


FILES = {
    "lua/fix/doors.lua": (
        'module ("fix.doors")\n\n'
        "--- Opens it\n---@param door Entity The door.\nfunction Open (door) end\n\n"
        "--- Shuts it.\nfunction Shut (door) end\n"
    ),
    "docs/reference/doors.md": (
        "# fix.doors\n\nIt's the doors' page.\n\n"
        "<!-- reference: module fix.doors lua/fix/doors.lua -->\n\n"
        "### `fix.doors.Open (door)`\n<!-- reference: entry fix.doors.Open -->\n\n"
        "<!-- reference: rest fix.doors -->\n"
    ),
}


class Main(unittest.TestCase):
    def _run(self, files, *argv):
        with tempfile.TemporaryDirectory() as root:
            for name, text in files.items():
                path = Path(root, name)
                path.parent.mkdir(parents=True, exist_ok=True)
                path.write_text(text, encoding="utf-8")
            out = io.StringIO()
            with contextlib.redirect_stdout(out):
                code = rp.main(["--root", root, *argv])
            return code, out.getvalue()

    def test_the_tree_is_linted_and_counted_by_pattern(self):
        code, out = self._run(FILES)
        self.assertEqual(code, 1)
        self.assertIn("docs/reference/doors.md:3: contraction: It's", out)
        self.assertIn("lua/fix/doors.lua:5: no-full-stop: fix.doors.Open", out)
        self.assertIn("contraction 1", out)
        self.assertIn("no-full-stop 1", out)
        self.assertIn("question-mark 0", out)

    def test_a_clean_tree_passes(self):
        files = dict(FILES)
        files["lua/fix/doors.lua"] = files["lua/fix/doors.lua"].replace("Opens it\n", "Opens it.\n")
        files["docs/reference/doors.md"] = files["docs/reference/doors.md"].replace("It's", "It is")
        code, out = self._run(files)
        self.assertEqual(code, 0, out)

    def test_a_console_help_string_is_not_linted(self):
        # Section 2.7 names no help string among the prose it governs: a convar's or a command's help
        # is the console's text. A COMMANDS key's `---` block is a source description, and is linted.
        files = dict(FILES)
        files["lua/fix/console.lua"] = (
            'CreateConVar ("fix_draw", "0", FCVAR_NONE, "Draws it")\n'
            'concommand.Add ("fix_dump", function () end, nil, "Dumps what isn\'t drawn")\n\n'
            "COMMANDS = {}\n\n--- Selects it\nfunction COMMANDS.fix_select (ply) end\n"
        )
        files["docs/reference/console.md"] = "# Console\n\n<!-- reference: console lua -->\n"
        code, out = self._run(files)
        self.assertNotIn("fix_draw", out)
        self.assertNotIn("fix_dump", out)
        self.assertIn("lua/fix/console.lua:7: no-full-stop: fix_select", out)

    def test_counts_alone(self):
        code, out = self._run(FILES, "--counts")
        self.assertEqual(code, 1)
        self.assertNotIn("doors.md:3", out)
        self.assertIn("contraction 1", out)


if __name__ == "__main__":
    unittest.main()

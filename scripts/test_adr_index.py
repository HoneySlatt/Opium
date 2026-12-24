"""Tests of scripts/adr-index.py: an ADR still in force is never amended by another, and a
supersession is named by both sides.

    python3 -I -m unittest discover -s scripts -p 'test_*.py'
"""

import importlib.util
import io
import tempfile
import unittest
from pathlib import Path
from unittest import mock

SCRIPT = Path(__file__).resolve().parent / "adr-index.py"
spec = importlib.util.spec_from_file_location("adr_index", SCRIPT)
adr_index = importlib.util.module_from_spec(spec)
spec.loader.exec_module(adr_index)


def read(statuses):
    """ADRs that hold these statuses, by number; their relations; what the check says of them."""
    with tempfile.TemporaryDirectory(prefix="adr-index-test-") as folder:
        adrs = []
        for number, status in statuses.items():
            path = Path(folder) / f"{number}-one.md"
            path.write_text(f"# {number}. One\n\n- Status: {status}\n- Date: 2026-12-24\n", encoding="utf-8")
            adrs.append(adr_index.Adr(path))
    problems = []
    relations = adr_index.relations_of(adrs, problems)
    return adrs, relations, problems


def problems_of(statuses):
    return read(statuses)[2]


class Relations(unittest.TestCase):
    def test_an_adr_in_force_amended_by_another_is_refused(self):
        for statuses in (
            {"0001": "Accepted", "0002": "Accepted; amends [0001](0001-one.md)"},
            {"0001": "Accepted; amended by [0002](0002-one.md)", "0002": "Accepted"},
        ):
            problems = problems_of(statuses)
            self.assertEqual(len(problems), 1, problems)
            self.assertIn("0001 is amended by 0002", problems[0])

    def test_a_superseded_adr_may_have_been_amended(self):
        self.assertEqual(problems_of({
            "0001": "Superseded by [0003](0003-one.md)",
            "0002": "Accepted; amends [0001](0001-one.md)",
            "0003": "Accepted; supersedes [0001](0001-one.md)",
        }), [])

    def test_a_supersession_named_by_one_side_is_refused(self):
        problems = problems_of({"0001": "Accepted", "0002": "Accepted; supersedes [0001](0001-one.md)"})
        self.assertEqual(problems, ["0001's status does not say that 0002 supersedes it"])

    def test_a_supersession_only_the_older_one_names_is_refused(self):
        problems = problems_of({"0001": "Superseded by [0002](0002-one.md)", "0002": "Accepted"})
        self.assertEqual(problems, ["0002's status does not say that it supersedes 0001"])

    def test_an_adr_that_does_not_exist_is_refused(self):
        problems = problems_of({"0001": "Accepted; supersedes in part [0009](0009-one.md)"})
        self.assertEqual(problems, ["0001's status names 0009, which does not exist"])

    def test_the_index_shows_what_an_adr_supersedes(self):
        adrs, relations, _ = read({
            "0001": "Superseded by [0002](0002-one.md)",
            "0002": "Accepted; supersedes [0001](0001-one.md)",
        })
        self.assertEqual(adr_index.index_status(adrs[1], relations["0002"]), "Accepted; supersedes 0001")

    def test_the_index_names_each_adr_that_supersedes_once(self):
        for status, said in (
            ("[0002](0002-one.md) and [0003](0003-one.md)", "Superseded by 0002 and 0003"),
            ("[0002](0002-one.md), [0003](0003-one.md) and [0004](0004-one.md)",
             "Superseded by 0002, 0003 and 0004"),
            ("[0002](0002-one.md) for the engine", "Superseded by 0002 for the engine"),
        ):
            later = {f"000{n}": "Accepted; supersedes [0001](0001-one.md)" for n in (2, 3, 4) if f"000{n}" in status}
            adrs, relations, problems = read({"0001": f"Superseded by {status}", **later})
            self.assertEqual(problems, [])
            self.assertEqual(adr_index.index_status(adrs[0], relations["0001"]), said)


class Run(unittest.TestCase):
    """The whole script on a folder of its own."""

    def setUp(self):
        folder = tempfile.TemporaryDirectory(prefix="adr-index-test-")
        self.addCleanup(folder.cleanup)
        self.folder = Path(folder.name)
        (self.folder / "README.md").write_text(f"Before.\n\n{adr_index.INDEX_HEADER}\nAfter.\n", encoding="utf-8")
        self.adr("0001-one.md", "Accepted")

    def adr(self, name, status):
        (self.folder / name).write_text(
            f"# {name[:4]}. Title {name[:4]}\n\n- Status: {status}\n- Date: 2026-12-24\n", encoding="utf-8")

    def readme(self):
        return (self.folder / "README.md").read_text(encoding="utf-8")

    def test_a_stale_index_is_refused_until_it_is_written(self):
        before = self.readme()
        problems = adr_index.run(self.folder, write=False)
        self.assertEqual(len(problems), 1, problems)
        self.assertIn("is not the one the ADRs give", problems[0])
        self.assertEqual(self.readme(), before)
        self.assertEqual(adr_index.run(self.folder, write=True), [])
        self.assertEqual(self.readme(), before.replace(
            adr_index.INDEX_HEADER, adr_index.INDEX_HEADER + "| [0001](0001-one.md) | Title 0001 | Accepted |\n"))
        self.assertEqual(adr_index.run(self.folder, write=False), [])

    def test_a_number_taken_twice_and_a_file_named_otherwise_are_refused(self):
        self.adr("0001-two.md", "Accepted")
        self.adr("0002_three.md", "Accepted")
        problems = adr_index.run(self.folder, write=True)
        self.assertEqual(len(problems), 2, problems)
        self.assertTrue(problems[0].startswith("0001-two.md: 0001-one.md has its number"), problems)
        self.assertTrue(problems[1].startswith("0002_three.md: not named"), problems)

    def test_a_status_that_starts_with_no_word_is_named(self):
        self.adr("0002-two.md", "[0001](0001-one.md)")
        with self.assertRaisesRegex(SystemExit, "0002-two.md: its status"):
            adr_index.run(self.folder, write=False)

    def test_the_command_fails_on_a_problem_and_passes_without(self):
        with mock.patch.object(adr_index, "ADR_DIRECTORY", self.folder), \
             mock.patch.object(adr_index.sys, "stderr", io.StringIO()):
            for arguments, status in (([], 1), (["--write"], 0), ([], 0)):
                with mock.patch.object(adr_index.sys, "argv", ["adr-index.py", *arguments]):
                    with self.assertRaises(SystemExit) as ended:
                        adr_index.main()
                self.assertEqual(ended.exception.code, status, arguments)


if __name__ == "__main__":
    unittest.main()

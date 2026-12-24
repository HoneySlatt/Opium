"""Tests of scripts/adr-index.py: an ADR still in force is never amended by another, and a
supersession is named by both sides.

    python3 -I -m unittest discover -s scripts -p 'test_*.py'
"""

import importlib.util
import tempfile
import unittest
from pathlib import Path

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

    def test_the_index_names_each_adr_that_supersedes_once(self):
        for status, said in (
            ("[0002](0002-one.md) and [0003](0003-one.md)", "Superseded by 0002, and 0003"),
            ("[0002](0002-one.md), [0003](0003-one.md) and [0004](0004-one.md)",
             "Superseded by 0002, and 0003 and 0004"),
            ("[0002](0002-one.md) for the engine and [0003](0003-one.md)",
             "Superseded by 0002 for the engine, and 0003"),
        ):
            later = {f"000{n}": "Accepted; supersedes [0001](0001-one.md)" for n in (2, 3, 4) if f"000{n}" in status}
            adrs, relations, problems = read({"0001": f"Superseded by {status}", **later})
            self.assertEqual(problems, [])
            self.assertEqual(adr_index.index_status(adrs[0], relations["0001"]), said)


if __name__ == "__main__":
    unittest.main()

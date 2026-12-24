"""Tests of scripts/changelog.py, on Python's standard library alone: its merge keeps every entry
CHANGELOG.md held, and refuses, changing nothing, what it could not place.

    python3 -I -m unittest discover -s scripts -p 'test_*.py'
"""

import importlib.util
import io
import re
import shutil
import tempfile
import unittest
from pathlib import Path
from unittest import mock

SCRIPTS = Path(__file__).resolve().parent
ROOT = SCRIPTS.parent


def load(name, file):
    """The script `file` as a module, loaded by its path: the scripts are no package, and
    `python3 -I` puts none of their folders on the path."""
    spec = importlib.util.spec_from_file_location(name, SCRIPTS / file)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


changelog = load("changelog", "changelog.py")


def entries(text):
    """Each list item of `text`, its continuation lines with it."""
    found, current = [], None
    for line in text.splitlines():
        if line.startswith("- "):
            current = [line]
            found.append(current)
        elif current is not None and line.startswith("  "):
            current.append(line)
        else:
            current = None
    return ["\n".join(lines) for lines in found]


def section_of(text, heading):
    """The first section of `text` under `### heading`, its last newlines left out."""
    after = text.split(f"### {heading}\n", 1)[1]
    return re.split(r"^##", after, maxsplit=1, flags=re.MULTILINE)[0].rstrip()


class Merge(unittest.TestCase):
    def setUp(self):
        self.root = Path(tempfile.mkdtemp(prefix="changelog-test-"))
        self.addCleanup(shutil.rmtree, self.root)
        (self.root / "changelog.d").mkdir()
        shutil.copy(ROOT / "CHANGELOG.md", self.root / "CHANGELOG.md")
        shutil.copy(ROOT / "changelog.d" / "README.md", self.root / "changelog.d" / "README.md")

    def changelog(self):
        return (self.root / "CHANGELOG.md").read_text(encoding="utf-8")

    def fragment(self, name, text):
        (self.root / "changelog.d" / name).write_text(text, encoding="utf-8")

    def left(self):
        return sorted(path.name for path in (self.root / "changelog.d").iterdir())

    def test_a_merge_into_todays_changelog_keeps_every_old_entry(self):
        old = self.changelog()
        self.fragment("fixed-a-crash-at-start.md", "- A crash at start no longer happens.\n")
        self.fragment("added-a-new-thing.md", "- A new thing, with a line\n  that goes on.\n")
        self.assertEqual(changelog.run(self.root, merge_them=True), [])
        new = self.changelog()
        for entry in entries(old):
            self.assertIn(entry, new)
        # A new entry goes at the end of its section, after the old ones.
        for heading, entry in (
            ("Added", "- A new thing, with a line\n  that goes on."),
            ("Fixed", "- A crash at start no longer happens."),
        ):
            section = section_of(new, heading)
            self.assertTrue(section.endswith(entry), section)
        self.assertEqual(self.left(), ["README.md"])
        # Merged again, with no fragment, it changes nothing.
        self.assertEqual(changelog.run(self.root, merge_them=True), [])
        self.assertEqual(self.changelog(), new)
        self.assertEqual(changelog.run(self.root, merge_them=False), [])

    def test_text_outside_the_sections_is_refused_and_nothing_changes(self):
        text = "# Changelog\n\n## [Unreleased]\n\nA paragraph of its own.\n\n### Added\n\n- One.\n"
        (self.root / "CHANGELOG.md").write_text(text, encoding="utf-8")
        self.fragment("added-two.md", "- Two.\n")
        problems = changelog.run(self.root, merge_them=True)
        self.assertEqual(len(problems), 1, problems)
        self.assertIn("outside its `###` sections", problems[0])
        self.assertIn("A paragraph of its own.", problems[0])
        self.assertEqual(self.changelog(), text)
        self.assertEqual(self.left(), ["README.md", "added-two.md"])
        # The check finds it before a release does.
        self.assertEqual(changelog.run(self.root, merge_them=False), problems)

    def test_entries_before_any_section_are_refused(self):
        # As CHANGELOG.md was before its entries were given their section.
        text = "# Changelog\n\n## [Unreleased]\n\n- An entry of no section.\n"
        (self.root / "CHANGELOG.md").write_text(text, encoding="utf-8")
        self.fragment("fixed-x.md", "- X.\n")
        problems = changelog.run(self.root, merge_them=True)
        self.assertIn("An entry of no section.", problems[0])
        self.assertEqual(self.changelog(), text)

    def test_a_changelog_without_unreleased_is_refused_and_nothing_changes(self):
        text = "# Changelog\n\n## [0.1] - 2027-01-01\n\n### Added\n\n- One.\n"
        (self.root / "CHANGELOG.md").write_text(text, encoding="utf-8")
        self.fragment("added-two.md", "- Two.\n")
        problems = changelog.run(self.root, merge_them=True)
        self.assertEqual(len(problems), 1, problems)
        self.assertIn("no `## [Unreleased]` heading", problems[0])
        self.assertEqual(self.changelog(), text)
        self.assertEqual(self.left(), ["README.md", "added-two.md"])

    def test_releases_below_unreleased_are_kept_whole(self):
        text = (
            "# Changelog\n\n## [Unreleased]\n\n### Fixed\n\n- Three.\n\n"
            "## [0.1] - 2027-01-01\n\nA release's own words.\n\n### Added\n\n- One.\n"
        )
        (self.root / "CHANGELOG.md").write_text(text, encoding="utf-8")
        self.fragment("added-two.md", "- Two.\n")
        self.assertEqual(changelog.run(self.root, merge_them=True), [])
        new = self.changelog()
        self.assertTrue(new.endswith("## [0.1] - 2027-01-01\n\nA release's own words.\n\n### Added\n\n- One.\n"), new)
        unreleased = new[: new.index("## [0.1]")]
        self.assertLess(unreleased.index("### Added\n\n- Two."), unreleased.index("### Fixed\n\n- Three."))

    def test_a_write_that_fails_leaves_the_changelog_and_the_fragments(self):
        old = self.changelog()
        self.fragment("added-two.md", "- Two.\n")
        with mock.patch.object(changelog.os, "replace", side_effect=OSError("the disk is full")):
            problems = changelog.run(self.root, merge_them=True)
        self.assertEqual(len(problems), 1, problems)
        self.assertIn("the disk is full", problems[0])
        self.assertEqual(self.changelog(), old)
        self.assertEqual(self.left(), ["README.md", "added-two.md"])
        self.assertEqual([path.name for path in self.root.glob(".*partial")], [])

    def test_a_malformed_fragment_is_named_and_nothing_merged(self):
        old = self.changelog()
        self.fragment("added-two.md", "- Two.\n")
        self.fragment("notes.md", "- Loose.\n")
        (self.root / "changelog.d" / "fixed-bytes.md").write_bytes(b"- \xff\n")
        problems = changelog.run(self.root, merge_them=True)
        self.assertEqual(len(problems), 2, problems)
        self.assertTrue(any(problem.startswith("fixed-bytes.md: cannot be read") for problem in problems), problems)
        self.assertTrue(any(problem.startswith("notes.md: not named") for problem in problems), problems)
        self.assertEqual(self.changelog(), old)


    def test_what_a_merge_would_leave_out_or_break_is_refused(self):
        for name, text, said in (
            ("fixed-x.txt", "- X.\n", "not named"),
            ("added-x.md", "X, no list.\n", "its entries are a list"),
            ("added-x.md", "- X.\n\n## More\n", "holds a heading"),
            ("added-x.md", "- X ([ADR-0001](../docs/adr/0001-x.md)).\n", "holds a relative link"),
        ):
            self.fragment(name, text)
            for merge_them in (False, True):
                problems = changelog.run(self.root, merge_them=merge_them)
                self.assertEqual(len(problems), 1, problems)
                self.assertIn(said, problems[0])
            (self.root / "changelog.d" / name).unlink()
        (self.root / "changelog.d" / "more").mkdir()
        self.assertEqual(len(changelog.run(self.root, merge_them=False)), 1)

    def test_two_sections_of_one_name_are_joined(self):
        text = "# Changelog\n\n## [Unreleased]\n\n### Fixed\n\n- One.\n\n### Fixed\n\n- Two.\n"
        merged = changelog.merge(text, [])
        self.assertEqual(entries(merged), ["- One.", "- Two."])
        self.assertEqual(merged.count("### Fixed"), 1)

    def test_the_merge_is_on_the_disk_before_it_takes_the_changelogs_place(self):
        self.fragment("added-two.md", "- Two.\n")
        steps = []
        replace = changelog.os.replace
        with mock.patch.object(changelog.os, "fsync", side_effect=lambda file: steps.append("flushed")), \
             mock.patch.object(changelog.os, "replace", side_effect=lambda a, b: (steps.append("renamed"), replace(a, b))):
            self.assertEqual(changelog.run(self.root, merge_them=True), [])
        self.assertEqual(steps, ["flushed", "renamed"])

    def test_a_merge_that_would_lose_a_line_is_refused(self):
        with mock.patch.object(changelog, "SECTION", re.compile("^### (Added)\n()", re.MULTILINE)):
            with self.assertRaisesRegex(changelog.Refused, "would lose a line"):
                changelog.merge("# Changelog\n\n## [Unreleased]\n\n### Added\n\n- One.\n", [])

    def test_the_command_fails_on_a_problem_and_passes_without(self):
        with mock.patch.object(changelog, "ROOT", self.root), \
             mock.patch.object(changelog.sys, "argv", ["changelog.py"]), \
             mock.patch.object(changelog.sys, "stderr", io.StringIO()):
            for status in (0, 1):
                with self.assertRaises(SystemExit) as ended:
                    changelog.main()
                self.assertEqual(ended.exception.code, status)
                self.fragment("loose.md", "- X.\n")


if __name__ == "__main__":
    unittest.main()

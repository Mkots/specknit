"""Attack merge-partitions.py with small reports, without building the workspace."""
import json
import runpy
import tempfile
import unittest
import uuid
import xml.etree.ElementTree as ET
from pathlib import Path

merge = runpy.run_path(str(Path(__file__).with_name("merge-partitions.py")))["main"]
ELSEWHERE = '<skipped message="Skipped: test is in a different partition"/>'
OUTCOMES = ["", "<failure/>", "<flakyFailure/>", '<skipped message="Skipped: test is ignored"/>', "", ""]


class Merge(unittest.TestCase):
    def setUp(self):
        temporary = tempfile.TemporaryDirectory()
        self.addCleanup(temporary.cleanup)
        self.root = Path(temporary.name) / "parts"
        self.output = Path(temporary.name) / "output"
        for part in range(3):
            run = str(uuid.uuid4())
            path = self.root / f"results-{part + 1}"
            (path / ".specknit/runs").mkdir(parents=True)
            (path / "target/nextest/default").mkdir(parents=True)
            (path / f".specknit/runs/{run}.json").write_text(json.dumps({"schemaVersion": 1, "commit": "head"}))
            cases = "".join(
                f'<testcase name="t{number}">{outcome if number % 3 == part else ELSEWHERE}</testcase>'
                for number, outcome in enumerate(OUTCOMES)
            )
            self.junit(path).write_text(
                f'<testsuites uuid="{run}" timestamp="2027-01-0{3 - part}T00:00:00Z" tests="7" skipped="4" failures="0" errors="0">'
                '<testsuite name="@setup-script:s" tests="1"><testcase name="s"/></testsuite>'
                f'<testsuite name="lib" tests="6" skipped="4" failures="0" errors="0">{cases}</testsuite></testsuites>'
            )

    def junit(self, path):
        return path / "target/nextest/default/junit.xml"

    def merge(self, count=3):
        merge(self.root, count, "head", self.output)

    def refused(self, count=3):
        with self.assertRaises((ValueError, OSError, KeyError, ET.ParseError)):
            self.merge(count)
        self.assertFalse(self.output.exists(), "a refused result was written")

    def test_keeps_every_outcome_once(self):
        self.merge()
        report = ET.parse(self.junit(self.output)).getroot()
        suite = report.findall("testsuite")[1]
        children = [[child.tag for child in case] for case in suite]
        self.assertEqual(children, [[], ["failure"], ["flakyFailure"], ["skipped"], [], []])
        self.assertNotIn("different partition", self.junit(self.output).read_text())
        self.assertEqual((suite.get("tests"), suite.get("skipped"), suite.get("failures")), ("6", "1", "1"))
        self.assertEqual((report.get("tests"), report.get("skipped"), report.get("failures")), ("7", "1", "1"))
        self.assertEqual(report.get("timestamp"), "2027-01-01T00:00:00Z")
        runs = [file.stem for file in (self.output / ".specknit/runs").iterdir()]
        self.assertEqual(runs, [report.get("uuid")])

    def test_missing_part(self):
        (self.root / "results-2").rename(self.root.parent / "lost")
        self.refused()
        # Also if the workflow expects too few.
        self.refused(2)

    def test_same_part_twice(self):
        first, second = (self.junit(self.root / f"results-{part}") for part in (1, 2))
        own = ET.parse(second).getroot().get("uuid")
        other = ET.parse(first).getroot().get("uuid")
        second.write_text(first.read_text().replace(other, own))
        self.refused()

    def test_bad_parts(self):
        path = self.root / "results-2"
        fingerprint = next((path / ".specknit/runs").iterdir())
        report = self.junit(path)
        for file, old, new in [
            (fingerprint, "head", "old"),
            (fingerprint, '"head"', '"head", "workingTree": "x"'),
            (fingerprint, '"schemaVersion": 1', '"schemaVersion": 2'),
            (report, f'<testcase name="t0">{ELSEWHERE}</testcase>', ""),
            (report, f'<testcase name="t0">{ELSEWHERE}</testcase>', '<testcase name="t0"/>'),
            (report, '<testcase name="t4"></testcase>', f'<testcase name="t4">{ELSEWHERE}</testcase>'),
            (report, '<testcase name="t4"></testcase>', '<testcase name="t4"/><testcase name="t4"/>'),
            (report, '<testcase name="s"/>', '<testcase name="s"><failure/></testcase>'),
            (report, 'uuid="', 'uuid="0'),
            (report, "</testsuites>", ""),
        ]:
            with self.subTest(old=old, new=new):
                original = file.read_text()
                self.assertIn(old, original)
                file.write_text(original.replace(old, new, 1))
                self.refused()
                file.write_text(original)
        self.merge()

    def test_fingerprint_of_another_run(self):
        fingerprint = next((self.root / "results-1/.specknit/runs").iterdir())
        fingerprint.rename(fingerprint.with_name(f"{uuid.uuid4()}.json"))
        self.refused()


if __name__ == "__main__":
    unittest.main()

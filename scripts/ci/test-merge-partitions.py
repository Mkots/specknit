"""Attack merge-partitions.py with small reports, without building the workspace."""
import json
import runpy
import shutil
import tempfile
import unittest
import uuid
import xml.etree.ElementTree as ET
from pathlib import Path

merge = runpy.run_path(str(Path(__file__).with_name("merge-partitions.py")))["main"]
ELSEWHERE = '<skipped message="Skipped: test is in a different partition"/>'
OUTCOMES = ["", "<failure/>", "<flakyFailure/>", '<skipped message="Skipped: test is ignored"/>', "", ""]


class Parts(unittest.TestCase):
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
            self.collect(path, run, [number for number in range(len(OUTCOMES)) if number % 3 == part])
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

    def collect(self, path, run, numbers):
        """Evidence of these tests. Only t0 and the passing attempt of t2 verify a requirement."""
        evidence = path / "target/specknit/evidence" / run
        evidence.mkdir(parents=True)
        files = ""
        for number in numbers:
            outcome = OUTCOMES[number]
            for attempt in range(1, 1 + ("skipped" not in outcome) + ("flaky" in outcome)):
                # The same names in each part
                own = evidence / f"random{number // 3}{attempt}"
                own.mkdir()
                (own / "attempt").write_text(
                    f"NEXTEST_RUN_ID={run}\nNEXTEST_BINARY_ID=lib\nNEXTEST_TEST_NAME=t{number}\n"
                    f"NEXTEST_ATTEMPT={attempt}\nNEXTEST_STRESS_CURRENT=none\n"
                )
                if (number, attempt) in {(0, 1), (2, 2)}:
                    (own / "coverage.json").write_text(json.dumps({"type": "llvm.coverage.json.export", "data": [number]}))
                    files += f"lib\tt{number}\t{attempt}\t/src/lib.rs\n"
        (evidence / "files").write_text(files)

    def evidence(self, part):
        return next((self.root / f"results-{part}/target/specknit/evidence").iterdir())

    def junit(self, path):
        return path / "target/nextest/default/junit.xml"

    def merge(self, count=3):
        merge(self.root, count, "head", self.output)

    def refused(self, count=3):
        with self.assertRaises((ValueError, OSError, KeyError, TypeError, ET.ParseError)):
            self.merge(count)
        self.assertFalse(self.output.exists(), "a refused result was written")


class Merge(Parts):
    def test_keeps_every_outcome_once(self):
        self.merge()
        report = ET.parse(self.junit(self.output)).getroot()
        suite = report.findall("testsuite")[1]
        children = [[child.tag for child in case if child.tag != "properties"] for case in suite]
        self.assertEqual(children, [[], ["failure"], ["flakyFailure"], ["skipped"], [], []])
        self.assertNotIn("different partition", self.junit(self.output).read_text())
        self.assertEqual((suite.get("tests"), suite.get("skipped"), suite.get("failures")), ("6", "1", "1"))
        self.assertEqual((report.get("tests"), report.get("skipped"), report.get("failures")), ("7", "1", "1"))
        self.assertEqual(report.get("timestamp"), "2027-01-01T00:00:00Z")
        runs = {file.stem for file in (self.output / ".specknit/runs").iterdir()}
        self.assertEqual(runs, {self.evidence(part).name for part in (1, 2, 3)})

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


class Evidence(Parts):
    def test_keeps_the_run_of_each_attempt(self):
        runs = [self.evidence(part).name for part in (1, 2, 3)]
        self.merge()
        report = ET.parse(self.junit(self.output)).getroot()
        self.assertEqual(report.get("uuid"), runs[0])
        for number, case in enumerate(report.findall("testsuite")[1]):
            origin = case.find("properties/property[@name='specknit.run']")
            # t3 is ignored, so no run has it.
            self.assertEqual(None if origin is None else origin.get("value"), None if number == 3 else runs[number % 3])
        found = {}
        merged = self.output / "target/specknit/evidence"
        self.assertEqual([path.name for path in merged.iterdir()], [runs[0]])
        for path in (merged / runs[0]).iterdir():
            values = dict(line.split("=", 1) for line in (path / "attempt").read_text().splitlines())
            self.assertEqual(values["NEXTEST_RUN_ID"], runs[0])
            coverage = path / "coverage.json"
            found[values["NEXTEST_TEST_NAME"], values["NEXTEST_ATTEMPT"]] = (
                values["ORIGINAL_RUN_ID"], json.loads(coverage.read_text())["data"] if coverage.exists() else None)
        self.assertEqual(found, {
            ("t0", "1"): (runs[0], [0]),
            ("t1", "1"): (runs[1], None),
            ("t2", "1"): (runs[2], None),
            ("t2", "2"): (runs[2], [2]),
            ("t4", "1"): (runs[1], None),
            ("t5", "1"): (runs[2], None),
        })

    def test_missing_or_surplus_evidence(self):
        first, third = self.evidence(1), self.evidence(3)
        for path in [first / "random01", first / "random01/attempt", first / "random01/coverage.json", first / "files",
                     third / "random01", third / "random02", first]:
            with self.subTest(missing=path.name):
                lost = self.root.parent / "lost"
                path.rename(lost)
                self.refused()
                lost.rename(path)
        # Of another part, and of a second run in the same one
        for target in [first / "random12", first.with_name(str(uuid.uuid4()))]:
            with self.subTest(surplus=target.name):
                shutil.copytree(third / "random11", target)
                self.refused()
                shutil.rmtree(target)
        self.merge()

    def test_wrong_attribution(self):
        attempt = self.evidence(3) / "random02/attempt"
        coverage = self.evidence(1) / "random01/coverage.json"
        for file, old, new in [
            (attempt, self.evidence(3).name, self.evidence(1).name),
            (attempt, "BINARY_ID=lib", "BINARY_ID=bin"),
            (attempt, "TEST_NAME=t2", "TEST_NAME=t1"),
            (attempt, "ATTEMPT=2", "ATTEMPT=1"),
            (attempt, "ATTEMPT=2", "ATTEMPT=3"),
            (attempt, "ATTEMPT=2", "ATTEMPT=x"),
            (attempt, "NEXTEST_ATTEMPT=2\n", ""),
            (attempt, "CURRENT=none", "CURRENT=1"),
            (self.evidence(1) / "files", "t0", "t3"),
            (coverage, "llvm.", "other."),
            (coverage, "}", ""),
        ]:
            with self.subTest(old=old, new=new):
                original = file.read_text()
                self.assertIn(old, original)
                file.write_text(original.replace(old, new, 1))
                self.refused()
                file.write_text(original)
        self.merge()

    def test_report_with_other_retries(self):
        report = self.junit(self.root / "results-3")
        report.write_text(report.read_text().replace("<flakyFailure/>", ""))
        self.refused()


if __name__ == "__main__":
    unittest.main()

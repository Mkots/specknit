"""Exercise the offline nextest comparison without building the workspace."""
import json
import runpy
import tempfile
import unittest
import uuid
from pathlib import Path

validate = runpy.run_path(str(Path(__file__).with_name("compare-partitions.py")))["main"]


class Partitions(unittest.TestCase):
    def setUp(self):
        temporary = tempfile.TemporaryDirectory()
        self.addCleanup(temporary.cleanup)
        self.root = Path(temporary.name) / "parts"
        self.root.mkdir()
        for job, sizes in [("build", [1, 2, 3]), ("reuse", [2, 3])]:
            for size in sizes:
                for index in range(1, size + 1):
                    self.write(job, index, size)

    def write(self, job, index, size):
        path = self.root / f"{job}-{index}-{size}"
        path.mkdir()
        run = str(uuid.uuid4())
        (path / "identity").write_text(f"{job} {index}/{size} head")
        (path / f"{run}.json").write_text(json.dumps({"commit": "head"}))
        outcomes = ["", "<failure/>", "<flakyFailure/>", "<skipped/>"]
        cases = ""
        for number, outcome in enumerate(outcomes):
            if number % size != index - 1:
                outcome = "<skipped/>"
            cases += f'<testcase name="{number}">{outcome}</testcase>'
        (path / "junit.xml").write_text(
            f'<testsuites uuid="{run}"><testsuite name="lib">{cases}</testsuite></testsuites>'
        )

    def test_matching_failures_retries_and_skips(self):
        validate(self.root, "head")

    def test_missing_shard(self):
        (self.root / "reuse-2-3").rename(self.root.parent / "excluded")
        with self.assertRaises(KeyError):
            validate(self.root, "head")

    def test_bad_inputs(self):
        path = self.root / "build-1-2"
        for filename, old, new in [
            ("identity", "head", "old"),
            ("*.json", "head", "old"),
            ("junit.xml", "<skipped/>", ""),
            ("junit.xml", "<flakyFailure/>", ""),
            ("junit.xml", '<testcase name="0"></testcase>', ""),
        ]:
            with self.subTest(filename=filename, old=old):
                file = next(path.glob(filename))
                original = file.read_text()
                file.write_text(original.replace(old, new, 1))
                with self.assertRaises(ValueError):
                    validate(self.root, "head")
                file.write_text(original)


if __name__ == "__main__":
    unittest.main()

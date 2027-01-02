"""Join the nextest reports and the execution evidence of one commit, if together they are one complete run.

Usage: GITHUB_SHA=... merge-partitions.py DIRECTORY COUNT
DIRECTORY holds a directory for each part, as the job `test` uploads it. Run it in the
root of the workspace: it writes the report, the fingerprints and the evidence that
`specknit verify` reads.

The result has the ID of the first run, because a report of nextest has only one. The run that an
attempt is really from stays in the property `specknit.run` of its test and in the line
`ORIGINAL_RUN_ID` of its evidence, and `.specknit/runs/` has the fingerprint of each run.
"""
# [impl:scale/fr-011#1]
import json
import os
import shutil
import sys
import uuid
import xml.etree.ElementTree as ET
from pathlib import Path

ELSEWHERE = "Skipped: test is in a different partition"
REPORT = "target/nextest/default/junit.xml"
RUNS = ".specknit/runs"
EVIDENCE = "target/specknit/evidence"


def require(condition, message):
    if not condition:
        raise ValueError(message)


def read(directory, commit):
    report = ET.parse(directory / REPORT).getroot()
    run = str(uuid.UUID(report.attrib["uuid"]))
    runs = list((directory / RUNS).iterdir())
    require([file.name for file in runs] == [f"{run}.json"], f"no single fingerprint of {run} in {directory}")
    fingerprint = json.loads(runs[0].read_text())
    require(fingerprint.get("commit") == commit and not fingerprint.get("workingTree"),
            f"{directory} is not about a clean {commit}")
    cases = {}
    for suite in report.findall("testsuite"):
        name = suite.attrib["name"]
        if name.startswith("@setup-script:"):
            for case in suite.findall("testcase"):
                require(all(case.find(tag) is None for tag in ("failure", "error")), f"{name} failed in {directory}")
            continue
        for case in suite.findall("testcase"):
            key = name, case.attrib["name"]
            require(key not in cases, f"{key} is twice in {directory}")
            cases[key] = case
    require(cases, f"no tests in {directory}")
    return run, fingerprint, report, cases, evidence(directory, run, cases)


# [impl:scale/fr-012#1]
def evidence(directory, run, cases):
    """The directory and the lines of each attempt. They have to be the attempts of this part, and no others."""
    runs = list((directory / EVIDENCE).iterdir())
    require([path.name for path in runs] == [run], f"no evidence of only the run {run} in {directory}")
    found = {}
    for path in sorted(path for path in runs[0].iterdir() if path.is_dir()):
        lines = (path / "attempt").read_text(encoding="utf-8").splitlines()
        values = dict(line.split("=", 1) for line in lines)
        require(values["NEXTEST_RUN_ID"] == run, f"{path} is of the run {values['NEXTEST_RUN_ID']}")
        require(values["NEXTEST_STRESS_CURRENT"] == "none", f"{path} is of a stress run")
        key = values["NEXTEST_BINARY_ID"], values["NEXTEST_TEST_NAME"], int(values["NEXTEST_ATTEMPT"])
        require(key not in found, f"the evidence of {key} is twice in {directory}")
        found[key] = path, lines
    expected = {(*key, number) for key, case in cases.items() for number in range(1, attempts(case) + 1)}
    require(found.keys() == expected, f"{directory} has other attempts in its evidence than in its report: "
                                      f"{sorted(found.keys() ^ expected)[:5]}")
    # What `specknit coverage-files` asked for, see scripts/evidence/collect.sh.
    wanted = {tuple(line.split("\t")[:3]) for line in (runs[0] / "files").read_text(encoding="utf-8").splitlines()}
    for binary, test, number in wanted:
        path, _ = found[binary, test, int(number)]
        coverage = json.loads((path / "coverage.json").read_text(encoding="utf-8"))
        require(coverage["type"] == "llvm.coverage.json.export", f"no coverage in {path}")
    return found


def attempts(case):
    """How often nextest ran the test."""
    if case.find("skipped") is not None:
        return 0
    return 1 + sum(child.tag in {"flakyFailure", "flakyError", "rerunFailure", "rerunError"} for child in case)


def elsewhere(case):
    skipped = case.find("skipped")
    return skipped is not None and skipped.get("message") == ELSEWHERE


def join(parts):
    """Put the results of all parts into the report of the first one."""
    _, fingerprint, report, inventory, _ = parts[0]
    require(len({run for run, *_ in parts}) == len(parts), "a run is there twice")
    chosen = {}
    for run, other, _, cases, _ in parts:
        require(other == fingerprint, f"{run} has another fingerprint")
        require(cases.keys() == inventory.keys(), f"{run} lists other tests: {sorted(cases.keys() ^ inventory.keys())[:5]}")
        for key, case in cases.items():
            if not elsewhere(case):
                require(key not in chosen, f"{key} belongs to two parts")
                chosen[key] = case
                if case.find("skipped") is None:
                    properties = ET.Element("properties")
                    ET.SubElement(properties, "property", name="specknit.run", value=run)
                    case.insert(0, properties)
    missing = sorted(inventory.keys() - chosen.keys())
    require(not missing, f"no part ran {len(missing)} tests: {missing[:5]}")

    for suite in report.findall("testsuite"):
        if suite.attrib["name"].startswith("@setup-script:"):
            continue
        for index, case in enumerate(list(suite)):
            if case.tag == "testcase":
                suite[index] = chosen[suite.attrib["name"], case.attrib["name"]]
        count(suite, [suite])
    count(report, report.findall("testsuite"))
    report.set("timestamp", min(part[2].attrib["timestamp"] for part in parts))
    return report


def count(element, suites):
    cases = [case for suite in suites for case in suite.findall("testcase")]
    element.set("tests", str(len(cases)))
    for attribute, tag in [("skipped", "skipped"), ("failures", "failure"), ("errors", "error")]:
        if attribute in element.attrib:
            element.set(attribute, str(sum(case.find(tag) is not None for case in cases)))


def main(root, count, commit, output=Path()):
    directories = sorted(root.iterdir())
    require(len(directories) == count, f"expected {count} parts, found {[path.name for path in directories]}")
    parts = [read(directory, commit) for directory in directories]
    report = join(parts)
    merged, fingerprint, *_ = parts[0]
    write(output / REPORT, ET.tostring(report, encoding="unicode", xml_declaration=True))
    total = 0
    for index, (run, *_, found) in enumerate(parts, 1):
        write(output / RUNS / f"{run}.json", json.dumps(fingerprint))
        for path, lines in found.values():
            # Two machines can choose the same random name.
            target = output / EVIDENCE / merged / f"{index}-{path.name}"
            shutil.copytree(path, target)
            lines = [f"NEXTEST_RUN_ID={merged}" if line.startswith("NEXTEST_RUN_ID=") else line for line in lines]
            write(target / "attempt", "\n".join([*lines, f"ORIGINAL_RUN_ID={run}", ""]))
        total += len(found)
    print(f"{report.get('tests')} tests and the evidence of {total} attempts from {count} parts")


def write(file, text):
    file.parent.mkdir(parents=True, exist_ok=True)
    file.write_text(text, encoding="utf-8")


if __name__ == "__main__":
    try:
        main(Path(sys.argv[1]), int(sys.argv[2]), os.environ["GITHUB_SHA"])
    except (ValueError, KeyError, TypeError, OSError, ET.ParseError) as error:
        sys.exit(f"::error::The parts are no complete run: {error!r}")

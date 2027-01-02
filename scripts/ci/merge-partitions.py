"""Join the nextest reports of one commit, if together they are one complete run.

Usage: GITHUB_SHA=... merge-partitions.py DIRECTORY COUNT
DIRECTORY holds a directory for each part, as the job `test` uploads it. Run it in the
root of the workspace: it writes the report and the fingerprint that `specknit verify` reads.
"""
# [impl:scale/fr-011#1]
import json
import os
import sys
import uuid
import xml.etree.ElementTree as ET
from pathlib import Path

ELSEWHERE = "Skipped: test is in a different partition"


def require(condition, message):
    if not condition:
        raise ValueError(message)


def read(directory, commit):
    report = ET.parse(directory / "target/nextest/default/junit.xml").getroot()
    run = str(uuid.UUID(report.attrib["uuid"]))
    runs = list((directory / ".specknit/runs").iterdir())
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
    return run, fingerprint, report, cases


def elsewhere(case):
    skipped = case.find("skipped")
    return skipped is not None and skipped.get("message") == ELSEWHERE


def join(parts):
    """Put the results of all parts into the report of the first one."""
    _, fingerprint, report, inventory = parts[0]
    require(len({run for run, *_ in parts}) == len(parts), "a run is there twice")
    chosen = {}
    for run, other, _, cases in parts:
        require(other == fingerprint, f"{run} has another fingerprint")
        require(cases.keys() == inventory.keys(), f"{run} lists other tests: {sorted(cases.keys() ^ inventory.keys())[:5]}")
        for key, case in cases.items():
            if not elsewhere(case):
                require(key not in chosen, f"{key} belongs to two parts")
                chosen[key] = case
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
    run, fingerprint, *_ = parts[0]
    for file, text in [
        (output / f".specknit/runs/{run}.json", json.dumps(fingerprint)),
        (output / "target/nextest/default/junit.xml", ET.tostring(report, encoding="unicode", xml_declaration=True)),
    ]:
        file.parent.mkdir(parents=True, exist_ok=True)
        file.write_text(text, encoding="utf-8")
    print(f"{report.get('tests')} tests from {count} parts")


if __name__ == "__main__":
    try:
        main(Path(sys.argv[1]), int(sys.argv[2]), os.environ["GITHUB_SHA"])
    except (ValueError, KeyError, OSError, ET.ParseError) as error:
        sys.exit(f"::error::The parts are no complete run: {error!r}")

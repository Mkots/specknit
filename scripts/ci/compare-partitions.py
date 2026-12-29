"""Compare nextest outcomes with the unpartitioned inventory from this run."""
import json
import os
import sys
import uuid
import xml.etree.ElementTree as ET
from pathlib import Path


def require(condition, message):
    if not condition:
        raise ValueError(message)


def read(directory, commit, seen):
    job, part, revision = (directory / "identity").read_text().split()
    require(revision == commit, f"wrong revision in {directory}")
    report = ET.parse(directory / "junit.xml").getroot()
    run = str(uuid.UUID(report.attrib["uuid"]))
    require(run not in seen, f"repeated run {run}")
    seen.add(run)
    fingerprint = json.loads((directory / f"{run}.json").read_text())
    require(fingerprint.get("commit") == commit and not fingerprint.get("workingTree"),
            f"wrong fingerprint in {directory}")
    results = {}
    for suite in report.findall("testsuite"):
        name = suite.attrib["name"]
        if name.startswith("@setup-script:"):
            continue
        for case in suite.findall("testcase"):
            key = name, case.attrib["name"]
            require(key not in results, f"duplicate {key} in {part}")
            results[key] = tuple(child.tag for child in case if child.tag in {
                "failure", "error", "skipped", "flakyFailure", "flakyError",
                "rerunFailure", "rerunError",
            })
    require(results, f"empty report in {directory}")
    return (job, part), results


def compare(parts):
    inventory = parts.pop(("build", "1/1"))
    for job in ("build", "reuse"):
        for count in (2, 3):
            merged = {}
            for index in range(1, count + 1):
                shard = parts.pop((job, f"{index}/{count}"))
                require(shard.keys() == inventory.keys(), f"incomplete inventory in {job} {index}/{count}")
                for key, status in shard.items():
                    # report-skipped = all includes tests assigned to other partitions.
                    if status != ("skipped",):
                        require(key not in merged, f"duplicate execution of {key}")
                        merged[key] = status
            for key, expected in inventory.items():
                require(merged.get(key, ("skipped",)) == expected, f"different verdict for {key}")
            print(job, count, len(inventory), "outcomes match")
    require(not parts, "unexpected shards")


def main(root, commit):
    parts = {}
    seen = set()
    for directory in root.iterdir():
        key, results = read(directory, commit, seen)
        require(key not in parts, f"duplicate shard {key}")
        parts[key] = results
    compare(parts)


if __name__ == "__main__":
    main(Path(sys.argv[1]), os.environ["GITHUB_SHA"])

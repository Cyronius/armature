# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.
"""Export complete, no-screenshot runs separately from the visual cohort."""

import argparse
import csv
import json
from pathlib import Path


def collect(path, label):
    meta = json.loads((path / "run.json").read_text())
    if not meta.get("skipCapture"):
        raise ValueError(f"{path} includes capture requests")
    sites = Path(__file__).with_name("sites.tsv").read_text().splitlines()
    for engine in ("armature", "firefox"):
        version = meta["binary"] if engine == "armature" else meta["firefox"]
        for index, site in enumerate(csv.reader(sites, delimiter="\t"), 1):
            data = json.loads((path / f"{index:02}-{engine}.json").read_text())
            if data["site"] != index or data["url"] != site[2] or data["engine"] != engine:
                raise ValueError(f"{path} has a different site list or engine at {index}")
            focus = data.get("focus") or []
            yield {
                "run": label,
                "engine": engine,
                "version": version,
                "site": index,
                "name": site[1],
                "utc": data["utc"],
                **{key: data.get(key) for key in ("ready", "load", "response", "pageMs", "focusMs", "peakRss")},
                "target": focus[1] if len(focus) > 1 else None,
                "focused": bool(focus and focus[0]),
                "scroll": data.get("scroll"),
                "return": data.get("return"),
                "error": data.get("error") or "—",
            }


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("output", type=Path)
    parser.add_argument("visits", nargs="+", help="Run label and directory, joined with =")
    args = parser.parse_args()
    records = []
    for visit in args.visits:
        label, directory = visit.split("=", maxsplit=1)
        records.extend(collect(Path(directory), label))
    with args.output.open("w") as output:
        writer = csv.DictWriter(output, fieldnames=list(records[0]), delimiter="\t", lineterminator="\n")
        writer.writeheader()
        writer.writerows(records)

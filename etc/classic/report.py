# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.
"""Generate a portable file:// viewer alongside compare.py output."""

import argparse
import csv
import json
from pathlib import Path

HERE = Path(__file__).resolve().parent


def report(root):
    data = {}
    sites = list(csv.reader((HERE / "sites.tsv").read_text().splitlines(), delimiter="\t"))
    for run in sorted(root.glob("*/run.json")):
        folder = run.parent
        for engine in ["firefox", "armature"]:
            label = folder.name + " · " + engine.capitalize()
            entries = {}
            for path in sorted(folder.glob(f"??-{engine}.json")):
                item = json.loads(path.read_text())
                for ext in [".webp", ".png"]:
                    image = path.with_suffix(ext)
                    if image.exists():
                        item["image"] = image.relative_to(root).as_posix()
                        break
                entries[item["site"]] = item
            data[label] = entries
    payload = {"sites": sites, "series": data}
    extra = root / "workflows.json"
    if extra.exists():
        payload["workflows"] = json.loads(extra.read_text())
    # The JSON includes untrusted text such as website titles. Keep it inert.
    serialized = json.dumps(payload, ensure_ascii=False).replace("<", r"\u003c")
    html = (HERE / "viewer.html").read_text().replace("<!--DATA-->", serialized)
    (root / "index.html").write_text(html)
    print((root / "index.html").resolve().as_uri())


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root", type=Path)
    report(parser.parse_args().root)

# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.
"""Alternate two Classic releases and Firefox on the same public page list."""

import argparse
import csv
import hashlib
import json
from pathlib import Path
from statistics import mean
import subprocess
import tempfile
import time
from types import SimpleNamespace

import compare

# Measure the synchronous change of focus and follow-up layout on a
# live page. No link gets activated. Report misses as well as samples.
TRAVERSE = """
const candidates = [];
const limit = Math.min(document.links.length, 200);
for (let i = 0; i < limit; ++i) {
  const el = document.links[i];
  if (el.localName !== "a") continue;
  const r = el.getBoundingClientRect();
  if (r.width < 4 || r.height < 4 || r.top < 0 || r.bottom > innerHeight) continue;
  const target = document.elementFromPoint(r.left+r.width/2,r.top+r.height/2);
  if (!target || !el.contains(target)) continue;
  candidates.push(el);
  if (candidates.length === 2) break;
}
const links = candidates.map(el=>[el.hostname,el.pathname,(el.innerText||el.ariaLabel||"").slice(0,60)]);
const samples = [];
const result = {links, samples};
if (links.length < 2) return result;
for (let i = 0; i < 14; ++i) {
  const el = candidates[i%2];
  const start = performance.now();
  el.focus();
  const width = el.getBoundingClientRect().width;
  samples.push([performance.now() - start, document.activeElement===el && width>=4]);
}
return result;
"""


def fingerprint(links):
    if len(links) != 2:
        return ""
    return hashlib.sha256(json.dumps(links).encode()).hexdigest()[:16]


def export(folder, output, labels):
    records = []
    for version, label in labels.items():
        for site in range(1, 51):
            path = folder / f"{site:02}-{version}.json"
            row = json.loads(path.read_text())
            if (row["site"], row["version"]) != (site, version):
                raise ValueError(f"Wrong result in {path}")
            trace = row.get("traverse") or {}
            samples = trace.get("samples", [])
            pair = fingerprint(trace.get("links", []))
            ok = bool(pair and len(samples) == 14 and all(step[1] for step in samples))
            durations = [round(step[0], 4) for step in samples]
            records.append(
                [
                    label,
                    "firefox" if version == "firefox" else "armature",
                    site,
                    row["utc"],
                    pair,
                    round(mean(durations[2:]), 5) if ok else "",
                    ok,
                    row.get("response"),
                    row.get("pageMs"),
                    row.get("focusMs"),
                    row.get("ready"),
                    row.get("load"),
                    row.get("peakRss"),
                    row.get("scroll"),
                    row.get("return"),
                    row.get("error", "—"),
                    json.dumps(durations, separators=(",", ":")),
                ]
            )
    with output.open("w", newline="") as dest:
        writer = csv.writer(dest, delimiter="\t", lineterminator="\n")
        writer.writerow(
            "run engine site utc pair move focused response pageMs focusMs ready load peakRss scroll return error times".split()
        )
        writer.writerows(records)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("folder", type=Path)
    parser.add_argument("output", type=Path)
    for name in ["before", "after"]:
        parser.add_argument("--" + name, nargs=3, metavar=("LABEL", "BINARY", "VISUAL_RUN"), required=True)
    parser.add_argument("--port", type=int, default=18906)
    parser.add_argument("--driver", default="geckodriver")
    parser.add_argument("--sites", type=int, nargs="+")
    options = parser.parse_args()
    metadata = {}
    binaries = {}
    for key, (name, binary, visual) in zip(["before", "after"], [options.before, options.after]):
        data = json.loads((Path(visual) / "run.json").read_text())
        with open(binary, "rb") as source:
            if hashlib.file_digest(source, "sha256").hexdigest() != data["binary"]:
                parser.error(f"{name} executable does not match the visual run")
        metadata[key] = dict(label=name, binary=data["binary"], prefs=data["prefs"])
        binaries[key] = binary
    metadata["firefox"] = subprocess.check_output(["firefox", "--version"], text=True).strip()
    metadata["driver"] = subprocess.check_output([options.driver, "--version"], text=True).splitlines()[0]
    folder = options.folder
    folder.mkdir(parents=True, exist_ok=True)
    manifest = folder / "run.json"
    if manifest.exists() and json.loads(manifest.read_text()) != metadata:
        parser.error("Different release or preferences. Use a fresh directory.")
    manifest.write_text(json.dumps(metadata, indent=2) + "\n")
    order = [
        ("before", "after", "firefox"),
        ("firefox", "after", "before"),
        ("after", "firefox", "before"),
        ("before", "firefox", "after"),
        ("after", "before", "firefox"),
        ("firefox", "before", "after"),
    ]
    with (compare.HERE / "sites.tsv").open() as listing:
        for site, (_, name, url) in enumerate(csv.reader(listing, delimiter="\t"), 1):
            if options.sites and site not in options.sites:
                continue
            for version in order[site % 6]:
                stem = folder / f"{site:02}-{version}"
                result = stem.with_suffix(".json")
                if result.exists():
                    continue
                engine = "firefox" if version == "firefox" else "armature"
                key = "before" if version == "before" else "after"
                args = SimpleNamespace(
                    driver=options.driver,
                    port=options.port,
                    binary=binaries[key],
                    settle=0,
                    sections=False,
                    memory_limit_mib=4096,
                    skip_capture=True,
                    prefs=metadata[key]["prefs"],
                )
                with tempfile.TemporaryDirectory() as profile:
                    row = compare.visit(args, engine, url, stem, profile, traverse=TRAVERSE)
                row.update(site=site, version=version, name=name, utc=time.strftime("%FT%TZ", time.gmtime()))
                print(site, name, version, row.get("error", ""), flush=True)
                result.write_text(json.dumps(row, indent=2) + "\n")
    if all((folder / f"{n:02}-{v}.json").exists() for n in range(1, 51) for v in order[0]):
        export(folder, options.output, dict(before=options.before[0], firefox=options.after[0], after=options.after[0]))


if __name__ == "__main__":
    main()

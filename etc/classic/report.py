# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.
"""Generate a portable file:// viewer alongside compare.py output."""

import argparse
import base64
import csv
import json
import re
from pathlib import Path

HERE = Path(__file__).resolve().parent


def report(root, portable=None):
    data = {}
    timelines = {}
    experiments = {}
    versions = {}
    sites = list(csv.reader((HERE / "sites.tsv").read_text().splitlines(), delimiter="\t"))

    def run_order(run):
        return [int(part) if part.isdigit() else part for part in re.split(r"(\d+)", run.parent.name)]

    for run in sorted(root.glob("*/run.json"), key=run_order):
        folder = run.parent
        info = json.loads(run.read_text())
        if info.get("skipCapture"):
            continue  # Isolated timing probes have no comparison images.
        for engine in ["firefox", "armature"]:
            label = folder.name + " · " + engine.capitalize()
            if "layout_css_has_selector_enabled" in info.get("prefs", []) and not info.get("desktopHas"):
                experiments[label] = "Experiment with CSS :has() enabled in Classic"
            versions[label] = info.get("firefox") if engine == "firefox" else info.get("binary", "")[:12]
            entries = {}
            for path in sorted(folder.glob(f"??-{engine}.json")):
                item = json.loads(path.read_text())
                if info.get("focusTiming"):
                    item["focusTiming"] = info["focusTiming"]
                if info.get("settle"):
                    item["settle"] = info["settle"]
                for ext in [".webp", ".png"]:
                    image = path.with_suffix(ext)
                    if image.exists():
                        item["image"] = image.relative_to(root).as_posix()
                        break
                if "image" not in item:
                    fallback = path.with_name(path.stem + "-headed.webp")
                    if fallback.exists():
                        item["image"] = fallback.relative_to(root).as_posix()
                        item["warning"] = "Separate desktop capture at 8 s"
                elif item.get("viewport") != [1280, 800]:
                    item["warning"] = "Different viewport"
                elif item.get("initialViewport"):
                    original = " × ".join(map(str, item["initialViewport"]))
                    item["warning"] = f"Resized after load from {original}"
                if (item.get("excerpt") or "").startswith(("Servo crashed!", "This page stopped working")):
                    item["error"] = "Engine crash · probes ran on the crash page"
                log = path.with_suffix(".log")
                if log.is_file():
                    messages = log.read_text(errors="replace")
                    if " ERROR servoshell::panic_hook]" in messages and "Engine crash" not in item.get("error", ""):
                        item["error"] = " · ".join(filter(None, ["Engine panic", item.get("error")]))
                    if "Caught signal 11" in messages:
                        cause = (
                            "libswscale assertion" if "Assertion desc failed at libswscale" in messages else "signal 11"
                        )
                        item["error"] = " · ".join(filter(None, ["Process crash", cause, item.get("error")]))
                entries[item["site"]] = item
            data[label] = entries
        # Timed frames are a separate visit, never part of the scored cohort.
        for seconds in (3, 8, 15, 25, 40):
            for frame in sorted((folder / "timeline").glob(f"??-armature-headed-{seconds}.webp")):
                site_id = int(frame.name[:2])
                if site_id not in data[folder.name + " · Armature"]:
                    continue
                name = f"{folder.name} · {seconds}s"
                versions[name] = info["binary"][:12]
                experiments[name] = experiments.get(folder.name + " · Armature", "Separate desktop visit")
                timelines.setdefault(name, {})[site_id] = {
                    "image": frame.relative_to(root).as_posix(),
                    "note": f"Classic · {seconds} seconds after launch",
                    "timeline": folder.name,
                    "seconds": seconds,
                    "title": sites[site_id - 1][1],
                }
    payload = {"sites": sites, "series": data, "experiments": experiments, "versions": versions}
    extra = root / "workflows.json"
    if extra.exists():
        payload["workflows"] = json.loads(extra.read_text())
    scores = root / "scores.json"
    if scores.exists():
        payload["reviews"] = json.loads(scores.read_text())
    for kind in ("interaction", "transitions"):
        path = root / f"{kind}.tsv"
        if not path.exists():
            continue
        payload[kind] = {}
        with path.open() as samples:
            for row in csv.DictReader(samples, delimiter="\t"):
                engine = "Classic" if row["engine"] == "armature" else "Firefox"
                label = row["run"] + " · " + engine
                sample = payload[kind].setdefault(label, {})
                sample[int(row["site"])] = row
    timing = root / "tab-switch.tsv"
    if timing.exists():
        payload["switches"] = {}
        with timing.open() as samples:
            for row in csv.DictReader(samples, delimiter="\t"):
                if int(row["trial"]) < 0:
                    continue
                trials = payload["switches"].setdefault(row["run"], [])
                trials.append(float(row["elapsed_ms"]) if row["expected"] == row["observed"] else None)
    for observations in sorted(root.glob("observations*.tsv")):
        name = observations.stem.removeprefix("observations-") if observations.stem != "observations" else "original"
        armature = data.get(name + " · Armature", {})
        with observations.open() as rows:
            for site, status, note in csv.reader(rows, delimiter="\t"):
                if int(site) in armature:
                    armature[int(site)]["observation"] = f"{status} · {note}"
    if data:
        write_metrics(root, data)
        write_focus_timings(root, data, versions)
        data.update(timelines)
    # The JSON includes untrusted text such as website titles. Keep it inert.
    serialized = json.dumps(payload, ensure_ascii=False).replace("<", r"\u003c")
    html = (HERE / "viewer.html").read_text().replace("<!--DATA-->", serialized)
    (root / "index.html").write_text(html)
    print((root / "index.html").resolve().as_uri())
    if portable:
        # Embed only the selected previews, never profiles, raw logs or arbitrary
        # files referenced by metadata in an imported result directory.
        for section in [data, payload.get("workflows", {}).get("series", {})]:
            for records in section.values():
                for entry in records.values():
                    if "image" not in entry:
                        continue
                    image = (root / entry["image"]).resolve()
                    if not image.is_relative_to(root.resolve()) or image.suffix not in (".png", ".webp"):
                        raise ValueError("Capture must be a PNG or WebP under the report root")
                    encoded = base64.b64encode(image.read_bytes()).decode("ascii")
                    entry["image"] = f"data:image/{image.suffix[1:]};base64,{encoded}"
        inline = json.dumps(payload, ensure_ascii=False, separators=(",", ":")).replace("<", r"\u003c")
        template = (HERE / "viewer.html").read_text().replace("img-src 'self' file:", "img-src data:")
        portable.write_text(template.replace("<!--DATA-->", inline))
        print(portable.resolve().as_uri())


def write_focus_timings(root, data, versions):
    with (root / "focus-timing.tsv").open("w", newline="") as output:
        writer = csv.writer(output, delimiter="\t", lineterminator="\n")
        writer.writerow(
            [
                "Run",
                "Version",
                "ID",
                "Site",
                "Capture ms",
                "Capture issue",
                "Driver ms",
                "Page probe ms",
                "Focus call ms",
                "Peak sampled RSS MiB",
            ]
        )
        for label, entries in data.items():
            for site, item in entries.items():
                if "focusTiming" in item:
                    writer.writerow(
                        [
                            label,
                            versions[label],
                            site,
                            item["name"],
                            item.get("captureMs"),
                            item.get("captureError") or item.get("error"),
                            item.get("response"),
                            item.get("pageMs"),
                            item.get("focusMs", "-"),
                            item.get("peakRss", "-"),
                        ]
                    )


def write_metrics(root, data):
    with (root / "metrics.tsv").open("w", newline="") as output:
        writer = csv.writer(output, delimiter="\t", lineterminator="\n")
        writer.writerow(
            [
                "Run",
                "ID",
                "Site",
                "Viewport",
                "Load ms",
                "Focus",
                "Probe ms",
                "Down",
                "Back",
                "RSS MiB",
                "Image",
                "Issue",
                "Section",
                "Section positions",
                "Section back",
            ]
        )
        for label, entries in data.items():
            for site, item in entries.items():
                focus = item.get("focus")
                mode = item.get("image", "")
                writer.writerow(
                    [
                        label,
                        site,
                        item["name"],
                        "x".join(map(str, item.get("viewport", []))),
                        item.get("load"),
                        focus[0] if focus else None,
                        item.get("response"),
                        item.get("scroll"),
                        item.get("return"),
                        item.get("rss"),
                        "headed" if "-headed." in mode else "driver" if mode else "missing",
                        item.get("error") or item.get("captureError") or "-",
                        item.get("fragment", "-"),
                        " > ".join(map(str, item.get("positions", []))) or "-",
                        item.get("restored", "-"),
                    ]
                )


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root", type=Path)
    parser.add_argument("--portable", type=Path, help="Also save a self-contained HTML viewer at this path")
    args = parser.parse_args()
    report(args.root, args.portable)

# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.
"""Paired, cold-profile Linux desktop page diagnostics. See README.md."""

import argparse
import base64
import csv
import hashlib
import io
import json
import os
from pathlib import Path
import signal
import subprocess
import tempfile
import threading
import time
import urllib.request

from PIL import Image

HERE = Path(__file__).resolve().parent
CLOCK = time.monotonic
STATUS = """
return [location.href, document.readyState, document.title,
        innerWidth, innerHeight, document.links.length,
        document.body ? document.body.innerText.slice(0,180) : ""];
"""
# Use a visible anchor or a button. Focus is a reversible interaction even on
# pages where activating an arbitrary target could have side effects.
FOCUS = """
const start = performance.now();
const items = document.querySelectorAll("a[href],button:not([disabled]),input[type=search]");
for (const el of items) {
  const r = el.getBoundingClientRect();
  if (r.width < 4 || r.height < 4 || r.top < 0 || r.bottom > innerHeight) continue;
  const target = document.elementFromPoint(r.left+r.width/2,r.top+r.height/2);
  if (!target || !el.contains(target)) continue;
  const before = performance.now();
  el.focus();
  const focusMs = performance.now() - before;
  const result = [document.activeElement===el, el.tagName, (el.innerText || el.ariaLabel || "").slice(0,60)];
  return [result, performance.now() - start, focusMs];
}
return null;
"""
SCROLL = """
const y=scrollY, h=document.scrollingElement.scrollHeight;
scrollBy(0,400);
return [y,h,innerHeight];
"""


# Choose an existing section link, without running arbitrary click handlers.
# The location check keeps Back within a newly created same-document entry.
SECTION = """
if (history.scrollRestoration !== "auto") return "manual";
if (location.hash) return "already at fragment";
for (const link of document.querySelectorAll('a[href^="#"]')) {
    const id = link.hash.slice(1);
    if (!/^[a-zA-Z0-9_-]+$/.test(id)) continue;
    const element = document.getElementById(id);
    if (!element || !element.getClientRects().length) continue;
    if (element.getBoundingClientRect().top < innerHeight) continue;
    const before = [id, location.href, history.length, scrollY];
    location.hash = id;
    return before;
}
return "no distant section link";
"""


def visit_section(js):
    start = js(SECTION)
    if not isinstance(start, list):
        return {"fragment": start or "unavailable"}
    section, url, count, position = start
    time.sleep(0.6)
    at, length, offset = js("return [location.href, history.length, scrollY]")
    if at != url + "#" + section or length != count + 1:
        return {"fragment": "unexpected history change"}
    js("history.back(); return true")
    time.sleep(0.65)
    final, restored = js("return [location.href, scrollY]")
    return {
        "fragment": "#" + section,
        "positions": [position, offset, restored],
        "restored": bool(final == url and abs(restored - position) <= 2 and abs(offset - position) > 2),
    }


def memory(pid):
    """Sum RSS for descendants still in the process tree at this instant."""
    pending = [pid]
    seen = set()
    pages = 0
    while pending:
        p = pending.pop()
        if p in seen:
            continue
        seen.add(p)
        path = Path("/proc") / str(p)
        try:
            pages += int((path / "statm").read_text().split()[1])
            for children in path.glob("task/*/children"):
                pending.extend(map(int, children.read_text().split()))
        except (OSError, IndexError):
            pass
    return round(pages * os.sysconf("SC_PAGE_SIZE") / 1048576)


def visit(args, engine, url, stem, folder, *, traverse=None):
    firefox = engine == "firefox"
    caps = {"pageLoadStrategy": "none"}
    if firefox:
        cmd = [args.driver, "--port", str(args.port)]
        caps["moz:firefoxOptions"] = {
            "args": ["-headless"],
            "prefs": {"layout.css.devPixelsPerPx": "1.0"},
        }
    else:
        cmd = [
            args.binary,
            "--headless",
            "--window-size=1280x800",
            f"--webdriver={args.port}",
            "--config-dir=" + folder,
            *("--pref=" + p for p in args.prefs),
            "about:blank",
        ]
    endpoint = f"http://127.0.0.1:{args.port}"
    result = {}
    phase = "startup"

    def call(route, payload=None, timeout=6):
        request = urllib.request.Request(
            endpoint + route,
            None if payload is None else json.dumps(payload).encode(),
            {"Content-Type": "application/json"},
        )
        with urllib.request.urlopen(request, timeout=timeout) as response:
            return json.load(response)["value"]

    def js(script):
        return call("/execute/sync", {"script": script, "args": []})

    def size_firefox():
        for _ in range(3):
            outer = call("/window/rect")
            w, h = js("return [innerWidth, innerHeight]")
            if (w, h) == (1280, 800):
                break
            call("/window/rect", {"width": outer["width"] + 1280 - w, "height": outer["height"] + 800 - h})
            time.sleep(0.12)

    with stem.with_suffix(".log").open("w") as log:
        proc = subprocess.Popen(
            cmd,
            env=dict(os.environ, LIBGL_ALWAYS_SOFTWARE="1", TZ="UTC", TMPDIR=folder),
            stdout=log,
            stderr=log,
            start_new_session=True,
        )
        stop = threading.Event()

        def watch_memory():
            while not stop.wait(0.25):
                rss = memory(proc.pid)
                result["peakRss"] = max(result.get("peakRss", 0), rss)
                if rss > args.memory_limit_mib:
                    result["memoryLimit"] = args.memory_limit_mib
                    try:
                        os.killpg(proc.pid, signal.SIGKILL)
                    except ProcessLookupError:
                        pass
                    return

        monitor = threading.Thread(target=watch_memory) if args.memory_limit_mib else None
        if monitor:
            monitor.start()
        try:
            deadline = CLOCK() + 6
            while True:
                try:
                    call("/status")
                    break
                except OSError:
                    if proc.poll() is not None or CLOCK() > deadline:
                        raise
                    time.sleep(0.05)
            phase = "session"
            info = call("/session", {"capabilities": {"alwaysMatch": caps}}, 12)
            endpoint += "/session/" + info["sessionId"]
            if firefox:
                size_firefox()
            phase = "navigation"
            start = CLOCK()
            call("/url", {"url": url}, 12)
            while True:
                # Marionette can return null while navigation replaces its actor.
                status = js(STATUS)
                if status is None and CLOCK() - start < 10:
                    time.sleep(0.12)
                    continue
                if status is None:
                    raise TimeoutError("no document after navigation")
                current, state, title, w, h, links, excerpt = status
                elapsed = CLOCK() - start
                if current != "about:blank" and state != "loading":
                    result.setdefault("ready", round(elapsed * 1000))
                    if state == "complete":
                        result["load"] = round(elapsed * 1000)
                        break
                if elapsed >= 10:
                    break
                time.sleep(0.12)
            time.sleep(0.65 + args.settle)
            phase = "snapshot"
            current, state, title, w, h, links, excerpt = js(STATUS)
            if firefox and (w, h) != (1280, 800):
                # Firefox can add a notification after navigation. Keep the original
                # timing and size, then correct the frame for visual comparisons.
                result["initialViewport"] = [w, h]
                size_firefox()
                current, state, title, w, h, links, excerpt = js(STATUS)
            result.update(
                title=title,
                state=state,
                viewport=[w, h],
                links=links,
                excerpt=excerpt,
                rss=memory(proc.pid),
                at=round((CLOCK() - start) * 1000),
            )
            if not args.skip_capture:
                capture_start = CLOCK()
                try:
                    raw = base64.b64decode(call("/screenshot"))
                    stem.with_suffix(".png").write_bytes(raw)
                    with Image.open(io.BytesIO(raw)) as im:
                        result["size"] = list(im.size)
                        im.save(stem.with_suffix(".webp"), quality=86)
                except OSError as error:
                    result["captureError"] = str(error)
                result["captureMs"] = round((CLOCK() - capture_start) * 1000, 1)
            phase = "focus"
            start = CLOCK()
            probe = js(FOCUS)
            result["response"] = round((CLOCK() - start) * 1000, 1)
            if probe:
                result["focus"], page_ms, focus_ms = probe
                result["pageMs"] = round(page_ms, 1)
                result["focusMs"] = round(focus_ms, 1)
            else:
                result["focus"] = None
            if traverse:
                phase = "traverse"
                result["traverse"] = js(traverse)
            phase = "scroll"
            y, height, vh = js(SCROLL)
            time.sleep(0.35)
            after = js("return scrollY")
            # A short document or an initial position at the bottom cannot
            # exercise downward scrolling. Keep the geometry for replay.
            result["scrollProbe"] = {"before": y, "height": height, "viewport": vh, "after": after}
            result["scroll"] = (after > y) if height > y + vh + 1 else None
            js(f"window.scrollTo(0,{y}); return true")
            time.sleep(0.25)
            result["return"] = abs(js("return scrollY") - y) < 2
            if args.sections:
                phase = "section"
                result.update(visit_section(js))
        except Exception as exc:
            result["error"] = phase + ": " + str(exc)[:160]
        finally:
            stop.set()
            if monitor:
                monitor.join()
            if result.get("memoryLimit"):
                result["error"] = f"{phase}: exceeded {args.memory_limit_mib} MiB process tree limit"
            if "/session/" in endpoint:
                try:
                    urllib.request.urlopen(urllib.request.Request(endpoint, method="DELETE"), timeout=2).close()
                except OSError:
                    pass
            try:
                os.killpg(proc.pid, signal.SIGKILL)
            except ProcessLookupError:
                pass
            proc.wait()
    return result


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("out", type=Path)
    parser.add_argument("round")
    parser.add_argument("--binary", default="target/release/servoshell")
    parser.add_argument("--driver", default="geckodriver")
    parser.add_argument("--port", default=18775, type=int)
    parser.add_argument("--sections", action="store_true", help="Navigate to an existing section and go back")
    parser.add_argument("--settle", type=float, default=0, help="Additional seconds to wait before the first probe")
    parser.add_argument(
        "--skip-capture",
        action="store_true",
        help="Separate diagnostic only. Measure focus without a screenshot request",
    )
    parser.add_argument("--sites", type=int, nargs="+")
    parser.add_argument(
        "--memory-limit-mib", type=int, help="Sample process tree RSS every 250 ms and stop above this limit"
    )
    parser.add_argument("--baseline", action="store_true", help="Desktop prefs before CSS masking")
    selectors = parser.add_mutually_exclusive_group()
    selectors.add_argument("--has-selector", action="store_true", help="Reproduce the earlier experimental :has() runs")
    selectors.add_argument("--pre-has", action="store_true", help="Desktop prefs for rounds 5 to 20")
    parser.add_argument("--pre-animations", action="store_true", help="Desktop prefs for rounds 1 to 4")
    parser.add_argument("--pre-container", action="store_true", help="Desktop prefs for rounds 21 to 24")
    args = parser.parse_args()
    args.prefs = ["dom_adoptedstylesheet_enabled", "dom_intersection_observer_enabled", "dom_popover_enabled"]
    if not args.baseline:
        args.prefs.append("layout_css_masking_enabled")
        if not args.pre_animations:
            args.prefs.append("dom_web_animations_enabled")
            if not args.pre_has:
                args.prefs.append("layout_css_has_selector_enabled")
                if not args.has_selector and not args.pre_container:
                    args.prefs.append("layout_css_container_queries_enabled")
    target = args.out / args.round
    target.mkdir(parents=True, exist_ok=True)
    with open(args.binary, "rb") as file:
        digest = hashlib.file_digest(file, "sha256").hexdigest()
    meta = {
        "binary": digest,
        "prefs": args.prefs,
        "firefox": subprocess.check_output(["firefox", "--version"], text=True).strip(),
        "driver": subprocess.check_output([args.driver, "--version"], text=True).splitlines()[0],
    }
    meta["focusTiming"] = 2
    if "layout_css_has_selector_enabled" in args.prefs and not args.has_selector:
        meta["desktopHas"] = True
    if args.memory_limit_mib:
        meta["memoryLimitMiB"] = args.memory_limit_mib
    if args.skip_capture:
        meta["skipCapture"] = True
    if args.sections:
        meta["sections"] = True
    if args.settle:
        meta["settle"] = args.settle
    path = target / "run.json"
    if path.exists() and json.loads(path.read_text()) != meta:
        parser.error("Different executable or preferences. Use a new round.")
    path.write_text(json.dumps(meta, indent=2) + "\n")
    with (HERE / "sites.tsv").open() as listing:
        for n, (category, name, url) in enumerate(csv.reader(listing, delimiter="\t"), 1):
            if args.sites and n not in args.sites:
                continue
            for engine in ["firefox", "armature"] if n % 2 else ["armature", "firefox"]:
                stem = target / f"{n:02}-{engine}"
                if stem.with_suffix(".json").exists():
                    continue
                with tempfile.TemporaryDirectory() as folder:
                    data = visit(args, engine, url, stem, folder)
                data.update(
                    name=name,
                    category=category,
                    url=url,
                    engine=engine,
                    site=n,
                    utc=time.strftime("%FT%TZ", time.gmtime()),
                )
                print(
                    n,
                    name,
                    engine,
                    data.get("error", data.get("title")),
                    data.get("viewport"),
                    data.get("load"),
                    flush=True,
                )
                stem.with_suffix(".json").write_text(json.dumps(data, ensure_ascii=False, indent=2) + "\n")


if __name__ == "__main__":
    main()

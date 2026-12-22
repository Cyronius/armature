# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.
"""Collect desktop fallback images or a separate sequence of loading frames."""

import argparse
from contextlib import ExitStack
import hashlib
import json
import os
from pathlib import Path
import subprocess
import tempfile
import time

from PIL import Image


def shutdown(proc):
    proc.terminate()
    try:
        proc.wait(3)
    except subprocess.TimeoutExpired:
        proc.kill()
        proc.wait()


def capture(folder, binary, url, path, prefs, timeline=False):
    env = dict(
        os.environ,
        WLR_BACKENDS="headless",
        WLR_RENDERER="pixman",
        WLR_LIBINPUT_NO_DEVICES="1",
        LIBGL_ALWAYS_SOFTWARE="1",
        XDG_RUNTIME_DIR=str(folder),
        XDG_CONFIG_HOME=str(folder),
        XDG_CACHE_HOME=str(folder / "cache"),
        TZ="UTC",
    )
    for name in ["DISPLAY", "WAYLAND_DISPLAY", "SWAYSOCK", "WAYLAND_SOCKET"]:
        env.pop(name, None)
    config = folder / "sway.conf"
    config.write_text("output * mode 1280x882\ndefault_border none\nxwayland disable\n")
    with ExitStack() as stack:
        log = stack.enter_context(path.with_suffix(".log").open("w"))
        compositor = subprocess.Popen(["sway", "-c", str(config)], env=env, stdout=log, stderr=log)
        stack.callback(shutdown, compositor)
        for _ in range(60):
            sockets = [p for p in folder.glob("wayland-*") if p.is_socket()]
            if sockets:
                break
            time.sleep(0.1)
        if not sockets:
            raise RuntimeError("No isolated display")
        env["WAYLAND_DISPLAY"] = sockets[0].name
        app = subprocess.Popen(
            [
                binary,
                "--window-size=1280x882",
                "--web-chrome",
                "--config-dir=" + str(folder / "profile"),
                *("--pref=" + p for p in prefs),
                url,
            ],
            env=env,
            stdout=log,
            stderr=log,
        )
        stack.callback(shutdown, app)
        start = time.monotonic()
        for seconds in [3, 8, 15, 25, 40] if timeline else [8]:
            time.sleep(max(0, start + seconds - time.monotonic()))
            if app.poll() is not None:
                raise RuntimeError(f"Browser exited with status {app.returncode}")
            frame = path.with_name(f"{path.stem}-{seconds}.png") if timeline else path
            # Fresh Classic profiles reserve an 82-pixel strip and toolbar.
            subprocess.run(["grim", "-g", "0,82 1280x800", str(frame)], env=env, check=True, timeout=8)
            print(frame.name, round(time.monotonic() - start, 1), flush=True)
            with Image.open(frame) as image:
                image.save(frame.with_suffix(".webp"), quality=86)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("run", type=Path)
    parser.add_argument("--binary", default="target/release/servoshell")
    parser.add_argument(
        "--timeline", type=int, nargs="+", help="Site numbers for separate 3, 8, 15, 25 and 40 s frames"
    )
    args = parser.parse_args()
    metadata = json.loads((args.run / "run.json").read_text())
    with open(args.binary, "rb") as file:
        if hashlib.file_digest(file, "sha256").hexdigest() != metadata["binary"]:
            parser.error("Use the same executable as the WebDriver run")
    for entry in sorted(args.run.glob("??-armature.json")):
        path = entry.with_name(entry.stem + "-headed.png")
        item = json.loads(entry.read_text())
        if item.get("memoryLimit"):
            continue
        if args.timeline:
            if item["site"] not in args.timeline:
                continue
            path = args.run / "timeline" / path.name
            path.parent.mkdir(exist_ok=True)
            if list(path.parent.glob(path.stem + "-*")):
                parser.error(f"Use a fresh folder to avoid combining visits for {path.stem}")
        elif path.exists() or entry.with_suffix(".png").exists():
            continue
        print(item["site"], item["name"], flush=True)
        with tempfile.TemporaryDirectory() as tmp:
            capture(Path(tmp), args.binary, item["url"], path, metadata["prefs"], bool(args.timeline))

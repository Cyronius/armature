# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.
"""Compare paused video memory in clean Linux software-rendered browser processes."""

import os
from pathlib import Path
import subprocess
import sys
import tempfile
import time

PAGE = """<!doctype html><meta charset="utf-8"><title>Paused video preload</title>
<video controls preload="auto" src="sample.webm"></video>
<script>
const clip = document.querySelector("video");
clip.onloadeddata = () => console.log("First frame", clip.videoWidth, clip.videoHeight, clip.paused);
clip.onerror = () => console.log("Video error");
</script>"""


def measure(binary, folder):
    log = folder / "session.log"
    with tempfile.TemporaryDirectory() as profile, log.open("w") as output:
        start = time.monotonic()
        app = subprocess.Popen(
            [binary, "--headless", "--config-dir=" + profile, (folder / "video.html").as_uri()],
            stdout=output,
            stderr=subprocess.STDOUT,
            env=dict(os.environ, LIBGL_ALWAYS_SOFTWARE="1"),
        )
        peak = 0
        first = None
        try:
            while app.poll() is None and time.monotonic() - start < 6:
                stats = Path(f"/proc/{app.pid}/status").read_text()
                for line in stats.splitlines():
                    if line.startswith("VmHWM:"):
                        peak = max(peak, int(line.split()[1]))
                if peak > 2048 * 1024:
                    raise RuntimeError("Video preload exceeded 2 GiB")
                if first is None and "First frame 640 360 true" in log.read_text(errors="replace"):
                    first = round((time.monotonic() - start) * 1000)
                time.sleep(0.05)
            if not first or app.poll() is not None:
                raise RuntimeError(log.read_text(errors="replace")[-1500:] or "No first frame")
            print(binary, first, round(peak / 1024, 1), flush=True)
        finally:
            if app.poll() is None:
                app.kill()
            app.wait()


with tempfile.TemporaryDirectory() as tmp:
    folder = Path(tmp)
    (folder / "video.html").write_text(PAGE)
    subprocess.run(
        [
            "ffmpeg",
            "-loglevel",
            "error",
            "-f",
            "lavfi",
            "-i",
            "testsrc2=size=640x360:rate=24",
            "-t",
            "12",
            "-c:v",
            "libvpx",
            "-threads",
            "1",
            "-deadline",
            "realtime",
            "-cpu-used",
            "8",
            str(folder / "sample.webm"),
        ],
        check=True,
    )
    print("Binary FirstFrameMs PeakMiB")
    for binary in sys.argv[1:] or ["target/release/servoshell"]:
        measure(binary, folder)

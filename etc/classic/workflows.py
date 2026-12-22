# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.
"""Exercise the bundled frontend in the release engine with simulated bridge messages."""

import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile

here = Path(__file__).resolve().parent
script = (here.parents[1] / "ports/servoshell/desktop/chrome.html").read_text()
fixture = (here / "workflows.js").read_text()
with tempfile.TemporaryDirectory() as directory:
    root = Path(directory)
    page = root / "test.html"
    page.write_text(script.replace('send("ready");', fixture))
    binary = sys.argv[1] if len(sys.argv) > 1 else "target/release/servoshell"
    out = subprocess.run(
        [
            binary,
            "--headless",
            "-x",
            "--window-size=720x720",
            "--config-dir=" + str(root / "mock"),
            "-o",
            str(root / "test.png"),
            page.as_uri(),
        ],
        env=dict(os.environ, LIBGL_ALWAYS_SOFTWARE="1"),
        capture_output=True,
        text=True,
        timeout=30,
    )
log = out.stdout + out.stderr
print("\n".join(line for line in log.splitlines() if not line.startswith("armature-chrome")))
requests = [
    json.loads(line.removeprefix("armature-chrome:"))
    for line in log.splitlines()
    if line.startswith("armature-chrome:")
]
navigations = [request for request in requests if request["op"] == "navigate"]
if (
    out.returncode
    or "DONE" not in log
    or "FAIL" in log
    or navigations
    != [
        {"op": "navigate", "url": "https://example.org/44"},
        {"op": "navigate", "url": "https://example.org/0"},
        {"op": "navigate", "url": "https://example.org/wait"},
    ]
    or '"op":"selectTab","tab":"10"' not in log
):
    sys.exit("Classic shell workflow regression")

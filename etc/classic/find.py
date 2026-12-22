# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.
"""Check the browser Find script and its selection in a real document."""

import os
from pathlib import Path
import subprocess
import sys
import tempfile

source = (Path(__file__).resolve().parents[2] / "ports/servoshell/desktop/chrome.rs").read_text()
script = source.split('const FIND: &str = r#"', 1)[1].split('"#;', 1)[0]
fixture = """<!doctype html><meta charset="utf-8"><title>Find controls</title>
<p>İstanbul · River river riverbank driver RIVER river2 _river</p>
<p>Água água águas</p><p>Cost [a+b]* per item</p>
<p hidden>river</p>
<script>
const find = SCRIPT;
const check = (result, message) => console.log((result ? "PASS " : "FAIL ") + message);
const search = (text, matchCase = false, wholeWords = false) => {
  getSelection().removeAllRanges();
  return find(text, false, true, 0, false, matchCase, wholeWords);
};
check(search("river")[1] === 7, "matches include embedded text and skip hidden content");
check(String(getSelection()) === "River", "original offsets after Unicode case folding");
check(search("river", true)[1] === 5, "match case");
check(search("river", false, true)[1] === 3, "whole words exclude digits and underscores");
check(search("river", true, true)[1] === 1 && String(getSelection()) === "river", "combine filters");
check(search("água", false, true)[1] === 2, "accented whole words");
check(search("[a+b]*")[1] === 1, "literal regular expression characters");
check(search("riverz")[1] === 0 && getSelection().rangeCount === 0, "miss clears match");
search("river", false, true);
const previous = find("river", true, false, 0, false, false, true);
check(previous[0] === 3 && previous[2] && String(getSelection()) === "RIVER", "backward wrap with filters");
console.log("DONE");
</script>"""
with tempfile.TemporaryDirectory() as tmp:
    root = Path(tmp)
    page = root / "find.html"
    page.write_text(fixture.replace("SCRIPT", script))
    binary = sys.argv[1] if len(sys.argv) > 1 else "target/release/servoshell"
    run = subprocess.run(
        [binary, "--headless", "-x", "--config-dir=" + str(root / "profile"), page.as_uri()],
        text=True,
        capture_output=True,
        env=dict(os.environ, LIBGL_ALWAYS_SOFTWARE="1"),
        timeout=30,
    )
    log = run.stdout + run.stderr
    print(log)
    if run.returncode or "DONE" not in log or "FAIL" in log or log.count("PASS ") != 9:
        sys.exit("Check Find results and selection")

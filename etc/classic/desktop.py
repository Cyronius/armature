# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.
"""Collect paired screenshots in an isolated, disposable Sway and Xwayland session."""

from pathlib import Path
import subprocess as sp
import os
import time
import sys
import tempfile

if len(sys.argv) not in (3, 4) or (
    len(sys.argv) == 4
    and sys.argv[3]
    not in (
        "--verify",
        "--accessibility",
        "--timing",
        "--editing",
        "--history",
        "--strip",
        "--boundary",
        "--reading",
        "--dispatch",
        "--invoice",
        "--receiving",
        "--contrast",
        "--fields",
        "--selection",
        "--order",
        "--edges",
        "--motion",
        "--resume",
        "--purchase",
        "--marks",
        "--handoff",
        "--pan",
        "--choices",
        "--radios",
        "--labels",
        "--capture",
        "--links",
        "--ownership",
    )
):
    sys.exit(
        "usage: desktop.py firefox|/path/to/servoshell OUTPUT_DIRECTORY "
        "[--verify|--accessibility|--timing|--editing|--history|--strip|--boundary|--reading|--dispatch|--invoice|--receiving|--contrast|--fields|--selection|--order|--edges|--motion|--resume|--purchase|--marks|--handoff|--pan|--choices|--radios|--labels|--capture|--links|--ownership]"
    )
verify = sys.argv[3:] == ["--verify"]
accessibility = sys.argv[3:] == ["--accessibility"]
editing = sys.argv[3:] == ["--editing"]
selection = sys.argv[3:] == ["--selection"]
motion = sys.argv[3:] == ["--motion"]
resume = sys.argv[3:] == ["--resume"]
handoff = sys.argv[3:] == ["--handoff"]
pan = sys.argv[3:] == ["--pan"]
marks = sys.argv[3:] == ["--marks"]
labels = sys.argv[3:] == ["--labels"]
radios = sys.argv[3:] == ["--radios"]
choices_test = sys.argv[3:] == ["--choices"]
purchase = sys.argv[3:] == ["--purchase"]
capture = sys.argv[3:] == ["--capture"]
edges = sys.argv[3:] == ["--edges"]
order = sys.argv[3:] == ["--order"]
links = sys.argv[3:] == ["--links"]
ownership = sys.argv[3:] == ["--ownership"]
fields = sys.argv[3:] == ["--fields"]
dispatch = sys.argv[3:] == ["--dispatch"]
invoice = sys.argv[3:] == ["--invoice"]
receiving = sys.argv[3:] == ["--receiving"]
contrast = sys.argv[3:] == ["--contrast"]
reading = sys.argv[3:] == ["--reading"]
boundary = sys.argv[3:] == ["--boundary"]
strip = sys.argv[3:] == ["--strip"]
history = sys.argv[3:] == ["--history"]
timing = sys.argv[3:] == ["--timing"]
root = Path(sys.argv[2]).resolve()
root.mkdir(parents=True, exist_ok=True)
test = Path(tempfile.mkdtemp(dir=root, prefix="session-"))
print(test, flush=True)
env = dict(
    os.environ,
    WLR_BACKENDS="headless",
    WLR_RENDERER="pixman",
    WLR_LIBINPUT_NO_DEVICES="1",
    LIBGL_ALWAYS_SOFTWARE="1",
    XDG_RUNTIME_DIR=str(test),
    XDG_CONFIG_HOME=str(test),
    XDG_CACHE_HOME=str(test / "cache"),
)
for name in ["WAYLAND_DISPLAY", "DISPLAY", "SWAYSOCK", "WAYLAND_SOCKET"]:
    env.pop(name, None)
(test / "sway.conf").write_text("output * mode 1000x740\ndefault_border none\nxwayland disable\n")
xway = None
with open(test / "session.log", "w") as log:
    sway = sp.Popen(["sway", "-c", str(test / "sway.conf")], env=env, stdout=log, stderr=log)
    app = None
    try:
        for _ in range(60):
            socks = [p for p in test.glob("wayland-*") if p.is_socket()]
            if socks:
                break
            time.sleep(0.1)
        assert socks
        env["WAYLAND_DISPLAY"] = socks[0].name

        def run(*args):
            sp.run(args, env=env, check=True, timeout=6)

        def shot(name):
            time.sleep(0.55)
            run("grim", str(test / (name + ".png")))

        r, w = os.pipe()
        xway = sp.Popen(
            ["Xwayland", "-geometry", "1000x740", "-displayfd", str(w), "-nolisten", "tcp", "-shm"],
            env=env,
            pass_fds=[w],
            stdout=log,
            stderr=log,
        )
        os.close(w)
        display = os.read(r, 32).strip()
        assert display.isdigit()
        appenv = env.copy()
        del appenv["WAYLAND_DISPLAY"]
        appenv["DISPLAY"] = ":" + display.decode()
        os.environ["DISPLAY"] = appenv["DISPLAY"]
        from ctypes import CDLL, c_void_p

        lib = CDLL("libX11.so.6")
        lib.XOpenDisplay.restype = c_void_p
        xt = CDLL("libXtst.so.6")
        d = c_void_p(lib.XOpenDisplay(None))
        assert d

        def key(*codes):
            for code in codes:
                xt.XTestFakeKeyEvent(d, code, 1, 0)
            for code in codes[::-1]:
                xt.XTestFakeKeyEvent(d, code, 0, 0)
            lib.XSync(d, 0)
            time.sleep(0.1)

        def click(x, y, button=1):
            xt.XTestFakeMotionEvent(d, -1, x, y, 0)
            lib.XSync(d, 0)
            time.sleep(0.1)
            xt.XTestFakeButtonEvent(d, button, 1, 0)
            xt.XTestFakeButtonEvent(d, button, 0, 0)
            lib.XSync(d, 0)
            time.sleep(0.3)

        (test / "demo.html").write_text(
            """<!doctype html><meta charset=utf-8><title>Field notes</title>
<style>body{font:22px/1.5 system-ui;margin:40px auto;max-width:780px}input{font:inherit}</style>
<h1>Field notes</h1><a href="lines.html">Open line spacing sample</a> <label>Notes <input></label>"""
            + "".join(
                f'<p id="s{i}">Section {i} — <a href="#s{i + 1}">Next section</a> — Watch for the river bend near the old bridge.</p>'
                for i in range(1, 101)
            )
        )
        (test / "lines.html").write_text(
            '<!doctype html><title>Line spacing</title><p>One<br style="display:block">Two</p>'
        )
        if strip:
            for name in ("demo", "east", "west", "report"):
                (test / f"{name}.html").write_text(Path(__file__).with_name("dispatch.html").read_text())
        url = (test / "demo.html").as_uri()
        if history:
            (test / "demo.html").write_text(
                """<!doctype html><title>Handoff</title>
<style>body{margin:32px;font:18px system-ui}input,textarea{display:block;margin:8px 0 18px;
font:18px monospace;width:380px}textarea{height:90px}</style>
<h1>Freight handoff</h1><label>Note<textarea name="note"></textarea></label>
<label>Temporary code<input autocomplete="off"></label>
<a href="lines.html" style="display:block;padding:12px 0">West service log</a><a href="absent.html">Archive</a>
<script>
setInterval(() => {
  const text = document.querySelector('textarea').value;
  const code = document.querySelector('input').value;
  const title = "Handoff [" + text + "] " + (code ? "filled" : "clear");
  if (title !== document.title) document.title = title;
}, 80);
</script>"""
            )
        if timing:
            # A distinct header color makes the document swap observable in
            # X11 without instrumentation or clocks inside either browser.
            for slug, title, color in (("demo", "Schedule", "234b75"), ("notes", "Minutes", "7c3826")):
                (test / f"{slug}.html").write_text(
                    f"""<!doctype html><meta charset="utf-8"><title>{title}</title>
<style>body{{margin:0;font:18px/1.5 system-ui}} header{{background:#{color};color:white;padding:24px 48px}}
a{{display:block;padding:16px 48px}}p{{margin:1em 48px}}</style>
<header>{title}</header><a href="notes.html">Open minutes</a>"""
                    + "".join(f"<p>{i}. Review the release timeline with the project leads.</p>" for i in range(500))
                )
        if editing:
            (test / "demo.html").write_text(
                r"""<!doctype html><meta charset=utf-8><title>Handover</title>
<style>body{font:18px/1.6 system-ui;margin:40px}input,textarea{display:block;font:inherit;width:600px}
textarea{height:120px}pre{font-size:14px;max-height:180px;overflow:auto}</style>
<h1>Shift handover</h1><label>Meeting room<input id=source value="Birch"></label>
<label>Note<textarea id=note></textarea></label><pre id=events></pre>
<script>
const field = document.querySelector("textarea");
const log = document.querySelector("pre");
let cancel = false;
document.onkeydown = e => {
  if (e.key === "F2") cancel = true;
  if (e.key === "F4") field.value = "Updated";
  if (e.key === "F8") field.setSelectionRange(1, 4, "backward");
};
field.onbeforeinput = e => {
  if (cancel && e.inputType === "historyUndo") {
    e.preventDefault();
    cancel = false;
    log.textContent += "Canceled undo  ";
  }
  log.textContent += "before " + e.inputType + "\n";
};
field.oninput = e => {
  log.textContent += e.inputType + "\n";
  log.scrollTop = log.scrollHeight;
};
setInterval(() => {
  const next = "[" + field.value + "] " + field.selectionStart + "-" + field.selectionEnd;
  if (document.title !== next) document.title = next;
}, 60);
</script>"""
            )
        if accessibility:
            (test / "demo.html").write_text(
                """<!doctype html><meta charset=utf-8><title>Facilities rota</title>
<style>body{font:18px/1.5 system-ui;margin:40px}input,button{font:inherit}</style>
<h1>Facilities</h1><p>Choose an area and record the key tag.</p>
<a href="lines.html">Entrance</a><div style="height:800px"></div>
<p><a href="lines.html">Staff lockers</a></p>
<form onsubmit="event.preventDefault();this.querySelector('output').value = 'Key tag accepted';
    document.title = this.querySelector('button').textContent =
    'Recorded ' + this.querySelector('input').value">
<label for="key">Key tag</label> <input id="key" size=6 required>
<button>Record</button> <output></output></form>"""
            )
            (test / "lines.html").write_text("<!doctype html><title>Keys</title><p>Pick up key tag 25.</p>")
        if verify:
            # Report the observed field value through the window title. Read the
            # native window, not the JS globals of the browser under test.
            fixture = test / "crossings.html"
            fixture.write_text(
                """<!doctype html><meta charset=utf-8><title>Departures</title>
<style>body{margin:40px;font:20px/1.5 system-ui}input{font:inherit}p{margin:90px 0}</style>
<h1>Departures</h1><label>Draft <input name="draft" autofocus></label>
<p><a href="demo.html">Ferry to Finch</a></p>
<div style="height:700px"></div>
<p><a href="lines.html"><strong>Ferry</strong> to Lake</a></p>
<script>
const field = document.querySelector("input");
setInterval(() => {
  const title = "Departures [" + field.value + "]";
  if (document.title !== title) document.title = title;
}, 100);
</script>"""
            )
            (test / "lines.html").write_text(
                """<!doctype html><meta charset=utf-8><title>Line spacing</title>
<style>
body {font:22px/1.5 system-ui;margin:40px auto;max-width:780px}
a {color:rgb(10,50,130)} a:visited {color:purple;font-size:70px}
</style>"""
                + "".join(
                    f'<p>Section {i} — <a href="demo.html#s{i}">Next section</a> — Watch for the river bend near the old bridge.</p>'
                    for i in range(1, 101)
                )
                + """<script>
const link = document.links[53];
let simulated = false;
let keyboard = false;
link.addEventListener("click", event => {
  event.preventDefault();
  simulated = !event.isTrusted && !event.ctrlKey;
}, {once: true});
link.click();
link.addEventListener("click", event => {
  keyboard = event.isTrusted && event.ctrlKey;
});
setInterval(() => {
  const rect = link.getBoundingClientRect();
  const visible = rect.top >= 0 && rect.bottom <= innerHeight;
  const style = getComputedStyle(link);
  const privateStyle = !document.querySelector(":visited") && link.matches(":link") &&
    !link.matches(":visited") && style.color === "rgb(10, 50, 130)" && style.fontSize === "22px";
  const title = "Line spacing " + (visible ? "visible" : "away") +
    (document.activeElement === link ? " focused" : "") + (privateStyle ? " private" : "") +
    (simulated ? " script" : "") + (keyboard ? " keyboard" : "");
  if (document.title !== title) document.title = title;
}, 100);
</script>"""
            )
            url = fixture.as_uri()
        if selection or order:
            names = "Atlas Birch Cedar Delta Elm Ford Glen Hill Iris Jet Knox Leaf Maple New Oak Pine Quay Rock Shore Tide Unity Vale West York".split()
            for number, name in enumerate(names):
                title = f"{number + 1:02} {name}"
                choices = "".join(f'<a href="{j}.html">{n}</a>' for j, n in enumerate(names) if j > number)
                (test / f"{number}.html").write_text(f"""<!doctype html><meta charset=utf-8><title>{title}</title>
<style>
body {{font:18px system-ui;margin:40px;color:#203553}}
h1 {{font-size:29px}}
main {{position:absolute;left:36px;top:146px;width:760px;display:grid;grid-template-columns:repeat(4,180px);grid-auto-rows:48px}}
a {{color:#2255ca;padding:8px}}
</style>
<h1>{title}</h1>Check the return slips for the stations below.
<main>{choices}</main>""")
            url = (test / "0.html").as_uri()
        if links:
            for name in ("east", "west", "old", "other"):
                (test / f"{name}.html").write_text(f"<!doctype html><title>{name}</title><h1>{name}</h1>")
            (test / "dispatch.html").write_bytes(Path(__file__).with_name("followed-links.html").read_bytes())
            url = (test / "dispatch.html").as_uri()
        if capture:
            url = Path(__file__).resolve().with_name("capture.html").as_uri()
        if handoff or pan:
            for index in range(1, 13):
                (test / f"report{index}.html").write_text(
                    f"<!doctype html><title>Report {index}</title><h1>Report {index}</h1>"
                )
            (test / "handoff.html").write_bytes(Path(__file__).with_name("handoff.html").read_bytes())
            url = (test / "handoff.html").as_uri()
        if marks:
            url = Path(__file__).resolve().with_name("prices.html").as_uri()
        if labels:
            url = Path(__file__).resolve().with_name("receipt.html").as_uri()
        if radios:
            url = Path(__file__).resolve().with_name("delivery.html").as_uri()
        if choices_test:
            url = Path(__file__).resolve().with_name("choices.html").as_uri()
        if purchase:
            url = Path(__file__).resolve().with_name("purchase.html").as_uri()
        if motion:
            url = Path(__file__).resolve().with_name("stationary-pointer.html").as_uri()
        if resume:
            for n, name in enumerate(("Atlas", "Baltimore", "Columbus"), 1):
                (test / f"{n}.html").write_text(f"<!doctype html><title>{name}</title><h1>{name}</h1>")
            (test / "draft.html").write_bytes(Path(__file__).with_name("requisitions.html").read_bytes())
            url = (test / "draft.html").as_uri()
        if edges:
            url = Path(__file__).resolve().with_name("zoom-borders.html").as_uri()
        if ownership:
            url = Path(__file__).resolve().with_name("ownership.html").as_uri()
        if dispatch:
            url = Path(__file__).resolve().with_name("shift-note.html").as_uri()
        if invoice:
            url = Path(__file__).resolve().with_name("invoice.html").as_uri()
        if receiving:
            (test / "gates.html").write_text("<!doctype html><title>Gate list</title><h1>Use the south gate</h1>")
            (test / "receiving.html").write_bytes(Path(__file__).with_name("receiving.html").read_bytes())
            url = (test / "receiving.html").as_uri()
        if reading:
            url = Path(__file__).resolve().with_name("handbook.html").as_uri()
        if contrast:
            url = Path(__file__).resolve().with_name("access.html").as_uri()
            if sys.argv[1] != "firefox":
                theme = "slate" if os.environ.get("CLASSIC_THEME") == "slate" else "daylight"
                (test / "profile").mkdir()
                (test / "profile/armature-chrome.json").write_text('{"settings":{"theme":"' + theme + '"}}')
        if fields:
            (test / "budget.html").write_text("<!doctype html><title>Budget</title><h2>Room allowance</h2>")
            (test / "quote.html").write_text("""<!doctype html><meta charset=utf-8><title>Venue quote</title>
<style>
body {margin:70px 36px;font:20px system-ui}
a {display:block;padding:28px 0}
textarea,input {display:block;font:21px system-ui;width:540px;margin-top:30px;padding:12px}
</style>
<h2>Joliet · venue quotes</h2><a href="budget.html">Review budget</a>
<textarea rows="3">Request a shared table for six guests.</textarea>
<input value="Include audio equipment" oninput="document.title = 'Quote ' + this.value">
<script>
for (const field of document.querySelectorAll("input,textarea")) {
    field.onmouseup = () => {
        if (field.selectionStart !== field.selectionEnd) document.title = "Selected " + field.localName;
    };
}
</script>""")
            url = (test / "quote.html").as_uri()
        if boundary:
            fixture = Path(__file__).with_name("register.html").read_bytes()
            for name in ("register.html", "desk.html"):
                (test / name).write_bytes(fixture)
            url = (test / "register.html").as_uri()
        if sys.argv[1] == "firefox":
            profile = test / "ff"
            profile.mkdir()
            (profile / "user.js").write_text(
                'user_pref("app.normandy.enabled",false);\nuser_pref("app.shield.optoutstudies.enabled",false);\nuser_pref("browser.shell.checkDefaultBrowser",false);\nuser_pref("browser.startup.homepage_override.mstone","ignore");\nuser_pref("browser.aboutwelcome.enabled",false);\nuser_pref("browser.startup.firstrunSkipsHomepage",true);\nuser_pref("datareporting.policy.dataSubmissionPolicyBypassNotification",true);\nuser_pref("browser.newtabpage.activity-stream.feeds.topsites",false);\n'
            )
            appenv["MOZ_ENABLE_WAYLAND"] = "0"
            args = ["firefox", "--no-remote", "--profile", str(profile), "--width", "1000", "--height", "740", url]
        else:
            args = [sys.argv[1], "--window-size=1000x740", "--web-chrome", "--config-dir=" + str(test / "profile"), url]
        app = sp.Popen(args, env=appenv, stdout=log, stderr=log)
        time.sleep(3)
        click(140, 310 if timing else 149 if accessibility or editing or invoice or receiving else 200)
        from ctypes import c_ulong, c_int, byref

        child = c_ulong()
        host = c_ulong()
        coords = [c_int() for _ in range(5)]
        lib.XQueryPointer(d, lib.XDefaultRootWindow(d), byref(host), byref(child), *[byref(c) for c in coords])
        print("focus", child.value, flush=True)
        assert child.value
        lib.XSetInputFocus(d, child, 1, 0)
        lib.XSync(d, 0)
        if timing:
            from statistics import median

            lib.XGetImage.restype = c_void_p
            lib.XGetPixel.restype = c_ulong

            def pixel():
                image = lib.XGetImage(d, child, 610, 135, 1, 1, c_ulong(-1), 2)
                if not image:
                    raise RuntimeError("Could not read the test window")
                try:
                    return lib.XGetPixel(c_void_p(image), 0, 0) & 0xFFFFFF
                finally:
                    lib.XDestroyImage(c_void_p(image))

            # The original shell activated middle-clicked links. Normalize
            # the selected tab before the four untimed warm-up switches.
            xt.XTestFakeMotionEvent(d, -1, 132, 195, 0)
            xt.XTestFakeButtonEvent(d, 2, 1, 0)
            xt.XTestFakeButtonEvent(d, 2, 0, 0)
            lib.XSync(d, 0)
            time.sleep(1)
            if pixel() == 0x7C3826:
                key(37, 23)
            shot("schedule")
            samples = []
            with (test / "switch.tsv").open("w") as output:
                print("trial\texpected\tobserved\telapsed_ms", file=output)
                for trial in range(-4, 100):
                    source, target = (0x7C3826, 0x234B75) if trial % 2 else (0x234B75, 0x7C3826)
                    if pixel() != source:
                        shot("unexpected")
                        sys.exit(f"Unexpected source document at trial {trial}, pixel {pixel():06x}")
                    start = time.perf_counter_ns()
                    for code, down in ((37, 1), (23, 1), (23, 0), (37, 0)):
                        xt.XTestFakeKeyEvent(d, code, down, 0)
                    lib.XFlush(d)
                    while True:
                        observed = pixel()
                        elapsed = (time.perf_counter_ns() - start) / 1e6
                        if observed == target or elapsed >= 2000:
                            break
                        time.sleep(0.002)
                    print(f"{trial}\t{target:06x}\t{observed:06x}\t{elapsed:.3f}", file=output, flush=True)
                    if observed != target:
                        shot("timeout")
                        sys.exit(f"Tab switch timed out at trial {trial}")
                    if trial == -4:
                        shot("minutes")
                    if trial >= 0:
                        samples.append(elapsed)
                    time.sleep(0.18 + 0.007 * (trial % 5))
            print(f"Ctrl+Tab n={len(samples)} median={median(samples):.1f} p95={sorted(samples)[94]:.1f} ms")
            sys.exit(0)
        if accessibility:
            import gi

            gi.require_version("Atspi", "2.0")
            from gi.repository import Atspi, GLib

            def read_tag(node, depth=0):
                if not node or depth > 18:
                    return False
                try:
                    if "Text" in node.get_interfaces() and "Pick up key tag 25." in Atspi.Text.get_text(node, 0, -1):
                        return True
                    return any(read_tag(node.get_child_at_index(i), depth + 1) for i in range(node.get_child_count()))
                except GLib.Error:
                    return False

            def controls(node, depth=0):
                if not node or depth > 18:
                    return
                node.clear_cache()
                yield node.get_role_name(), node.get_name()
                for index in range(node.get_child_count()):
                    yield from controls(node.get_child_at_index(index), depth + 1)

            def check_controls(frame, expected):
                if sys.argv[1] == "firefox":
                    return
                tree = list(controls(Atspi.get_desktop(0)))
                (test / (frame + ".tsv")).write_text("".join(f"{role}\t{name}\n" for role, name in tree))
                missing = expected.difference(tree)
                if missing:
                    sys.exit(f"Missing from the accessible hierarchy in {frame}: {sorted(missing)}")

            key(23)
            shot("first-link")
            # A focused document node has its own local AccessKit id.
            # Move focus off the window and back with that link still focused.
            lib.XSetInputFocus(d, host.value, 1, 0)
            lib.XSync(d, 0)
            time.sleep(0.4)
            if app.poll() is not None:
                sys.exit("Browser exited on window focus loss")
            lib.XSetInputFocus(d, child.value, 1, 0)
            lib.XSync(d, 0)
            time.sleep(0.4)
            shot("reactivated")
            key(37, 41)
            for code in [46, 32, 54, 45]:  # lock
                key(code)
            key(53)  # lockx
            shot("miss")
            key(22)
            shot("find")
            key(9)
            shot("link")
            key(36)
            shot("details")
            Atspi.init()
            Atspi.set_timeout(300, 300)
            print("AT-SPI paragraph", read_tag(Atspi.get_desktop(0)), flush=True)
            check_controls(
                "details",
                {
                    ("document web", "Armature browser controls"),
                    ("document web", "Keys"),
                    ("page tab list", "Tabs"),
                    ("tool bar", "Navigation"),
                    ("combo box", "Search or enter address"),
                    ("button", "Armature menu"),
                },
            )
            key(64, 113)
            shot("back")
            key(37, 41)
            key(37, 38)
            for code in [46, 32, 54, 45]:
                key(code)
            time.sleep(0.5)
            check_controls(
                "find",
                {
                    ("document web", "Facilities rota"),
                    ("combo box", "Find in this page"),
                    ("button", "Next match"),
                    ("toggle button", "Whole words"),
                },
            )
            key(9)
            key(23)
            shot("entry")
            key(36)
            shot("required")
            key(11)
            key(14)
            key(23)
            for _ in range(20):
                title = sp.check_output(
                    ["xprop", "-id", str(child.value), "_NET_WM_NAME"], env=appenv, timeout=3, text=True
                )
                if "Recorded 25" in title:
                    break
                time.sleep(0.1)
            shot("record")
            print("Record action", title.strip(), flush=True)
            key(72)
            shot("address")
            key(37, 28)
            shot("new-tab")
            key(37, 25)
            shot("return")
            if app.poll() is not None:
                sys.exit("Browser exited during accessibility test")
            sys.exit(0)
        if (
            verify
            or editing
            or history
            or strip
            or fields
            or boundary
            or reading
            or dispatch
            or invoice
            or receiving
            or contrast
            or selection
            or order
            or edges
            or motion
            or resume
            or purchase
            or handoff
            or pan
            or marks
            or choices_test
            or radios
            or labels
            or capture
            or links
            or ownership
        ):
            failures = []

            def expect_title(frame, title):
                for _ in range(20):
                    value = sp.check_output(
                        ["xprop", "-id", str(child.value), "_NET_WM_NAME"], env=appenv, timeout=3, text=True
                    )
                    if title in value:
                        break
                    time.sleep(0.1)
                else:
                    failures.append(f"{frame} expected {title}, got {value.strip()}")
                shot(frame)
                return value

            def modified_click(code, x, y):
                xt.XTestFakeKeyEvent(d, code, 1, 0)
                click(x, y)
                xt.XTestFakeKeyEvent(d, code, 0, 0)
                lib.XSync(d, 0)

            if receiving:
                offset = 7 if sys.argv[1] == "firefox" else 0
                for y in (273, 329):
                    click(192, y + offset)
                click(161, 216 + offset, 2)
                key(37, 23)
                expect_title("reference", "Gate list")
                key(37, 23)
                click(179, 441 + offset)
                expect_title("ready", "Receiving 1101")
                key(37, 25)
                expect_title("closed", "Gate list")
                key(37, 50, 28)
                expect_title("reopened", "Receiving 1101")
                if failures:
                    sys.exit("\n".join(failures))
                print("PASS two checks and a radio choice after switching and undo")
                sys.exit(0)
            if handoff or pan:
                ff = sys.argv[1] == "firefox"
                offset = 7 if ff else 0
                if pan:
                    for i in range(12):
                        click(113 + 136 * (i % 6), 593 + 44 * (i // 6) + offset, 2)
                else:
                    click(517, 194 + offset, 2)
                    for y in (196, 250, 304):
                        click(86, y + offset)
                click(253, 437 + offset)
                key(37, 115)
                for code in (43, 32, 46, 40):
                    key(code)
                value = ("000" if pan else "111") + " / Ready if both checks pass. hold"
                expect_title("edit", value + " / true")
                if pan:
                    click(777 if ff else 942, 20)
                    expect_title("pan", value + " / true")
                    for code in (65, 11, 43):  # hold 2h
                        key(code)
                    expect_title("continued", value + " 2h / true")
                    key(64, 10)
                    expect_title("first", value + " 2h / true")
                else:
                    key(37, 25)
                    expect_title("closed", "Report 1")
                    key(37, 50, 28)
                    expect_title("reopened", value if ff else value + " / true")
                    if not ff:
                        click(291, 20)
                        expect_title("close-button", "Report 1")
                        click(704, 20)
                        expect_title("reopen-button", value + " / true")
                        for code in (65, 11, 43):
                            key(code)
                        expect_title("continued", value + " 2h / true")
                        key(37, 110)  # Ctrl+Home
                        key(37, 50, 115)  # Ctrl+Shift+End
                        for code in (39, 26, 57, 40):
                            key(code)
                        expect_title("replace", "111 / send / true")
                if failures:
                    sys.exit("\n".join(failures))
                print("PASS tab strip and typing" if pan else "PASS checklist, prefilled handoff and undo")
                sys.exit(0)
            if labels:
                # The initial click was on the label, outside its text input.
                expect_title("name", "name empty none")
                key(26)
                key(46)
                key(58)
                expect_title("typed", "name elm none")
                click(118, 248)
                expect_title("paper", "paper elm paper")
                key(65)
                expect_title("clear", "paper elm none")
                click(120, 296)
                expect_title("disabled", " elm none")
                click(120, 344)
                expect_title("prevented", " elm none")
                click(120, 392)
                expect_title("link", " elm none #terms")
                if failures:
                    sys.exit("\n".join(failures))
                print("PASS type after a label click, Space, disabled and canceled controls, nested link")
                sys.exit(0)
            if radios:
                # Stay put while both choices are on screen. Exercise a move
                # over a long price list and wrap in both directions.
                expect_title("first", "bike true true 0")
                key(116)
                expect_title("visible", "parcel true true 0")
                key(116)
                expect_title("below", "pickup true true ")
                key(116)
                expect_title("wrap", "bike true true ")
                key(111)
                expect_title("reverse", "pickup true true ")
                if failures:
                    sys.exit("\n".join(failures))
                print("PASS arrow keys keep each radio choice in view in both directions")
                sys.exit(0)
            if choices_test:
                # Browser defaults vary. Each pair after the first records
                # an author-sized checkbox and radio, in CSS pixels.
                sizes = "22x22 22x22 32x32 32x32 11x11 11x11 32x18 32x18 24x24 24x24"
                value = expect_title("before", sizes)
                offset = 7 if sys.argv[1] == "firefox" else 0
                click(195, 216 + offset)
                expect_title("outer", "wide Email true")
                key(65)
                expect_title("toggle", "wide Email false")
                click(195, 462 + offset)
                expect_title("radio", "wide Office true")
                if failures:
                    sys.exit("\n".join(failures))
                print("PASS checkbox and radio sizes, edge click, Space and group change", value.strip())
                sys.exit(0)
            if marks:
                firefox = sys.argv[1] == "firefox"
                for x in (82, 311):
                    modified_click(37, x, 175 if firefox else 168)
                key(64, 11)
                time.sleep(0.4)
                click(592, 244)
                key(117)
                expect_title("content", "Oak · ")
                key(37, 41)
                for code in (58, 31, 57, 28):
                    key(code)
                time.sleep(0.5)
                key(9)
                before = expect_title("result", " · true")
                modified_click(50, 508 if firefox else 667, 20)
                expect_title("range", " · true")
                key(117)
                after = expect_title("down", " · true")
                key(37, 25)
                expect_title("survivor", "Business cards")
                if failures:
                    sys.exit("\n".join(failures))
                start, end = (int(title.split("Oak · ")[1].split(" · ")[0]) for title in (before, after))
                if end <= start:
                    sys.exit(f"Page Down did not scroll after selecting tabs ({start} to {end})")
                print(f"PASS Find, Shift-click, Page Down ({start} to {end}) and close selected tabs")
                sys.exit(0)
            if motion:
                xt.XTestFakeMotionEvent(d, -1, 164, 305, 0)
                lib.XSync(d, 0)
                shot("point")
                for code, old, new in [(68, "north", "south"), (70, "south", "north")]:
                    key(code)
                    events = sorted(
                        [
                            f"{kind}{action}-{row}"
                            for kind in ("mouse", "pointer")
                            for action, row in [("out", old), ("over", new)]
                        ]
                    )
                    expect_title(new, f"{new} {','.join(events)} 0")
                if failures:
                    sys.exit("\n".join(failures))
                print("PASS hover follows reordered links without movement events")
                sys.exit(0)

            if capture:
                for row, y in [("standard", 281), ("express", 395), ("standard", 281)]:
                    click(106, y)
                    if row == "standard":
                        events = "pointerdown – button, mousedown – button, pointerup – row, mouseup – row, click – row"
                    else:
                        events = "pointerdown – button, pointerup – row, click – row"
                    expect_title(row, row + " " + events)
                if failures:
                    sys.exit("\n".join(failures))
                print("PASS mouse capture, canceled pointerdown and next press")
                sys.exit(0)

            if purchase:
                ff = sys.argv[1] == "firefox"
                click(327, 259 + 7 * ff)
                key(115)
                for code in (26, 46, 58, 65, 11, 16, 19):
                    key(code)
                prefix = "Office printer elm 270 / "
                expect_title("quote", prefix + "22 / true / Within budget")
                for x in (90, 315):
                    modified_click(37, x, 164 + 7 * ff)
                for code, vendor in ((11, "Elm Office"), (12, "Reed Print")):
                    key(64, code)
                    expect_title(vendor.split()[0], vendor)
                key(64, 10)
                click(381, 259 + 7 * ff)
                key(115)
                key(113)
                expect_title("draft", prefix + "21 / true / Within budget")
                if failures:
                    sys.exit("\n".join(failures))
                for method in ("shortcut", "middle"):
                    if method == "shortcut":
                        key(37, 25)
                    else:
                        click(91, 20, 2)
                    expect_title(method + "-away", "Elm Office")
                    key(37, 50, 28)
                    expect_title(method + "-recovered", prefix if ff else prefix + "21 / true")
                key(37, 27)
                expect_title("reload", prefix if ff else prefix + "21 / true")
                if not ff and not failures:
                    key(38)
                    expect_title("continue", "Office printer elm 27a0 / 22 / true")
                if failures:
                    sys.exit("\n".join(failures))
                print("PASS prefilled purchase note survives two closes, undo and reload")
                sys.exit(0)

            if resume:
                ff = sys.argv[1] == "firefox"
                click(187, 221 + 7 * ff)
                for code in (38, 39, 40, 113):
                    key(code)
                expect_title("draft", "note true asd 2")
                for _ in range(3):
                    key(23)
                expect_title("third", "supplies true asd 2")
                key(36)
                expect_title("away", "Columbus")
                key(64, 113)
                expect_title("return", "supplies true asd 2")
                key(23)
                expect_title("continue", "reviewed true asd 2")
                for i in range(3):
                    modified_click(37, 106 + 210 * i, 294 + 7 * ff)
                time.sleep(0.6)
                click(84, 225 + 7 * ff)
                key(115)
                key(113)
                expect_title("before", "note true asd 2")
                click(306, 20)
                expect_title("second", "Atlas")
                modified_click(50, 685 if ff else 817, 20)
                expect_title("range", "Atlas")
                key(37, 25)
                expect_title("survivor", "note true asd 2")
                if not failures:
                    key(57)
                    expect_title("typed", "note true asnd 3")
                    key(37, 50, 28)
                    # Firefox can activate another member of the restored
                    # selection. Verify all three positions in both browsers.
                    if ff:
                        shot("restored")
                    else:
                        expect_title("restored", "Atlas")
                    for code, title in enumerate(("Atlas", "Baltimore", "Columbus"), 11):
                        key(64, code)
                        expect_title(title, title)
                if failures:
                    sys.exit("\n".join(failures))
                print("PASS Back, next field and typing into the surviving draft after bulk close")
                sys.exit(0)

            if edges:
                from PIL import Image, ImageDraw

                # The first three rows alternate checkboxes and CSS boxes at
                # shifted origins. Count enclosed interiors, independent of
                # border radius and pixel rounding at the corners.
                for step in range(1, 8):
                    key(37, 21)
                    if step not in (5, 7):
                        continue
                    frame = "150" if step == 5 else "170"
                    shot(frame)
                    crop = (15, 204, 434, 348) if step == 5 else (15, 220, 490, 384)
                    with Image.open(test / (frame + ".png")) as image:
                        mask = image.crop(crop).convert("L").point(lambda shade: 255 if shade >= 202 else 0)
                    ImageDraw.floodfill(mask, (0, 0), 0)
                    enclosed = 0
                    while box := mask.getbbox():
                        x = box[0]
                        y = next(y for y in range(mask.height) if mask.getpixel((x, y)))
                        before = mask.histogram()[255]
                        ImageDraw.floodfill(mask, (x, y), 0)
                        if before - mask.histogram()[255] > 75:
                            enclosed += 1
                    if enclosed != 36:
                        failures.append(f"{frame}% zoom enclosed {enclosed}/36 controls and boxes")
                if failures:
                    sys.exit("\n".join(failures))
                print("PASS all 36 borders at both 150% and 170%")
                sys.exit(0)

            if order:
                y = 256 if sys.argv[1] == "firefox" else 249
                modified_click(37, 623, y)
                expect_title("pair", "01 Atlas")
                key(37, 25)
                expect_title("elm", "05 Elm")
                key(37, 50, 28)
                expect_title("restored", "01 Atlas")
                for x in (83, 263, 443):
                    modified_click(37, x, y)
                expect_title("before", "01 Atlas")
                for step in range(2):
                    key(37, 25)
                    expect_title(f"closed{step}", "02 Birch")
                    key(64, 10)
                    expect_title(f"first{step}", "02 Birch")
                    key(64, 18)
                    expect_title(f"last{step}", "05 Elm")
                    key(37, 50, 28)
                    expect_title(f"undo{step}", "01 Atlas")
                if failures:
                    sys.exit("\n".join(failures))
                for _ in range(4):
                    key(64, 18)
                    key(37, 25)
                    time.sleep(0.3)
                expect_title("clear", "01 Atlas")
                for i in range(1, 12):
                    modified_click(37, 83, y)
                    key(37, 23)
                    expect_title(f"level{i + 1}", f"{i + 1:02} {names[i]}")
                    if failures:
                        sys.exit("\n".join(failures))
                key(64, 18)
                expect_title("last", "12 Leaf")
                key(37, 50, 23)
                expect_title("back", "11 Knox")
                if failures:
                    sys.exit("\n".join(failures))
                print("PASS surviving tab order, repeated undo and twelve reachable levels")
                sys.exit(0)

            if selection:
                ff = sys.argv[1] == "firefox"

                def queue(start, end):
                    for i in range(start, end):
                        modified_click(37, 83 + (i % 4) * 180, 249 + (i // 4) * 48 + 7 * ff)
                    time.sleep(0.5)

                queue(0, 3)
                key(64, 11)
                expect_title("second", "02 Birch")
                # The same pixel must still be title text after a range selection.
                x = 690 if ff else 819
                modified_click(50, x, 20)
                expect_title("range", "02 Birch")
                click(x, 20)
                expect_title("activate", "04 Delta")
                if failures:
                    sys.exit("\n".join(failures))
                # Firefox inserts new children before previously selected tabs.
                # Start the long queue with the parent alone in both browsers.
                for _ in range(3):
                    key(64, 18)
                    key(37, 25)
                    time.sleep(0.25)
                expect_title("clear", "01 Atlas")
                queue(0, 23)
                expect_title("queue", "01 Atlas")
                modified_click(37, 190 if ff else 250, 20)
                modified_click(37, 287 if ff else 375, 20)
                shot("three")
                key(37, 25)
                expect_title("neighbor", "04 Delta")
                key(37, 50, 28)
                if not ff:
                    expect_title("undo", "01 Atlas")
                    key(64, 13)
                    expect_title("fourth", "04 Delta")
                else:
                    shot("undo")
                if failures:
                    sys.exit("\n".join(failures))
                print("PASS stationary tab targets and next visible survivor")
                sys.exit(0)

            if ownership:
                click(255, 198 + (7 if sys.argv[1] == "firefox" else 0))
                for code in (38, 39, 40, 113):
                    key(code)
                expect_title("draft", "asd 2 permit 1 1 1 1")
                key(37, 46)
                expect_title("address", "asd 2 permit 0 0 0 0")
                key(9)
                if sys.argv[1] != "firefox":
                    expect_title("return", "asd 2 permit 1 1 1 1")
                    key(57)
                    expect_title("continued", "asnd 3 permit 1 1 1 1")
                if failures:
                    sys.exit("\n".join(failures))
                print("PASS page focus styles and address focus")
                sys.exit(0)

            if links:
                from PIL import Image

                ff = sys.argv[1] == "firefox"

                def colors(frame, expected, changed=False):
                    expect_title(frame, "Private " + ("other" if changed else "old") + ".html")
                    if ff:
                        return  # Firefox can paint other links to the same destination.
                    with Image.open(test / (frame + ".png")) as image:
                        # Empty and explicit self-references resolve to this
                        # document. A link with an empty fragment is distinct.
                        for index, visited in enumerate([*expected, True, True, False]):
                            y = 218 + 58 * index
                            region = image.crop((34, y, 284, y + 54)).convert("RGB")
                            palette = {rgb: n for n, rgb in region.getcolors(65536)}
                            blue = palette.get((0, 64, 192), 0)
                            purple = palette.get((128, 0, 96), 0)
                            if (purple if visited else blue) < 50 or (blue if visited else purple) > 0:
                                failures.append(f"{frame} link {index + 1} had {blue} blue and {purple} purple pixels")

                colors("start", [False] * 4)
                key(68)  # F2 changes the final destination.
                for y in (241, 297, 412):
                    modified_click(37, 91, y + ff * 7)
                colors("opened", [True, True, False, True], True)
                key(37, 25)
                expect_title("away", "east")
                key(37, 50, 28)
                colors("reopened", [True, True, False, False])
                key(37, 27)
                time.sleep(0.7)
                colors("reload", [True, True, False, False])
                key(70)  # F4 gives the first link a different href.
                colors("changed", [False, True, False, False])
                if failures:
                    sys.exit("\n".join(failures))
                print("PASS link state privacy and recovery")
                sys.exit(0)

            if fields:
                from PIL import Image

                ff = sys.argv[1] == "firefox"
                for attempt, action in enumerate(("middle", "button"), 1):
                    click(100, 258, 2)
                    click(310, 474 + (7 if ff else 0))
                    key(115)
                    key(26)  # e
                    shot(action + "-draft")
                    if action == "middle":
                        click(360, 21, 2)
                    else:
                        click(478 if ff else 552, 29 if ff else 21)
                    key(24)  # q
                    expect_title(action, "equipment" + "eq" * attempt)
                click(140, 625)
                for word, codes in (("shared", (39, 43, 38, 27, 26, 40)), ("audio", (38, 30, 40, 31, 32))):
                    key(37, 41)
                    for code in codes:
                        key(code)
                    shot(word)
                    key(9)
                    shot(word + "-escape")
                    key(37, 41)
                    shot(word + "-reopen")
                    key(37, 38)
                    key(22)
                    shot(word + "-clear")
                    key(9)
                    if not ff:
                        for suffix, active in (("", True), ("-escape", False), ("-reopen", True), ("-clear", False)):
                            frame = word + suffix
                            with Image.open(test / (frame + ".png")) as image:
                                box = (35, 315, 610, 416) if word == "shared" else (35, 437, 610, 504)
                                colors = dict((rgb, n) for n, rgb in image.convert("RGB").crop(box).getcolors(65536))
                                if (colors.get((255, 218, 79), 0) > 80) != active:
                                    failures.append("Unexpected field highlight in " + frame)
                # A live drag can ask for layout while the field's editor is
                # updating the selection. Exercise both editors after Find.
                for kind, top in (("input", 470), ("textarea", 350)):
                    y = top + (20 if ff and kind == "input" else 7 if ff else 0)
                    # Collapse any selection left by the browser, so this is
                    # a fresh selection rather than a drag of selected text.
                    click(350, y)
                    xt.XTestFakeMotionEvent(d, -1, 60, y, 0)
                    xt.XTestFakeButtonEvent(d, 1, 1, 0)
                    lib.XSync(d, 0)
                    time.sleep(0.12)
                    for x in range(70, 220, 15):
                        xt.XTestFakeMotionEvent(d, -1, x, y, 0)
                        lib.XSync(d, 0)
                        time.sleep(0.04)
                    xt.XTestFakeButtonEvent(d, 1, 0, 0)
                    lib.XSync(d, 0)
                    if app.poll() is not None:
                        sys.exit("Browser exited during drag in " + kind)
                    expect_title("drag-" + kind, "Selected " + kind)
                if failures:
                    sys.exit("\n".join(failures))
                print("PASS typing after background close and Find in fields")
                sys.exit(0)

            if contrast:
                from PIL import Image

                for name in ("input", "textarea", "p"):
                    key(23)
                    expect_title(name, "Workshop " + name)
                    with Image.open(test / (name + ".png")) as image:
                        pixels = dict((rgb, n) for n, rgb in image.convert("RGB").getcolors(65536))
                        if pixels.get((255, 238, 128), 0) < 800 or pixels.get((19, 35, 53), 0) < 80:
                            failures.append("Missing selection background or foreground in " + name)
                key(37, 41)
                for code in (46, 31, 41, 28, 53):  # liftx
                    key(code)
                shot("miss")
                key(9)
                key(37, 41)
                shot("selected")
                if sys.argv[1] != "firefox":
                    with Image.open(test / "selected.png") as image:
                        query = image.convert("RGB").crop((192, 48, 236, 72))
                        pixels = dict((rgb, n) for n, rgb in query.getcolors(65536))
                        ink, paper = (
                            ((31, 34, 37), (192, 217, 253)) if theme == "daylight" else ((243, 244, 249), (61, 86, 138))
                        )
                        if pixels.get(ink, 0) < 5 or pixels.get(paper, 0) < 100:
                            failures.append("Unreadable selected query in " + theme)
                if failures:
                    sys.exit("\n".join(failures))
                print("PASS selected text colors and failed query")
                sys.exit(0)

            if invoice:
                key(23)
                key(23)
                expect_title("company", "company 0 18 West Street Studio")
                key(23)
                expect_title("order", "order 0 6")
                key(23)
                expect_title("notes", "notes 0 0")
                key(23)
                expect_title("override", "account 4 8 West Street Studio 8")
                for _ in range(3):
                    key(50, 23)
                if "company" not in expect_title("return", "company 0 18"):
                    sys.exit("Did not return to the company field")
                key(27)
                expect_title("replace", "company 1 1 r ")
                key(50, 23)
                key(36)
                time.sleep(0.8)
                shot("missing")
                if sys.argv[1] == "firefox":
                    key(64, 113)
                else:
                    key(36)
                expect_title("back", "June invoice")
                if failures:
                    sys.exit("\n".join(failures))
                print("PASS keyboard selection, replacement, focus override and missing receipt recovery")
                sys.exit(0)

            if dispatch:
                key(37, 28)
                time.sleep(0.5)
                key(37, 50, 23)
                expect_title("start", "Handoff Lines")
                for _ in range(3):
                    key(23)
                if "editing" not in expect_title("focused", "editing"):
                    sys.exit("Did not reach the draft")
                key(115)  # End
                for code in (26, 13, 13, 65, 25, 12, 17):  # e44 w38
                    key(code)
                expect_title("draft", "Lines e44 w38")
                key(37, 25)
                time.sleep(0.8)
                key(37, 50, 28)
                time.sleep(1)
                title = expect_title("reopened", "Lines e44 w38")
                if sys.argv[1] != "firefox" and "editing" not in title:
                    failures.append("The reopened draft did not have focus")
                if failures:
                    sys.exit("\n".join(failures))
                print("PASS prefilled draft with a separate prompt")
                sys.exit(0)

            if reading:
                ff = sys.argv[1] == "firefox"
                key(37, 28)
                time.sleep(0.5)
                key(37, 50, 23)
                expect_title("start", "Office handbook")
                key(37, 41)
                for code in (33, 38, 29, 27, 32, 46, 46):  # payroll
                    key(code)
                shot("find")
                key(9)
                key(23)
                expect_title("exceptions", "Reading See exceptions")
                key(37, 25)
                time.sleep(0.7)
                key(37, 50, 28)
                time.sleep(1)
                expect_title("restored", "Office handbook" if ff else "Reading See exceptions")
                key(23)
                expect_title("next", "Reading Overview" if ff else "Reading Contact payroll")
                key(37, 41)
                shot("query")
                if failures:
                    sys.exit("\n".join(failures))
                print("PASS reading after undo")
                sys.exit(0)

            if boundary:
                ff = sys.argv[1] == "firefox"
                delta = 7 if ff else 0
                first_window = child.value

                def focus_window(original):
                    # Standalone XWayland provides no focus policy. Check
                    # Classic before sending input. Firefox needs a handoff
                    # to the surviving window after closing the new one.
                    for _ in range(30):
                        time.sleep(0.1)
                        lib.XQueryPointer(
                            d, lib.XDefaultRootWindow(d), byref(host), byref(child), *[byref(c) for c in coords]
                        )
                        if child.value and (child.value == first_window) == original:
                            actual = c_ulong()
                            lib.XGetInputFocus(d, byref(actual), byref(c_int()))
                            if actual.value != child.value:
                                if not (ff and original):
                                    continue
                                lib.XSetInputFocus(d, child, 1, 0)
                                lib.XSync(d, 0)
                            time.sleep(0.55)
                            return
                    sys.exit("Window transition did not complete")

                click(216, 195 + delta)
                key(38)
                key(39)
                key(37, 41)
                for code in (42, 38, 27, 40, 26, 57):  # garden
                    key(code)
                shot("find")
                key(9)
                key(23)
                expect_title("ninth", "desk9")
                key(36)
                expect_title("opened", "Team desk")
                key(64, 113)
                expect_title("returned", "Return register")
                key(37, 110)  # Ctrl+Home
                expect_title("top", "y0")
                key(23)
                expect_title("next", "note y0")
                xt.XTestFakeKeyEvent(d, 50, 1, 0)
                click(83, 347 + delta)
                xt.XTestFakeKeyEvent(d, 50, 0, 0)
                lib.XSync(d, 0)
                focus_window(False)
                expect_title("desk", "Team desk")
                click(167, 197 + delta)
                for code in (30, 27, 42, 26, 57, 28):  # urgent
                    key(code)
                expect_title("draft", "Team desk [urgent] note")
                key(37, 25)
                focus_window(True)
                expect_title("original", "Return register")
                key(37, 50, 57)
                focus_window(False)
                expect_title("reopened", "Team desk [urgent]" if ff else "Team desk [urgent] note")
                if failures:
                    sys.exit("\n".join(failures))
                print("PASS Find, Back, Ctrl+Home, Tab and last-tab window recovery")
                sys.exit(0)

            if strip:
                ff = sys.argv[1] == "firefox"
                delta = 6 if ff else 0
                click(95, 428 + delta)
                expect_title("last", "[finish]")
                key(23)
                expect_title("edge", "[outside]")
                key(50, 23)
                if not ff:
                    # Classic has a tab search button before its active tab.
                    key(50, 23)
                expect_title("reverse", "[finish] ring")
                click(150, 193 + delta)
                key(50, 23)
                expect_title("back", "[outside]")
                key(23)
                expect_title("return", "[room]")
                click(150, 193 + delta)
                key(53)
                key(23)
                expect_title("cancelled", "[room]")
                key(22)
                key(23)
                expect_title("reserve", "[reserve]")

                key(36)
                time.sleep(0.4)
                click(95, 428 + delta)
                key(23)
                expect_title("frame", "[status]")
                key(23)
                expect_title("past-frame", "[outside]")

                def chord(code, x, y):
                    xt.XTestFakeKeyEvent(d, code, 1, 0)
                    click(x, y)
                    xt.XTestFakeKeyEvent(d, code, 0, 0)
                    lib.XSync(d, 0)
                    time.sleep(0.25)

                for y in (275, 328, 381):
                    chord(37, 91, y + delta)
                shot("opened")
                key(64, 12)
                expect_title("third", "West dispatch")
                chord(37, 325, 21)
                expect_title("add", "West dispatch")
                key(37, 25)
                time.sleep(0.5)
                key(64, 11)
                expect_title("closed", "Shift report")
                key(37, 50, 28)
                time.sleep(1)
                key(64, 11)
                expect_title("restored-second", "East dispatch")
                key(64, 12)
                expect_title("undo", "West dispatch")
                key(64, 10)
                expect_title("first", "Night dispatch")
                chord(50, 580, 21)
                shot("range")
                key(9)
                shot("cleared")
                xt.XTestFakeMotionEvent(d, -1, 130, 20, 0)
                xt.XTestFakeButtonEvent(d, 3, 1, 0)
                xt.XTestFakeButtonEvent(d, 3, 0, 0)
                lib.XSync(d, 0)
                shot("context")
                if not ff:
                    click(115, 60)
                    shot("pin")
                    for _ in range(10):
                        key(37, 28)
                    time.sleep(1)
                    shot("dense")
                    key(64, 10)
                    expect_title("queue", "Night dispatch")
                if failures:
                    sys.exit("\n".join(failures))
                print("PASS focus handoff, prevented Tab and selected tabs")
                sys.exit(0)

            if history:
                click(120, 255)
                for code in (25, 26, 39, 28):  # west
                    key(code)
                expect_title("typed", "Handoff [west] clear")
                click(130, 369 if sys.argv[1] == "firefox" else 364)
                key(11)
                expect_title("before", "Handoff [west] filled")
                # Keep the window open via a background service log.
                xt.XTestFakeMotionEvent(d, -1, 90, 420, 0)
                xt.XTestFakeButtonEvent(d, 2, 1, 0)
                xt.XTestFakeButtonEvent(d, 2, 0, 0)
                lib.XSync(d, 0)
                time.sleep(0.7)
                click(60, 457)
                time.sleep(1)
                shot("missing")
                key(37, 25)
                time.sleep(0.4)
                key(37, 50, 28)
                time.sleep(1)
                shot("reopened")
                key(64, 113)
                expect_title("returned", "Handoff [west] clear")
                if failures:
                    sys.exit("\n".join(failures))
                print("PASS previous entry recovered after closing the error tab, autocomplete off respected")
                sys.exit(0)

            if editing:
                key(23)
                key(37, 38)
                key(37, 54)  # Copy Birch
                key(23)
                key(37, 55)
                key(37, 55)
                expect_title("duplicate", "[BirchBirch] 10-10")
                key(37, 52)
                expect_title("undo", "[Birch] 5-5")
                key(37, 50, 52)
                expect_title("redo", "[BirchBirch] 10-10")
                key(68)  # F2 cancels the next beforeinput historyUndo.
                key(37, 52)
                expect_title("canceled", "[BirchBirch] 10-10")
                key(37, 52)
                expect_title("retried", "[Birch] 5-5")
                key(74)  # F8 selects the middle three letters.
                key(37, 53)  # Cut
                expect_title("cut", "[Bh] 1-1")
                key(37, 52)
                expect_title("selection", "[Birch] 1-4")
                key(38)
                key(39)
                expect_title("typing", "[Bash] 3-3")
                key(37, 29)  # Ctrl+Y cannot replay after branching.
                expect_title("branch", "[Bash] 3-3")
                key(37, 52)
                expect_title("group", "[Birch] 1-4")
                key(70)  # F4 simulates an external update.
                key(37, 52)
                expect_title("external", "[Updated]")
                if failures:
                    sys.exit("\n".join(failures))
                print("PASS duplicate paste, undo, redo, cancellation, cut, selection, typing and script reset")
                sys.exit(0)

            # The window is focused explicitly above. Click the field because
            # focusing the test window can dismiss the page's autofocus.
            click(183, 240 if sys.argv[1] == "firefox" else 228)
            for k in [27, 31, 55, 26, 27]:
                key(k)  # river
            expect_title("edited", "Departures [river]")
            key(37, 27)  # Ctrl+R
            time.sleep(1)
            expect_title("reloaded", "Departures [river]")
            key(37, 41)
            for k in [41, 26, 27, 27, 29]:
                key(k)  # ferry
            time.sleep(0.5)
            key(50, 36)  # Shift+Enter wraps to the last, nested match
            shot("last")
            key(9)
            expect_title("dismissed", "Departures")
            key(36)
            expect_title("followed", "Line spacing")
            for _ in range(6):
                key(37, 21)  # Ctrl+=
            key(37, 41)
            key(14)  # 5
            key(13)  # 4
            time.sleep(0.4)
            key(9)
            key(23)  # focus the next link
            expect_title("enlarged", "visible focused private script")
            key(37, 19)  # Ctrl+0
            expect_title("reset", "visible focused private script")
            key(37, 36)  # Ctrl+Enter on the link
            time.sleep(0.5)
            expect_title("opened", "visible focused private script keyboard")
            key(64, 113)
            expect_title("back", "Departures")
            if failures:
                sys.exit("\n".join(failures))
            print("PASS draft reload, Find, link activation, zoom, selector privacy and return")
            sys.exit(0)
        # X11 keycodes for a US keyboard. Keep the search case independent of tab order.
        key(37, 41)  # Ctrl+F
        for k in [27, 31, 55, 26, 27]:
            key(k)  # river
        shot("first")
        key(9)
        key(69)  # F3
        shot("second")
        key(9)
        key(37, 42)  # Ctrl+G
        shot("third")
        key(9)
        key(37, 50, 21)
        key(37, 50, 21)
        shot("zoom")
        key(37, 19)
        xt.XTestFakeMotionEvent(d, -1, 155, 253 if sys.argv[1] == "firefox" else 246, 0)
        lib.XSync(d, 0)
        shot("destination")
        xt.XTestFakeButtonEvent(d, 2, 1, 0)
        xt.XTestFakeButtonEvent(d, 2, 0, 0)
        lib.XSync(d, 0)
        shot("middle")
        key(37, 23)
        shot("switch")
        key(37, 25)
        shot("closed")
        key(37, 50, 28)
        shot("reopen")
        # Return to Field notes, leave an unfinished edit and open two
        # consecutive address fields. Local files must stay out of disk history.
        key(37, 50, 23)
        time.sleep(0.5)
        click(515, 244 if sys.argv[1] != "firefox" else 255)
        for k in [27, 31, 55, 26, 27]:
            key(k)
        shot("before-undo")
        key(37, 25)
        time.sleep(0.5)
        key(37, 50, 28)
        time.sleep(0.6)
        shot("after-undo")
        for label, codes in (("rain", [27, 38, 31, 57]), ("maps", [58, 38, 33, 39])):
            key(37, 28)
            time.sleep(0.3)
            for k in codes:
                key(k)
            shot(label)
        for _ in range(9):
            key(37, 28)
            time.sleep(0.2)
        shot("overflow")
        if app.poll() is not None:
            raise RuntimeError("Browser exited before the final capture")
    finally:
        if app:
            app.terminate()
            app.wait(timeout=6)
        if xway:
            xway.terminate()
        sway.terminate()
        sway.wait(timeout=6)

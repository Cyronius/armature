# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.
"""Exercise focus, reading, Find feedback, text edits and activation on a private Linux AT-SPI bus."""

import os
from pathlib import Path
import subprocess
import sys
import tempfile


def desktop(binary, output):
    import gi

    gi.require_version("Atspi", "2.0")
    from gi.repository import Atspi, GLib

    bus = ["gdbus", "call", "--session", "--dest", "org.a11y.Bus", "--object-path", "/org/a11y/bus", "--method"]
    subprocess.run(
        [*bus, "org.freedesktop.DBus.Properties.Set", "org.a11y.Status", "IsEnabled", "<true>"],
        check=True,
    )
    address = subprocess.check_output([*bus, "org.a11y.Bus.GetAddress"], text=True).split("'")[1]
    os.environ["AT_SPI_BUS_ADDRESS"] = address
    registry = subprocess.Popen(["/usr/lib/at-spi2-registryd"])
    try:
        Atspi.init()
        seen = []
        feedback = []
        typed = []

        def record(event, *_):
            if event.type.startswith(("object:announcement", "object:text-changed:insert")):
                try:
                    label = event.source.get_name()
                except GLib.Error:
                    return
                value = str(event.any_data)
                print("Feedback", event.type, repr(label), repr(value), flush=True)
                if event.type.startswith("object:announcement"):
                    feedback.append(value)
                elif label == "Key tag":
                    typed.append(value)
                return
            if event.detail1:
                try:
                    role = event.source.get_role_name()
                    label = event.source.get_name()
                except GLib.Error as exc:
                    print("Unavailable focus target", exc, flush=True)
                    return
                print("Focus", role, repr(label), flush=True)
                seen.append((role, label))
                if role == "button" and label == "Record":
                    print("Click", Atspi.Action.do_action(event.source, 0), flush=True)

        listener = Atspi.EventListener.new(record)
        for event in ("object:state-changed:focused", "object:announcement", "object:text-changed:insert"):
            if not listener.register(event):
                raise RuntimeError(f"Could not register AT-SPI listener for {event}")
        loop = GLib.MainLoop()
        runner = Path(__file__).with_name("desktop.py")
        log = Path(output) / "desktop.log"
        log.parent.mkdir(parents=True, exist_ok=True)
        with (
            log.open("w") as stream,
            subprocess.Popen([sys.executable, runner, binary, output, "--accessibility"], stdout=stream) as session,
        ):

            def poll():
                if session.poll() is not None:
                    loop.quit()
                    return False
                return True

            GLib.timeout_add(150, poll)
            loop.run()
            print(log.read_text(), end="")
            if session.returncode:
                raise SystemExit(session.returncode)
        for name in ("Entrance", "Staff lockers", "Key tag", "Record"):
            if not any(label == name for _, label in seen):
                raise SystemExit(f"Missing focus event for {name}")
        if not any("find" in label.lower() for _, label in seen if label):
            raise SystemExit("No toolbar Find focus event")
        if "AT-SPI paragraph True" not in log.read_text():
            raise SystemExit("The key tag paragraph was unavailable through AT-SPI Text")
        if "25" not in "".join(typed):
            raise SystemExit("Missing AT-SPI text insertion events for the key tag")
        if binary != "firefox":
            if "Key tag accepted" not in feedback:
                raise SystemExit("Missing implicit output announcement")
            if ("document web", "Facilities rota") not in seen:
                raise SystemExit("Missing named document at viewport focus")
            if "Keys" not in feedback or "Facilities rota" not in feedback[feedback.index("Keys") + 1 :]:
                raise SystemExit("Missing document announcements after navigation or Back")
            if not any("This field is required." in value for value in feedback):
                raise SystemExit("Missing required field announcement")
        if binary != "firefox" and not any(
            value == "No matches" and "1 of 1" in feedback[i + 1 :] for i, value in enumerate(feedback)
        ):
            raise SystemExit("Find did not announce the miss and correction")
        if "Recorded 25" not in log.read_text():
            raise SystemExit("AT-SPI button action did not record the key tag")
        print("PASS focus, paragraph reading, text insertion and AT-SPI click")
    finally:
        registry.terminate()
        registry.wait(timeout=5)


if __name__ == "__main__":
    if len(sys.argv) != 3:
        sys.exit("usage: accessibility.py firefox|/path/to/servoshell OUTPUT_DIRECTORY")
    if os.environ.get("CLASSIC_PRIVATE_BUS") == os.environ.get("DBUS_SESSION_BUS_ADDRESS", "absent"):
        desktop(*sys.argv[1:])
    else:
        with tempfile.TemporaryDirectory() as temp:
            env = dict(
                os.environ,
                XDG_CONFIG_HOME=temp,
                XDG_CACHE_HOME=temp,
                XDG_RUNTIME_DIR=temp,
                XDG_CURRENT_DESKTOP="sway",
                GSETTINGS_BACKEND="memory",
                GTK_USE_PORTAL="0",
                GTK_MODULES="atk-bridge",
                MOZ_ACCESSIBILITY_ATSPI="1",
                NO_AT_BRIDGE="0",
                LC_ALL="C.UTF-8",
            )
            for key in ("AT_SPI_BUS_ADDRESS", "DISPLAY", "WAYLAND_DISPLAY", "DBUS_SESSION_BUS_ADDRESS"):
                env.pop(key, None)
            # Start only the accessibility bus. Desktop portals would otherwise
            # mount filesystems in the test's disposable runtime directory.
            root = Path(temp)
            (root / "org.a11y.Bus.service").symlink_to("/usr/share/dbus-1/services/org.a11y.Bus.service")
            config = root / "bus.conf"
            config.write_text(
                "<busconfig><type>session</type><listen>unix:tmpdir=/tmp</listen><auth>EXTERNAL</auth>"
                f'<servicedir>{root}</servicedir><policy context="default"><allow send_destination="*"/>'
                '<allow receive_sender="*"/><allow own="*"/></policy></busconfig>'
            )
            command = [
                "dbus-run-session",
                f"--config-file={config}",
                "--",
                "sh",
                "-c",
                'export CLASSIC_PRIVATE_BUS="$DBUS_SESSION_BUS_ADDRESS"; exec "$@"',
                "classic",
                sys.executable,
                *sys.argv,
            ]
            sys.exit(subprocess.run(command, env=env).returncode)

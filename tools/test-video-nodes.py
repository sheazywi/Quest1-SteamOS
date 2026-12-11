#!/usr/bin/env python3
"""Offline Linux test of the exact helper and unit installed by holo-steam-session.sh."""
import os
from pathlib import Path
import subprocess
import tempfile

source = (Path(__file__).resolve().parents[1] / "device/holo-steam-session.sh").read_text()


def installed(path):
    return source.split(f"cat > {path} <<'EOF'\n", 1)[1].split("\nEOF", 1)[0]


with tempfile.TemporaryDirectory() as folder:
    root = Path(folder)
    helper = root / "q1-video-nodes"
    body = installed("/usr/local/bin/q1-video-nodes").replace("/dev/video", folder + "/video")
    helper.write_text(body.replace("udevadm trigger", f"{root}/udevadm trigger"))
    helper.chmod(0o755)
    unit = installed("/etc/systemd/system/quest1-video-nodes.service")
    command = unit.split("ExecStart=", 1)[1].splitlines()[0]
    command = command.replace("/usr/local/bin/q1-video-nodes", str(helper))
    command = command.replace("/usr/bin/udevadm", str(root / "udevadm")).replace(" 60 ", " 1 ")
    env = dict(os.environ, PATH=folder + ":/usr/bin:/bin")
    # Exercise the access checks as the invoking user. Never send real udev events.
    (root / "setpriv").write_text('''#!/bin/sh
[ "$1 $2 $3 $4" = "--reuid=steamos --regid=steamos --init-groups --" ] || exit 2
shift 4
exec "$@"
''')
    (root / "udevadm").write_text('''#!/bin/sh
echo "$@" >> events
if [ "$REPAIR" = yes ]; then
    ln -sfn video32 video-dec0
    ln -sfn video33 video-enc0
fi
''')
    (root / "sleep").write_text('''#!/bin/sh
if [ "$REPAIR" = delayed ]; then
    ln -sfn video33 video-enc0
fi
exec /bin/sleep "$@"
''')
    for name in ("setpriv", "udevadm", "sleep"):
        (root / name).chmod(0o755)
    (root / "video32").symlink_to("/dev/null")
    (root / "video33").symlink_to("/dev/zero")
    events = root / "events"

    def trial(label, count, repair="yes"):
        events.write_text("")
        subprocess.run(command, cwd=root, env=dict(env, REPAIR=repair),
                       shell=True, timeout=5, check=True)
        assert events.read_text().splitlines() == [
            "trigger --action=add /sys/class/video4linux/video32 /sys/class/video4linux/video33"
        ] * count, label
        print("PASS", label)

    trial("both missing", 1)
    trial("already ready", 0)
    (root / "video-enc0").unlink()
    trial("delayed encoder", 1, repair="delayed")
    (root / "video-dec0").unlink()
    (root / "video-dec0").symlink_to("video33")
    trial("wrong decoder", 1)
    for path in ("/dev/ttyS0", "/dev/console", "/dev/tty0"):
        if Path(path).is_char_device() and not os.access(path, os.R_OK | os.W_OK):
            (root / "video32").unlink()
            (root / "video32").symlink_to(path)
            trial("insufficient access", 2, repair="no")
            break
    else:
        print("SKIP no inaccessible character device")
    (root / "video32").unlink()
    (root / "video32").touch()
    trial("non-device and timeout fallback", 2, repair="no")

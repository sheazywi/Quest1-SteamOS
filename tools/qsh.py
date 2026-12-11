#!/usr/bin/env python3
"""Run commands on the headset's native debug shell (busybox telnetd on 192.168.77.1:23).

  qsh.py 'cmd ...'                  run a command, print its output, exit with its status
  qsh.py --put LOCAL REMOTE         copy a file (raw TCP via busybox nc on port 9000)
  echo script | qsh.py -            run a script read from stdin
Runs from WSL (the USB NCM link is reachable through Windows' NAT)."""
import os
import re
import shlex
import socket
import sys
import time
import uuid

HOST = os.environ.get("QHOST", "192.168.77.1")


def strip_telnet(data: bytes) -> bytes:
    out = bytearray()
    i = 0
    while i < len(data):
        b = data[i]
        if b == 255 and i + 1 < len(data):  # IAC
            cmd = data[i + 1]
            i += 3 if cmd in (251, 252, 253, 254) else 2
            continue
        out.append(b)
        i += 1
    return bytes(out)


def emit(text: str) -> None:
    # 2026-12-11: on Windows the console's code page (cp1252) can't encode systemctl's bullets and box lines, and
    # sys.stdout.write raised UnicodeEncodeError after the command had run: write UTF-8 bytes instead.
    sys.stdout.buffer.write(text.encode("utf-8", errors="replace"))
    sys.stdout.flush()


def run(cmd: str, timeout: float = 600) -> int:
    s = socket.create_connection((HOST, 23), timeout=10)
    tag = uuid.uuid4().hex[:8]
    time.sleep(0.3)
    s.recv(65536)
    # quiet prompt/echo, then run the command and print a marker with its status
    s.sendall(b"stty -echo 2>/dev/null; PS1=''; export PS1\n")
    time.sleep(0.2)
    payload = f"{cmd}\necho __Q{tag}_$?__\n"
    s.sendall(payload.encode())
    buf = b""
    end = re.compile(rf"__Q{tag}_(\d+)__".encode())
    deadline = time.time() + timeout
    s.settimeout(1)
    while time.time() < deadline:
        try:
            chunk = s.recv(65536)
        except socket.timeout:
            continue
        if not chunk:
            break
        buf += strip_telnet(chunk)
        m = end.search(buf)
        if m:
            text = buf[: m.start()].decode(errors="replace").replace("\r", "")
            # drop the stty line's leftovers
            text = re.sub(r"^.*?PS1.*?\n", "", text, count=1, flags=re.S) if "PS1=''" in text else text
            emit(text)
            s.sendall(b"exit\n")
            s.close()
            return int(m.group(1))
    emit(buf.decode(errors="replace"))
    return 124


def put(local: str, remote: str) -> int:
    size = os.path.getsize(local)
    dest = shlex.quote(remote)
    with open(local, "rb") as f, socket.create_connection((HOST, 23), timeout=10) as ctl:
        time.sleep(0.3)
        ctl.recv(65536)
        ctl.sendall(f"nc -l -p 9000 > {dest}\n".encode())
        # 2026-12-11: SteamVR startup can delay nc. Include connect time in the budget.
        deadline = time.monotonic() + 15
        while True:
            remaining = deadline - time.monotonic()
            if remaining <= 0:
                print("qsh: the headset's nc listener did not come up", file=sys.stderr)
                return 1
            try:
                d = socket.create_connection((HOST, 9000), timeout=min(2, remaining))
                break
            except (ConnectionRefusedError, socket.timeout):
                time.sleep(min(0.5, remaining))
        with d:
            d.settimeout(30)
            while chunk := f.read(1 << 20):
                d.sendall(chunk)
            d.shutdown(socket.SHUT_WR)
            time.sleep(0.5)
    time.sleep(0.5)
    return run(f"[ $(wc -c < {dest}) -eq {size} ] && echo 'put ok' {dest} '({size} bytes)'")


if __name__ == "__main__":
    if len(sys.argv) >= 4 and sys.argv[1] == "--put":
        sys.exit(put(sys.argv[2], sys.argv[3]))
    cmd = sys.stdin.read() if sys.argv[1:] == ["-"] else " ".join(sys.argv[1:])
    sys.exit(run(cmd))

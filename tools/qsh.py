#!/usr/bin/env python3
"""Quest shell. Pair once over USB, then use pinned SSH over Wi-Fi by default.

  qsh.py --pair              install this PC's public key via USB and verify Wi-Fi
  qsh.py --status            check the paired Wi-Fi connection
  qsh.py --enable-discovery  set up mDNS on an already paired Quest
  qsh.py --usb 'cmd'         explicit USB rescue shell
  qsh.py 'cmd ...'           run a command and return its exit status
  echo script | qsh.py -     run a script read from stdin
  qsh.py --put LOCAL REMOTE  upload a file
  qsh.py --get REMOTE LOCAL  download a file over SSH
  qsh.py --shell             interactive SSH
  qsh.py --address IP        verify and remember a new Wi-Fi address
  qsh.py --unpair            revoke this PC's key via Wi-Fi
"""
import hashlib
import ipaddress
import os
import re
import shlex
import socket
import subprocess
import sys
import tempfile
import time
import uuid
from pathlib import Path

HOST = "192.168.77.1"  # Never redirect the unauthenticated rescue shell to Wi-Fi.
STATE = Path.home() / ".ssh" / "quest1"
KEY = STATE / "id_ed25519"
KNOWN = STATE / "known_hosts"
ADDRESS = STATE / "address"
CHECK = """set -- $SSH_CONNECTION
ip -o -4 addr show | awk -v ip="$3" '$2 ~ /^wl/ && index($4, ip "/")==1 {ok=1} END {exit !ok}' &&
test "$(id -u)" = 0"""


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


def run(cmd: str, timeout: float = 600, output=emit, pairing=False) -> int:
    source = ("192.168.77.2", 0) if pairing and os.name == "nt" else None
    s = socket.create_connection((HOST, 23), timeout=10, source_address=source)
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
            output(text)
            s.sendall(b"exit\n")
            s.close()
            return int(m.group(1))
    output(buf.decode(errors="replace"))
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


def address(value):
    ip = ipaddress.IPv4Address(value.removeprefix("root@"))
    if ip.is_loopback or ip.is_multicast or ip.is_unspecified or str(ip).startswith("192.168.77."):
        raise ValueError("expected the headset's Wi-Fi IPv4 address")
    return str(ip)


def save(path, value):
    with tempfile.NamedTemporaryFile(dir=STATE, delete=False, mode="w", encoding="ascii", newline="\n") as f:
        f.write(value + "\n")
    os.replace(f.name, path)


def ssh(host, command=None, **kwargs):
    # Only the USB-pinned host key and this PC's dedicated identity may authenticate.
    args = ["ssh", "-F", "none", "-i", str(KEY), "-o", "BatchMode=yes", "-o", "IdentitiesOnly=yes",
            "-o", "HostKeyAlias=quest1", "-o", "StrictHostKeyChecking=yes", "-o", "UpdateHostKeys=no",
            "-o", "UserKnownHostsFile=~/.ssh/quest1/known_hosts", "-o", "GlobalKnownHostsFile=none",
            "-o", "ConnectTimeout=5", "-o", "ServerAliveInterval=10", "-o", "ServerAliveCountMax=3",
            "-tt" if command is None else "-T", "root@" + address(host)]
    if command is not None:
        args.append(command)
        if "input" not in kwargs:
            kwargs.setdefault("stdin", subprocess.DEVNULL)
        kwargs.setdefault("timeout", 600)
    return subprocess.run(args, **kwargs).returncode


def reachable(host):
    try:
        return ssh(host, CHECK, timeout=7, stderr=subprocess.DEVNULL) == 0
    except (subprocess.TimeoutExpired, ValueError):
        return False


def resolve():
    # Never retry a user's command after an ambiguous disconnect. Only the
    # read-only probe can be repeated, including when DHCP recycled the IP.
    cached = ADDRESS.read_text().strip() if ADDRESS.exists() else ""
    if cached and reachable(cached):
        return cached
    key = KNOWN.read_bytes().split()[2]
    name = "q1-" + hashlib.sha256(key).hexdigest()[:16] + ".local"
    try:
        candidates = socket.gethostbyname_ex(name)[2]
    except socket.gaierror:
        candidates = []
    for host in dict.fromkeys(candidates):
        if reachable(host):
            save(ADDRESS, host)
            return host
    raise RuntimeError("Paired Quest unavailable. Check Remote Login, Wi-Fi and local multicast DNS.")


def enable_discovery(host):
    setup = Path(__file__).resolve().parents[1] / "device" / "q1-discovery.sh"
    if ssh(host, "timeout 20 sh -ec " + shlex.quote(setup.read_text(encoding="utf-8")), timeout=30):
        raise RuntimeError("SSH is paired but mDNS setup failed. Check Avahi and retry --enable-discovery.")


def verify(host):
    if not KEY.exists() or not KNOWN.exists():
        raise RuntimeError("Pair over USB first with --pair.")
    if ssh(host, CHECK, timeout=15):
        raise RuntimeError("Wi-Fi verification failed. Check Remote Login, the Wi-Fi address and LAN isolation.")


def remember(host):
    host = address(host)
    verify(host)
    save(ADDRESS, host)
    print("Verified the paired Quest over Wi-Fi. Wireless commands are now the default.")


def usb_pair_command(cmd):
    out = []
    if run(cmd, timeout=20, output=out.append, pairing=True):
        raise RuntimeError("USB pairing failed. Check SteamOS, Wi-Fi and sshd.")
    return "".join(out)


def pair():
    info = usb_pair_command(
        "ip -4 -o addr show scope global | awk '$2 ~ /^wl/ {split($4,a,\"/\"); print \"wifi=\" a[1]; exit}'; "
        "awk '{print \"host=\" $1 \" \" $2}' /etc/ssh/ssh_host_ed25519_key.pub")
    wifi = re.search(r"^wifi=([0-9.]+)$", info, re.M)
    host = re.search(r"^host=(ssh-ed25519 [A-Za-z0-9+/=]+)$", info, re.M)
    if not wifi or not host:
        raise RuntimeError("USB pairing needs SteamOS connected to Wi-Fi and an Ed25519 SSH host key.")
    ip = address(wifi[1])
    pin = "quest1 " + host[1]
    STATE.mkdir(mode=0o700, parents=True, exist_ok=True)
    if KNOWN.exists() and KNOWN.read_text().strip() != pin:
        raise RuntimeError("Different headset key. Verify the device and remove the old pairing first.")
    if not KEY.exists():
        subprocess.run(["ssh-keygen", "-q", "-t", "ed25519", "-N", "", "-C", "qsh", "-f", str(KEY)],
                       check=True, stdin=subprocess.DEVNULL)
    pub = subprocess.check_output(["ssh-keygen", "-y", "-f", str(KEY)], stdin=subprocess.DEVNULL,
                                  text=True).split()
    if pub[0] != "ssh-ed25519" or not re.fullmatch(r"[A-Za-z0-9+/=]+", pub[1]):
        raise RuntimeError("Unexpected public key format")
    save(KNOWN, pin)
    line = shlex.quote("restrict,pty ssh-ed25519 " + pub[1] + " qsh")
    usb_pair_command(
        "timeout 15 sh -ec " + shlex.quote(
            "umask 077; mkdir -p /root/.ssh; chmod 700 /root/.ssh; cd /root/.ssh; "
            "touch authorized_keys; chmod 600 authorized_keys; "
            f"grep -Fqx -- {line} authorized_keys || printf '\\n%s\\n' {line} >> authorized_keys; "
            "systemctl enable --now sshd.service >/dev/null 2>&1"))
    remember(ip)
    enable_discovery(ip)


def unpair(host):
    pub = subprocess.check_output(["ssh-keygen", "-y", "-f", str(KEY)], text=True).split()[1]
    line = shlex.quote("restrict,pty ssh-ed25519 " + pub + " qsh")
    rc = ssh(host, "set -e; cd /root/.ssh; umask 077; tmp=$(mktemp .keys.XXXXXX); trap 'rm -f \"$tmp\"' EXIT; "
             f"awk -v line={line} '$0 != line' authorized_keys > \"$tmp\"; mv \"$tmp\" authorized_keys")
    if not rc:
        ADDRESS.unlink(missing_ok=True)
        KNOWN.unlink(missing_ok=True)
        print("Revoked this PC's Quest key. USB rescue is the default.")
    return rc


def upload(host, local, remote):
    # A dropped connection must not replace a good binary with a partial file.
    with open(local, "rb") as f:
        size = os.fstat(f.fileno()).st_size
        return ssh(host, f"set -e; dst={shlex.quote(remote)}; tmp=$(mktemp -- \"$dst.XXXXXX\"); "
                   "trap 'rm -f -- \"$tmp\"' EXIT; cat > \"$tmp\"; "
                   f"test \"$(wc -c < \"$tmp\")\" -eq {size}; "
                   'mv -fT -- "$tmp" "$dst"', stdin=f)


def download(host, remote, local):
    with tempfile.NamedTemporaryFile(dir=Path(local).parent, delete=False) as f:
        tmp = Path(f.name)
    try:
        with tmp.open("wb") as f:
            rc = ssh(host, "cat -- " + shlex.quote(remote), stdout=f)
        if not rc:
            os.replace(tmp, local)
        return rc
    finally:
        tmp.unlink(missing_ok=True)


def main(args):
    if not args or args[0] in ("-h", "--help"):
        print(__doc__)
        return 0
    if args == ["--pair"]:
        pair()
        return 0
    if len(args) == 2 and args[0] == "--address":
        remember(args[1])
        return 0
    mode = args.pop(0) if args[0] in ("--wifi", "--usb") else None
    if not args:
        raise ValueError("missing command")
    override = os.getenv("QHOST")
    wireless = mode == "--wifi" or (mode is None and (KNOWN.exists() or ADDRESS.exists() or override))
    if args[0] in ("--put", "--get") and len(args) != 3:
        raise ValueError("expected two file paths")
    if args[0] == "--put" and not wireless:
        return put(*args[1:])
    if wireless:
        if not KNOWN.exists() or not KEY.exists():
            raise RuntimeError("Pair over USB first with --pair.")
        host = override or resolve()
        if args == ["--enable-discovery"]:
            enable_discovery(host)
            return 0
        if args == ["--status"]:
            if override:
                verify(host)
            print("Quest connected over Wi-Fi. Host key verified, root access ready.")
            return 0
        if args == ["--shell"]:
            return ssh(host)
        if args == ["--unpair"]:
            return unpair(host)
        if args[0] == "--put":
            return upload(host, *args[1:])
        if args[0] == "--get":
            return download(host, *args[1:])
    if args[0].startswith("--"):
        raise ValueError("unknown option or missing Wi-Fi pairing. See --help")
    cmd = sys.stdin.read() if args == ["-"] else " ".join(args)
    if wireless:
        return ssh(host, "sh -s", input=cmd.replace("\r\n", "\n").encode()) if args == ["-"] else ssh(host, cmd)
    return run(cmd)


if __name__ == "__main__":
    try:
        sys.exit(main(sys.argv[1:]))
    except (OSError, ValueError, RuntimeError, subprocess.SubprocessError) as exc:
        sys.exit(f"qsh: {exc}")

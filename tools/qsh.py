#!/usr/bin/env python3
"""Quest shell. Use pinned SSH over Wi-Fi; connect automatically when it can.

A headset flashed by this PC already trusts its key (the flashing step installs it),
so the first command connects on its own: the headset is found on the local LAN, its
host key is pinned on first use and verified. A named mDNS lookup is asked directly
of the multicast group, so no mDNS daemon is needed on this side. USB remains the
one-time bootstrap (--pair) and the rescue path; neither is needed day to day.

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
import concurrent.futures
import hashlib
import ipaddress
import os
import re
import shlex
import socket
import struct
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


# --- discovery without a local mDNS daemon ------------------------------------
# 2026-12-17: this PC's avahi-daemon is inactive, so socket.gethostbyname_ex never
# resolved the headset's name and recovery fell back to the cached address until a
# DHCP change broke it. Ask the multicast group directly instead: one DNS query to
# 224.0.0.251:5353, answered by the headset's Avahi, no daemon or resolver config
# needed on this side. Works on Windows and Linux alike.

MDNS_GROUP = "224.0.0.251"
MDNS_PORT = 5353


def _encode_name(name):
    out = bytearray()
    for label in name.split("."):
        if label:
            out.append(len(label))
            out.extend(label.encode("ascii"))
    out.append(0)
    return bytes(out)


def _skip_name(data, pos):
    while True:
        length = data[pos]
        if length & 0xC0 == 0xC0:  # a compression pointer: two bytes, done
            return pos + 2
        if length == 0:
            return pos + 1
        pos += 1 + length


def _parse_answers(data):
    """IPv4 addresses from an mDNS response's answer section (A records only)."""
    ips = []
    if len(data) < 12:
        return ips
    pos = 12
    questions = struct.unpack(">H", data[4:6])[0]
    for _ in range(questions):
        pos = _skip_name(data, pos)
        pos += 4  # question type and class
    answers = struct.unpack(">H", data[6:8])[0]
    for _ in range(answers):
        if pos + 10 > len(data):
            break
        pos = _skip_name(data, pos)
        rtype, _class, _ttl, rdlen = struct.unpack(">HHIH", data[pos:pos + 10])
        pos += 10
        if rtype == 1 and rdlen == 4 and pos + 4 <= len(data):
            ips.append(".".join(str(b) for b in data[pos:pos + 4]))
        pos += rdlen
    return ips


def mdns_query(name, timeout=3.0):
    """Resolve a name against the multicast group ourselves. Returns candidate
    addresses, possibly several while more than one Avahi answers."""
    query = struct.pack(">HHHHHH", uuid.uuid4().int & 0xFFFF, 0x0100, 1, 0, 0, 0)
    query += _encode_name(name) + struct.pack(">HH", 1, 1)
    ips = []
    with socket.socket(socket.AF_INET, socket.SOCK_DGRAM) as s:
        s.settimeout(timeout)
        s.sendto(query, (MDNS_GROUP, MDNS_PORT))
        deadline = time.monotonic() + timeout
        while time.monotonic() < deadline:
            try:
                data, _ = s.recvfrom(4096)
            except socket.timeout:
                continue
            ips.extend(_parse_answers(data))
    return list(dict.fromkeys(ips))


def local_ip():
    """This PC's address on the network the default route uses, without sending."""
    with socket.socket(socket.AF_INET, socket.SOCK_DGRAM) as s:
        try:
            s.connect(("223.5.5.5", 56))
            return s.getsockname()[0]
        except OSError:
            return None


def _ssh_probe(host, pair):
    """One candidate: does its sshd answer with this PC's key, and is it root on a
    wireless interface? Paired probes enforce the pinned key; a first connect
    accepts it on first use and returns the key line to pin."""
    args = ["ssh", "-F", "none", "-i", str(KEY), "-o", "BatchMode=yes", "-o", "IdentitiesOnly=yes",
            "-o", "HostKeyAlias=quest1", "-o", "ConnectTimeout=3", "-o", "ServerAliveInterval=10",
            "-o", "ServerAliveCountMax=3", "-T", "root@" + host, CHECK]
    if pair and KNOWN.exists():
        args += ["-o", "StrictHostKeyChecking=yes", "-o", "UpdateHostKeys=no", "-o", "GlobalKnownHostsFile=none",
                 "-o", "UserKnownHostsFile=" + str(KNOWN)]
        rc = subprocess.run(args, timeout=10, stdout=subprocess.DEVNULL,
                            stderr=subprocess.DEVNULL).returncode
        return (host, None) if rc == 0 else None
    STATE.mkdir(mode=0o700, parents=True, exist_ok=True)
    with tempfile.NamedTemporaryFile(dir=str(STATE), delete=False, suffix=".hosts") as uf:
        tmp = uf.name
    try:
        args += ["-o", "StrictHostKeyChecking=accept-new", "-o", "GlobalKnownHostsFile=none",
                 "-o", "UserKnownHostsFile=" + tmp]
        rc = subprocess.run(args, timeout=10, stdout=subprocess.DEVNULL,
                            stderr=subprocess.DEVNULL).returncode
        if rc != 0:
            return None
        line = Path(tmp).read_text().strip()
        return (host, line) if line else None
    finally:
        Path(tmp).unlink(missing_ok=True)


def scan(pair, workers=24, rate=20.0):
    """Find the headset on this PC's /24 by asking every address's ssh, then probing
    the ones that answer. Only a headset that trusts this PC's key authenticates, so
    the probe picks it out of ordinary LAN noise. Rate-limited so a missing headset
    is not re-scanned on every poll. Returns (address, key line or None)."""
    stamp = STATE / "last-scan"
    now = time.time()
    try:
        if now - float(stamp.read_text().strip()) < rate:
            return None
    except (OSError, ValueError):
        pass
    STATE.mkdir(mode=0o700, parents=True, exist_ok=True)
    save(stamp, repr(now))
    me = local_ip()
    if me is None:
        return None
    prefix = me.rsplit(".", 1)[0]
    hosts = ["%s.%d" % (prefix, i) for i in range(1, 255) if "%s.%d" % (prefix, i) != me]

    def open_ssh(host):
        try:
            with socket.create_connection((host, 22), timeout=2.0):
                return host
        except OSError:
            return None

    with concurrent.futures.ThreadPoolExecutor(max_workers=workers) as pool:
        answering = [h for h in pool.map(open_ssh, hosts) if h]
    for host in answering:
        found = _ssh_probe(host, pair)
        if found:
            return found
    return None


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
    # Ask the multicast group ourselves first: this PC may have no mDNS daemon.
    candidates = mdns_query(name)
    if not candidates:
        try:
            candidates = socket.gethostbyname_ex(name)[2]
        except socket.gaierror:
            candidates = []
    for host in dict.fromkeys(candidates):
        if reachable(host):
            save(ADDRESS, host)
            return host
    # The name did not answer (multicast blocked): find it by asking every ssh on
    # the local /24; the pinned key rejects anything that is not this headset.
    found = scan(pair=True)
    if found:
        save(ADDRESS, found[0])
        return found[0]
    raise RuntimeError("Paired Quest unavailable. Check Remote Login, Wi-Fi and local multicast DNS.")


def auto_connect():
    """First Wi-Fi connect with no prior pairing: find the headset on the local LAN,
    pin its key on first use and verify it, so a flashed headset connects on its own
    (the flashing step already installed this PC's key). True once the state exists;
    False when nothing on the LAN answers, leaving the USB rescue default."""
    if not KEY.exists():
        subprocess.run(["ssh-keygen", "-q", "-t", "ed25519", "-N", "", "-C", "qsh", "-f", str(KEY)],
                       check=True, stdin=subprocess.DEVNULL)
    found = scan(pair=False)
    if not found:
        return False
    host, line = found
    STATE.mkdir(mode=0o700, parents=True, exist_ok=True)
    save(KNOWN, line)
    verify(host)
    save(ADDRESS, host)
    print("Quest connected over Wi-Fi. Host key pinned on first use.")
    try:
        enable_discovery(host)
    except RuntimeError:
        pass  # mDNS may already be configured; the connection works either way
    return True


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
    if not wireless and mode is None and not override:
        # No pairing state yet: try to connect on our own over Wi-Fi before falling
        # back to the USB rescue. A headset flashed by this PC already trusts its
        # key, so the first connect needs no cable; the scan is rate-limited, so a
        # missing headset does not make every poll wait for the whole sweep.
        if auto_connect():
            wireless = True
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

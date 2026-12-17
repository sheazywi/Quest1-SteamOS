"""PC side of Orbit Connect. Only fixed actions cross the WebView boundary."""
import base64
import contextlib
import hashlib
import json
import os
from pathlib import Path, PurePosixPath
import re
import shlex
import subprocess as sp
import sys
import tempfile
import zlib

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent
sys.path.insert(0,str(ROOT/"tools"))
import qsh


def remote(host, op, arg="", **kwargs):
    code = base64.b64encode(zlib.compress((HERE/"quest.py").read_bytes())).decode()
    script = "import zlib,base64;exec(zlib.decompress(base64.b64decode('%s')))" % code
    return qsh.ssh(host,shlex.join(["timeout","3600","python3","-I","-S","-u","-c",script,json.dumps([op,arg])]),
                   **kwargs)


def response(host, op, arg=""):
    with tempfile.TemporaryFile() as f:
        rc=remote(host,op,arg,stdout=f)
        f.seek(0)
        obj=json.loads(f.read())
    if rc or "error" in obj:
        raise RuntimeError(obj.get("error","Request failed"))
    return obj


def checked(rc):
    if rc:
        raise RuntimeError("Operation failed (exit %d). Check the connection and permissions." % rc)


def local(path):
    if not path or path.startswith(("\\\\","//")) or not Path(path).is_absolute():
        raise ValueError("Choose an absolute local path")
    return Path(path)


def transfer(host, op, path, pc):
    dst=PurePosixPath(path)
    dst.relative_to("/home/steamos")
    if any(s.startswith(".") for s in dst.parts) or dst.name=="steamos":
        raise ValueError("Choose a visible file inside the SteamOS home folder.")
    # File actions run as the desktop account, including symlink resolution.
    program='set -eu; file=$1; case "$(realpath -m -- "$file")" in /home/steamos/*) ;; *) exit 2;; esac; '
    if op=="upload":
        program+='tmp=$(mktemp -- "$file.XXXXXX"); trap \'rm -f -- "$tmp"\' EXIT; cat > "$tmp"; '
        program+='test "$(wc -c < "$tmp")" -eq '+str(pc.stat().st_size)+'; ln -T -- "$tmp" "$file"'
    else:
        program+='test -f "$file"; cat -- "$file"'
    cmd=shlex.join(["runuser","-u","steamos","--","sh","-c",program,"orbit",str(dst)])
    if op=="upload":
        with pc.open("rb") as f:
            checked(qsh.ssh(host,cmd,stdin=f))
    else:
        with tempfile.TemporaryDirectory(dir=pc.parent) as d:
            tmp=Path(d)/"file"
            with tmp.open("wb") as f:
                checked(qsh.ssh(host,cmd,stdout=f))
            tmp.rename(pc)  # Windows refuses to overwrite an existing destination


def deploy(host, op, checkout):
    if op=="deploy":
        repo=local(checkout)
        source=repo/"src/dashboard/vr"
        if not (source/"bridge.cpp").is_file():
            raise ValueError("Select the root of a trusted Quest1-SteamOS checkout")
        sp.run(["wsl.exe","-d","Ubuntu-24.04","--","env",
                "CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_LINKER=aarch64-linux-gnu-gcc",
                "cargo","build","--locked","--release","--target","aarch64-unknown-linux-gnu"],
               cwd=source,stdout=sp.DEVNULL,stderr=sp.DEVNULL,check=True,timeout=600)
    stage=response(host,"stage")["stage"]
    if not re.fullmatch(r"/var/tmp/orbit\.[a-zA-Z0-9]{8}",stage):
        raise RuntimeError("Invalid staging directory")
    try:
        if op=="deploy":
            hashes=""
            for src in (source/"bridge.cpp",source/"target/aarch64-unknown-linux-gnu/release/libq1_panel.a",
                        repo/"src/monado/src/xrt/compositor/main/quest1_refresh.h"):
                hashes+=hashlib.sha256(src.read_bytes()).hexdigest()+"  "+src.name+"\n"
                checked(qsh.upload(host,str(src),stage+"/"+src.name))
            checked(qsh.ssh(host,"cat > "+stage+"/checksums",input=hashes.encode()))
        for name in ("orbit-access.sh","orbit-devices","orbit-deploy.sh"):
            checked(qsh.upload(host,str(ROOT/"device"/name),stage+"/"+name))
        cmd=shlex.join(["systemd-run","--quiet","--collect","--wait","--unit=orbit-deploy",
                         "sh","/root/q1restart.sh","orbit","dashboard","sh",stage+"/orbit-deploy.sh",stage,op])
        if qsh.ssh(host,cmd,timeout=240):
            raise RuntimeError("Deployment failed. Check service health and the deployment journal.")
    finally:
        # Don't race a still-running transient unit after a client disconnect.
        qsh.ssh(host,"if ! systemctl is-active --quiet orbit-deploy.service; then cd "+stage+
                " && rm -f -- checksums candidate bridge.cpp quest1_refresh.h libq1_panel.a orbit-deploy.sh orbit-devices orbit-access.sh && rmdir "+stage+"; fi")


def main(req):
    op=req["op"]
    arg=req.get("arg","")
    if op=="pair":
        with contextlib.redirect_stdout(sys.stderr):
            qsh.pair()
        return {"message":"Paired and verified over Wi-Fi."}
    if not qsh.KNOWN.exists() or not qsh.KEY.exists():
        raise RuntimeError("Connect the USB cable and choose Pair headset once.")
    host=qsh.resolve()
    if op in ("monitor","mirror"):
        checked(remote(host,op,stdin=sys.stdin.buffer,timeout=3610))
        return
    if op in ("upload","download"):
        transfer(host,op,arg,local(req["pc"]))
        return {"message":"Transfer complete"}
    if op in ("deploy","restore"):
        deploy(host,op,arg)
        return {"message":"Orbit is running and passed the startup check."}
    if op=="reports":
        checked(qsh.ssh(host,"timeout 20 sh -ec "+shlex.quote((ROOT/"device/orbit-recovery.sh").read_text())))
        return {"message":"Crash reports enabled for Orbit and Quick Settings."}
    if op=="discovery":
        qsh.enable_discovery(host)
        return {"message":"Wi-Fi discovery enabled."}
    if op=="unpair":
        with contextlib.redirect_stdout(sys.stderr):
            checked(qsh.unpair(host))
        return {"message":"This PC was unpaired."}
    obj=response(host,op,arg)
    if op=="devices":
        pub=sp.check_output(["ssh-keygen","-y","-f",str(qsh.KEY)],stdin=sp.DEVNULL).split()[1]
        obj["current"]=hashlib.sha256(pub).hexdigest()[:16]
    return obj


if __name__=="__main__":
    try:
        result=main(json.loads(sys.stdin.buffer.readline()))
        if result is not None:
            print(json.dumps(result))
    except Exception as exc:
        print(json.dumps({"error":str(exc) if not isinstance(exc,sp.SubprocessError) else "A build or connection step failed or timed out."}))
        sys.exit(1)

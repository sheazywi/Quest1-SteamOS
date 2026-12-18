# Orbit Connect

## Pairing and daily use (2026-12-17)

Run these commands from the checkout with Python 3.9+ and OpenSSH Client installed.
Connect the PC and the Quest to the same trusted LAN. Ethernet on the PC works.
For initial pairing, boot SteamOS and connect the USB data cable.

```sh
python tools/qsh.py --pair
python tools/qsh.py --status
```

Pairing reads the headset's Ed25519 host key and wireless IPv4 address over USB,
installs a dedicated public key in root's authorized keys and enables the existing
sshd service. The PC verifies the pinned host key, root login and the actual wireless
interface before remembering the address. Once this succeeds, unplug USB.
Pairing also runs `device/q1-discovery.sh` over authenticated SSH. For older
pairings, run `python tools/qsh.py --enable-discovery` once while connected.

```sh
python tools/qsh.py --status
python tools/qsh.py "uptime; free -m"
python tools/qsh.py --shell
python tools/qsh.py --put local.bin /var/tmp/staged.bin
python tools/qsh.py --get /var/tmp/staged.bin copy.bin
```

Use `python tools/qsh.py -` to pipe a shell script from stdin. Commands preserve
remote exit status. Noninteractive SSH calls have a ten-minute client timeout.
Keep a separate timeout on the headset for benches. Uploads stage a private file
beside the destination and check the length before rename. Install binaries from
staging with the required mode, backup and restart lock. Downloads replace the
destination only on success. The update tool's existing installation requirements
still apply.

## Access and recovery

- The private key in `~/.ssh/quest1` has no passphrase for automation. Protect that
  PC account as root access to the Quest. Keep the directory out of the checkout.
  Run pairing from the same OS account and environment used for commands.
- `--unpair` removes this PC's entry over SSH and clears its local pin and address.
  Other keys and sshd remain in place. If the PC is lost, remove the matching public
  key from `/root/.ssh/authorized_keys` via USB. Remote Login in the quick menu
  switches SSH off for everyone.
- Address changes are automatic on a LAN with multicast DNS. If multicast is
  blocked, use `python tools/qsh.py --address IP` with the new address shown in
  Remote Login. `QHOST` overrides discovery for one environment. It cannot
  redirect the USB rescue protocol.
- Each command opens a new SSH session. After a disconnect, check whether the
  original command completed before retrying. Paired commands never silently
  retry over USB. `--wifi` requires pairing. Use `--usb` explicitly for the original
  debug shell or upload while connected by cable. Unpaired installs default to USB.
- A changed host key stops pairing. Verify the headset before resetting trust.
  RAM boot, bootloader access, the serial console and recovery when networking
  is down still need USB.

## Automatic address recovery (2026-12-17)

Avahi publishes a Wi-Fi-only IPv4 name derived from the pinned SSH host public
key (`q1-<suffix>.local`, the suffix the first 16 hex digits of the key's
SHA-256): unique per headset, and the daemon tracks its address. Other devices
on the LAN can resolve that name. The installer keeps the vendor configuration
intact, adds an Avahi service drop-in and links startup to sshd. The Quest
kernel requires the avahi account to have the aid_inet group for IP sockets.
No change to the system hostname or DNS resolver is needed. An independently
active or enabled Avahi installation is left alone.

A second, fixed name `quest1.local` is published beside it (2026-12-17), known
to the PC before any pairing: a standing publisher (`/usr/local/bin/q1-fixed-name.sh`,
its systemd unit, installed by `device/q1-discovery.sh`) runs
`avahi-publish -a -R quest1.local <ip>` and re-publishes when the Wi-Fi address
changes or the publisher exits. Two findings, measured on the headset, shape
this: the daemon's host-name is one opaque label (a comma does not publish a
second name; the value truncates at the first dot), and a second name for one
address collides on the reverse entry ("Local name collision", the daemon's
record conflict check) unless the publisher skips the reverse record with `-R`.
A static `/etc/avahi/hosts` entry publishes the A record but hits the same
collision. With `avahi-publish -a -R`, both names resolve to the headset's
address at once (verified live: `quest1.local` and the key-derived name).

Each invocation first runs a read-only SSH probe. A missing or rejected address
triggers a name lookup: the multicast group asked directly, since this PC may
have no mDNS daemon (2026-12-17: this PC's avahi-daemon is inactive, so
`gethostbyname` never resolved the name and recovery fell back to the cached
address until a DHCP change broke it). If no name answers, a rate-limited SSH
sweep of the local /24 finds the headset. Only a candidate that passes the
pinned SSH key, root and wireless interface checks replaces the saved address.
The actual command or file transfer runs once. A running session cannot migrate
mid-command.

## First connect over Wi-Fi, no cable (2026-12-17)

A headset flashed from this PC already trusts this PC's key: the image build
installs it at setup time (`device/native-setup.sh` reads `/root/pc.pub`;
`installer/build_image.py` stages the key from the stage — `installer/remote_build.py`
uploads it, the app uploads it too — or from the local pairing state). Flashing
then needs no cable for pairing.

With no pairing state, `tools/qsh.py` tries a first connect before falling back
to USB: it sweeps ssh on this PC's /24 (rate-limited, so a missing headset is
not re-scanned on every poll), probes only the addresses whose sshd answers with
a wireless interface, pins the host key on first use, verifies root, saves the
address and enables discovery. The pin is permanent: a different headset key
later stops the connect, as with USB pairing. USB `--pair` remains the fallback
for RAM boots, bootloader access and a LAN without multicast.

On the Quest, Avahi used 548,864 bytes in its service cgroup at one sample.
With a temporary cache pointing at the excluded USB address, the PC found
and verified the Quest over Wi-Fi in 0.35 seconds. An empty cache also recovered
and a command returned 37. Neither test changed the router's lease.

## network-online does not gate boot (2026-12-18)

systemd-networkd-wait-online timed out at boot and after updates (reported
2026-12-18; repo-only investigation, the headset confirmation is queued). The
manager split is intended and unchanged: NetworkManager runs wlan0,
systemd-networkd runs usb0 — the static link to the PC (192.168.77.1), no DHCP
client, no gateway (`device/holo-wifi.sh`). On a wireless boot (USB unplugged,
the daily state since pairing) usb0 has no carrier, so networkd's wait-online
never sees an online link and runs to its 120 s default timeout before
network-online.target; `q1-fixed-name.service`'s `Wants=network-online.target`
(2026-12-17) made the target a boot gate, and steam.service waits for it
(`After=`). NetworkManager's wait-online was already disabled (no 30 s stall
with no Wi-Fi around).

Fix, one mechanism: `device/holo-wifi.sh` disables both wait-online units in
one statement. The consumers wait for the Wi-Fi themselves — q1-fixed-name
polls the address every 10 s, q1-update has need_net/wifi_watch — and Steam
starts offline. `tests/test_holo_wifi.py` checks both units are disabled in one
statement and the manager split is intact (it fails without the fix and passes
with it; the suite is otherwise green except the pre-existing camtap GPU test).
Only the headset can confirm: which wait-online unit the Holo base enables, the
timeout duration, and usb0's wireless link state (`networkctl list` with USB
unplugged).

## Verification

On a running Quest, the PC verified that the SSH server address belonged to the
wireless interface and that the remote UID was zero. A piped script returned 37,
a 2,097,408-byte binary survived a round trip through a path containing a space
and an apostrophe, and a missing remote file left the existing PC copy intact.
Run `python -B tools/test-qsh.py` for the offline failure and routing tests, and
`python3 -m pytest tests/test_qsh.py` for the auto-connect path (mDNS packet
parsing, the resolution order, the scan rate limit and the first-use flow, all
with fake sockets and probes; `tests/test_build_image.py` and
`tests/test_remote_build.py` cover the key staging at image build).

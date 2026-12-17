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
key. Other devices on the LAN can resolve that name. The installer keeps the
vendor configuration intact, adds an Avahi service drop-in and links startup
to sshd. The Quest kernel requires the avahi account to have the aid_inet group
for IP sockets. No change to the system hostname or DNS resolver is needed.
An independently active or enabled Avahi installation is left alone.

Each invocation first runs a read-only SSH probe. A missing or rejected address
triggers a .local lookup. Only a candidate that passes the pinned SSH key,
root and wireless interface checks replaces the saved address. The actual
command or file transfer runs once. A running session cannot migrate mid-command.

On the Quest, Avahi used 548,864 bytes in its service cgroup at one sample.
With a temporary cache pointing at the excluded USB address, the PC found
and verified the Quest over Wi-Fi in 0.35 seconds. An empty cache also recovered
and a command returned 37. Neither test changed the router's lease.

## Verification

On a running Quest, the PC verified that the SSH server address belonged to the
wireless interface and that the remote UID was zero. A piped script returned 37,
a 2,097,408-byte binary survived a round trip through a path containing a space
and an apostrophe, and a missing remote file left the existing PC copy intact.
Run `python -B tools/test-qsh.py` for the offline failure and routing tests.

"""Offline transport and pairing checks. Run with python -B tools/test-qsh.py."""
import os
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

import qsh


class QuestShell(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        root = Path(folder.name)
        paths = patch.multiple(qsh, STATE=root, KEY=root / "key", KNOWN=root / "pin", ADDRESS=root / "ip")
        paths.start()
        self.addCleanup(paths.stop)
        env = patch.dict(os.environ, QHOST="")
        env.start()
        self.addCleanup(env.stop)
        qsh.KEY.touch()
        qsh.KNOWN.write_text("quest1 ssh-ed25519 AAAA")
        qsh.ADDRESS.write_text("192.0.2.10")

    @patch("qsh.reachable", return_value=True)
    @patch("qsh.run")
    @patch("qsh.subprocess.run")
    def test_no_replay_on_ssh_failure(self, execute, usb, probe):
        execute.return_value.returncode = 255
        self.assertEqual(qsh.main(["example"]), 255)
        usb.assert_not_called()
        execute.assert_called_once()
        argv = execute.call_args.args[0]
        self.assertIn("StrictHostKeyChecking=yes", argv)
        self.assertIn("HostKeyAlias=quest1", argv)
        self.assertEqual(argv[-2:], ["root@192.0.2.10", "example"])

    @patch("qsh.socket.gethostbyname_ex", return_value=("", [], ["192.0.2.11", "192.0.2.12"]))
    @patch("qsh.ssh", side_effect=[255, 255, 0, 37])
    def test_only_verified_address_receives_command(self, ssh, lookup):
        self.assertEqual(qsh.main(["example"]), 37)
        self.assertEqual(qsh.ADDRESS.read_text().strip(), "192.0.2.12")
        self.assertEqual([c.args[1] for c in ssh.call_args_list], [qsh.CHECK] * 3 + ["example"])
        self.assertEqual(ssh.call_args.args[0], "192.0.2.12")

    @patch("qsh.socket.gethostbyname_ex", return_value=("", [], ["192.0.2.11"]))
    @patch("qsh.ssh", return_value=255)
    def test_wrong_host_never_replaces_cache(self, ssh, lookup):
        with self.assertRaises(RuntimeError):
            qsh.main(["example"])
        self.assertEqual(qsh.ADDRESS.read_text(), "192.0.2.10")
        self.assertTrue(all(c.args[1] == qsh.CHECK for c in ssh.call_args_list))

    @patch("qsh.run", return_value=0)
    def test_rescue(self, usb):
        self.assertEqual(qsh.main(["--usb", "true"]), 0)
        qsh.KNOWN.unlink()
        qsh.ADDRESS.unlink()
        self.assertEqual(qsh.main(["true"]), 0)
        with self.assertRaises(RuntimeError):
            qsh.main(["--wifi", "true"])
        self.assertEqual(usb.call_count, 2)

    @patch("qsh.usb_pair_command", return_value="wifi=192.0.2.1\nhost=ssh-ed25519 BBBB\n")
    def test_changed_host_rejected_before_install(self, usb):
        with self.assertRaisesRegex(RuntimeError, "Different headset"):
            qsh.pair()
        usb.assert_called_once()
        self.assertEqual(qsh.KNOWN.read_text(), "quest1 ssh-ed25519 AAAA")

    @patch("qsh.ssh", return_value=255)
    def test_failed_verification_keeps_previous_address(self, ssh):
        with self.assertRaises(RuntimeError):
            qsh.remember("192.0.2.11")
        self.assertEqual(qsh.ADDRESS.read_text(), "192.0.2.10")
        with self.assertRaises(ValueError):
            qsh.remember(qsh.HOST)
        ssh.assert_called_once()

    @patch("qsh.ssh", return_value=1)
    def test_failed_download_keeps_existing_file(self, ssh):
        dst = qsh.STATE / "local"
        dst.write_bytes(b"original")
        self.assertEqual(qsh.download("192.0.2.10", "file name", dst), 1)
        self.assertEqual(dst.read_bytes(), b"original")


if __name__ == "__main__":
    unittest.main()

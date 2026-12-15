"""The strip loop of tools/build-native.sh must not fail the build when a batch ends with a file that is not an ELF."""
import os
import shutil
import subprocess
import unittest

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))


def strip_line():
    with open(os.path.join(ROOT, "tools", "build-native.sh"), encoding="utf-8") as f:
        for line in f:
            if line.startswith("find $D -type f -exec sh -c") and "strip" in line:
                return line.strip()
    raise AssertionError("the strip line is not in tools/build-native.sh")


@unittest.skipUnless(os.name == "posix" and all(shutil.which(t) for t in ("sh", "find", "head", "grep", "strip")),
                     "needs a POSIX shell, find, head, grep and strip")
class StripLoopTest(unittest.TestCase):
    def run_loop(self, tmp, names):
        elf = shutil.which("sh")
        for name in names:
            path = os.path.join(tmp, name)
            if name.startswith("elf"):
                shutil.copy(elf, path)
            else:
                with open(path, "w") as f:
                    f.write("not an ELF\n")
        # one file per find batch is not guaranteed, so also run the loop by hand with the text file last
        line = strip_line().replace("$D", '"$D"')
        return subprocess.run(["sh", "-ec", line], env=dict(os.environ, D=tmp)).returncode

    def test_text_files_do_not_fail_the_step(self):
        import tempfile
        with tempfile.TemporaryDirectory() as tmp:
            self.assertEqual(self.run_loop(tmp, ["elf1", "a.txt", "z.json", "b.service"]), 0)

    def test_loop_alone_ends_with_zero_when_last_is_text(self):
        import tempfile
        with tempfile.TemporaryDirectory() as tmp:
            elf = os.path.join(tmp, "elf")
            shutil.copy(shutil.which("sh"), elf)
            text = os.path.join(tmp, "text")
            with open(text, "w") as f:
                f.write("hi\n")
            loop = strip_line().split("-exec sh -c '", 1)[1].rsplit("' sh {} +", 1)[0]
            rc = subprocess.run(["sh", "-c", loop, "sh", elf, text]).returncode
            self.assertEqual(rc, 0)


if __name__ == "__main__":
    unittest.main()

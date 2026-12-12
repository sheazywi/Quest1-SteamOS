"""Synthetic Steam Link VR summaries. Run with python tools/pc/test_stream_report.py."""
import csv
import json
import runpy
import tempfile
import unittest
from pathlib import Path

report = runpy.run_path(str(Path(__file__).with_name("quest1-stream-report.py")))


class ReportTest(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.path = Path(tmp.name) / "sample"

    def pairs(self, *rows):
        with self.path.open("w", newline="", encoding="utf-8-sig") as out:
            writer = csv.writer(out)
            writer.writerow(["Present ID", *report["STAGES"]])
            writer.writerows(rows)
        return report["gaps"](self.path).split()

    def test_first_gap_only(self):
        # Independent clocks. A slow receive also shifts decode and submission.
        base = [1000000, 1001000, 100, 200, 300]
        for stage in range(5):
            end = [t + (27777 if i < stage else 27778) for i, t in enumerate(base)]
            self.assertEqual(self.pairs([1, *base], [2, *end]),
                             ["1"] + ["0/1"] * stage + ["1/1"] + ["-"] * (4 - stage))

    def test_invalid_prefix(self):
        for value in ("", "bad", 0, 99, 100):
            self.assertEqual(self.pairs([1, 100, 100, 100, 100, 100],
                                        [2, 200, value, 50000, 50000, 50000]),
                             ["1", "0/1", "-", "-", "-", "-"])

    def test_id_discontinuities(self):
        with self.assertRaises(ValueError):
            self.pairs(*[[i, 100 * n] for n, i in enumerate((1, 3, 3, 1, "", 1), 1)])

    def test_summary(self):
        self.path.write_text(json.dumps({"frames": 100, "causes": {"RenderGpuSlow": 2},
                                         "outcomes": {"NotEncoded": 55}}))
        self.assertEqual(report["counters"](self.path).split(),
                         ["100", "-", "2.00", "-", "-", "-", "55.00", "-", "-", "-"])


if __name__ == "__main__":
    unittest.main()

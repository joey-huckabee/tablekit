"""The assertion-based checker must refuse optimized Python before reporting success."""
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest


class TimestampCheckerTests(unittest.TestCase):
    def test_optimized_python_refuses_and_preserves_report(self):
        checker = Path(__file__).resolve().parents[1] / "scripts/check_timestamp_metadata.py"
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            report = root / "report.json"
            report.write_bytes(b"existing report\n")
            for flag in ("-O", "-OO"):
                with self.subTest(flag=flag):
                    result = subprocess.run(
                        [sys.executable, flag, str(checker), str(root / "absent"), str(report)],
                        capture_output=True,
                        text=True,
                        check=False,
                    )
                    self.assertNotEqual(result.returncode, 0)
                    self.assertIn("requires assertions", result.stderr)
                    self.assertEqual(result.stdout, "")
                    self.assertEqual(report.read_bytes(), b"existing report\n")


if __name__ == "__main__":
    unittest.main()

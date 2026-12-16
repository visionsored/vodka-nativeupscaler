import importlib.util
import tempfile
import unittest
from pathlib import Path

spec = importlib.util.spec_from_file_location("taau", Path(__file__).parents[1] / "native_taau_scan.py")
taau = importlib.util.module_from_spec(spec)
spec.loader.exec_module(taau)


class NativeTaauScanTests(unittest.TestCase):
    def test_compute_candidate_and_non_candidate(self):
        shader = "1234567890abcdef"
        other = "fedcba0987654321"
        with tempfile.TemporaryDirectory() as tmp:
            p = Path(tmp) / "frame-42-ops.txt"
            p.write_text(
                f'1 list 0x123 dispatch 160x90x1 pass | {shader}: tables ["{shader} Srv s0+0: 1707x960 f10 flags 0x0 of 0xabc", "{shader} Srv s0+1: 2560x1440 f10 flags 0x0 of 0xdef", "{shader} Uav s0+2: uav texture 2560x1440 f10 flags 0x4 of 0x123"]\n'
                f'2 list 0x123 dispatch 1x1x1 pass | {other}: tables ["{other} Srv s0+0: 2560x1440 f10 flags 0x0 of 0xabc"]\n',
                encoding="utf-8",
            )
            report = taau.scan([p], (2560, 1440), (1707, 960))
        self.assertEqual(report["operations"], 2)
        self.assertEqual([x["shader"] for x in report["candidates"]], [shader])
        self.assertEqual(report["candidates"][0]["output_sized_reads"], 1)

    def test_graphics_target_not_depth(self):
        shader = "1234567890abcdef"
        body = f'draw 3x1 pass targets ["0xabc 2560x1440 f10"] depth Some("0xdef 1707x960 f40") | {shader}: tables []'
        self.assertEqual(list(taau.bindings(body)), [(shader, "graphics_target", (2560, 1440), 10, "0xabc")])


if __name__ == "__main__":
    unittest.main()

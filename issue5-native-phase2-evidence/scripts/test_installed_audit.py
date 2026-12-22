"""Synthetic guard tests only. No calendar is launched or measured here."""
import importlib.util
import json
import tempfile
import unittest
from datetime import datetime, timedelta
from pathlib import Path

from frozen_candidate import REFERENCE, installed, manifest, verify

spec = importlib.util.spec_from_file_location("matrix", Path(__file__).with_name("audit-frozen-matrix.py"))
matrix = importlib.util.module_from_spec(spec)
spec.loader.exec_module(matrix)
CANDIDATE = manifest(REFERENCE)


def record(prefix=r"D:\验收 用例\日历"):
    path = prefix + r"\li-calendar-native.exe"
    return dict(path=path, display_icon=path, install_location=prefix, pid=1, session=1,
                version="0.1.1", owner_verified=True, installed_sha256=CANDIDATE["application_sha256"],
                sha256=CANDIDATE["application_sha256"], local_isolated=False,
                account_mode="current", original_machine=True)


class AuditTest(unittest.TestCase):
    def test_paths_and_owner(self):
        for root in [r"C:\Users\Test\AppData\Local\Programs\LiCalendarNative", r"D:\验收 用例\日历"]:
            item = record(root)
            self.assertTrue(installed(item, CANDIDATE))
            for field, bad in dict(path=r"D:\builds\li-calendar-native.exe", display_icon="other",
                                   install_location="elsewhere", owner_verified=False, session=0,
                                   installed_sha256="0"*64, sha256="0"*64, version="0.1.0").items():
                self.assertFalse(installed(dict(item, **{field: bad}), CANDIDATE), field)

    def test_reject_manifest_and_package(self):
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "candidate.json"
            for field in ("setup_sha256", "application_sha256", "source"):
                path.write_text(json.dumps(dict(CANDIDATE, **{field: "0"*64})))
                with self.assertRaises(ValueError):
                    manifest(path)
            path.write_bytes(REFERENCE.read_bytes())
            (path.parent / CANDIDATE["setup"]).write_bytes(b"not an installer")
            with self.assertRaisesRegex(ValueError, "wrong Setup"):
                verify(path)

    def test_matrix_eligibility_and_threshold(self):
        with tempfile.TemporaryDirectory() as tmp:
            folder = Path(tmp)
            start = datetime.fromisoformat("2026-12-01T12:00:00+08:00")
            pid = 0
            for desk in (False, True):
                for weather in (False, True):
                    for n in range(1, 4):
                        pid += 1
                        label = f"r{n}-w{weather}-d{desk}"
                        events = ["tray_ready"]
                        if desk:
                            events.append("desktop_shown")
                        if weather:
                            events.append("weather_forecast_applied days=2 temps=2")
                        log = folder / (label+"-config") / "li-calendar-native/startup.log"
                        log.parent.mkdir(parents=True)
                        log.write_text("".join(f"{start.isoformat()} pid={pid} {e}\n" for e in events))
                        rows = [dict(pb=100*2**20, pws=90*2**20, children=0, popup=0, cpu_ms=i,
                                     desktop_visible=desk, time=(start+timedelta(seconds=i)).isoformat())
                                for i in range(1, 7)]
                        data = dict(record(), pid=pid, start=start.isoformat(), desktop=desk, weather=weather,
                                    desktop_visible=desk, samples=rows, exit=0, remaining=0,
                                    log=["taskbar_restored_and_exit"])
                        path = folder / (label+".json")
                        path.write_text(json.dumps(data))
            self.assertEqual(matrix.audit(folder, CANDIDATE)["status"], "BLOCKED")
            report = matrix.audit(folder, CANDIDATE, True)
            self.assertEqual((report["valid_points"], report["status"]), (72, "PASS"))
            self.assertEqual(len(report["comparison"]), 8)
            for key in ("local_isolated", "original_machine"):
                path.write_text(json.dumps(dict(data, **{key: not data[key]})))
                self.assertEqual(matrix.audit(folder, CANDIDATE, True)["status"], "BLOCKED")
            rows[0]["pws"] = 600*2**20
            path.write_text(json.dumps(data))
            self.assertEqual(matrix.audit(folder, CANDIDATE, True)["status"], "FAIL")
            for key, invalid in [("desktop_visible", False), ("popup", 1), ("children", 1)]:
                old = rows[0][key]
                rows[0][key] = invalid
                path.write_text(json.dumps(data))
                report = matrix.audit(folder, CANDIDATE, True)
                self.assertEqual(report["valid_points"], 66)
                self.assertTrue(all(i["reduction_pct"] is None for i in report["comparison"].values()))
                rows[0][key] = old
            path.write_text(json.dumps(data))
            log.write_text(f"{start.isoformat()} pid={pid} tray_ready\n{start.isoformat()} pid={pid} desktop_shown\n")
            self.assertEqual(matrix.audit(folder, CANDIDATE, True)["status"], "BLOCKED")


if __name__ == "__main__":
    unittest.main()

"""Recompute the Issue 5 matrix from the saved Windows process samples."""
import json
import re
from datetime import datetime
from pathlib import Path
from statistics import mean

root = Path(__file__).resolve().parents[1]
sha = (root / "EXE-SHA256.txt").read_text().strip()
baseline = json.loads((root.parent / "issue3-native-poc-evidence/SUMMARY.json")
                      .read_text(encoding="utf-8-sig"))["aggregate"]


def load(name):
    path = root / "release-check" / f"{name}.json"
    data = json.loads(path.read_text(encoding="utf-8-sig"))
    assert data["sha256"] == sha and data["exit"] == data["remaining"] == 0, path
    assert data["log"][-1].endswith("taskbar_restored_and_exit"), path
    if data["weather"]:
        assert any(re.search(r"weather_forecast_applied days=[1-9]\d* temps=[1-9]", line)
                   for line in data["log"]), path
    else:
        assert not any("weather_" in line for line in data["log"]), path
    return data


summary = {"exe_sha256": sha, "units": "MiB", "scenarios": {}}
for desk in (False, True):
    scene = "desk" if desk else "tray"
    base = {k: round(baseline[f"baseline_{scene}_{k}"], 2) for k in ("pb", "pws")}
    for weather in (False, True):
        runs = []
        for i in range(1, 4):
            name = f"r{i}-w{weather}-d{desk}"
            data = load(name)
            assert data["desktop"] == data["desktop_visible"] == desk
            assert data["weather"] == weather
            samples = data["samples"]
            assert len(samples) == 6
            assert all(s["pb"] > 0 and s["pws"] > 0 and s["children"] == s["popup"] == 0
                       for s in samples)
            first, last = samples[0], samples[-1]
            dt = datetime.fromisoformat(last["time"]) - datetime.fromisoformat(first["time"])
            cpu = (last["cpu_ms"] - first["cpu_ms"]) / (10 * dt.total_seconds() * data["cores"])
            if weather:
                applied = next(line.split()[0] for line in data["log"] if "weather_forecast_applied" in line)
                assert applied < first["time"][11:23], name
            runs.append({"file": name, "pid": data["pid"], "cpu_pct": round(cpu, 5),
                         **{k: round(mean(s[k] for s in samples) / 2**20, 4) for k in base}})
        assert len({run["pid"] for run in runs}) == 3
        avg = {k: round(mean(r[k] for r in runs), 2) for k in base}
        drop = {k: round(100 * (1 - avg[k] / base[k]), 2) for k in base}
        summary["scenarios"][f"{scene}_weather_{weather}"] = dict(
            baseline=base, runs=runs, mean=avg, reduction_pct=drop,
            cpu_pct=round(mean(r["cpu_pct"] for r in runs), 5))
        print(scene, weather, avg, drop, [r["cpu_pct"] for r in runs])

assert load("desktop-check")["dpi"] == 144
life = load("life")
assert len(life["cycles"]) == 20 and len(life["hidden"]) == 11
assert life["hidden"][-1]["elapsed_ms"] >= 300000
assert not any(row["popup"] for row in life["hidden"])
assert sum("popup_destroyed_on_hide" in x for x in life["log"]) == 20
assert sum(x.endswith(" popup_shown") for x in life["log"]) == 21
hidden = life["hidden"]
wall = (datetime.fromisoformat(hidden[-1]["time"]) -
        datetime.fromisoformat(hidden[0]["time"])).total_seconds()
assert all(a["elapsed_ms"] < b["elapsed_ms"] for a, b in zip(hidden, hidden[1:]))
assert abs(wall - (hidden[-1]["elapsed_ms"] - hidden[0]["elapsed_ms"]) / 1000) < 1
summary["lifecycle"] = {
    "cycles": len(life["cycles"]),
    "hidden_elapsed_ms": hidden[-1]["elapsed_ms"],
    "hidden_cpu_ms": hidden[-1]["cpu_ms"] - hidden[0]["cpu_ms"],
    "observations": [
        {"phase": label, "pb": round(row["pb"] / 2**20, 2),
         "pws": round(row["pws"] / 2**20, 2), "handles": row["handles"]}
        for label, row in [
            *((key, life[key]) for key in ("open1", "open10", "open20")),
            *((f"hidden_{row['elapsed_ms']}ms", row) for row in hidden),
        ]
    ],
}
for enabled in (True, False):
    assert load(f"ui-{enabled}")["dpi"] == 144
ops = load("ops")
assert ops["before"] == ops["disabled"] == ops["after_exit"]
assert ops["during"] == ops["reenabled"] != ops["before"]
assert ops["instances"] == 1 and ops["open_hwnd"] == ops["after_second"] != 0
assert not ops["after_click_close"] and not ops["host_visible"]
assert ops["second_exit"] == 0
burst = load("burst")
assert len(burst["opens"]) == 4 and burst["host_respond_ms"] > 0
summary["response_ms"] = {"host": burst["host_respond_ms"], "opens": burst["opens"]}
summary["minimum_reduction_pct"] = min(
    value for scene in summary["scenarios"].values() for value in scene["reduction_pct"].values()
)
for stage in ("network", "animation"):
    peaks = {k: round(max(row[k] for row in burst[stage]) / 2**20, 2) for k in ("pb", "pws")}
    assert all(value > 0 for value in peaks.values())
    print(stage, peaks)
    summary[stage + "_observed_max"] = peaks
(root / "RESOURCE-SUMMARY.json").write_text(json.dumps(summary, indent=2) + "\n", encoding="utf-8")

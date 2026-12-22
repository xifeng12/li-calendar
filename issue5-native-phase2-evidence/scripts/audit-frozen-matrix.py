"""Audit one extracted verify-release.ps1 matrix directory. No cross-machine percentages."""
import argparse
import json
import re
from datetime import datetime
from pathlib import Path
from statistics import mean
from frozen_candidate import installed, manifest


def require(condition, reason):
    if not condition:
        raise ValueError(reason)


def inspect(path, weather, desktop, candidate):
    data = json.loads(path.read_text(encoding="utf-8-sig"))
    pid = data["pid"]
    require(installed(data, candidate), "wrong identity")
    require(data["exit"] == data["remaining"] == 0 and
            data["log"][-1].endswith("taskbar_restored_and_exit"), "unclean exit")
    require(data["weather"] is weather and data["desktop"] is desktop, "wrong scenario")
    rows = data.get("samples", [])
    require(len(rows) == 6, f"{len(rows)} of 6 points")
    require(data["desktop_visible"] is desktop, "wrong visibility")
    times = [datetime.fromisoformat(row["time"]) for row in rows]
    start = datetime.fromisoformat(data["start"])
    require(start < times[0] and all(a < b for a, b in zip(times, times[1:])), "bad times")
    require(all(row["pb"] > 0 and row["pws"] > 0 and row["children"] == row["popup"] == 0
                and row["desktop_visible"] is desktop
                for row in rows), "invalid memory or idle state")
    log = path.parent / (path.stem + "-config") / "li-calendar-native" / "startup.log"
    events = log.read_text(encoding="utf-8-sig").splitlines()
    require(all(f" pid={pid} " in e for e in events) and
            any(e.endswith(" tray_ready") for e in events), "wrong log or tray not ready")
    require(any(e.endswith(" desktop_shown") for e in events) == desktop, "desktop log mismatch")
    applied = None
    if weather:
        for event in events:
            if re.search(r" weather_forecast_applied days=[1-9]\d* temps=[1-9]\d*$", event):
                when = datetime.fromisoformat(event.split(" pid=")[0].replace(" +", "+").replace(" -", "-"))
                if start <= when < times[0]:
                    applied = event
                    break
        require(applied, "no valid forecast before sampling")
    else:
        require(not any("weather_" in line for line in data["log"]), "weather active")
    return dict(file=path.stem, pid=pid, start=data["start"], desktop_visible=data["desktop_visible"],
                session=data["session"], path=data["path"], isolated=data["local_isolated"],
                mode=data["account_mode"], original=data["original_machine"],
                forecast=applied, points=[[r[k] for k in ("time", "pb", "pws", "cpu_ms")] for r in rows])


def audit(folder, candidate, original_machine=False):
    result = dict(application_sha256=candidate["application_sha256"], columns=["time", "pb_bytes", "pws_bytes", "cpu_ms"],
                  groups={}, rejected={}, valid_points=0)
    identities = set()
    for desktop in (False, True):
        for weather in (False, True):
            group = ("desktop" if desktop else "tray") + ("_on" if weather else "_off")
            valid = []
            for n in (1, 2, 3):
                label = f"r{n}-w{weather}-d{desktop}"
                choices = []
                for suffix in ("", "-retry"):
                    path = folder / f"{label}{suffix}.json"
                    if not path.exists():
                        continue
                    try:
                        choices.append(inspect(path, weather, desktop, candidate))
                    except (ValueError, KeyError, OSError, TypeError, IndexError) as exc:
                        result["rejected"][path.stem] = str(exc)
                if len(choices) != 1:
                    result["rejected"][label + "/round"] = f"{len(choices)} eligible attempts"
                    continue
                run = choices[0]
                identity = run["pid"], run["start"]
                require(identity not in identities, "duplicate process")
                identities.add(identity)
                valid.append(run)
            points = [point for run in valid for point in run["points"]]
            result["valid_points"] += len(points)
            item = dict(runs=valid)
            for col, name in ((1, "pb"), (2, "pws")):
                if points:
                    values = [p[col] / 2**20 for p in points]
                    item[name + "_MiB"] = [round(f(values), 4) for f in (min, mean, max)]
            result["groups"][group] = item
    runs = [run for group in result["groups"].values() for run in group["runs"]]
    comparable = (original_machine and result["valid_points"] == 72 and
                  len({run["mode"] for run in runs}) == 1 and
                  all(run["original"] is True and run["mode"] in ("current", "isolated") and
                      run["isolated"] is (run["mode"] == "isolated") for run in runs) and
                  len({(run["session"], run["path"].casefold()) for run in runs}) == 1)
    baselines = json.loads((Path(__file__).resolve().parents[1] / "RESOURCE-SUMMARY.json")
                           .read_text(encoding="utf-8-sig"))["scenarios"]
    result["comparison"] = {}
    for group, item in result["groups"].items():
        surface, weather = group.split("_")
        key = ("desk" if surface == "desktop" else "tray") + "_weather_" + str(weather == "on")
        for column, metric in enumerate(("pb", "pws"), 1):
            baseline = baselines[key]["baseline"][metric]
            value = reduction = None
            status = "BLOCKED"
            if comparable:
                value = mean(p[column] for run in item["runs"] for p in run["points"]) / 2**20
                reduction = 100 * (1 - value / baseline)
                status = "PASS" if reduction >= 50 else "FAIL"
            result["comparison"][group + "_" + metric] = dict(
                baseline_MiB=baseline, candidate_MiB=value, reduction_pct=reduction, status=status)
    result["status"] = ("BLOCKED" if not comparable else "PASS" if all(
        row["status"] == "PASS" for row in result["comparison"].values()) else "FAIL")
    return result


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("folder", type=Path)
    parser.add_argument("--candidate", type=Path, required=True)
    parser.add_argument("--original-machine", action="store_true", help="Only for verified c742501 baseline hardware")
    args = parser.parse_args()
    report = audit(args.folder, manifest(args.candidate), args.original_machine)
    print(json.dumps(report, indent=2))
    raise SystemExit({"PASS": 0, "FAIL": 1, "BLOCKED": 2}[report["status"]])

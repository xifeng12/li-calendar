"""Audit one extracted verify-release.ps1 matrix directory. No cross-machine percentages."""
import argparse
import json
import re
from datetime import datetime
from pathlib import Path, PureWindowsPath
from statistics import mean

EXE = "50ae4f83206c0606e5a11bc7dd2776ef0cdc929f49385c345aaad04b9a8d03ce"
SUFFIX = ("appdata", "local", "programs", "licalendarnative", "li-calendar-native.exe")


def require(condition, reason):
    if not condition:
        raise ValueError(reason)


def inspect(path, weather, desktop):
    data = json.loads(path.read_text(encoding="utf-8-sig"))
    pid = data["pid"]
    require(data["sha256"].lower() == EXE and pid > 0 and
            PureWindowsPath(data["path"].lower()).parts[-5:] == SUFFIX, "wrong identity")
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
                forecast=applied, points=[[r[k] for k in ("time", "pb", "pws", "cpu_ms")] for r in rows])


def audit(folder):
    result = dict(application_sha256=EXE, columns=["time", "pb_bytes", "pws_bytes", "cpu_ms"],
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
                        choices.append(inspect(path, weather, desktop))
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
    return result


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("folder", type=Path)
    parser.add_argument("--candidate", type=Path, help="Frozen candidate.json for the new installation")
    args = parser.parse_args()
    if args.candidate:
        EXE = json.loads(args.candidate.read_text(encoding="utf-8-sig"))["application_sha256"].lower()
        if not re.fullmatch("[0-9a-f]{64}", EXE):
            parser.error("invalid candidate hash")
    report = audit(args.folder)
    print(json.dumps(report, indent=2))
    raise SystemExit(0 if report["valid_points"] == 72 else 1)

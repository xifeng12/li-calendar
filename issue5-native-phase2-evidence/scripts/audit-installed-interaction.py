"""Verify an installed interaction run. Screenshots and shell UI still require review."""
import argparse
import json
from datetime import datetime
from pathlib import Path, PureWindowsPath
from frozen_candidate import installed, manifest

parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("folder", type=Path)
parser.add_argument("--candidate", required=True, type=Path)
scope = parser.add_mutually_exclusive_group()
scope.add_argument("--clock-folder", type=Path, help="Separate protected clock run for full audit")
scope.add_argument("--historical-replay", action="store_true", help="Only re-evaluate the archived field test")
scope.add_argument("--smoke", action="store_true", help="Check launch, capture and exit only")
scope.add_argument("--ordinary-only", action="store_true")
scope.add_argument("--clock-only", action="store_true", help="Audit the separate current-account clock directory")
args = parser.parse_args()
if args.historical_replay:
    historical = Path(__file__).resolve().parents[1] / "v0.1.1/field-test/install/candidate.json"
    if args.candidate.read_bytes() != historical.read_bytes():
        parser.error("wrong historical manifest")
    candidate = json.loads(historical.read_text(encoding="utf-8-sig"))
else:
    candidate = manifest(args.candidate)
EXE = candidate["application_sha256"]
failures = []


def check(ok, description):
    if not ok:
        failures.append(description)


def read(label):
    protected = label.startswith(("clock-", "external-", "restore-")) or label in (
        "read-denied", "bad-config", "restoration", "cleanup", "account-before", "account-after")
    root = args.clock_folder if protected and args.clock_folder else args.folder
    try:
        return json.loads((root / (label + ".json")).read_text(encoding="utf-8-sig"))
    except (OSError, ValueError):
        print(f"BLOCKED: missing or invalid {label}.json")
        raise SystemExit(2)


def case(label):
    record = read(label)
    if args.historical_replay:
        check(record["sha256"].lower() == EXE and record["pid"] > 0 and
              PureWindowsPath(record["path"].lower()).parts[-5:] == (
                  "appdata", "local", "programs", "licalendarnative", "li-calendar-native.exe"), label + " image")
    else:
        if not installed(record, candidate):
            raise SystemExit(label + " image mismatch")
    check(record["remaining"] == record["exit"] == 0, label + " exit")
    return record


if args.smoke:
    smoke = case("smoke")
    image = args.folder / "smoke.png"
    check(smoke["dpi"] in (96, 144) and image.is_file() and
          image.read_bytes().startswith(b"\x89PNG\r\n\x1a\n") and
          smoke["log"][-1].endswith("taskbar_restored_and_exit"), "capture or exit")
    print(json.dumps(dict(scope="smoke", application_sha256=EXE, issues=failures)))
    raise SystemExit(bool(failures))

item = case("save-denied")
check(item["alert"] and item["window"] and item["before"] == item["disk"] and
      item["initialDark"] == 0 and item["draftDark"] == 1 and item["closed"] and
      item["afterRetry"]["theme"] == "dark" and item["memoryDark"] == case("restart")["dark"] == 1,
      "write failure / retry")

blocked = []


def audit_clock():
    account_modes = set()
    if not args.historical_replay:
        initial_account = read("account-before")
        clock_root = args.clock_folder or args.folder
        denied = clock_root / "denied-dacl.txt"
        check(read("cleanup") == dict(formats=True, permissions=True, pending=False, remaining=0)
              and initial_account == read("account-after"), "account cleanup")
    for name in ("read-denied", "bad-config"):
        item = read(name)
        check((args.historical_replay or installed(item, candidate)) and
              item["sha256"].lower() == EXE and item["pid"] > 0 and item["exit"] != 0 and
              item["before"] == item["after"] and item["original"] == item["formats"], name)
    for initial in (True, False):
        for action in ("save", "cancel", "close"):
            name = f"clock-{initial}-{action}"
            item = case(name)
            if not args.historical_replay:
                account_modes.add(item["account_mode"])
            after = not initial if action == "save" else initial
            check(item["checkAfter32"] == int(not initial), name + " draft")
            for key, expected in (("clickBefore", initial), ("clickAfter", after)):
                if item[key] is None:
                    blocked.append(name + " " + key + " covered")
                else:
                    check(item[key] is expected, name + " " + key)
            elapsed = (datetime.fromisoformat(item["after32"]["time"]) -
                       datetime.fromisoformat(item["toggled"]["time"])).total_seconds()
            check(elapsed >= 32, name + " duration")
            custom = dict(sShortTime="HH:mm", sTimeFormat="HH:mm", sLongTime="HH:mm",
                          sShortDate="ddd yyyy-M-d", sLongDate="ddd yyyy-M-d")
            for step in ("initial", "toggled", "after32", "closed"):
                enabled = after if step == "closed" else initial
                state = item[step]
                check(state["backup"] is enabled and state["onDisk"] is enabled and
                      state["formats"] == (custom if enabled else item["baseline"]) and not state["alert"],
                      name + " " + step)
    if not args.historical_replay:
        if len(account_modes) != 1:
            raise SystemExit("Mixed clock account modes")
        if account_modes == {"current"}:
            blocked.extend(["external edits", "denied recovery and retry"])
            return
        check(denied.is_file() and denied.read_text(encoding="utf-8-sig").strip()
              not in ("", initial_account["dacl"]), "missing denial evidence")
    for ending in ("tick", "disable", "exit"):
        name = "external-" + ending
        item = case(name)
        for formats in (item["after"]["formats"], read(name + "-exited")):
            check(formats["sShortTime"] == "H:mm:ss" and formats["sShortDate"] == "yyyy.MM.dd", name)
    item = case("restore-denied")
    restored = read("restoration")
    check(item["backupBefore"] == item["backupDuring"] and item["denied"]["alert"] and
          item["beforeExit"]["backup"] and not restored["backup"] and
          restored["original"] == restored["afterExit"], "denial / restore")

if not args.ordinary_only:
    audit_clock()
if args.clock_only:
    print(json.dumps(dict(scope="clock", application_sha256=EXE, issues=failures, blocked=blocked), indent=2))
    raise SystemExit(1 if failures else 2 if blocked else 0)

item = case("controls")
check(len(item["wheel"]) == 15 and {(r["id"], r["phase"]) for r in item["wheel"]} ==
      {(i, p) for i in (2103, 2101, 2102, 2105, 2106) for p in ("hover", "focus", "expanded")},
      "missing wheel cases")
for row in item["wheel"]:
    label = f"{row['id']} {row['phase']}"
    if "blocked" in row:
        failures.append(label + " blocked: " + row["blocked"])
        continue
    before = row["before"]
    if row["phase"] != "expanded":
        for step in ("after", "second"):
            check(all(row[step][k] == before[k] for k in ("text", "selection", "dropped"))
                  and row[step]["page"] > before["page"], label + " " + step)
    else:
        check(before["dropped"] and not row["esc"]["dropped"] and
              row["keyboard"]["selection"] != row["second"]["selection"], label)
        original = row.get("original", before)
        if not args.historical_replay:
            check("original" in row and row["keyboard"]["dropped"] and
                  row["keyboard"]["selection"] >= 0 and row["keyboard"]["selection"] != original["selection"],
                  label + " no temporary selection")
            if row["id"] == 2105:
                check(row["second"]["top"] != before["top"], label + " province list did not scroll")
        check(all(row["esc"][k] == original[k] for k in ("text", "selection")),
              label + " Esc did not restore text and selection")
check(item["focusBefore"] == item["focusReverse"] != item["focusAfterTab"] and
      item["tabs"][-1]["id"] == 2201 and item["tabs"][-1]["page"] > 0 and
      not item["visibleAfterEsc"], "focus traversal")
check(item["desktopBeforeSave"] and item["desktopAfterSave"] and item["saved"]["reduce_motion"] and
      all(item["before"][k] != item["external"][k] == item["saved"][k]
          for k in ("theme", "calendar_pinned", "desktop_enabled")), "concurrent changes")
if not args.historical_replay:
    esc = case("esc")
    restart = case("esc-restart")
    check(len(esc["rows"]) == 10 and
          {(r["method"], r["id"]) for r in esc["rows"]} ==
          {(m, i) for m in ("mouse", "keyboard") for i in (2103, 2101, 2102, 2105, 2106)},
          "missing Esc cases")
    for row in esc["rows"]:
        original = row["original"]
        field = original[str(row["id"])]
        check(row["open"]["dropped"] and row["preview"]["dropped"] and
              row["preview"]["selection"] != field["selection"] and
              not row["closed"]["dropped"] and original == row["restored"] and
              len(original["results"]) > original["district"] >= 0 and original["motion"] and
              "石家庄市" in original["pending"] and row["preview"]["selection"] >= 0 and
              (row["id"] not in (2101, 2102) or field["selection"] == -1),
              f'{row["method"]} {row["id"]} draft rollback')
    for method in ("mouse", "keyboard"):
        check(not esc[method]["visible"] and esc[method]["disk"] == esc["initial"] and
              esc[method]["formats"] == esc["formats"], method + " second Esc")
    check(len(esc["saveRows"]) == 5 and {r["id"] for r in esc["saveRows"]} == {2103, 2101, 2102, 2105, 2106}, "Esc before save coverage")
    for row in esc["saveRows"]:
        reopened = restart["reopened"][str(row["id"])]
        check(row["preview"]["dropped"] and not row["closed"]["dropped"] and
              row["preview"]["selection"] >= 0 and row["preview"]["selection"] != row["original"]["selection"] and
              all(row["original"][k] == row["closed"][k] == reopened[k] for k in ("selection", "text")),
              f'{row["id"]} Esc before save')
    check(dict(esc["initial"], reduce_motion=True) == esc["saved"] == restart["disk"],
          "Esc save changed more than reduce_motion")
    check(not esc["initial"]["reduce_motion"] and esc["saved"]["reduce_motion"] and
          restart["reopened"]["motion"] and esc["formats"] == esc["afterFormats"] == restart["formats"] and
          [restart["reopened"][str(i)]["text"] for i in (2103, 2101, 2102)] ==
          ["云母", "H:mm:ss", "yyyy-MM-dd"], "Esc restart")
    pending = restart["pendingSaved"]
    check((pending["weather_city"], pending["weather_lat"], pending["weather_lon"]) ==
          ("河北省 / 石家庄市", 38.04139, 114.509), "pending location after Esc")
    for method, key in (("enter", "time_format"), ("click", "date_format")):
        result = restart[method]
        check(not result["dropped"] and result["selection"] >= 0 and
              result["text"] == restart["confirmed"][key] != restart["disk"][key], method + " confirm")
item = case("custom-wheel")
if not args.historical_replay:
    check(len(item["wheel"]) == 3 and all(
        all(row["before"][key] == row["after"][key] for key in ("selection", "text", "dropped"))
        for row in item["wheel"]), "custom wheel change")
check([item["saved"][k] for k in ("window_effect", "time_format", "date_format")] ==
      ["mica", "H:mm:ss", "yyyy-MM-dd"] and
      [r["text"] for r in item["reopened"]] == [r["before"]["text"] for r in item["wheel"]],
      "custom values after reopening")
item = case("weather-settings")
check(item["prior"] == item["cancelled"] and item["selected"] != item["pending"], "filter cancellation")
for step in ("enabled", "disabled", "reenabled"):
    cfg = item[step]
    check(cfg["weather_enabled"] == (step != "disabled") and
          (cfg["weather_city"], cfg["weather_lat"], cfg["weather_lon"]) == ("北京市", 39.90359, 116.39904),
          "weather " + step)
item = case("reduced")
for date in ("2028-02-29", "2026-12-24"):
    check(all(item[f"{date}-{x}"] for x in (35, 112, 139, 184)), "jump " + date)
for theme in ("light", "dark"):
    item = case("toolbar-" + theme)
    check(item["clicked219"]["theme"] != theme and not item["clicked249"]["calendar_pinned"] and
          item["hostAfterCollapse"], theme + " toolbar")
item = case("navigation")
check(item["clickText"] and not item["escDialog"] and not item["afterCollapse"] and
      item["frames"][-1] >= 3200, "navigation and capture duration")
mode = "historical" if args.historical_replay else "ordinary" if args.ordinary_only else "full"
print(json.dumps({"scope": mode, "application_sha256": EXE, "issues": failures, "blocked": blocked}, ensure_ascii=False, indent=2))
raise SystemExit(1 if failures else 2 if blocked else 0)

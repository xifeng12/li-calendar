"""Verify an installed interaction run. Screenshots and shell UI still require review."""
import argparse
import json
from datetime import datetime
from pathlib import Path, PureWindowsPath

EXE = "50ae4f83206c0606e5a11bc7dd2776ef0cdc929f49385c345aaad04b9a8d03ce"
parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("folder", type=Path)
parser.add_argument("--candidate", type=Path, help="Frozen candidate.json for the new installation")
args = parser.parse_args()
if args.candidate:
    EXE = json.loads(args.candidate.read_text(encoding="utf-8-sig"))["application_sha256"].lower()
    if len(EXE) != 64 or any(c not in "0123456789abcdef" for c in EXE):
        parser.error("invalid candidate hash")
failures = []


def check(ok, description):
    if not ok:
        failures.append(description)


def read(label):
    return json.loads((args.folder / (label + ".json")).read_text(encoding="utf-8-sig"))


def case(label):
    record = read(label)
    check(record["sha256"].lower() == EXE and record["pid"] > 0 and
          PureWindowsPath(record["path"].lower()).parts[-5:] == (
              "appdata", "local", "programs", "licalendarnative", "li-calendar-native.exe"),
          label + " image")
    check(record["remaining"] == record["exit"] == 0, label + " exit")
    return record


for name in ("read-denied", "bad-config"):
    item = read(name)
    check(item["sha256"].lower() == EXE and item["pid"] > 0 and item["exit"] != 0 and
          item["before"] == item["after"] and item["original"] == item["formats"], name)
item = case("save-denied")
check(item["alert"] and item["window"] and item["before"] == item["disk"] and
      item["initialDark"] == 0 and item["draftDark"] == 1 and item["closed"] and
      item["afterRetry"]["theme"] == "dark" and item["memoryDark"] == case("restart")["dark"] == 1,
      "write failure / retry")

for initial in (True, False):
    for action in ("save", "cancel", "close"):
        name = f"clock-{initial}-{action}"
        item = case(name)
        after = not initial if action == "save" else initial
        check(item["checkAfter32"] == int(not initial) and item["clickBefore"] is initial and
              item["clickAfter"] is after, name + " actual click or draft")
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

item = case("controls")
check(len(item["wheel"]) == 15, "missing wheel cases")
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
        check(all(row["esc"][k] == original[k] for k in ("text", "selection")),
              label + " Esc did not restore text and selection")
check(item["focusBefore"] == item["focusReverse"] != item["focusAfterTab"] and
      item["tabs"][-1]["id"] == 2201 and item["tabs"][-1]["page"] > 0 and
      not item["visibleAfterEsc"], "focus traversal")
check(item["desktopBeforeSave"] and item["desktopAfterSave"] and item["saved"]["reduce_motion"] and
      all(item["before"][k] != item["external"][k] == item["saved"][k]
          for k in ("theme", "calendar_pinned", "desktop_enabled")), "concurrent changes")
if args.candidate or (args.folder / "esc.json").exists() or any("original" in row for row in item["wheel"]):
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
    for key in ("window_effect", "time_format", "date_format", "weather_city", "weather_lat", "weather_lon"):
        check(esc["initial"][key] == esc["saved"][key] == restart["disk"][key], "Esc save " + key)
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
print(json.dumps({"application_sha256": EXE, "issues": failures}, ensure_ascii=False, indent=2))
raise SystemExit(bool(failures))

"""Read-only verification of the frozen NSIS installer and recorded process identities."""
import argparse
import hashlib
import json
import lzma
import struct
from pathlib import Path, PureWindowsPath

REFERENCE = Path(__file__).resolve().parents[1] / "v0.1.1/round-3/candidate.json"


def manifest(path):
    expected = json.loads(REFERENCE.read_text(encoding="utf-8-sig"))
    actual = json.loads(path.read_text(encoding="utf-8-sig"))
    if actual != expected or expected["source"] != "19abd132647b14ca2366d10f5a8c5cf27f093d08":
        raise ValueError("wrong frozen candidate")
    return expected


def installed(record, candidate):
    path = PureWindowsPath(record["path"])
    location = PureWindowsPath(record["install_location"])
    return (location.is_absolute() and ".." not in location.parts and
            path == location / "li-calendar-native.exe" == PureWindowsPath(record["display_icon"]) and
            record["version"] == candidate["version"] and record["session"] > 0 and
            record["owner_verified"] is True and record["pid"] > 0 and
            record["installed_sha256"].lower() == record["sha256"].lower() == candidate["application_sha256"])


def verify(path):
    identity = manifest(path)
    setup = path.parent / identity["setup"]
    data = setup.read_bytes()
    digest = hashlib.sha256(data).hexdigest()
    if digest != identity["setup_sha256"] or Path(str(setup) + ".sha256").read_text(
            encoding="utf-8-sig").split() != [digest, setup.name]:
        raise ValueError("wrong Setup or checksum")
    # This pinned NSIS build uses a single solid LZMA stream of length-prefixed records.
    offset = data.index(b"\xef\xbe\xad\xdeNullsoftInst") + 24
    prop = data[offset]
    decoder = lzma.LZMADecompressor(format=lzma.FORMAT_RAW, filters=[dict(
        id=lzma.FILTER_LZMA1, dict_size=struct.unpack_from("<I", data, offset+1)[0],
        lc=prop % 9, lp=prop // 9 % 5, pb=prop // 45)])
    raw = decoder.decompress(data[offset+5:], max_length=80*1024*1024)
    pos = 0
    while pos + 4 <= len(raw):
        size = struct.unpack_from("<I", raw, pos)[0]
        pos += 4
        if pos + size > len(raw):
            break
        payload = raw[pos:pos+size]
        if hashlib.sha256(payload).hexdigest() == identity["application_sha256"]:
            return dict(identity, setup_bytes=len(data), embedded_exe_bytes=size)
        pos += size
    raise ValueError("missing frozen payload")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--candidate", required=True, type=Path)
    args = parser.parse_args()
    print(json.dumps(verify(args.candidate), indent=2))

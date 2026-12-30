"""Capture the named Aurelia cast in-engine and audit an independent visual review."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[4]
ART = ROOT / "docs/concept"
KIT = ROOT / "assets/models/people"
VIEWS = {
    "front": "--turn 0 --silver --back",
    "three_left": "--silver --turn -45 --back",
    "three_right": "--turn 45 --back",
    "left": "--turn -90 --back",
    "right": "--turn 90 --back",
    "portrait": "--faces --turn 0",
    "portrait_left": "--faces --turn -45",
    "portrait_right": "--faces --turn 45",
    "portrait_profile": "--faces --turn -90",
    "portrait_reverse": "--faces --turn 90",
    "smile": "--faces --face 0,0.7,0,0,0.3",
    "blink": "--faces --face 1,0,0,0,0",
    "talk": "--silver --talk --face 0,0.6,0,0,0.25",
    "level": "--silver --level",
    "moving_front": "--motion --front",
    "moving_back": "--motion",
}
AXES = "silhouette face eyes hair costume colour finish life concept family".split()
ROLES = ("artist", "reviewer")
# A high silhouette score cannot compensate for a generic face or tubular hair.
CRITICAL = {"silhouette", "face", "eyes", "hair", "costume", "finish", "concept", "family"}
# Deliberately require pairs. One flattering portrait cannot clear the other angles.
PROOFS = {
    "identity": ("portrait", "portrait_left", "portrait_right"),
    "expression": ("portrait", "smile", "blink", "dialogue"),
    "hair": ("portrait_left", "portrait_right", "front"),
    "profile": ("portrait_profile", "portrait_reverse"),
    "tailoring": ("front", "three_left", "three_right", "talk"),
    "contact": ("moving_front", "moving_back", "meeting", "dialogue"),
}
REFERENCES = ART / "turnarounds"


def secondary():
    catalog = REFERENCES / "references.json"
    data = json.loads(catalog.read_bytes())
    expected = {"author-paintover.png", "engine-before.png"}
    expected.update(f"{who}.png" for who in approved())
    if set(data) != expected:
        raise ValueError("Missing turnaround or comparison source")
    for name in expected:
        if digest(REFERENCES / name) != data[name]:
            raise ValueError(f"Reference changed: {name}")
    return [catalog, *(REFERENCES / name for name in expected)]



def write(path, data):
    path.write_text(json.dumps(data, ensure_ascii=False, indent=2) + "\n", encoding="utf8")


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def approved():
    data = json.loads((ART / "approved.json").read_bytes())
    if not data:
        raise ValueError("Missing choices")
    for who, spec in data.items():
        if (not re.fullmatch("[a-z_]+", who) or spec["variant"] not in ("A", "B")
                or not spec["landmarks"] or digest(ART / spec["sheet"]) != spec["sha256"]):
            raise ValueError(f"{who}: check the original sheet and approved row")
    return data


def fingerprint():
    manifest = KIT / "people.gltf"
    kit = json.loads(manifest.read_bytes())
    paths = [manifest, ART / "approved.json", *KIT.glob("*.ron")]
    paths.extend(KIT / b["uri"] for b in kit["buffers"] + kit["images"])
    # Visual changes in the animator, level, shaders or wardrobe invalidate the sheets.
    paths.extend((ROOT / "crates").rglob("*.rs"))
    paths.extend((ROOT / "crates").rglob("*.wgsl"))
    paths.extend((ROOT / "tools/people").rglob("*.py"))
    paths.extend(secondary())
    paths.append(Path(__file__))
    return hashlib.sha256(json.dumps({
        p.relative_to(ROOT).as_posix(): digest(p) for p in sorted(paths)
    }).encode()).hexdigest()


def run(*args):
    subprocess.run(args, cwd=ROOT, check=True)


def capture(folder):
    cast = approved()
    folder.mkdir(parents=True, exist_ok=False)
    before = fingerprint()
    run(sys.executable, "tools/people/check.py")
    run("cargo", "test", "-p", "slm-anim", "--lib", "named_residents")
    run("cargo", "build", "-p", "silver")
    run("cargo", "build", "-p", "slm-render", "--example", "lineup")
    debug = Path(os.environ.get("CARGO_TARGET_DIR", ROOT / "target")) / "debug"
    ext = ".exe" if os.name == "nt" else ""
    roster = folder / "cast.ron"
    roster.write_text("[\n" + ",\n".join((KIT / f"{n}.ron").read_text(encoding="utf8")
                      for n in cast) + "\n]", encoding="utf8")
    for view, options in VIEWS.items():
        motion = "--motion" in options
        run(debug / "examples" / ("lineup" + ext), folder / view, "--looks", roster,
            "--row", str(len(cast)), "--cell", "300" if motion else "640", *options.split())
    run(debug / ("silver" + ext), "--headless", "--checkpoint", "Aurelia", "--lang", "es",
        "--size", "1280x720", "--fps", "30", "--seconds", "95", "--every", "30",
        "--out", folder / "game")
    if before != fingerprint():
        raise ValueError("The project changed during capture. Rebuild the sheets.")
    evidence = pictures(folder)
    write(folder / "capture.json", dict(inputs=before, images=evidence))
    for who, spec in cast.items():
        for role in ROLES:
            write(folder / f"{who}-{role}.json", {
                "who": who, "row": spec["variant"], "by": "",
                "capture": digest(folder / "capture.json"),
                "views": {v: "" for v in VIEWS},
                "scene": {"meeting": "", "dialogue": ""},
                "landmarks": {k: "" for k in spec["landmarks"]},
                "scores": {k: {"value": None, "view": "", "why": ""} for k in AXES},
                "comparison": {
                    k: {"target": "", "observed": {v: "" for v in views}, "parity": None}
                    for k, views in PROOFS.items()
                },
                "defects": None, "verdict": "unreviewed",
            })


def pictures(folder):
    result = {}
    for view, args in VIEWS.items():
        kind = "motion" if "--motion" in args else "lineup"
        path = f"{view}/{kind}_00.png"
        result[path] = digest(folder / path)
    for t in range(95):
        name = f"game/frame_{30*t:05d}.png"
        result[name] = digest(folder / name)
    return result


def filled(value):
    return (isinstance(value, str) and len(value.strip()) >= 12
            and not value.strip().lower().startswith(("todo", "pending", "pendiente")))


def audit(who, spec, reports, seal, images):
    people = set()
    scores = {k: 5 for k in AXES}
    seen = set()
    for role in ROLES:
        record = reports[role]
        by = record["by"].strip().casefold()
        if not by:
            raise ValueError(f"{who}: {role} has not reviewed this capture")
        if by in people:
            raise ValueError(f"{who}: independent reviewer required")
        people.add(by)
        if (record["who"], record["row"], record["capture"]) != (who, spec["variant"], seal):
            raise ValueError(f"{role}: wrong model, row or capture")
        for key, expected in (("views", VIEWS), ("landmarks", spec["landmarks"])):
            entries = record[key]
            if set(entries) != set(expected) or not all(map(filled, entries.values())):
                raise ValueError(f"{role}: incomplete {key}")
        meeting, dialogue = (record["scene"][v] for v in ("meeting", "dialogue"))
        if meeting == dialogue or any(p not in images or not p.startswith("game/")
                                      for p in (meeting, dialogue)):
            raise ValueError(f"{role}: identify meeting and conversation frames")
        for key in AXES:
            item = record["scores"][key]
            n = item["value"]
            if (type(n) is not int or not 1 <= n <= 5 or not filled(item["why"])
                    or item["view"] not in (*VIEWS, meeting, dialogue)):
                raise ValueError(f"{role}: missing evidence for {key}")
            scores[key] = min(scores[key], n)
        notes = [*record["views"].values(), *record["landmarks"].values(),
                 *(record["scores"][k]["why"] for k in AXES)]
        proof = record.get("comparison", {})
        if set(proof) != set(PROOFS):
            raise ValueError(f"{role}: missing comparison to target")
        for feature, required in PROOFS.items():
            entry = proof[feature]
            actual = entry["observed"]
            if (entry["parity"] is not True or set(actual) != set(required)
                    or not filled(entry["target"]) or not all(map(filled, actual.values()))):
                raise ValueError(f"{role}: unresolved visual comparison for {feature}")
            notes.extend(actual.values())
        for note in notes:
            key = " ".join(note.casefold().split())
            if key in seen:
                raise ValueError(f"{role}: duplicated observations")
            seen.add(key)
        if record["defects"] != [] or record["verdict"] != "pass":
            raise ValueError(f"{role}: open issues or verdict pending")
    if min(scores.values()) < 4 or any(scores[k] < 5 for k in CRITICAL):
        raise ValueError(f"below threshold: {scores}")


def verify(folder, only):
    cast = approved()
    seal = folder / "capture.json"
    metadata = json.loads(seal.read_bytes())
    if metadata != dict(inputs=fingerprint(), images=pictures(folder)):
        raise ValueError("Stale or altered inputs or pictures. Capture again.")
    for who in ([only] if only else cast):
        audit(who, cast[who], {r: json.loads((folder / f"{who}-{r}.json").read_bytes())
              for r in ROLES}, digest(seal), metadata["images"])
        print(who, "evidence complete, awaiting author sign-off")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("mode", choices=["capture", "verify"])
    parser.add_argument("folder", type=Path)
    parser.add_argument("--only", help="verify one NPC")
    args = parser.parse_args()
    try:
        if args.mode == "capture":
            if args.only:
                parser.error("--only applies to verify")
            capture(args.folder.resolve())
        else:
            verify(args.folder.resolve(), args.only)
    except (ValueError, TypeError, KeyError, AttributeError, OSError, subprocess.CalledProcessError) as err:
        sys.exit(f"BLOCKED: {err}")

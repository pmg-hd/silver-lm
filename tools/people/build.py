"""Builds the kit. blender -b -P build.py -- LIBRARY.glb MAKEHUMAN_DATA OUT/people.gltf [--only MODULE] [--draft]

Built modules are cached. A module is built again when its files (`tops.py`, `tops_*.py`) or the framework changed; with
`--only` just the named ones are, whatever happened to the others."""

import argparse
import glob
import hashlib
import importlib.util
import os
import pickle
import sys
import tempfile
import time

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)

import bpy  # noqa: E402

MODULES = ("body", "head", "hair", "tops", "bottoms", "extras")


def digest(*files):
    h = hashlib.sha1()
    for f in sorted(files):
        h.update(open(f, "rb").read())
    return h.hexdigest()[:12]


def load(name, path):
    spec = importlib.util.spec_from_file_location(f"pieces.{name}", path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def newest(folder, start):
    found = [os.path.join(folder, f) for f in os.listdir(folder) if f.startswith(start) and f.endswith(".pkl")]
    return max(found, key=os.path.getmtime, default=None)


def main():
    a = argparse.ArgumentParser()
    a.add_argument("library")
    a.add_argument("makehuman")
    a.add_argument("out")
    a.add_argument("--only", default="", help="modules to rebuild, comma separated; the others come from the cache")
    a.add_argument("--draft", action="store_true", help="half size textures, quick occlusion")
    a.add_argument("--cache", default=os.path.join(tempfile.gettempdir(), "people_cache"))
    a.add_argument("--pieces", default="", help="folder whose modules replace those of pieces/, for experiments")
    o = a.parse_args(sys.argv[sys.argv.index("--") + 1:])
    bpy.ops.wm.read_factory_settings(use_empty=True)

    import export
    from figure import Figure
    from piece import compile_module

    os.makedirs(o.cache, exist_ok=True)
    fig = Figure(o.library, o.makehuman)
    # Named costumes are appended after export. They cannot invalidate base pieces.
    from signatures import NAMES
    separate = {"build", "check", "iria", "iria_pattern", "export", "preview", "signatures", *NAMES}
    frame = digest(*(f for f in glob.glob(os.path.join(HERE, "*.py"))
                     if os.path.splitext(os.path.basename(f))[0] not in separate))
    # Pieces only fit the skeleton they were built on.
    bones = hashlib.sha1(b"".join(s.round(5).tobytes() for s in fig.joint_shift.values()) + "".join(fig.rig.index).encode()).hexdigest()[:8]
    only = [m for m in o.only.split(",") if m]
    assert set(only) <= set(MODULES), f"modules are {', '.join(MODULES)}"
    built = []
    for m in MODULES:
        path = next((p for p in (os.path.join(d, f"{m}.py") for d in (o.pieces, os.path.join(HERE, "pieces")) if d) if os.path.exists(p)), None)
        if path is None:
            print(f"{m}: not written yet")
            continue
        start = f"{m}_{'draft' if o.draft else 'full'}_{bones}_"
        parts = glob.glob(os.path.join(os.path.dirname(path), f"{m}_*.py"))
        store = os.path.join(o.cache, f"{start}{digest(path, *parts)}_{frame}.pkl")
        known = store if os.path.exists(store) else newest(o.cache, start) if only and not o.pieces else None
        if known and m not in only:
            with open(known, "rb") as f:
                built.append(pickle.load(f))
            print(f"{m}: cached" + ("" if known == store else ", older than its source"))
            continue
        t = time.time()
        print(f"{m}:")
        module = load(m, path)
        images = module.images(2 if o.draft else 1) if hasattr(module, "images") else None
        done = compile_module(fig, m, module.build(fig), images, o.draft)
        with open(f"{store}.{os.getpid()}", "wb") as f:
            pickle.dump(done, f, protocol=4)
        os.replace(f"{store}.{os.getpid()}", store)
        built.append(done)
        print(f"{m}: {time.time() - t:.1f} s")
    export.write(o.out, fig, built, o.draft)
    if not o.draft:
        from pathlib import Path
        from signatures import assemble
        assemble(Path(o.out))


main()

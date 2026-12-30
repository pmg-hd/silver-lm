"""Build all named costumes, or a single isolated preview from the shipped kit."""
import argparse
import json
from pathlib import Path
import shutil
from tempfile import TemporaryDirectory

from iria import Tailor
from mara import Mara
from teo import Teo
from alba import Alba
from ines import Ines

SHIPPED = Path(__file__).resolve().parents[2] / 'assets/models/people/people.gltf'
DESIGNS = {cls.signature: cls for cls in (Mara, Teo, Alba, Ines)}
NAMES = tuple(DESIGNS)


def assemble(path, names=NAMES, draft=False):
    """Work off a private manifest, so a failed design leaves the input usable."""
    path = path.resolve()
    if path.parent == SHIPPED.parent and (path != SHIPPED or draft or tuple(names) != NAMES):
        raise ValueError('Use --out for a partial wardrobe or a draft')
    path.parent.mkdir(parents=True, exist_ok=True)
    with TemporaryDirectory(dir=path.parent) as tmp:
        scratch = Path(tmp) / path.name
        # An already exported base, even a custom one, must remain the source.
        source = path if path.exists() else SHIPPED
        g = json.loads(source.read_bytes())
        buffers = [b['uri'] for b in g['buffers']]
        if 'iria.bin' in buffers:
            ours = {f'{n}.bin' for n in ('iria', *NAMES)}
            if set(buffers[buffers.index('iria.bin'):]) - ours:
                raise ValueError("Unknown buffers after Iria. Rebuild from the base kit.")
        for item in g['images'] + g['buffers']:
            uri = Path(item['uri'])
            if uri.is_absolute() or '..' in uri.parts:
                raise ValueError(uri)
            dest = scratch.parent / uri
            dest.parent.mkdir(parents=True, exist_ok=True)
            shutil.copyfile(source.parent / uri, dest)
        shutil.copyfile(source, scratch)
        Tailor(scratch, draft=draft and not names).build()
        for name in names:
            maker = DESIGNS[name](scratch, draft)
            maker.build()
            if maker.pending or not maker.data:
                raise ValueError(f'{name} has unfinished pieces')
            maker.write()
            print(f'{name} {len(maker.data):,} bytes')
        kit = json.loads(scratch.read_bytes())
        files = [Path(b['uri']) for b in kit['buffers'] + kit['images']]
        sizes = [(scratch.parent / uri).stat().st_size for uri in files] + [scratch.stat().st_size]
        if max(sizes) >= 8_000_000 or sum(sizes) >= 90_000_000:
            raise ValueError('Kit exceeds 90 MB total or 8 MB per file')
        generated = {f'{n}.bin' for n in (*names, 'iria')}
        for uri in files:
            if path.parent == source.parent and uri.name not in generated:
                continue
            dest = path.parent / uri
            dest.parent.mkdir(parents=True, exist_ok=True)
            (scratch.parent / uri).replace(dest)
        scratch.replace(path)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--out', type=Path, default=SHIPPED.parent)
    parser.add_argument('--draft', action='store_true')
    parser.add_argument('--only', choices=('iria', *NAMES))
    args = parser.parse_args()
    selected = NAMES if not args.only else (() if args.only == 'iria' else (args.only,))
    assemble(args.out / 'people.gltf', selected, args.draft)

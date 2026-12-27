"""Shared texture atlases: which corner belongs to whom, packing, rasterising and baking.

Every module of `pieces/` owns a fixed rectangle of each atlas, so it can be built, painted and
cached without knowing about the others."""

import io

import numpy as np
from PIL import Image

from kits import bgeo

SIZES = {"cloth": 4096, "metal": 2048, "hair": 2048, "skin": 2048, "face": 2048, "iris": 512}
# atlas -> module -> (x, y, width, height) in pixels from the upper left corner.
AREAS = {
    "cloth": {"tops": (0, 0, 2048, 4096), "bottoms": (2048, 0, 2048, 2048), "extras": (2048, 2048, 2048, 1536),
              "body": (2048, 3584, 1024, 512), "hair": (3072, 3584, 1024, 512)},
    "metal": {"tops": (0, 0, 1024, 1024), "bottoms": (1024, 0, 1024, 1024), "extras": (0, 1024, 1536, 1024), "hair": (1536, 1024, 512, 1024)},
    "hair": {"hair": (0, 0, 2048, 1920), "head": (0, 1920, 2048, 128)},
    "skin": {"body": (0, 0, 2048, 2048)},
    "face": {"head": (0, 0, 2048, 2048)},
    "iris": {"head": (0, 0, 512, 512)},
}
# Maps an atlas carries besides its colour.
RELIEF = ("cloth", "metal")
# material -> (atlas or None, metallic, roughness)
MATERIALS = {
    "skin_body": ("skin", 0, .6), "face_head": ("face", 0, .6), "face_lash": ("face", 0, .9), "face_mouth": ("face", 0, .7),
    "face_eye_white": ("face", 0, .35), "face_eye_shine": (None, 0, .3), "face_iris": ("iris", 0, .35), "hair_main": ("hair", 0, .45),
    "cloth_main": ("cloth", 1, 1), "cloth_second": ("cloth", 1, 1), "cloth_accent": ("cloth", 1, 1), "cloth_leather": ("cloth", 1, 1),
    "metal_trim": ("metal", 1, 1),
}
PAD = 6         # pixels around every chart


def pack(sizes, width, height):
    """Shelf packing of (w, h) pixel boxes. Returns their corners or None when they do not fit."""
    order = sorted(range(len(sizes)), key=lambda i: -sizes[i][1])
    out, x, y, shelf = [None] * len(sizes), 0, 0, 0
    for i in order:
        w, h = sizes[i]
        if w > width:
            return None
        if x + w > width:
            x, y, shelf = 0, y + shelf, 0
        if y + h > height:
            return None
        out[i] = (x, y)
        x, shelf = x + w, max(shelf, h)
    return out


class Sheet:
    """The rectangle of one module in one atlas, while it is being laid out and painted."""

    def __init__(self, atlas, module, scale=1):
        x, y, w, h = AREAS[atlas][module]
        self.atlas, self.scale = atlas, scale
        self.x, self.y, self.w, self.h = x // scale, y // scale, w // scale, h // scale
        self.size = SIZES[atlas] // scale
        self.maps = {"base": np.ones((self.h, self.w, 3), np.float32)}
        if atlas in RELIEF:
            self.maps["orm"] = np.ones((self.h, self.w, 3), np.float32) * np.float32([1, .85, 0])
            self.maps["height"] = np.zeros((self.h, self.w), np.float32)
            self.ppm = np.full((self.h, self.w), 1000.0, np.float32)
        self.mask = np.zeros((self.h, self.w), bool)

    def to_atlas(self, uv):
        """0..1 inside the area (origin at the upper left) to the whole atlas."""
        return (np.asarray(uv, float) * [self.w, self.h] + [self.x, self.y]) / self.size

    def layout(self, parts):
        """Packs the charts of `parts` (uv in metres) as large as they fit. Sets `part.px`, the pixel
        position of every vertex inside the area."""
        charts = []
        for p in parts:
            for c in np.unique(p.chart):
                k = np.flatnonzero(p.chart == c)
                q = p.uv[k] * p.density
                charts.append((p, k, q.min(0), np.ptp(q, axis=0)))
        lo, hi, best = 10.0, 6000.0, None
        for _ in range(22):
            ppm = (lo + hi) / 2
            at = pack([tuple(np.ceil(size * ppm).astype(int) + 2 * PAD) for *_, size in charts], self.w, self.h)
            if at is None:
                hi = ppm
            else:
                lo, best = ppm, at
        for p in parts:
            p.px, p.ppm = np.zeros((len(p.v), 2)), lo * p.density
        for (p, k, corner, size), (x, y) in zip(charts, best):
            q = (p.uv[k] * p.density - corner) * lo
            p.px[k] = np.column_stack([q[:, 0], size[1] * lo - q[:, 1]]) + [x + PAD, y + PAD]
        return lo

    def raster(self, part, extra):
        """Interpolates vertex attributes over the texels of a part. Returns (rows, cols), {name: values}."""
        tri, bar, rc = rasterise(part.px, part.tri, self.w, self.h)
        out = {k: np.einsum("nk,nk...->n...", bar, np.asarray(a, np.float32)[part.tri[tri]]) for k, a in extra.items()}
        out["nrm"] = bgeo.unit(out["nrm"]).astype(np.float32)
        return rc, out

    def paint(self, part, extra):
        rc, d = self.raster(part, extra)
        got = part.paint(d)
        r, c = rc
        self.mask[r, c] = True
        n = len(r)
        full = lambda x, k: np.broadcast_to(np.asarray(x, np.float32).reshape((-1, k) if k > 1 else -1), (n, k) if k > 1 else (n,))
        self.maps["base"][r, c] = full(got["base"], 3)
        if self.atlas in RELIEF:
            self.maps["orm"][r, c] = np.column_stack([d["ao"], full(got.get("rough", .85), 1), full(got.get("metal", 1.0 if self.atlas == "metal" else 0.0), 1)])
            self.maps["height"][r, c] = full(got.get("height", 0.0), 1)
            self.ppm[r, c] = part.ppm

    def finish(self):
        """Fills the gutters and turns heights into normals. Returns {map: uint8 array}."""
        m = dict(self.maps)
        if self.mask.any() and not self.mask.all():
            from scipy.ndimage import distance_transform_edt
            i = distance_transform_edt(~self.mask, return_distances=False, return_indices=True)
            m = {k: a[i[0], i[1]] for k, a in m.items()}
            if "height" in m:
                self.ppm = self.ppm[i[0], i[1]]
        if "height" in m:
            gy, gx = np.gradient(m.pop("height"))
            n = np.dstack([-gx * self.ppm, gy * self.ppm, np.ones_like(gx)])
            m["normal"] = n / np.linalg.norm(n, axis=2, keepdims=True) * .5 + .5
        return {k: (np.clip(a, 0, 1) * 255 + .5).astype(np.uint8) for k, a in m.items()}


def rasterise(px, tri, w, h, grow=.75):
    """Texels covered by triangles, with a little margin. Returns triangle, barycentrics, (rows, cols)."""
    ids, bars, rows, cols = [], [], [], []
    p = px[tri]
    lo = np.maximum(np.floor(p.min(1) - grow - .5).astype(int), 0)
    hi = np.minimum(np.ceil(p.max(1) + grow + .5).astype(int), [w, h])
    e0, e1 = p[:, 1] - p[:, 0], p[:, 2] - p[:, 0]
    det = e0[:, 0] * e1[:, 1] - e0[:, 1] * e1[:, 0]
    for t in np.flatnonzero(np.abs(det) > 1e-9):
        x = np.arange(lo[t, 0], hi[t, 0]) + .5
        y = np.arange(lo[t, 1], hi[t, 1]) + .5
        if not len(x) or not len(y):
            continue
        X, Y = np.meshgrid(x - p[t, 0, 0], y - p[t, 0, 1])
        b = (X * e1[t, 1] - Y * e1[t, 0]) / det[t]
        c = (Y * e0[t, 0] - X * e0[t, 1]) / det[t]
        a = 1 - b - c
        # Distance to every edge in pixels.
        s = np.abs(det[t])
        la, lb, lc = (s / max(np.hypot(*q), 1e-9) for q in (e1[t] - e0[t], e1[t], e0[t]))
        k = (a * la > -grow) & (b * lb > -grow) & (c * lc > -grow)
        if k.any():
            r, q = np.nonzero(k)
            rows.append(r + lo[t, 1]), cols.append(q + lo[t, 0])
            bars.append(np.column_stack([a[k], b[k], c[k]])), ids.append(np.full(len(r), t))
    ids, bars, rows, cols = np.concatenate(ids), np.concatenate(bars), np.concatenate(rows), np.concatenate(cols)
    # A texel in the margin of one triangle may be inside its neighbour: the most interior one wins.
    order = np.argsort(bars.min(1), kind="stable")
    ids, bars, rows, cols = ids[order], bars[order], rows[order], cols[order]
    _, last = np.unique((rows.astype(np.int64) * w + cols)[::-1], return_index=True)
    last = len(rows) - 1 - last
    return ids[last], np.clip(bars[last], 0, 1).astype(np.float32), (rows[last], cols[last])


def encode(a, lossless=False):
    out = io.BytesIO()
    if lossless:
        Image.fromarray(a).save(out, "PNG", optimize=True)
        return out.getvalue(), "image/png"
    Image.fromarray(a).save(out, "JPEG", quality=94, subsampling=0)
    return out.getvalue(), "image/jpeg"


def noise(p, frequency, seed=0):
    """Smooth value noise in 0..1 over 2D or 3D points; `frequency` in cells per metre."""
    q = np.asarray(p, float) * frequency + seed * 17.31
    i = np.floor(q).astype(np.int64)
    f = q - i
    f = f * f * (3 - 2 * f)
    dim = q.shape[-1]
    out = np.zeros(q.shape[:-1], np.float32)
    for corner in range(1 << dim):
        w, h = 1.0, np.full(q.shape[:-1], seed * 7919 + 13, np.int64)
        for k in range(dim):
            b = corner >> k & 1
            w = w * (f[..., k] if b else 1 - f[..., k])
            h = (h ^ (i[..., k] + b)) * np.int64(0x9E3779B1) & 0x7FFFFFFF
            h ^= h >> 13
        out += (w * ((h * 48271 & 0x7FFFFFFF) / 0x7FFFFFFF)).astype(np.float32)
    return out


def fbm(p, frequency, octaves=3, seed=0):
    s = sum(noise(p, frequency * 2 ** k, seed + k) * .5 ** k for k in range(octaves))
    return s / (2 - .5 ** (octaves - 1))

"""The head of everybody: face, ears, eyes, lashes and mouth, eyebrows and beards.

Written in face space (skull.py), like the head of Silver (tools/character/outfit/head.py), whose
drawing style it follows with calmer eyes, rounder chins and plainer lashes."""

import numpy as np
from mathutils import Vector
from mathutils.geometry import delaunay_2d_cdt

import skull
from figure import BODY_SHAPES, CORRECTIONS, EXPRESSIONS, FACE_SHAPES
from kits import bgeo, bpaint
from piece import Part, Piece, join
from skull import CENTER, EYE, cast, face_point, normal, shading_normal, temple

catmull, curve, grid_tris, lerp, lin = bgeo.catmull, bgeo.curve, bgeo.grid_tris, bgeo.lerp, bgeo.lin
resample, smoothstep, unit = bgeo.resample, bgeo.smoothstep, bgeo.unit
Canvas, blur, hexrgb = bpaint.Canvas, bpaint.blur, bpaint.hexrgb

SKIN = .945                             # same brightness as the skin of the body
WIN, WIN_Y = .176, 1.440                # planar window of the face drawing, metres
FACE_PX = 1792                          # it takes this corner of the area; swatches use the strip below
# Left eye (x > 0).
EYE_UP = np.array([(.0238, 1.5552), (.0274, 1.5606), (.0333, 1.5655), (.0415, 1.5690), (.0508, 1.5699), (.0594, 1.5680), (.0657, 1.5636), (.0688, 1.5582)])
EYE_LO = np.array([(.0238, 1.5552), (.0270, 1.5490), (.0338, 1.5443), (.0432, 1.5421), (.0530, 1.5428), (.0616, 1.5472), (.0668, 1.5527), (.0688, 1.5582)])
IRIS = (.0461, 1.5563, .0133, .0152)
MOUTH_HALF = .0168
JAW_FLOOR = 1.4640


def mouth_line(x):
    a = np.abs(x) / MOUTH_HALF
    return 1.4952 + .0030 * np.clip(a, 0, 1.3) ** 2 - .0003 * np.exp(-(x / .003) ** 2)


_LIDS = [catmull(EYE_UP, 200), catmull(EYE_LO, 200)]


def lid(x, upper):
    d = _LIDS[0 if upper else 1]
    return np.interp(np.abs(x), d[:, 0], d[:, 1])


# --- expressions -----------------------------------------------------------------------------------

def warp(name, x, y, lower_lip, brow_only=False):
    """Displacement (dx, dy) of an expression in the frontal plane."""
    ax, sx = np.abs(x), np.sign(x)
    zero = np.zeros_like(x)

    def lids(close, raise_low=0.0):
        if brow_only:
            return zero
        inside = smoothstep(.0150, .0225, ax) * smoothstep(.0780, .0688, ax)
        up, lo = lid(ax, True), lid(ax, False)
        mid = (up + lo) / 2
        meet = lo + (up - lo) * .10
        above = np.where(y >= mid, np.clip(1 - (y - up) / .017, 0, 1), 0)
        above = np.where((y > mid) & (y < up), 1.0, above)
        above = above * above * (3 - 2 * above)
        below = np.where(y < mid, np.clip(1 - (lo - y) / .012, 0, 1), 0)
        return inside * (above * (meet - up) * close + below * ((meet - lo) * close + (up - lo) * raise_low))

    def brow(dy_in, dy_out, dx_):
        k = (1.0 if brow_only else smoothstep(1.5700, 1.5870, y)) * smoothstep(1.618, 1.600, y) * smoothstep(.004, .013, ax) * smoothstep(.084, .070, ax)
        return k * (dy_in + (dy_out - dy_in) * np.clip((ax - .022) / .046, 0, 1)), k * dx_ * sx

    def corners(up, out, r=.012):
        k = np.exp(-.5 * (((ax - MOUTH_HALF) / r) ** 2 + ((y - 1.4975) / .009) ** 2))
        return k * up, k * out * sx

    def open_mouth(drop, lift=0.0):
        w = np.clip(1 - (ax / (MOUTH_HALF * 1.02)) ** 2, 0, 1) ** .6
        near = np.exp(-np.maximum(0, 1.4937 - y) / .026)
        jaw = .55 * np.exp(-.5 * (ax / .032) ** 2) * smoothstep(1.4957, 1.481, y)
        return np.where(lower_lip, -drop * np.maximum(w * near, jaw * .9), lift * w * np.exp(-np.maximum(0, y - 1.498) / .007))

    if name == "blink":
        return zero, lids(1.0)
    if name == "smile":
        up, out = corners(.0036, .0030)
        return out, up + lids(.10, .16) + .0016 * np.exp(-.5 * (((ax - .042) / .014) ** 2 + ((y - 1.522) / .009) ** 2))
    if name == "focus":
        a, b = brow(-.0050, -.0005, -.0018)
        c, d = corners(-.0010, -.0010)
        return b + d, a + c + lids(.20, .07)
    if name == "pain":
        a, b = brow(.0030, -.0045, -.0030)
        c, d = corners(-.0020, .0035)
        return b + d, a + c + lids(.52, .10) + open_mouth(.0052, .0008)
    c, d = corners(-.0004, -.0018)
    return d, c + open_mouth(.0120, .0012)


def expressions(v, lower=None, brow=False):
    """{expression: displacement} of points in face space, slid along the surface of the face."""
    lower = np.zeros(len(v), bool) if lower is None else lower
    y0 = np.clip(v[:, 1], JAW_FLOOR, 1.66)
    base = temple(v[:, 0], y0)
    slide = smoothstep(1.4720, 1.4880, v[:, 1]) * (1 - .85 * np.exp(-(((v[:, 1] - 1.4990) / .0055) ** 2 + (v[:, 0] / .020) ** 2)))
    out = {}
    for m in EXPRESSIONS:
        dx, dy = warp(m, v[:, 0], v[:, 1], lower, brow)
        q = temple(v[:, 0] + dx, np.clip(y0 + dy, JAW_FLOOR, 1.66))
        d = np.column_stack([dx, dy, (q[:, 2] - base[:, 2]) * slide])
        d[(np.abs(dx) + np.abs(dy) < 1e-6) | (v[:, 2] < 0)] = 0
        out[m] = d
    out.update({m: out[m.split("+")[0]] * k for m, k in CORRECTIONS.items()})
    return out


# --- assembling ------------------------------------------------------------------------------------

class Kit:
    """Turns meshes in face space into parts in design space with all their shapes."""

    def __init__(self, fig):
        self.fig = fig

    def part(self, v, tri, mat, kind, uv=None, anchors=None, lower=None, still=False, n=None, extra=None, face_out=True, **kw):
        """`anchors`: points of the face whose movement every vertex copies (default: its own place).
        `still`: ignores the expressions. `extra`: {shape: displacement} added on top."""
        v = np.asarray(v, float).reshape(-1, 3)
        tri = np.asarray(tri, int)
        a = v if anchors is None else np.asarray(anchors, float).reshape(-1, 3)
        moves = {s: skull.shape(s, a, kind) for s in BODY_SHAPES + FACE_SHAPES}
        moves["male"] = moves["male"] + (v - a) * (skull.MALE_SCALE - 1)
        for s, d in (extra or {}).items():
            moves[s] = moves[s] + d
        if not still:
            moves.update(expressions(a, lower, kind == "brow"))
            if kind == "brow":
                # The skin below bends in coarser steps: keep the brow above them.
                for m in ("focus", "pain"):
                    moves[m] = moves[m] + n * .0008
        if n is not None and face_out:
            f = np.cross(v[tri[:, 1]] - v[tri[:, 0]], v[tri[:, 2]] - v[tri[:, 0]])
            flip = (f * n[tri[:, 0]]).sum(1) < 0
            tri = np.where(flip[:, None], tri[:, ::-1], tri)
        shift = {s: self.fig.head_shift(s) for s in BODY_SHAPES}
        moves = {s: d * skull.SCALE + shift.get(s, 0) for s, d in moves.items()}
        q = Part(self.fig.head(v), tri, mat, uv, area=True, follow=None, n=n, morphs=moves, **kw)
        q.rigid("Head")
        return q


def swatch(k):
    """Centre of a flat patch in the strip below the drawing: skin, lash, brown, red, dark, tooth, line, white."""
    return np.array([(k + .5) * 128 / 2048, (FACE_PX + 128) / 2048])


def face_uv(v):
    """Frontal projection; the back of the head keeps to the empty border of the drawing."""
    side = np.where(v[:, 0] >= 0, 1.0, -1.0)
    back = smoothstep(.022, -.012, v[:, 2])
    x = lerp(v[:, 0], side * np.maximum(np.abs(v[:, 0]), .0845), back)
    y = np.clip(v[:, 1], WIN_Y + .002, WIN_Y + WIN - .002)
    y = np.where(v[:, 1] > 1.603, np.minimum(1.603 + (v[:, 1] - 1.603) * .10, y), y)
    uv = np.column_stack([np.clip(x / WIN + .5, .004, .996), 1 - (y - WIN_Y) / WIN])
    return uv * FACE_PX / 2048


def build(fig):
    kit = Kit(fig)
    parts = _face(kit) + _ears(kit) + _eyes(kit) + _lashes(kit) + _mouth(kit) + _wrinkles(kit)
    pieces = [Piece("head", parts)]
    for name, keys in BROWS.items():
        pieces.append(Piece(f"brows:{name}", _brows(kit, *keys), tags=BROW_TAGS.get(name, [])))
    return pieces + _beards(kit)


# --- skin of the face ------------------------------------------------------------------------------

def _eye_loop(n=30):
    up, lo = catmull(EYE_UP, n), catmull(EYE_LO, n)
    return np.vstack([up, lo[-2:0:-1]])


MOUTH_N = 21


def _mouth_loop():
    x = np.linspace(-MOUTH_HALF, MOUTH_HALF, MOUTH_N)
    y = mouth_line(x)
    return np.vstack([np.column_stack([x, y + 4e-5]), np.column_stack([x, y - 4e-5])[-2:0:-1]])


def _inside(poly, q):
    x, y = q[:, 0], q[:, 1]
    r = np.zeros(len(q), bool)
    for (x0, y0), (x1, y1) in zip(poly, np.roll(poly, -1, 0)):
        c = (y0 > y) != (y1 > y)
        with np.errstate(divide="ignore", invalid="ignore"):
            r ^= c & (x < (x1 - x0) * (y - y0) / (y1 - y0) + x0)
    return r


def _area(lp):
    return .5 * np.sum(lp[:, 0] * np.roll(lp[:, 1], -1) - np.roll(lp[:, 0], -1) * lp[:, 1])


def _spacing(p):
    x, y = np.abs(p[:, 0]), p[:, 1]
    d = np.minimum.reduce([np.hypot((x - .045) / 1.5, y - 1.556) - .018, np.hypot(x / 1.6, y - 1.496) - .011, np.hypot(x, (y - 1.522) / 1.5) - .008])
    chin = np.maximum(np.abs(y - 1.466) - .010, 0) + np.maximum(.03 - p[:, 2], 0)
    front = np.clip(.0023 + .15 * np.maximum(d, 0), .0023, .0080)
    front = np.minimum(front, np.clip(.0040 + .3 * chin, .0040, .0076))
    # The skull above the forehead is always under hair.
    return np.where(p[:, 2] > .03, front, .0130) + .005 * smoothstep(1.625, 1.66, y)


# The face is meshed in a conformal map of the directions, seen from the hole at the neck.
POLE = unit(np.array([0.0, -.900, -.436]))
_RIGHT = np.array([1.0, 0, 0])
_FRONT = np.cross(_RIGHT, -POLE)
RIM, FACE_RIM = 4.0, 1.95    # radius of the map: the hole hidden in the neck, end of the face


def _to_map(p):
    d = unit(p - CENTER)
    k = 1 / np.maximum(1 + d @ -POLE, 1e-6)
    return np.column_stack([d @ _RIGHT, d @ _FRONT]) * k[:, None]


def _from_map(q):
    r2 = (q ** 2).sum(-1)
    return (2 * (q[..., :1] * _RIGHT + q[..., 1:] * _FRONT) + (1 - r2)[..., None] * -POLE) / (1 + r2)[..., None]


def _thin(points, spacing, taken):
    """Keeps points no closer than `spacing` to each other and to `taken`, in symmetric pairs."""
    from scipy.spatial import cKDTree
    d = cKDTree(taken).query(points)[0]
    out, grid, cell = [], {}, .0035
    for i in np.flatnonzero(d > .62 * spacing):
        p, h = points[i], .80 * spacing[i]
        k = np.floor(p / cell).astype(int)
        m = int(np.ceil(h / cell))
        near = (q for a in range(-m, m + 1) for b in range(-m, m + 1) for c in range(-m, m + 1) for q in grid.get((k[0] + a, k[1] + b, k[2] + c), ()))
        if any((p[0] - q[0]) ** 2 + (p[1] - q[1]) ** 2 + (p[2] - q[2]) ** 2 < h * h for q in near):
            continue
        out.append(p), grid.setdefault(tuple(k), []).append(p)
    out = np.array(out).reshape(-1, 3)
    out[np.abs(out[:, 0]) < .0012, 0] = 0
    side = out[out[:, 0] > 0]
    return np.vstack([out[out[:, 0] == 0], side, side * [-1, 1, 1]])


def _face(kit):
    eye = _eye_loop()
    lps = [eye, (eye * [-1, 1])[::-1], _mouth_loop()]
    fixed, edges, free = [], [], []
    for lp in lps:
        s = sum(len(q) for q in fixed)
        fixed.append(lp)
        edges += [(s + i, s + (i + 1) % len(lp)) for i in range(len(lp))]
        t = unit(np.roll(lp, -1, 0) - np.roll(lp, 1, 0))
        out = np.column_stack([t[:, 1], -t[:, 0]]) * np.sign(_area(lp))
        for d in (.0014, .0030, .0050):
            q = resample(np.vstack([lp + out * d, (lp + out * d)[:1]]), max(14, int(len(lp) * (1 - d * 40))), True)
            free.append(face_point(q[:, 0], q[:, 1]))
    fixed = np.vstack(fixed)
    a = np.linspace(0, 2 * np.pi, 48, endpoint=False) + np.pi / 2
    rim = CENTER + (r := _from_map(RIM * np.column_stack([np.cos(a), np.sin(a)]))) * cast(CENTER, r)[:, None]
    acc = np.vstack([face_point(fixed[:, 0], fixed[:, 1]), rim])
    s = len(fixed)
    edges += [(s + i, s + (i + 1) % 48) for i in range(48)]
    for step in (.10, .05, .025, .0125):
        # Hexagonal lattices, coarse to fine; the fine ones only find room where detail is wanted.
        rim = RIM if step > .04 else FACE_RIM
        g = np.arange(-rim, rim + step, step)
        X, Y = np.meshgrid(g, np.arange(-rim, rim + step, step * .866), indexing="ij")
        X = X + (np.arange(X.shape[1]) % 2) * step * .5
        q = np.column_stack([X.ravel(), Y.ravel()])
        q = q[(np.hypot(*q.T) < rim * .985) & (q[:, 0] > -step)]
        ray = _from_map(q)
        free.append(CENTER + ray * cast(CENTER, ray)[:, None])
    for group in free:
        group = group[group[:, 0] > -.0012]
        front = group[:, 2] > .02
        keep = ~(front & _inside(lps[0], group[:, :2]))
        group = group[keep]
        if len(group):
            acc = np.vstack([acc, _thin(group, _spacing(group), acc)])
    flat = _to_map(acc)
    res = delaunay_2d_cdt([Vector(q) for q in flat.tolist()], edges, [], 0, 1e-8)
    tri = np.array(res[2])
    src = np.array([o[0] for o in res[3]])
    v = acc[src]
    c = v[tri].mean(1)
    drop = np.zeros(len(tri), bool)
    for lp in lps[:2]:
        drop |= (c[:, 2] > .02) & _inside(lp, c[:, :2])
    m0 = len(eye) * 2
    lips = (src >= m0) & (src < m0 + len(lps[2]))
    drop |= lips[tri].all(1)
    drop |= np.hypot(*flat[src][tri].mean(1).T) > RIM
    tri = tri[~drop]
    f = np.cross(v[tri[:, 1]] - v[tri[:, 0]], v[tri[:, 2]] - v[tri[:, 0]])
    flip = (f * (v[tri].mean(1) - CENTER)).sum(1) < 0
    tri[flip] = tri[flip][:, ::-1]
    lower = np.where(lips, src - m0 >= MOUTH_N, v[:, 1] < mouth_line(v[:, 0]))
    v[lips, 1] = mouth_line(v[lips, 0])
    outline = np.where(v[:, 2] > .06, .55, .8)
    # No ink on the lips and around the eyes, where moving skin would turn it into stray marks.
    outline[(np.abs(v[:, 0]) < .022) & (np.abs(v[:, 1] - 1.4965) < .0085) & (v[:, 2] > 0)] = 0
    outline[(np.abs(v[:, 0]) < .071) & (np.abs(v[:, 1] - 1.571) < .038) & (v[:, 2] > .02)] = 0
    used, inv = np.unique(tri, return_inverse=True)
    v, lower, outline, tri = v[used], lower[used], outline[used], inv.reshape(-1, 3)
    kit_face.update(v=v, tri=tri, lower=lower.astype(float))
    parts = [kit.part(v, tri, "face_head", "skin", face_uv(v), lower=lower, n=shading_normal(v), outline=outline)]
    # Lid rims: short walls from the contour back to the eyeball.
    for lp in lps[:2]:
        a = face_point(lp[:, 0], lp[:, 1])
        o = lp + unit(lp - lp.mean(0)) * .0012
        g = np.stack([a, np.column_stack([o, a[:, 2] - .0085])], 1)
        m = len(lp)
        parts.append(kit.part(g, grid_tris(m, 2, _area(lp) < 0, True), "face_head", "skin", np.tile(swatch(2), (2 * m, 1)), anchors=np.repeat(a, 2, 0),
                              n=np.repeat(shading_normal(a), 2, 0), outline=0.0, face_out=False))
    return parts


def _ears(kit):
    """Helix, inner ridge, bowl and lobe as a height field over an ear shaped outline."""
    n, rings = 34, np.array([1.02, 1.05, 1.0, .92, .84, .74, .62, .50, .36, .20, .04])
    a = np.linspace(0, 2 * np.pi, n, endpoint=False)
    r = .0122 + .0030 * np.cos(a - 1.0) + .0008 * np.cos(2 * a)
    ox, oy = r * np.cos(a), .0262 * np.sin(a) * (1 + .04 * np.cos(a))
    parts = []
    for side in (1, -1):
        base = np.array([side * .0745, 1.5440, -.024])
        back = unit([side * .34, -.12, -1.0])
        up = unit(np.array([side * .08, 1.0, -.16]))
        up = unit(up - (up @ back) * back)
        out = np.cross(up, back)
        out *= np.sign(out[0]) * side
        pts, tone = [], []
        for j, k in enumerate(rings):
            x, y = ox * k, oy * k
            behind = smoothstep(-.6, .3, np.cos(a - .9))            # The helix fades out at the front.
            lobe = smoothstep(-.012, -.021, y)
            rim = (.0052 * np.interp(k, [.70, .84, .97, 1.06], [0, .75, 1, .35])) * lerp(.55, 1, behind)
            fold = .0030 * np.exp(-((k - .58) / .10) ** 2) * smoothstep(-.4, .5, np.sin(a + .3)) * behind
            bowl = -.0034 * np.exp(-((k / .42) ** 2))
            h = lerp(rim + fold + bowl, .0032 * np.interp(k, [0, .8, 1.06], [1, 1, .3]), lobe)
            h = np.where(j == 0, -.010, h)
            pts.append(base + np.outer(x, back) + np.outer(y, up) + np.outer(h, out))
            tone.append(np.where(j < 4, 0, np.clip(1.0 - (h + .001) / .005, 0, 1)) * (1 - lobe))
        g = np.stack(pts, 1)
        u = np.clip(np.stack(tone, 1).reshape(-1), 0, 1)
        # Swatch 8 is a ramp from plain skin to the shade of the bowl.
        uv = np.column_stack([lerp(8.15, 9.85, u) * 128 / 2048, np.full(len(u), swatch(0)[1])])
        t = grid_tris(n, len(rings), False, True)
        f = np.cross(g.reshape(-1, 3)[t[:, 1]] - g.reshape(-1, 3)[t[:, 0]], g.reshape(-1, 3)[t[:, 2]] - g.reshape(-1, 3)[t[:, 0]])
        t = t[:, ::-1] if (f @ out).sum() < 0 else t
        anchor = np.broadcast_to(base + [side * -.004, 0, .02], (g.size // 3, 3))
        grow = {s: (g.reshape(-1, 3) - base) * k for s, k in (("elder_f", .10), ("elder_m", .16), ("male", .04))}
        parts.append(kit.part(g, t, "face_head", "free", uv, anchors=anchor, still=True, extra=grow, outline=.6, angle=80))
    return parts


# --- eyes ------------------------------------------------------------------------------------------

EYE_WIN = (.0190, 1.5385, .0500, .0350)     # x, y, width, height of the painted white
WHITE_PX = (1360, FACE_PX, 336, 224)        # its place in the face atlas, right eye mirrored


def _ball(X, Y, lift=0.0):
    """Shallow bowl behind the opening of the eye."""
    p = face_point(np.minimum(np.abs(X), .985 * skull._width(Y)), Y, 0.0)
    e = np.clip(1 - ((np.abs(X) - IRIS[0]) / .032) ** 2 - ((Y - IRIS[1]) / .024) ** 2, 0, 1)
    # Its outer border turns inwards, or it would come out at the temple.
    p[..., 2] -= .0048 + .0014 * e - lift + 1.2 * np.clip(np.abs(X) - .0665, 0, None)
    p[..., 0] = X
    n = normal(p * [1, 1, 1], 0.0, .006)
    return p, n


def _eyes(kit):
    out = []
    nx, ny = 15, 11
    for side in (1, -1):
        u, w = np.meshgrid(np.linspace(0, 1, nx), np.linspace(0, 1, ny), indexing="ij")
        p, n = _ball(side * (EYE_WIN[0] + EYE_WIN[2] * u), EYE_WIN[1] + EYE_WIN[3] * w)
        x0, y0, pw, ph = WHITE_PX
        uv = np.stack([x0 + 4 + u * (pw - 8), y0 + 4 + (1 - w) * (ph - 8)], -1).reshape(-1, 2) / 2048
        out.append(kit.part(p, grid_tris(nx, ny), "face_eye_white", "lash", uv, still=True, n=n.reshape(-1, 3), outline=0.0))
        out.append(_disk(kit, side, (0, 0), IRIS[2:], .0006, "face_iris", True))
        # A large light above on the outside of both eyes' left, a small one opposite.
        out.append(_disk(kit, side, (-.0050, .0064), (.0032, .0036), .0011, "face_eye_shine", False))
        out.append(_disk(kit, side, (.0056, -.0052), (.0017, .0019), .0011, "face_eye_shine", False))
    return out


def _disk(kit, side, offset, radii, lift, mat, textured):
    m, rings = (30, 7) if textured else (14, 3)
    a = np.linspace(0, 2 * np.pi, m, endpoint=False)
    k = np.linspace(1, 0, rings)
    x = np.outer(np.cos(a), k)
    y = np.outer(np.sin(a), k)
    p, n = _ball(side * IRIS[0] + offset[0] + x * radii[0], IRIS[1] + offset[1] + y * radii[1], lift)
    uv = np.stack([.5 + x * .492, .5 - y * .492], -1).reshape(-1, 2) if textured else None
    return kit.part(p, grid_tris(m, rings, False, True), mat, "iris", uv, still=True, n=n.reshape(-1, 3), outline=0.0)


def _strip(kit, low, high, lift, mat, kind, uv, anchors=None, male=None, extra=None):
    """Ribbon between two frontal curves floating above the face. `lift`: metres at both edges.
    `male`: the two curves of the male version."""
    def place(lo, hi):
        a, b = temple(lo[:, 0], lo[:, 1], 0.0), temple(hi[:, 0], hi[:, 1], 0.0)
        # Above the detailed surface as well.
        for p in (a, b):
            p[:, 2] = np.maximum(p[:, 2], temple(p[:, 0], p[:, 1])[:, 2])
        na, nb = shading_normal(a), shading_normal(b)
        return np.stack([a + na * np.asarray(lift[0])[..., None], b + nb * np.asarray(lift[1])[..., None]], 1).reshape(-1, 3), np.stack([na, nb], 1).reshape(-1, 3)
    p, n = place(low, high)
    grow = dict(extra or {})
    if male is not None:
        grow["male"] = place(*male)[0] - p
    ref = np.stack([low, high] if anchors is None else [anchors, anchors], 1).reshape(-1, 2)
    ref = temple(ref[:, 0], ref[:, 1], 0.0)
    uv = np.tile(uv, (len(p), 1)) if np.ndim(uv) == 1 else uv
    q = kit.part(p, grid_tris(len(low), 2), mat, kind, uv, anchors=ref, n=n, outline=0.0, extra=grow)
    return q


def _lashes(kit):
    out = []
    up = catmull(EYE_UP, 33)
    s = np.linspace(0, 1, len(up))
    tip = (.0772, 1.5618)
    high = catmull([(.0230, 1.5556), (.0266, 1.5627), (.0333, 1.5697), (.0408, 1.5735), (.0480, 1.5753), (.0550, 1.5757), (.0615, 1.5742), (.0680, 1.5704),
                    (.0730, 1.5660), tip], 33)
    low = up - [0, .0010] * np.clip(np.sin(np.pi * s), 0, 1)[:, None]
    # Men: a thinner line without a wing.
    plain = up + (high - up) * np.interp(s, [0, .15, .75, 1], [.5, .52, .50, .22])[:, None]
    wedge_in = catmull([(.0688, 1.5582), (.0679, 1.5552), (.0668, 1.5527)], 7)
    wedge_out = catmull([tip, (.0742, 1.5588), (.0712, 1.5553), (.0673, 1.5520)], 7)
    wedge_m = lerp(wedge_in, wedge_out, .22)
    k = catmull([(.0673, 1.5528), (.0637, 1.5488), (.0592, 1.5451), (.0545, 1.5430)], 11)
    sk = np.linspace(0, 1, len(k))
    t = unit(np.gradient(k, axis=0))
    under = k + np.column_stack([-t[:, 1], t[:, 0]]) * (.0012 * (1 - sk) ** .6)[:, None]
    corner = np.broadcast_to(up[-1], wedge_in.shape)
    dark, soft = swatch(1), swatch(6)
    for side in (1, -1):
        m = np.array([side, 1.0])
        out.append(_strip(kit, low * m, high * m, (.0007, .0021), "face_lash", "lash", dark, up * m, (low * m, plain * m)))
        out.append(_strip(kit, wedge_in * m, wedge_out * m, (.0007, .0021), "face_lash", "lash", dark, corner * m, (wedge_in * m, wedge_m * m)))
        out.append(_strip(kit, under * m, k * m, (.0008, .0008), "face_lash", "lash", soft, None, (lerp(k, under, .7) * m, k * m)))
        # Two single lashes at the outer corner.
        for x0, tip2, w in ((.80, (.0755, 1.5690), .0013), (.92, (.0790, 1.5650), .0012)):
            i = int(x0 * 32)
            root, d = high[i] * .6 + up[i] * .4, np.array(tip2)
            c = catmull([root, (root + d) / 2 + [.0006, -.0006], d], 6)
            t = unit(np.gradient(c, axis=0))
            h = np.column_stack([-t[:, 1], t[:, 0]]) * (w * (1 - np.linspace(0, 1, 6)) ** .8)[:, None]
            gone = np.repeat(root[None], 6, 0) + (c - root) * .15
            out.append(_strip(kit, (c - h) * m, (c + h) * m, (.0014, .0014), "face_lash", "lash", dark, np.broadcast_to(up[i], c.shape) * m, (gone * m, gone * m)))
    return out


# --- mouth -----------------------------------------------------------------------------------------

def _mouth(kit):
    x, y = np.linspace(-1, 1, 13), np.linspace(0, 1, 9)
    X, Y = np.meshgrid(x, y, indexing="ij")
    p = face_point(X * MOUTH_HALF * (1.02 - .35 * (1 - Y)), lerp(1.4790, 1.4998, Y), 0.0)
    p[..., 2] -= .0055 + .004 * (1 - X ** 2)
    # Dark cavity above, tongue below.
    tongue = (Y < .42 + .10 * (1 - X ** 2)).reshape(-1)
    uv = np.where(tongue[:, None], swatch(3), swatch(4))
    n = normal(p, 0.0, .006).reshape(-1, 3)
    out = [kit.part(p, grid_tris(13, 9), "face_mouth", "skin", uv, still=True, n=n, outline=0.0)]
    tx = np.stack([x * .0122] * 2, 1)
    ty = np.stack([1.4938 + .0008 * x ** 2, mouth_line(x * .0122) + .0012], 1)
    q = face_point(tx, ty, 0.0)
    q[..., 2] -= .0030
    out.append(kit.part(q, grid_tris(13, 2), "face_mouth", "skin", np.tile(swatch(5), (26, 1)), still=True, n=normal(q, 0.0, .006).reshape(-1, 3), outline=0.0))
    return out


# --- age -------------------------------------------------------------------------------------------

HIDE, SHOW = -.0022, .0038


def _wrinkles(kit):
    """Fine lines that lie under the skin and come out with the shapes of age."""
    left = [
        ([(.0170, 1.5180), (.0225, 1.5095), (.0250, 1.5010)], .00085),          # nose to mouth
        ([(.0285, 1.5385), (.0370, 1.5338), (.0470, 1.5330)], .00070),          # below the eye
        ([(.0715, 1.5605), (.0745, 1.5622)], .00060), ([(.0718, 1.5560), (.0748, 1.5553)], .00060),    # corner of the eye
        ([(.0212, 1.4915), (.0225, 1.4860)], .00065),
    ]
    middle = [([(-.030, 1.6120), (-.012, 1.6138), (.012, 1.6138), (.030, 1.6120)], .00065), ([(-.022, 1.6035), (0, 1.6050), (.022, 1.6035)], .00060)]
    strokes = [(np.array(k) * [s, 1], w) for k, w in left for s in (1, -1)] + [(np.array(k), w) for k, w in middle]
    out = []
    for keys, width in strokes:
        m = 13 if len(keys) > 2 else 6
        c = catmull(keys, m)
        t = unit(np.gradient(c, axis=0))
        h = np.column_stack([-t[:, 1], t[:, 0]]) * (width * np.sin(np.pi * np.linspace(.04, .96, m)) ** .7)[:, None]
        a, b = temple(*(c - h).T), temple(*(c + h).T)
        g = np.stack([a, b], 1).reshape(-1, 3)
        nr = shading_normal(g)
        rise = nr * SHOW
        out.append(kit.part(g + nr * HIDE, grid_tris(m, 2), "face_head", "skin", np.tile(swatch(7), (2 * m, 1)), anchors=g, n=nr, outline=0.0,
                            extra={"elder_f": rise * .92, "elder_m": rise}))
    return out


# --- eyebrows and beards ---------------------------------------------------------------------------

_BROW_SOFT = [(.0155, 1.5850), (.0225, 1.5872), (.0325, 1.5897), (.0435, 1.5912), (.0545, 1.5906), (.0635, 1.5878), (.0700, 1.5836)]
BROW_TAGS = {"thin": ["f"], "arched": ["f"], "thick": ["m"]}
BROWS = {   # middle line, half width from the nose to the temple
    "soft": (_BROW_SOFT, [.0010, .0019, .0019, .0013, .0002]),
    "thin": ([(.0170, 1.5862), (.0240, 1.5892), (.0340, 1.5922), (.0450, 1.5935), (.0555, 1.5922), (.0645, 1.5884), (.0708, 1.5832)], [.0006, .0011, .0011, .0008, .0001]),
    "straight": ([(.0145, 1.5832), (.0230, 1.5850), (.0335, 1.5870), (.0445, 1.5888), (.0555, 1.5896), (.0645, 1.5882), (.0712, 1.5850)], [.0013, .0024, .0025, .0019, .0002]),
    "thick": ([(.0132, 1.5838), (.0215, 1.5860), (.0325, 1.5882), (.0440, 1.5898), (.0550, 1.5892), (.0645, 1.5860), (.0718, 1.5808)], [.0021, .0036, .0037, .0028, .0003]),
    "arched": ([(.0165, 1.5822), (.0245, 1.5868), (.0350, 1.5920), (.0460, 1.5950), (.0560, 1.5936), (.0645, 1.5884), (.0708, 1.5815)], [.0010, .0018, .0019, .0013, .0002]),
}


def _brows(kit, keys, width):
    out = []
    m = 25
    c = catmull(keys, m)
    s = np.linspace(0, 1, m)
    t = unit(np.gradient(c, axis=0))
    nrm = np.column_stack([-t[:, 1], t[:, 0]])
    w = curve([0, .10, .45, .78, 1], width)(s)
    # A drawn edge: strands leave the upper border near the nose.
    jag = 1 + .35 * np.clip(np.sin(s * 40), 0, 1) * smoothstep(.5, .05, s)
    lo, hi = c - nrm * w[:, None], c + nrm * (w * jag)[:, None]
    mid = (lo + hi) / 2
    for side in (1, -1):
        k = np.array([side, 1.0])
        uv = np.column_stack([np.repeat(s * .9 + .05, 2), np.tile([.25, .75], m)])     # v up: no ring of light along the strands
        for a, b, la, lb in ((lo, mid, .0008, .0020), (mid, hi, .0020, .0010)):
            q = _strip(kit, a * k, b * k, (la, lb), "hair_main", "brow", uv, c * k)
            q.rgb[:] = [0, 1, 1]
            q.n = unit(q.n * [.08, .7, 1])       # Turned to the front, or its ends would catch the rim light.
            out.append(q)
    return [join(out)]


def _beards(kit):
    """Clumps that grow from the skin downwards over a close layer, so no gap shows between them."""
    rng = np.random.default_rng(12)

    def lock(keys, width, thick, lift=.0010, drop=0.0, m=9, level=False):
        """`keys`: frontal points (x, y) from root to tip; the tip leaves the face by `drop` metres."""
        c = catmull(keys, m)
        s = np.linspace(0, 1, m)
        p = temple(c[:, 0], np.maximum(c[:, 1], 1.4635), 0.0)
        nr = normal(p, 0.0, .006)
        low = np.maximum(1.4635 - c[:, 1], 0)       # Below the chin the hair hangs free.
        p = p + nr * (lift + .6 * thick + drop * s ** 1.5)[:, None]
        p[:, 1] -= low
        p[:, 2] -= .35 * low
        tan = unit(np.gradient(p, axis=0))
        side = unit(np.cross(nr, tan))
        up = unit(np.cross(tan, side))
        w = width * np.interp(s, [0, .25, .6, 1], [.55, 1, .85, .02]) / 2
        h = thick * np.interp(s, [0, .2, .7, 1], [.3, 1, .8, .1])
        prof = np.array([(-1, 0), (-.6, .7), (0, 1), (.6, .7), (1, 0), (0, -.6)])
        g = p[:, None] + side[:, None] * (prof[None, :, :1] * w[:, None, None]) + up[:, None] * (prof[None, :, 1:] * h[:, None, None])
        n = unit(nr[:, None] * .75 + side[:, None] * (prof[None, :, :1] * .55) + up[:, None] * (prof[None, :, 1:] * .3))
        k = len(prof)
        tri = grid_tris(m, k, False, False)
        i = np.arange(m - 1)
        tri = np.vstack([tri, np.column_stack([i * k + k - 1, i * k + 2 * k - 1, (i + 1) * k]), np.column_stack([i * k + k - 1, (i + 1) * k, i * k])])
        f = np.cross(g.reshape(-1, 3)[tri[:, 1]] - g.reshape(-1, 3)[tri[:, 0]], g.reshape(-1, 3)[tri[:, 2]] - g.reshape(-1, 3)[tri[:, 0]])
        out = (g - p[:, None]).reshape(-1, 3)
        tri = tri[:, ::-1] if (f * out[tri].mean(1)).sum() < 0 else tri
        anchor = temple(np.repeat(c[:, 0], k), np.repeat(np.maximum(c[:, 1], 1.4640), k), 0.0)
        u0 = rng.uniform(.05, .85)
        # The ring of light of the hair needs strands that hang. Level ones turn their pattern.
        a, b = .5 + .4 * prof[None, :, 0], .06 + .85 * s[:, None]
        uv = np.stack(np.broadcast_arrays(*((b, a) if level else (u0 + .1 * (a - .5), b))), -1).reshape(-1, 2)
        lower = np.repeat(c[:, 1] < 1.4955, k)
        q = kit.part(g, tri, "hair_main", "skin", uv, anchors=anchor, lower=lower, n=n.reshape(-1, 3), outline=np.repeat(.55 * np.clip(w / .003, .1, 1), k), face_out=False)
        q.rgb[:] = 1
        q.rgb[:, 0] = np.repeat(s * .6, k)
        return q

    def close(edge, thick, name_lower=True):
        """Short, even layer: the skin of the jaw where `edge(x, y, z)` > 0, lifted. Thins out at the border."""
        f = kit_face["v"], kit_face["tri"]
        v, tri = f
        e = edge(v)
        from surface import Cutter
        cut = Cutter(v, tri, np.column_stack([e, kit_face["lower"]]))
        cut.cut(lambda a, d: d[:, 0], 0, 1, .25)
        used, t = cut.part(1)
        q, d = cut.v[used], cut.data[used]
        nr = normal(q, .3, .004)
        h = .0004 + thick * smoothstep(0, .010, d[:, 0])
        # Around the head, so that the strands hang on the cheeks as well.
        uv = np.column_stack([.5 + .22 * np.arctan2(q[:, 0], q[:, 2] + .015), np.clip((1.58 - q[:, 1]) * 7.5, .02, .98)])
        r = kit.part(q + nr * h[:, None], t, "hair_main", "skin", uv, anchors=q, lower=d[:, 1] > .5, n=shading_normal(q), outline=.35 * smoothstep(.002, .010, d[:, 0]), face_out=False)
        r.rgb[:] = 1
        r.rgb[:, 0] = 0
        return r

    def jaw_edge(top, chin_gap):
        """Signed distance (roughly metres) inside the bearded zone."""
        def f(v):
            ax, y = np.abs(v[:, 0]), v[:, 1]
            side = top(ax)
            lips = np.hypot(ax / 1.55, (y - 1.4935) / .95) - .0125        # Free space around the mouth.
            back = v[:, 2] + .020
            throat = y - (1.462 + .10 * np.clip(.07 - v[:, 2], 0, 1))
            return np.minimum.reduce([side - y, lips, back, throat + chin_gap])
        return f

    # From the sideburn along the cheek to the corner of the mouth.
    cheek = curve([0, .018, .030, .045, .056, .063, .068, .080], [1.516, 1.514, 1.505, 1.503, 1.511, 1.530, 1.566, 1.590])
    whisk = lambda s: [
        lock([(s * .0010, 1.5075), (s * .0100, 1.5055), (s * .0190, 1.5000), (s * .0235, 1.4940)], .0075, .0022, drop=.0004, level=True),
        lock([(s * .0030, 1.5095), (s * .0130, 1.5070), (s * .0220, 1.5010), (s * .0262, 1.4950)], .0070, .0020, drop=.0006, level=True)]
    short, full = [close(jaw_edge(cheek, .002), .0022)], [close(jaw_edge(lambda x: cheek(x) + .002, .004), .0040)]
    short += whisk(1) + whisk(-1)
    full += whisk(1) + whisk(-1)
    for s in (1, -1):
        for x0, y0, x1, y1 in ((.003, 1.4850, .001, 1.4630), (.010, 1.4840, .007, 1.4625), (.018, 1.4830, .013, 1.4640), (.026, 1.4860, .021, 1.4665), (.034, 1.4900, .029, 1.4705),
                               (.042, 1.4960, .038, 1.4760), (.050, 1.5010, .047, 1.4830)):
            short.append(lock([(s * x0, y0), (s * lerp(x0, x1, .4), lerp(y0, y1, .5)), (s * x1, y1)], .0088, .0020, .0014, .0010))
    for s in (1, -1):
        for row, (dy, n, reach) in enumerate(((.012, 9, .020), (.004, 8, .030), (-.004, 7, .040))):
            for i in range(n):
                x = lerp(.002 + .003 * (row % 2), .056 - .005 * row, i / (n - 1)) + rng.uniform(-.001, .001)
                y = np.interp(x, [0, .02, .035, .05, .062], [1.478, 1.480, 1.488, 1.498, 1.512]) + dy
                length = reach * lerp(1.0, .55, (x / .062) ** 1.3) * rng.uniform(.9, 1.1)
                tip = (s * x * lerp(.52, .80, x / .062), y - length)
                full.append(lock([(s * x, y), (s * lerp(x, tip[0] * s, .35), lerp(y, tip[1], .5)), tip], (.0105, .0125, .0125)[row], (.0022, .0032, .0034)[row], .0018, .0030 + .0015 * row, 10))
    tash = []
    for s in (1, -1):
        for keys, w, h, d in (([(.0004, 1.5080), (.0100, 1.5058), (.0200, 1.4995), (.0275, 1.4958), (.0325, 1.4975)], .0095, .0034, .0026),
                              ([(.0008, 1.5055), (.0110, 1.5030), (.0205, 1.4968), (.0275, 1.4935)], .0070, .0030, .0020),
                              ([(.0050, 1.5088), (.0145, 1.5058), (.0235, 1.5000), (.0295, 1.4978)], .0060, .0028, .0026)):
            tash.append(lock([(s * x, y) for x, y in keys], w, h, .0012, d, 12, True))
    return [Piece("beard:short", [join(short)], tags=["m"]), Piece("beard:moustache", [join(tash)], tags=["m", "elder"]), Piece("beard:full", [join(full)], tags=["m"])]


kit_face = {}       # mesh of the skin in face space, kept for the beards


# --- painting --------------------------------------------------------------------------------------

class _Window:
    def __init__(self, w, h, pw, ph):
        self.w, self.h, self.box = w, h, (0, 0, pw, ph)


def _over(base, colour, a):
    """Multiplies by a colour given as #RRGGBB, so the drawing works on any skin."""
    return base * (1 + (hexrgb(colour) / 255 - 1) * np.clip(a, 0, 1)[..., None])


def images(scale=1):
    sheet = np.full((2048, 2048, 3), SKIN, np.float32)
    sheet[:FACE_PX, :FACE_PX] = _paint_face(FACE_PX)
    table = {0: (SKIN,) * 3, 1: (.110, .078, .100), 2: (.80, .56, .54), 3: (.78, .40, .41), 4: (.30, .10, .15), 5: (.97, .95, .94), 6: (.34, .22, .25), 7: (.70, .50, .46)}
    for k, c in table.items():
        sheet[FACE_PX + 64:FACE_PX + 192, k * 128:k * 128 + 128] = c
    ramp = np.linspace(0, 1, 256)[None, :, None]
    sheet[FACE_PX + 64:FACE_PX + 192, 1024:1280] = SKIN * (1 + (np.array([.86, .69, .66]) - 1) * ramp)
    x, y, w, h = WHITE_PX
    sheet[y:y + h, x:x + w] = _paint_white(w, h)
    tile = np.ones((128, 2048, 3), np.float32) * .92
    n = bpaint.value_noise(128, 2048, 90, np.random.default_rng(4))
    tile *= (.90 + .14 * n)[..., None]
    return {"face": {"base": sheet}, "iris": {"base": _paint_iris(512)}, "hair": {"base": tile}}


def _paint_face(n):
    c = Canvas(_Window(WIN, WIN, n, n))
    X, Y = c.X - WIN / 2, c.Y + WIN_Y
    ax, q = np.abs(X), n / 1024
    to = lambda pts: np.asarray(pts, float) + [WIN / 2, -WIN_Y]
    spot = lambda x, y, a, b: np.exp(-.5 * (((ax - x) / a) ** 2 + ((Y - y) / b) ** 2))
    img = np.full((n, n, 3), SKIN, np.float32)
    img = _over(img, "#F4A39A", .23 * spot(.0485, 1.5285, .0125, .0062))
    img = _over(img, "#F0A596", .24 * np.exp(-.5 * ((X / .006) ** 2 + ((Y - 1.5160) / .0035) ** 2)))
    for s in (1, -1):
        for i in range(4):
            x0 = .0405 + .0044 * i
            c.stroke(to([(s * x0 - .0012, 1.5255), (s * x0 + .0014, 1.5312)]), .0006, "blush", 0, (.4, .4))
        crease = catmull([(.0240, 1.5640), (.0278, 1.5698), (.0342, 1.5748), (.0415, 1.5777), (.0495, 1.5794), (.0570, 1.5791), (.0615, 1.5777)], 30)
        c.stroke(to(crease * [s, 1]), .00115, "crease", 0, (.35, .6))
        c.stroke(to(crease * [s, 1] - [0, .0022]), .0050, "lid", 0, (.3, .3))
        c.stroke(to(catmull([(.0310, 1.5405), (.0390, 1.5375), (.0480, 1.5370)], 16) * [s, 1]), .0008, "bag", 0, (.5, .5))
        c.stroke(to(catmull([(.0098, 1.5650), (.0076, 1.5560), (.0066, 1.5450)], 16) * [s, 1]), .0040, "bridge", 0, (.5, .7))
    img = _over(img, "#EE8078", .24 * c.layers["blush"])
    img = _over(img, "#E3A59B", .60 * blur(c.layers["lid"], 5 * q))
    img = _over(img, "#E3AFA6", .45 * blur(c.layers["bag"], 1.5 * q))
    img = _over(img, "#EBBFB4", .22 * blur(c.layers["bridge"], 4 * q))
    img = _over(img, "#A45F52", .74 * c.layers["crease"])
    # A tapered mark below the tip. Leave a break before the highlight so
    # both survive a few levels of mip filtering in the conversation camera.
    c.stroke(to([(-.0016, 1.5144), (.0005, 1.5175), (.0013, 1.5196)]),
             [.0004, .0024, .0006], "nose", 0, (.15, .2))
    img = _over(img, "#602A2B", .98 * c.layers["nose"])
    c.stroke(to([(-.0023, 1.5221), (-.0016, 1.5256), (-.0007, 1.5295)]),
             [.0014, .0038, .0010], "gleam", 0, (.25, .25))
    img += (1.0 - img) * c.layers["gleam"][..., None]
    xs = np.linspace(-MOUTH_HALF, MOUTH_HALF, 40)
    c.stroke(to(np.column_stack([xs * .66, mouth_line(xs * .30) - .0033])), .0033, "lip", 0, (.5, .5))
    c.stroke(to(np.column_stack([xs * .72, mouth_line(xs * .72) + .0012])), .0022, "lip", 0, (.5, .5))
    img = _over(img, "#F7787D", .42 * blur(c.layers["lip"], 3.2 * q))
    c.stroke(to([(-.0040, 1.4908), (.0010, 1.4906)]), .0010, "wet", 0, (.5, .5))
    img = img + (1.0 - img) * (.55 * blur(c.layers["wet"], 1.5 * q))[..., None]
    c.stroke(to(np.column_stack([xs, mouth_line(xs)])), [.0007, .0015, .0011, .0005, .0011, .0015, .0007], "mouth", 0, (.12, .12))
    img = _over(img, "#492329", .99 * c.layers["mouth"])
    c.stroke(to([(-.0050, 1.4850), (.0050, 1.4850)]), .0012, "chin", 0, (.5, .5))
    return _over(img, "#DE9C8C", .12 * blur(c.layers["chin"], 2 * q))


def _paint_white(w, h):
    y = np.linspace(1, 0, h)[:, None] * EYE_WIN[3] + EYE_WIN[1]
    x = np.linspace(0, 1, w)[None] * EYE_WIN[2] + EYE_WIN[0]
    x, y = np.broadcast_arrays(x, y)
    img = np.zeros((h, w, 3), np.float32) + np.array([.985, .98, .985], np.float32)
    up = lid(x, True)
    k = .92 * smoothstep(.0105, .0040, up - y)
    img += (np.array([.73, .70, .83]) - img) * k[..., None]
    e = .75 * smoothstep(.014, .022, np.abs(x - IRIS[0]))
    return img + (np.array([.90, .85, .87]) - img) * e[..., None]


def _paint_iris(n):
    """Value painting, tinted per resident. Coordinates match the eye disc UVs."""
    g = ((np.arange(n) + .5) / n * 2 - 1) / .984
    x, y = np.meshgrid(g, -g)
    r = np.hypot(x, y)
    a = np.arctan2(y, x)
    # One dark upper mass, then a stepped transition into a luminous lower pool.
    edge = y - .19*x*x
    v = lerp(.35, .60, smoothstep(.61, .02, edge))
    v = lerp(v, .85, smoothstep(-.06, -.15, edge))
    v = lerp(v, .99, smoothstep(-.19, -.60, edge))
    crescent = smoothstep(.55, .67, r) * smoothstep(.86, .76, r)
    v += .105 * crescent * smoothstep(.03, -.5, y)
    # Broken facets rather than a regular sunburst. Keep them away from the pupil.
    rays = np.cos(17*a + 2.8*np.sin(5*a) + .6*r)
    shoulder = smoothstep(.4, .56, r) * smoothstep(.88, .73, r)
    v -= .15 * smoothstep(.3, .8, rays) * shoulder
    v += .13 * smoothstep(-.4, -.8, rays) * shoulder
    # The rim is widest at the top. It stays continuous against the white.
    edge = .85 - .053*y + .014*np.sin(6*a)
    v = lerp(v, .13, smoothstep(edge, edge+.06, r))
    pupil = np.hypot(x*1.17, (y-.055)*.93)
    v = lerp(v, .095, smoothstep(.46, .435, pupil))
    v += .23 * smoothstep(-.1, -.41, y) * smoothstep(.45, .39, pupil)
    # Two small flecks above the rim. The main white reflections are geometry.
    for u,w,rx,ry in [(-.34,-.62,.12,.057),(.63,-.2,.069,.036)]:
        gleam = np.hypot((x-u)/rx,(y-w-.38*(x-u))/ry)
        v = lerp(v, 1., smoothstep(1.15,.8,gleam))
    return np.repeat(np.clip(v,.06,1.)[...,None],3,2).astype(np.float32)

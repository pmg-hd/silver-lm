"""Tailoring for tops.py: cut cloth with trims, hanging sheets, bands around the arms, ornaments.

Symmetric garments are modelled as a left half and mirrored; both halves share their texels, which
doubles the sharpness of everything. Lengths in metres, places in the design pose of the base body."""

import numpy as np
from mathutils import Vector
from mathutils.bvhtree import BVHTree

import fabric
import garments
from figure import FEMALE, vertex_normals
from garments import Zones, edged
from kits import bgeo
from piece import Part
from surface import Anchors, Cutter, around, decimate, loops, sew

unit, smoothstep, lerp = bgeo.unit, bgeo.smoothstep, bgeo.lerp
CENTRE = 1e-7           # vertices of a half on the plane x = 0


# --- places ----------------------------------------------------------------------------------------

class Places(Zones):
    """Zones with angles: `az` around the trunk (0 front, 90 her left, 180 back; the same on both
    sides) and `roll` around the arm (0 front, 90 outside, 180 back, -90 below), in degrees."""

    def __init__(self, fig, v, w):
        super().__init__(fig, v, w)
        self.az = np.degrees(np.arctan2(self.side, self.z + .012))
        q = v * np.where(self.x[:, None] < 0, [-1, 1, 1], [1, 1, 1])
        a, d, front, out = arm_frame(fig.base)
        self.roll = np.degrees(np.arctan2((q - a) @ out, (q - a) @ front))
        self.front = smoothstep(-.02, .02, self.z - .005)
        # Counted from the neck down, also over the chest.
        self.neck = np.maximum(self.neck, 2.2 * (1.287 - self.y))


def clear_top(y):
    """Distance to the hull of the hips that leaves room for the skirts and trousers of the kit."""
    return .0170 + .120 * np.maximum(1.045 - y, 0) + .05 * np.maximum(.88 - y, 0)


def clear_over(y):
    """The same for what is worn over a top and its belt, or over a dress."""
    return .0370 + .140 * np.maximum(1.045 - np.maximum(y, .740), 0) + .080 * np.maximum(.740 - y, 0)


def arm_frame(body):
    a = body.p("upperarm_l")
    d = unit(body.p("hand_l") - a)
    front = unit(np.array([0, 0, 1.0]) - d[2] * d)
    return a, d, front, unit(np.cross(d, front)) * np.sign(np.cross(d, front)[0])


def vee(z, bottom, slope):
    """Metres outside of a V-shaped opening in front, whose lowest point is at height `bottom`."""
    k = (z.side - (z.y - bottom) * slope) / np.hypot(1, slope)
    return ahead(z, k)


def ahead(z, field):
    """A field that counts in front and fades out behind the shoulders without a step."""
    return field + 5 * np.maximum(-z.z - .01, 0)


def gathers(z, y, count, depth, below=.05, above=.05, start=0.0):
    """Vertical folds that die out away from the height `y`, for cloth pulled together by a belt."""
    t = z.y - y
    fade = np.exp(-np.abs(t) / np.where(t > 0, above, below)) * (1 - z.arm)
    a = np.radians(z.az) * count / 2 + .5 * np.sin(np.radians(z.az) * 3) + start
    return depth * fade * ridge(a)


def ridge(a):
    """-1..1 with broad backs and narrow valleys, period pi."""
    return 2 * np.abs(np.sin(a)) ** .7 - 1.2


def crease(z, a, b, width, depth, back=False):
    """One soft ridge from a to b, both (|x|, y) on the front or the back of the trunk."""
    a, b = np.array(a), np.array(b)
    p = np.column_stack([z.side, z.y])
    t = np.clip((p - a) @ (b - a) / ((b - a) @ (b - a)), 0, 1)
    d = np.linalg.norm(p - a - t[:, None] * (b - a), axis=1)
    face = smoothstep(.0, .03, -z.z if back else z.z)
    return depth * np.exp(-((d / (width * (1 - .5 * t))) ** 2)) * np.sin(np.pi * np.clip(t * .85 + .15, 0, 1)) ** .5 * face


def trunk_folds(z, waist=1.06, amount=1.0):
    """The usual folds of a loose shirt: from the armpits over the chest and pressed at the waist."""
    k = (1 - z.arm) * amount
    f = crease(z, (.150, 1.275), (.045, 1.215), .013, .0050) + crease(z, (.150, 1.235), (.060, 1.150), .013, .0055)
    f += crease(z, (.135, waist + .075), (.030, waist + .020), .012, .0045) + crease(z, (.140, waist + .010), (.045, waist - .035), .012, .0045)
    f += crease(z, (.150, 1.290), (.050, 1.200), .014, .0050, True) + crease(z, (.145, waist + .060), (.020, waist + .005), .013, .0050, True)
    f += crease(z, (.140, waist + .125), (.040, waist + .080), .013, .0045, True)
    return .0060 * np.tanh(1.7 * f * k / .0060)


def sleeve_folds(z, depth=.004, at=(.10, .16, .23, .30, .37), lean=.035):
    """Oblique rings along the sleeve, strongest inside the elbow."""
    f = np.zeros(len(z.x))
    r = np.radians(z.roll)
    for i, s in enumerate(at):
        d = z.reach - s - lean * (np.cos(r + i * 2.4) + .3 * np.sin(2 * r + i))
        f += np.exp(-((d / .012) ** 2)) * (.55 + .45 * np.cos(r + i * 1.9))
    near = 1 + .5 * np.exp(-(((z.reach - .23) / .06) ** 2))
    return 1.35 * depth * f * near * z.arm


# --- cloth cut from the body -----------------------------------------------------------------------

class Trim:
    """Cloth of its own where `field(zones)` > 0: a raised band, a collar, a panel."""

    def __init__(self, field, mat="cloth_second", lift=.0016, paint=None, **kw):
        self.field, self.mat, self.lift, self.paint, self.kw = field, mat, lift, paint, kw


def cloth(fig, keep, off=.010, relax=8, drape=0.0, folds=None, move=None, triangles=3000, trims=(), mirror=True, fine=1, thick=.0028, turn=.014,
          paint=None, mat="cloth_main", under=False, clear=clear_top, **kw):
    """Like `garments.shell`, on a finer mesh and with trims. Returns parts: the cloth, then the trims.

    folds      zones -> metres outwards; hollows are painted a little darker
    move       zones -> displacement (n, 3), for cloth that hangs away from the limbs
    turn       depth of the inside at the borders: a number, a function of the middle of a border, or a
               tuple with a function of the vertices
    under      keeps the cloth below the trims
    clear      least distance to the hull of the trunk from the waist down, by height"""
    base = fig.base
    smooth = {n: garments._dense(b, relax, drape, np.zeros(len(b.v))) for n, b in fig.bodies.items()}
    field = keep(Places(fig, smooth["base"], base.w))
    live = fig.weight_of("Head") < .5
    tri = fig.tri[(field[fig.tri].max(1) > -.02) & live[fig.tri].any(1)]
    used, inv = np.unique(tri, return_inverse=True)
    tri = inv.reshape(-1, 3)
    skin, w = base.v[used], base.w[used]
    # What it must not come closer to: the skin, or for what is worn over a top the shape of a top.
    over = clear is clear_over
    below = {n: [garments._dense(b, 9, k, np.zeros(len(b.v)))[used] for k in (0, .8)] if over else [b.modest(None)[used]] for n, b in fig.bodies.items()}
    smooth = {n: q[used] for n, q in smooth.items()}
    for _ in range(fine):
        m, tri = _halve(tri, len(skin))
        skin, w = m @ skin, m @ w
        smooth = {n: m @ q for n, q in smooth.items()}
        below = {n: [m @ x for x in q] for n, q in below.items()}
    rim = np.zeros(len(skin), bool)
    for r in loops(tri):
        rim[r] = True
    m = _average(tri, len(skin))
    for n, q in smooth.items():         # Rounds the facets that were cut in half.
        for _ in range(3):
            q = np.where(rim[:, None], q, q + .5 * (m @ q - q))
        smooth[n] = q
    z = Places(fig, skin, w)
    where = Places(fig, smooth["base"], w)
    lift = off(z) if callable(off) else np.full(len(z.x), float(off))
    fold = folds(z) if folds else np.zeros(len(z.x))
    shift = move(z) if move else 0.0
    dense = {}
    for n, q in smooth.items():
        q = q + vertex_normals(q, tri) * lift[:, None]
        if clear:
            b = fig.bodies[n]
            tall = b.p("pelvis")[1] / FEMALE["pelvis"][1]
            r = np.hypot(q[:, 0], q[:, 2] + .012)
            g = b.girdle(q[:, 1], np.degrees(np.arctan2(q[:, 0], q[:, 2] + .012)))
            least = np.hypot(g[:, 0], g[:, 2] + .012) + clear(q[:, 1] / tall)
            k = 1 + np.maximum(least - r, 0) / r * smoothstep(1.13, 1.06, q[:, 1] / tall) * (1 - z.arm)
            q = np.column_stack([q[:, 0] * k, q[:, 1], (q[:, 2] + .012) * k - .012])
        # Smoothing and hanging may have brought it closer than it should be. The hull sees to the hips.
        up = vertex_normals(q, tri)
        near = np.zeros(len(q))
        for bare in below[n]:
            near = np.maximum(near, np.clip((lift - .003 if over else .75 * lift) - ((q - bare) * up).sum(1), 0, .025))
        near *= smoothstep(1.03, 1.09, z.y) * (1 - smoothstep(.3, .9, z.arm)) * smoothstep(.02, .06, z.neck) * (1 - .8 * np.exp(-(((z.reach - .01) / .05) ** 2)) * smoothstep(.09, .12, z.side))
        for _ in range(3):
            near = np.maximum(near, m @ near)
        for _ in range(8):
            near = m @ near
        q = q + up * near[:, None]
        q = _uncrumple(q, smooth[n], tri, m, rim)
        dense[n] = q + vertex_normals(q, tri) * fold[:, None] + shift
    normal = {n: vertex_normals(q, tri) for n, q in dense.items()}
    v = dense["base"]
    fields = np.column_stack([keep(where)] + [t.field(where) for t in trims])
    # More triangles where a trim ends, for clean lines.
    line = np.abs(np.where(fields[:, :1] > -.01, fields[:, 1:], 1)).min(1) if trims else np.ones(len(v))
    # `decimate` makes edges about as long as 1 / (1 - weight); a weight of 1 would end in long slabs.
    size = lerp(.55, 1.0, smoothstep(.004, .016, line)) * (1 - .4 * np.exp(-(((z.reach - .02) / .07) ** 2)) * smoothstep(1.24, 1.30, z.y) * smoothstep(.08, .12, z.side))
    crisp = 1 - .25 / np.clip(size, .33, 1)
    q, qt = decimate(v, tri, triangles / len(tri), crisp) if len(tri) > triangles else (v, tri)
    a = Anchors(q, v, tri)
    data = np.column_stack([a.mix(fields), _sunk(q, qt, dense, v, tri)])
    heights, count = list(dense), 1 + len(trims)
    out = []
    for k in range(len(trims) + 1):
        t = trims[k - 1] if k else None
        cut = Cutter(q, qt, data)
        if mirror:                  # Edges along the middle, so that narrow trims there are not lost.
            cut.cut(lambda p, d: p[:, 0], 0, 5, .3)
            cut.label[:] = 0
        cut.cut(lambda p, d: d[:, 0], 0, 1, .3)
        if t:
            cut.cut(lambda p, d: d[:, k], 1, 2, .3)
        else:
            if trims and not under:
                cut.cut(lambda p, d: d[:, 1:count].max(1) - .006, 1, 4, .3)
            cut.label[cut.label == 1] = 2
        if mirror:
            cut.cut(lambda p, d: p[:, 0], 2, 3, .3)
        ids, ct = _solid(*cut.part(3 if mirror else 2))
        ink = np.zeros(len(ids)) if t or not trims else cut.data[ids, 1:count].max(1)
        if not len(ct):
            continue
        p = cut.v[ids]
        a = Anchors(p, v, tri)
        up = 0.0 if not t else a.mix(t.lift(where))[:, None] if callable(t.lift) else t.lift
        pos, nrm = {}, {}
        for n, d in dense.items():
            nrm[n] = unit(a.mix(normal[n]))
            pos[n] = a(d, tri) + nrm[n] * (up + cut.data[ids, count + heights.index(n)][:, None])
            if mirror:
                mid = np.abs(p[:, 0]) < CENTRE + 1e-6
                pos[n][mid, 0], nrm[n][mid, 0] = 0, 0
        zones = Places(fig, a.mix(skin), a.mix(w))
        low = np.maximum(-a.mix(fold), 0) if folds else np.zeros(len(p))
        opts = {**kw, **(t.kw if t else {})}
        deep, edge = opts.pop("turn", turn), opts.pop("thick", thick)
        out += _sewn(fig, pos, nrm, ct, a.mix(w), zones, low, edge, deep, dict(opts, mat=t.mat if t else mat, paint=(t.paint or paint) if t else paint), mirror, ink, cut.data[ids, 0], lambda q: _along(q, dense, normal, v, tri))
    return both(out) if mirror else out


def _halve(tri, n):
    """Splits every triangle in four. Returns the matrix from old to new vertices and the triangles."""
    from scipy.sparse import coo_matrix, identity, vstack
    e = np.sort(np.vstack([tri[:, [0, 1]], tri[:, [1, 2]], tri[:, [2, 0]]]), 1)
    e, back = np.unique(e, axis=0, return_inverse=True)
    a, b, c = n + back.reshape(3, -1)
    i = np.arange(len(e))
    mid = coo_matrix((np.full(2 * len(e), .5), (np.r_[i, i], np.r_[e[:, 0], e[:, 1]])), (len(e), n))
    x, y, z = tri.T
    return vstack([identity(n), mid]).tocsr(), np.vstack([np.column_stack(t) for t in ((x, a, c), (a, y, b), (c, b, z), (a, b, c))])


def _solid(ids, tri, least=16):
    """Without scraps of a few triangles that a cut left behind."""
    if not len(tri):
        return ids, tri
    from scipy.sparse import coo_matrix
    from scipy.sparse.csgraph import connected_components
    n = len(ids)
    _, c = connected_components(coo_matrix((np.ones(2 * len(tri)), (np.r_[tri[:, 0], tri[:, 1]], np.r_[tri[:, 1], tri[:, 2]])), (n, n)), False)
    count = np.bincount(c[tri[:, 0]])
    tri = tri[count[c[tri[:, 0]]] >= min(least, count.max())]
    used, inv = np.unique(tri, return_inverse=True)
    return np.asarray(ids)[used], inv.reshape(-1, 3)


def _uncrumple(q, before, tri, m, rim):
    """Relaxes the places where cloth that was moved outwards folds over itself, as in the armpits."""
    def face(p):
        c = np.cross(p[tri[:, 1]] - p[tri[:, 0]], p[tri[:, 2]] - p[tri[:, 0]])
        return unit(c), np.linalg.norm(c, axis=1)
    up, big = face(before)
    q = q.copy()
    for _ in range(40):
        now, area = face(q)
        bad = tri[((now * up).sum(1) < .75) | (area < .25 * big)]
        if not len(bad):
            break
        k = np.zeros(len(q))
        k[bad] = 1
        k = np.where(rim, 0, np.minimum(k + 2 * (m @ k), 1))
        q += .6 * k[:, None] * (m @ q - q)
    return q


def _average(tri, n):
    from figure import smoother
    return smoother(tri, n)


def _sewn(fig, pos, nrm, tri, w, zones, low, thick, turn, kw, half, under, border, lie):
    """The outside with given normals, and its borders with thickness. What lies `under` a trim, where
    that is positive, has no ink and no thickness, or they would show through."""
    v = pos["base"]
    chart, uv = garments._pattern(fig, v[tri], zones, tri)
    mid = np.abs(v[:, 0]) < CENTRE if half else np.zeros(len(v), bool)
    rims = []
    for r in _rings(tri):
        rims += _open(r, mid | (under > .0015))
    lines = [v[r if not closed else r + r[:1]] for r, closed in rims]
    src, t, suv, sch = sew(tri, chart, uv)
    names = fig.named(w)
    opts = dict(kw)
    opts["paint"] = edged(_low(kw["paint"]), lines)
    outer = Part(v[src], t, opts.pop("mat"), suv, sch, follow=None, n=nrm["base"][src], outline=.9 * smoothstep(.0005, -.004, under[src]), attrs={"low": low[src], "arm": zones.arm[src], "reach": zones.reach[src]}, **opts)
    outer.w = {b: x[src] for b, x in names.items()}
    outer.morphs = {s: (pos[s] - pos[p])[src] for s, p in fig.parents.items()}
    outer.lines = lines
    out = [outer]
    if not thick or not rims:
        return out
    near = {}
    for a, b, c in tri.tolist():
        for i, j in ((a, b), (b, c), (c, a)):
            near.setdefault(i, []).append(j), near.setdefault(j, []).append(i)
    rows = {n: [] for n in pos}
    tris, uvs, charts, weights, ink, count = [], [], [], [], [], 0
    for c, (r, closed) in enumerate(rims):
        r, m = np.array(r), len(r)
        s = np.r_[0, np.cumsum(np.linalg.norm(np.diff(v[np.r_[r, r[:1]]], axis=0), axis=1))]
        # Deep at the borders of the garment, shallow where a trim lies on the cloth.
        depth = np.where(border[r] < .002, turn(v[r].mean(0)) if callable(turn) else turn[0](v[r]) if isinstance(turn, tuple) else turn, .004)[:, None]
        inner = None
        for n, q in pos.items():
            nr = nrm[n][r]
            d = np.array([np.mean(q[near[i]], 0) - q[i] for i in r])
            e = unit(np.roll(q[r], -1, 0) - np.roll(q[r], 1, 0)) if closed else unit(np.gradient(q[r], axis=0))
            d = d - (d * e).sum(1, keepdims=True) * e - (d * nr).sum(1, keepdims=True) * nr
            d[mid[r], 0] = 0
            d = unit(d)
            for _ in range(3):
                x = d + np.roll(d, 1, 0) + np.roll(d, -1, 0) if closed else np.vstack([d[:1], (d[:-2] + d[1:-1] + d[2:]) if m > 2 else d[1:1], d[-1:]])
                d = unit(x)
            if inner is None:       # The first body is the base.
                aim = q[r] + d * depth
                inner = lie(aim)
                stray = np.linalg.norm(inner[n][0] - aim, axis=1) > .015       # caught by an arm
                if stray.any():
                    close = lie(q[r] + d * .004)
                    inner = {b: [np.where(stray[:, None], y, x) for x, y in zip(inner[b], close[b])] for b in inner}
            a = q[r] - nr * thick
            rows[n] += [q[r], a, inner[n][0] - inner[n][1] * (thick * 1.4 + .007 * (depth > .005)) + (nr * ((q[r] - inner[n][0]) * nr).sum(1, keepdims=True) * (depth < .005))]
        for j0, a0, a1 in ((0, 0, thick), (1, thick, thick + float(depth.max()))):
            lo, hi = count + j0 * m, count + (j0 + 1) * m
            for i in range(m if closed else m - 1):
                j = (i + 1) % m
                if j0 and max(depth[i, 0], depth[j, 0]) < .005:
                    continue        # Nobody sees below a trim.
                tris += [[lo + i, hi + i, hi + j], [lo + i, hi + j, lo + j]]
                uvs += [[(s[i], a0), (s[i], a1), (s[i + 1], a1)], [(s[i], a0), (s[i + 1], a1), (s[i + 1], a0)]]
                charts += [c, c]
        weights += [w[r]] * 3
        ink += [np.ones(2 * m), np.zeros(m)]
        count += 3 * m
    rows = {n: np.vstack(q) for n, q in rows.items()}
    ink = np.concatenate(ink)
    inside = lambda d: fabric.shade(kw["paint"]({**d, "edge": np.full(len(d["pos"]), .2, np.float32), "along": d["uv"][:, 0], "low": np.zeros(len(d["pos"])), "arm": np.zeros(len(d["pos"])), "reach": np.zeros(len(d["pos"]))}), np.full(len(d["pos"]), .55))
    rim = garments._part(fig, rows, np.array(tris), np.array(uvs), np.array(charts), fig.named(np.vstack(weights)), [], {**kw, "paint": None, "density": .5 * kw.get("density", 1.0)})
    rim.paint, rim.angle, rim.lines = inside, 50.0, []
    from scipy.spatial import cKDTree
    rim.outline = rim.outline * ink[cKDTree(rows["base"]).query(rim.v)[1]]      # none on the inside
    return out + [rim]


def _sunk(q, qt, dense, v, tri):
    """How much every vertex of the coarse mesh has to rise for its flat triangles not to cut into the
    round cloth they stand for. One column per body."""
    a, e = Anchors(q, v, tri), np.unique(np.sort(np.vstack([qt[:, [0, 1]], qt[:, [1, 2]], qt[:, [2, 0]]]), 1), axis=0)
    mid, flat = Anchors(q[e].mean(1), v, tri), Anchors(q[qt].mean(1), v, tri)
    out = []
    for d in dense.values():
        c = a(d, tri)
        n = vertex_normals(d, tri)
        up = np.zeros(len(q))
        for m, ids in ((mid, e), (flat, qt)):
            deep = ((m.mix(d) - c[ids].mean(1)) * unit(m.mix(n))).sum(1)
            for k in range(ids.shape[1]):
                np.maximum.at(up, ids[:, k], .8 * np.clip(deep, 0, .012))
        out.append(up)
    return np.column_stack(out)


def _along(points, dense, normal, v, tri):
    """Places on the cloth next to `points`, on every body: {body: (points, normals)}."""
    a = Anchors(points, v, tri)
    return {n: (a.mix(q), unit(a.mix(normal[n]))) for n, q in dense.items()}


def _rings(tri):
    """Closed borders like `loops`, also right where two borders touch in one vertex."""
    third = {}
    for a, b, c in tri.tolist():
        third[a, b], third[b, c], third[c, a] = c, a, b
    left = {e for e in third if e[::-1] not in third}
    out = []
    while left:
        e = min(left)
        ring = []
        while e in left:
            left.discard(e)
            ring.append(e[0])
            b, c = e[1], third[e]
            for _ in range(64):         # Around b to its other open edge.
                if (c, b) not in third:
                    break
                c = third[c, b]
            e = b, c
        if len(ring) > 2:
            out.append(ring)
    return out


def _open(ring, mid):
    """A border without its stretches on the centre plane: [(vertices, closed)]."""
    m = [bool(mid[i]) for i in ring]
    n = len(ring)
    cut = [k for k in range(n) if m[k] and m[(k + 1) % n]]
    if not cut:
        return [(ring, True)]
    out = []
    for a, b in zip(cut, cut[1:] + [cut[0] + n]):
        run = [ring[k % n] for k in range(a + 1, b + 1)]
        if len(run) > 1:
            out.append((run, False))
    return out


def _low(paint):
    """Shades the hollows of modelled folds."""
    def run(d):
        out = paint(d)
        return fabric.shade(out, .75 * smoothstep(.0004, .0040, d["low"]), (.70, .68, .73))
    return run


def both(parts):
    """The parts of a left half and their mirror images."""
    out = []
    for p in parts:
        q = p.mirrored()
        q.w = {_other(b): x for b, x in q.w.items()}
        q.lines = [x * [-1, 1, 1] for x in getattr(p, "lines", [])]
        out += [p, q]
    return out


def _other(bone):
    for family, last in (("spring_cape_", 4), ("spring_scarf_", 1)):
        if bone.startswith(family):
            strand, link = bone[len(family):].split("_")
            return f"{family}{last - int(strand)}_{link}"
    return bone


# --- hanging sheets --------------------------------------------------------------------------------

def sheet(fig, make, weights, thick=.003, closed=False, lining=0, rims="bottom sides", paint=None, mat="cloth_main", low=None, share=.45, **kw):
    """Cloth from `make(body)` -> grid (around, down, 3), columns counter-clockwise seen from above.

    lining   first row whose back is modelled, None for no back at all
    rims     borders with thickness: of `top bottom sides`
    low      grid with the depth of hollows, painted darker
    share    size of the texture of the back"""
    grids = {n: np.asarray(make(b), float) for n, b in fig.bodies.items()}
    g = grids["base"]
    nu, nv = g.shape[:2]
    pos = {}
    for n, q in grids.items():
        m = bgeo.grid_normals(q, closed)
        pos[n] = np.vstack([q.reshape(-1, 3), (q + m * thick).reshape(-1, 3)])      # grid_normals points inwards here
    N, cols = nu * nv, nu if closed else nu - 1
    ring = np.concatenate([g, g[:1]]) if closed else g
    down = np.r_[0, np.cumsum(np.linalg.norm(np.diff(g, axis=1), axis=2).mean(0))]
    across = np.r_[0, np.cumsum(np.linalg.norm(np.diff(ring, axis=0), axis=2).max(1))]
    tris, uv, chart = [], [], []

    def quad(p, ch):
        for t in ((p[0], p[1], p[2]), (p[0], p[2], p[3])):
            tris.append([x[0] for x in t]), uv.append([x[1] for x in t]), chart.append(ch)
    at = lambda i, j, k=1.0: (across[i] * k, -down[j] * k)
    for i in range(cols):
        e = (i + 1) % nu
        for j in range(nv - 1):
            q = [(i * nv + j, at(i, j)), (i * nv + j + 1, at(i, j + 1)), (e * nv + j + 1, at(i + 1, j + 1)), (e * nv + j, at(i + 1, j))]
            quad(q, 0)
            if lining is not None and j >= lining:
                quad([(a + N, (x * share, y * share)) for a, (x, y) in q][::-1], 1)
    lines = []

    def rim(ids, s, ch, turned):
        for a, b, x, y in zip(ids[:-1], ids[1:], s[:-1], s[1:]):
            q = [(a, (x, 0)), (a + N, (x, thick)), (b + N, (y, thick)), (b, (y, 0))]
            quad(q[::-1] if turned else q, ch)
        lines.append(pos["base"][ids])
    row = np.r_[np.arange(nu), 0] if closed else np.arange(nu)
    if "top" in rims:
        rim(row * nv, across, 2, True)
    if "bottom" in rims:
        rim(row * nv + nv - 1, across, 3, False)
    if "sides" in rims and not closed:
        rim(np.arange(nv), down, 4, False)
        rim((nu - 1) * nv + np.arange(nv), down, 5, True)
    w = weights(g.reshape(-1, 3)) if callable(weights) else {b: np.broadcast_to(np.asarray(x, float), (N,)) for b, x in weights.items()}
    w = {b: np.r_[x, x] for b, x in w.items()}
    uv, chart = np.array(uv, float), np.array(chart)
    # Long strips are cut into charts that pack well.
    chart = chart + 8 * (uv[..., 0].mean(1) / (.62 * np.where(chart == 1, share, 1))).astype(int)
    src, t, uvs, ch = sew(np.array(tris), chart, uv)
    hollow = np.zeros(2 * N) if low is None else np.r_[np.asarray(low, float).reshape(-1), np.zeros(N)]
    q = Part(pos["base"][src], t, mat, uvs, ch, follow=None, paint=edged(_low(paint), lines) if paint else None,
             attrs={"low": hollow[src], "back": (ch % 8 == 1).astype(float), "down": np.tile(np.tile(down, nu), 2)[src], "across": np.tile(np.repeat(across[:nu], nv), 2)[src]}, **kw)
    q.w = {b: x[src] for b, x in w.items()}
    q.morphs = {s: (pos[s] - pos[p])[src] for s, p in fig.parents.items()}
    q.lines, q.grid, q.closed = lines, g, closed
    return q


class Fall:
    """The shape of a skirt or of the tails of a coat, as a function of height and direction.

    flare   metres the hem stands out, on top of the widest place of the hips
    folds   number around, `depth` = how deep the valleys are at the hem; ridges stay on the envelope,
            so layers keep their order. `gather` = depth at the waist
    clear   height -> least distance to the hips, instead of `off` and `flare`"""

    def __init__(self, top, hem, off=.014, flare=.07, folds=12, depth=.022, gather=.004, tilt=0.0, phase=.4, wild=1.0, sharp=.75, power=1.15, even=False, clear=None):
        self.top, self.hem, self.off, self.flare, self.folds, self.depth, self.gather = top, hem, off, flare, folds, depth, gather
        self.tilt, self.phase, self.wild, self.sharp, self.power, self.even, self.clear = tilt, phase, wild, sharp, power, even, clear

    def valley(self, az, s):
        """0 on the ridges .. 1 in the valleys."""
        t = np.radians(az)
        p = self.folds * t + self.phase
        if not self.even:
            p = p + self.wild * (1.0 * np.sin(2 * t + .4) + .55 * np.sin(3 * t + 2.0) + .25 * s * np.sin(5 * t))
        k = 1 - np.abs(np.sin(p / 2)) ** self.sharp
        return k * (1.0 if self.even else .72 + .28 * np.sin(2 * t + 1.0))

    def __call__(self, body, az, s, lift=0.0):
        k = body.p("pelvis")[1] / FEMALE["pelvis"][1]
        th = np.radians(az)
        low = self.valley(az, s)
        y = lerp(self.top, self.hem, s) - self.tilt * s * (.5 - .5 * np.cos(th))
        # The widest place above decides, so the cloth falls straight from the hips.
        r = np.zeros(np.broadcast(az, s).shape)
        for q in np.linspace(0, 1, 9):
            h = lerp(self.top, y, q) * k
            p = body.girdle(np.maximum(h, .80 * k), az, 0.0)
            r = np.maximum(r, np.hypot(p[..., 0], p[..., 2] + .012))
        deep = self.gather + (self.depth - self.gather) * s ** .7
        r = r + (self.clear(y) + deep if self.clear else self.off + self.flare * s ** self.power) - low * deep + lift
        y = y + .010 * low * s ** 2
        return np.stack([r * np.sin(th), y * k, -.012 + r * np.cos(th)], -1)


def skirt(fig, fall, columns=120, rows=13, opening=None, front=None, start=0.0, s0=0.0, s1=1.0, lift=0.0, span=None, **kw):
    """A `Fall` as cloth on the springs. `opening`: degrees left open on each side of the front;
    `span`: (from, to) azimuth instead. `s0`, `s1`, `lift`: only a band of it, raised, for trims."""
    closed = opening is None and span is None
    lo, hi = span or ((0, 360) if closed else (opening, 360 - opening))
    az = np.linspace(lo, hi, columns, endpoint=not closed)
    s = lerp(s0, s1, np.linspace(0, 1, rows))
    A, S = np.meshgrid(az, s, indexing="ij")
    kind = front or ("closed" if closed or span else "open")
    return sheet(fig, lambda b: fall(b, A, S, lift), lambda p: garments.skirt_weights(fig, p, kind, start), closed=closed, low=fall.valley(A, S) * fall.depth * S ** .7 * .16, **kw)


# --- bands around the clothes ----------------------------------------------------------------------

class Girth:
    """How a taut band lies around the trunk over finished parts, on every body."""

    def __init__(self, fig, parts, taut=True):
        self.trees, self.taut = {}, taut
        for n in fig.bodies:
            line, k = [], n
            while k in fig.parents:
                line.append(k)
                k = fig.parents[k]
            off, v, t = 0, [], []
            for p in parts:
                arm = sum((x for b, x in p.w.items() if b.startswith(("upperarm", "lowerarm", "hand"))), np.zeros(len(p.v)))
                v.append(p.v + sum((p.morphs[s] for s in line if s in p.morphs), np.zeros(3))), t.append(p.tri[(arm[p.tri] < .4).all(1)] + off)
                off += len(p.v)
            self.trees[n] = BVHTree.FromPolygons(np.vstack(v).tolist(), np.vstack(t).tolist())
        self.known = {}

    def __call__(self, body, y, az):
        """Radius at height `y` of this very body, for azimuths in degrees."""
        key = (body.name, round(float(y), 4))
        if key not in self.known:
            th = np.linspace(-np.pi, np.pi, 72, endpoint=False)
            d = np.column_stack([np.sin(th), np.cos(th)])
            r = np.zeros(72)
            for j, (a, c) in enumerate(d):
                h = self.trees[body.name].ray_cast(Vector((a * .6, y, -.012 + c * .6)), Vector((-a, 0, -c)), .6)
                r[j] = .6 - h[3] if h[0] is not None else 0
            far = np.median(r)
            r = np.where((r < .5 * far) | (r > 1.8 * far), far, r)      # past the arms and openings
            if not self.taut:
                r = bgeo._blur(r[None], 0.01, 1.5)[0]
                self.known[key] = th, r
                return self(body, y, az)
            hull = (r[:, None] * np.cos(th[:, None] - th[None])).max(0)
            c = np.cos(th[:, None] - th[None])
            r = np.where(c > .15, hull[None] / np.maximum(c, .15), np.inf).min(1)
            self.known[key] = th, r
        th, r = self.known[key]
        a = (np.radians(np.asarray(az, float)) + np.pi) % (2 * np.pi) - np.pi
        return np.interp(a, np.r_[th, np.pi], np.r_[r, r[0]])


TRUNK = ("pelvis", "spine_01", "spine_02", "spine_03")


def girdle(fig, parts, y, rows, columns=56, span=None, shape=None, thick=.003, tilt=0.0, **kw):
    """A belt or sash over `parts`. `rows`: (height from y, distance) from the top down.
    `shape(az, height)` adds distance: folds of a sash."""
    girth = parts if isinstance(parts, Girth) else Girth(fig, parts)
    rows = np.asarray(rows, float)
    lo, hi = span or (0, 360)
    az = np.linspace(lo, hi, columns, endpoint=span is not None)
    A, H = np.meshgrid(az, rows[:, 0], indexing="ij")
    O = np.broadcast_to(rows[:, 1], H.shape) + (shape(A, H) if shape else 0)

    def make(b):
        k = b.p("spine_01")[1] / FEMALE["spine_01"][1]
        fine = np.linspace(rows[:, 0].min(), rows[:, 0].max(), 9)
        every = np.stack([girth(b, (y + h) * k, az) for h in fine], 1)
        r = np.stack([every[:, np.abs(fine - h) < .011].max(1) for h in rows[:, 0]], 1)
        # A belt gives in to the waist, but only as far as leather does.
        r = np.maximum(r, r.max(1, keepdims=True) - .004)
        t = np.radians(A)
        r = r + O
        return np.stack([r * np.sin(t), (y + H + tilt * np.cos(t)) * k, -.012 + r * np.cos(t)], -1)
    opts = {"lining": None, "rims": "top bottom sides", **kw}
    return sheet(fig, make, lambda p: fig.weights(p, TRUNK), thick, closed=span is None, **opts)


# --- arms ------------------------------------------------------------------------------------------

def arm_ring(body, reach, roll, off=0.0, relax=8):
    """Points around the left arm at `reach` metres from the shoulder (base body)."""
    key = ("arm", relax)
    if key not in body._cache:
        a, d, f, o = arm_frame(body)
        v = body.clothed(relax)
        own = body.weight_of("upperarm_l", "lowerarm_l", "hand_l") > .5
        tri = body.tri[own[body.tri].all(1)]
        tree = BVHTree.FromPolygons(v.tolist(), tri.tolist())
        size = np.linalg.norm(body.p("hand_l") - a)
        ts, th = np.linspace(.10, 1.0, 40), np.linspace(0, 2 * np.pi, 36, endpoint=False)
        along = (v - a) @ d
        mid = np.array([np.mean(v[own & (np.abs(along - t * size) < .014)], 0) for t in ts])
        for _ in range(4):
            mid[1:-1] = (mid[:-2] + 2 * mid[1:-1] + mid[2:]) / 4
        r = np.full((len(ts), len(th)), np.nan)
        for i, c in enumerate(mid):
            for j, x in enumerate(th):
                e = f * np.cos(x) + o * np.sin(x)
                hit = tree.ray_cast(Vector(c), Vector(e), .15)
                if hit[0] is not None:
                    r[i, j] = hit[3]
        r = np.where(np.isnan(r), np.nanmedian(r, axis=1, keepdims=True), r)
        body._cache[key] = ts, mid, bgeo._blur(r, 1.0, 1.0), f, o, size
    ts, mid, r, f, o, size = body._cache[key]
    reach, roll, off = np.broadcast_arrays(np.asarray(reach, float), np.radians(np.asarray(roll, float)), np.asarray(off, float))
    x = np.clip((reach / .465 - ts[0]) / (ts[1] - ts[0]), 0, len(ts) - 1.001)
    i, u = x.astype(int), (x - x.astype(int))
    y = (roll / (2 * np.pi) * 36) % 36
    j, w = y.astype(int) % 36, y - np.floor(y)
    k = (j + 1) % 36
    rad = (1 - u) * ((1 - w) * r[i, j] + w * r[i, k]) + u * ((1 - w) * r[i + 1, j] + w * r[i + 1, k]) + off
    c = (1 - u)[..., None] * mid[i] + u[..., None] * mid[i + 1]
    return c + rad[..., None] * (np.cos(roll)[..., None] * f + np.sin(roll)[..., None] * o)


ARM = tuple(f"{b}_{s}" for b in ("clavicle", "upperarm", "lowerarm", "hand") for s in "lr")


def cuff(fig, rows, columns=22, relax=8, thick=.002, shape=None, lining=0, **kw):
    """A band around both arms. `rows`: (reach, distance) from the shoulder down; it may turn back.
    `shape(reach, roll, row 0..1)` adds distance."""
    rows = np.asarray(rows, float)
    roll = np.linspace(0, 360, columns, endpoint=False)
    R, T = np.meshgrid(roll, rows[:, 0], indexing="ij")
    O = np.broadcast_to(rows[:, 1], T.shape)
    if shape:
        O = O + shape(T, R, np.linspace(0, 1, len(rows))[None])
    q = sheet(fig, lambda b: arm_ring(b, T, R, O, relax), lambda p: fig.weights(p, ARM), thick, closed=True, lining=lining, rims="top bottom", **kw)
    return both([q])


# --- things on the cloth ---------------------------------------------------------------------------

class Surface:
    """The outside of some parts, to find places on and to fasten things to."""

    def __init__(self, *parts):
        off, v, t, w, m = 0, [], [], [], []
        bones = sorted({b for p in parts for b in p.w})
        shapes = sorted({s for p in parts for s in p.morphs})
        for p in parts:
            v.append(p.v), t.append(p.tri + off)
            w.append(np.column_stack([p.w.get(b, np.zeros(len(p.v))) for b in bones]))
            m.append(np.stack([p.morphs.get(s, np.zeros((len(p.v), 3))) for s in shapes], 1))
            off += len(p.v)
        self.bones, self.shapes = bones, shapes
        self.v, self.tri, self.w, self.m = np.vstack(v), np.vstack(t), np.vstack(w), np.concatenate(m)
        self.n = vertex_normals(self.v, self.tri)
        _, back = np.unique(np.round(self.v / 1e-5).astype(np.int64), axis=0, return_inverse=True)
        n = np.zeros((back.max() + 1, 3))
        np.add.at(n, back.reshape(-1), self.n)
        self.n = unit(n)[back.reshape(-1)]
        self.tree = BVHTree.FromPolygons(self.v.tolist(), self.tri.tolist())

    def _mix(self, point, face):
        t = self.tri[face]
        a, b, c = self.v[t]
        n = np.cross(b - a, c - a)
        k = np.clip([np.cross(c - b, point - b) @ n, np.cross(a - c, point - c) @ n], 0, None) / max(n @ n, 1e-18)
        k = np.r_[k, max(1 - k.sum(), 0)]
        return t, k / k.sum()

    def cast(self, points, direction=(0, 0, -1), far=1.0):
        """Where rays that come from outside against `direction` meet the cloth: points, normals."""
        d = unit(np.asarray(direction, float))
        out, nrm = [], []
        for p in np.atleast_2d(np.asarray(points, float)):
            h = self.tree.ray_cast(Vector(p - d * far), Vector(d))
            if h[0] is None:
                h = self.tree.find_nearest(Vector(p))
            q = np.array(h[0][:])
            t, k = self._mix(q, h[2])
            out.append(q), nrm.append(unit(k @ self.n[t]))
        return np.array(out), np.array(nrm)

    def near(self, points):
        out, nrm = [], []
        for p in np.atleast_2d(np.asarray(points, float)):
            h = self.tree.find_nearest(Vector(p))
            q = np.array(h[0][:])
            t, k = self._mix(q, h[2])
            out.append(q), nrm.append(unit(k @ self.n[t]))
        return np.array(out), np.array(nrm)

    def fasten(self, part, at=None):
        """Weights and shapes of the cloth below every vertex, or below the one place `at`."""
        q = part.v if at is None else np.atleast_2d(np.asarray(at, float))
        w, m = [], []
        for p in q:
            h = self.tree.find_nearest(Vector(p))
            t, k = self._mix(np.array(h[0][:]), h[2])
            w.append(k @ self.w[t]), m.append(np.einsum("k,ksc->sc", k, self.m[t]))
        w, m = np.array(w), np.array(m)
        if at is not None:
            w, m = np.repeat(w, len(part.v), 0), np.repeat(m, len(part.v), 0)
        part.w = {b: w[:, j] for j, b in enumerate(self.bones) if w[:, j].max() > 1e-4}
        part.morphs = {s: m[:, j] for j, s in enumerate(self.shapes)}
        return part


def small(part, mat, paint, density=1.0, angle=45.0, outline=None):
    """A shape made with the modelling kit as a `Part`: uv from its three sides."""
    c = np.cross(part.v[part.tri[:, 1]] - part.v[part.tri[:, 0]], part.v[part.tri[:, 2]] - part.v[part.tri[:, 0]])
    axis = np.abs(c).argmax(1)
    back = c[np.arange(len(c)), axis] < 0
    p = part.v[part.tri]
    uv = np.where((axis == 0)[:, None, None], p[..., [2, 1]], np.where((axis == 1)[:, None, None], p[..., [0, 2]], p[..., [0, 1]]))
    src, t, uvs, ch = sew(part.tri, axis * 2 + back, uv)
    return Part(part.v[src], t, mat, uvs, ch, paint=paint, density=density, angle=angle, outline=outline)


def button(place, normal, r=.0062, h=.0035, mat="metal_trim", paint=None, sides=12):
    """A small domed button."""
    rings = np.array([(1.0, -.4), (1.0, .55), (.80, 1.0), (.55, .80), (.0, .86)])
    a = np.linspace(0, 2 * np.pi, sides, endpoint=False)
    v = np.vstack([np.column_stack([np.cos(a) * r * k, np.sin(a) * r * k, np.full(sides, h * z)]) for k, z in rings[:-1]] + [[[0, 0, h * rings[-1][1]]]])
    t = []
    for k in range(len(rings) - 2):
        for i in range(sides):
            j = (i + 1) % sides
            t += [[k * sides + i, k * sides + j, (k + 1) * sides + j], [k * sides + i, (k + 1) * sides + j, (k + 1) * sides + i]]
    last = (len(rings) - 2) * sides
    t += [[last + i, last + (i + 1) % sides, len(v) - 1] for i in range(sides)]
    p = bgeo.Part(v, t).moved(bgeo.frame_at(place, normal), np.asarray(place, float))
    f = bgeo.frame_at(place, normal)
    uv = (p.v - place) @ f[:, :2]
    return Part(p.v, p.tri, mat, uv, 0, paint=paint or fabric.metal, angle=38.0, outline=.5)


def buttons(surface, points, direction=(0, 0, -1), **kw):
    q, n = surface.cast(points, direction)
    first, out = None, []
    for p, m in zip(q, n):
        b = surface.fasten(button(p, m, **kw), p)
        b.twin, first = first, first or b
        out.append(b)
    return out


def strap(points, normals, width, thick=.0025, mat="cloth_accent", paint=None, density=1.0, closed=False, raise_=0.0, outline=None):
    """A flat band with thickness along a line. `width`: a number or one per point."""
    p, n = np.asarray(points, float), unit(np.asarray(normals, float))
    w = np.broadcast_to(np.asarray(width, float), (len(p),))
    tan = unit(np.roll(p, -1, 0) - np.roll(p, 1, 0)) if closed else unit(np.gradient(p, axis=0))
    side = unit(np.cross(n, tan))
    n = unit(np.cross(tan, side))
    p = p + n * raise_
    prof = [(-.5, 0), (-.5, .75), (-.32, 1), (.32, 1), (.5, .75), (.5, 0)]
    g = np.stack([p + side * (x * w)[:, None] + n * thick * y for x, y in prof], 1)
    m = len(prof)
    s = np.r_[0, np.cumsum(np.linalg.norm(np.diff(np.vstack([p, p[:1]]) if closed else p, axis=0), axis=1))]
    across = np.r_[0, np.cumsum(np.linalg.norm(np.diff(g, axis=1), axis=2).max(0))]
    back = across[-1]
    tris, uv, ch = [], [], []
    for i in range(len(p) if closed else len(p) - 1):
        e = (i + 1) % len(p)
        for k in range(m):
            l = (k + 1) % m
            q = [(i * m + k, (across[k], s[i])), (e * m + k, (across[k], s[i + 1])), (e * m + l, (across[l], s[i + 1])), (i * m + l, (across[l], s[i]))]
            c = 0
            if k == m - 1:
                c = 1
                q = [(q[0][0], (0, s[i] * .5)), (q[1][0], (0, s[i + 1] * .5)), (q[2][0], (back * .5, s[i + 1] * .5)), (q[3][0], (back * .5, s[i] * .5))]
            q = q[::-1]
            for t in ((0, 1, 2), (0, 2, 3)):
                tris.append([q[x][0] for x in t]), uv.append([q[x][1] for x in t]), ch.append(c)
    if not closed:
        for o, turn in ((0, True), ((len(p) - 1) * m, False)):
            for k in range(1, m - 1):
                t = [o, o + k, o + k + 1]
                t = t[::-1] if turn else t
                tris.append(t), uv.append([(across[x - o], prof[x - o][1] * thick) for x in t]), ch.append(2)
    src, t, uvs, chart = sew(np.array(tris), np.array(ch), np.array(uv, float))
    v = g.reshape(-1, 3)
    c = np.cross(v[tris[0][1]] - v[tris[0][0]], v[tris[0][2]] - v[tris[0][0]])
    if c @ side[0] > 0:             # The first face looks to the negative side.
        t = t[:, ::-1]
    x = np.array([prof[i % m][0] for i in src])
    return Part(v[src], t, mat, uvs, chart, paint=paint, density=density, angle=50.0, outline=outline,
                attrs={"edge": (.5 - np.abs(x)) * w[src // m], "along": s[src // m]})


def ornament(surface, path, inward, motif, pitch, mat="cloth_accent", lift=.0011, paint=None, closed=False, step=.022):
    """Repeats flat shapes of a second colour along a line on the cloth.

    path, inward   points of the line and directions on the cloth, away from the border
    motif          list of polygons [(along, inward), ...] in metres, each star-shaped around its middle"""
    path, inward = np.asarray(path, float), unit(np.asarray(inward, float))
    s = np.r_[0, np.cumsum(np.linalg.norm(np.diff(path, axis=0), axis=1))]
    count = max(int(round(s[-1] / pitch)), 1)
    real = s[-1] / count
    v, t, off = [], [], 0
    for k in range(count):
        for poly in motif:
            q = _refine(np.asarray(poly, float), step)
            q = np.vstack([q, q.mean(0)])
            x = (k + .5) * real + q[:, 0] * real / pitch
            p = np.column_stack([np.interp(x, s, path[:, c]) for c in range(3)])
            d = unit(np.column_stack([np.interp(x, s, inward[:, c]) for c in range(3)]))
            m = len(q) - 1
            v.append(p + d * q[:, 1:]), t.append([[off + i, off + (i + 1) % m, off + m] for i in range(m)])
            off += m + 1
    p, n = surface.near(np.vstack(v))
    t = np.vstack(t)
    c = np.cross(p[t[:, 1]] - p[t[:, 0]], p[t[:, 2]] - p[t[:, 0]])
    wrong = (c * n[t[:, 0]]).sum(1) < 0
    t[wrong] = t[wrong][:, ::-1]
    # All shapes share one small painted patch.
    uv = np.tile([[.0, .0]], (len(p), 1)) + np.column_stack([np.arange(len(p)) % 7, np.arange(len(p)) % 5]) * .0012
    q = Part(p + n * lift, t, mat, uv, 0, paint=paint or (lambda d: fabric.cloth(d, "silk", 0)), n=n, density=1.0, outline=0.0)
    return surface.fasten(q)


def _refine(poly, step):
    out = []
    for a, b in zip(poly, np.roll(poly, -1, 0)):
        n = max(int(np.ceil(np.linalg.norm(b - a) / step)), 1)
        out += [lerp(a, b, k / n) for k in range(n)]
    return np.array(out)


def disc(x, y, rx, ry=None, n=8):
    a = np.linspace(0, 2 * np.pi, n, endpoint=False)
    return np.column_stack([x + rx * np.cos(a), y + (ry or rx) * np.sin(a)])


def gem(x, y, w, h):
    return [(x - w, y), (x, y - h), (x + w, y), (x, y + h)]


def petal(x, y, length, width, angle, n=5):
    """A pointed leaf from (x, y) in the direction `angle` (degrees; 90 = inward)."""
    t = np.linspace(0, 1, n)
    b = width * np.sin(np.pi * t ** .8)
    q = np.vstack([np.column_stack([t * length, b]), np.column_stack([t[-2:0:-1] * length, -b[-2:0:-1]])])
    a = np.radians(angle)
    return q @ np.array([[np.cos(a), np.sin(a)], [-np.sin(a), np.cos(a)]]) + [x, y]


def curl(x, y, r, width, turns=1.1, start=0, side=1, n=11):
    """A rolling wave as a chain of short quads."""
    a = np.radians(start) + side * np.linspace(0, turns * 2 * np.pi, n)
    k = r * (1 - .75 * np.linspace(0, 1, n))
    c = np.column_stack([x + k * np.cos(a), y + k * np.sin(a)])
    d = np.column_stack([np.cos(a), np.sin(a)]) * (width / 2 * np.linspace(1, .5, n))[:, None]
    return [np.array([c[i] - d[i], c[i] + d[i], c[i + 1] + d[i + 1], c[i + 1] - d[i + 1]]) for i in range(n - 1)]


# --- paint -----------------------------------------------------------------------------------------

def plain(kind="linen", hem=.016, stitched=True, creases=.7):
    """Cloth with a turned hem at its borders."""
    def paint(d):
        out = fabric.cloth(d, kind, creases)
        if hem:
            e = d["edge"]
            out["height"] = out["height"] + .0007 * smoothstep(hem + .001, hem - .001, e)
            fabric.shade(out, .42 * np.exp(-(((e - hem - .001) / .0014) ** 2)))
            if stitched:
                fabric.stitches(out, e, d["along"], hem * .72, .011, .0021)
        return out
    return paint


def ribbon(kind="silk", piping=.0035, ground=1.0):
    """A trim with darker lines along both borders."""
    def paint(d):
        out = fabric.cloth(d, kind, .4)
        out["base"] = out["base"] * ground
        return fabric.shade(out, .55 * np.exp(-(((d["edge"] - piping) / .0011) ** 2)))
    return paint


def hide(d):
    """Belts: leather with a pressed line and stitches."""
    out = fabric.cloth(d, "leather")
    e = d.get("edge")
    if e is not None:
        fabric.shade(out, .6 * np.exp(-(((e - .0050) / .0009) ** 2)))
        out["base"] = out["base"] * (1 + .10 * smoothstep(.003, .0008, e))[:, None]
    return out

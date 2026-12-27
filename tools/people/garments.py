"""Clothes from the surface of the body, and cloth that hangs on springs.

Everything here is evaluated on all nine bodies, so the shapes of a garment are exact and not guessed
from the skin next to it. All lengths in metres, all places in the design pose of the base body."""

import numpy as np

import figure
from figure import COAT_TOP, FEMALE, vertex_normals
from kits import bgeo
from piece import Part
from surface import Anchors, Cutter, around, decimate, loops, sew

unit, smoothstep, lerp, grid_tris = bgeo.unit, bgeo.smoothstep, bgeo.lerp, bgeo.grid_tris


class Zones:
    """What the fields of `shell` may ask about points on the body.

    x, y, z   place; `side` = |x|
    arm, leg  0..1, how much a point belongs to an arm or a leg
    reach     metres along the arm: 0 at the shoulder, about .23 at the elbow, .45 at the wrist
    neck      metres outside of the neck (negative inside)"""

    def __init__(self, fig, v, w):
        self.x, self.y, self.z, self.v = v[:, 0], v[:, 1], v[:, 2], v
        self.side = np.abs(self.x)
        names = [b.name for b in fig.rig.bones[:fig.w.shape[1]]]
        pick = lambda *start: w[:, [j for j, n in enumerate(names) if n.startswith(start)]].sum(1)
        self.arm = np.minimum(pick("upperarm", "lowerarm", "hand", "thumb", "index", "middle", "ring", "pinky"), smoothstep(.105, .135, self.side))
        self.leg = pick("thigh", "calf", "foot", "ball")
        q = np.where(v[:, :1] > 0, v, v * [-1, 1, 1])
        a = fig.p("upperarm_l")
        self.reach = (q - a) @ unit(fig.p("hand_l") - a)
        self.neck = fig.neck_gap(v)


def shell(fig, keep, off=.008, relax=6, drape=0.0, folds=None, triangles=3000, thick=.0025, turn=.014, **kw):
    """Cloth that follows the body, cut out where `keep(zones)` > 0 (metres, for clean edges).

    off      distance to the skin: a number or a function of the zones
    relax    rounds of smoothing; 0 shows the anatomy, 12 hides it
    drape    0..1: how much the trunk hangs straight from its widest places instead of clinging
    folds    function of the zones, extra metres outwards: modelled folds, pleats, puffs
    thick    thickness shown at the borders; `turn` = depth of the inside that can be seen
    kw       for `Part`: mat, paint, density, angle ... The painter gets `edge` and `along`: metres
             from the closest border and along it."""
    base, tri = fig.base, fig.tri
    z = Zones(fig, base.v, base.w)
    lift = off(z) if callable(off) else np.full(len(z.x), float(off))
    if folds is not None:
        lift = lift + folds(z)
    dense = {n: _dense(b, relax, drape, lift) for n, b in fig.bodies.items()}
    field = keep(Zones(fig, dense["base"], base.w))
    live = fig.weight_of("Head") < .5
    pick = (tri[:, 0] >= 0) & (field[tri].max(1) > -.004) & live[tri].any(1)
    t = tri[pick]
    used, inv = np.unique(t, return_inverse=True)
    t = inv.reshape(-1, 3)
    v = dense["base"][used]
    if len(t) > triangles:
        q, qt = decimate(v, t, triangles / len(t))
    else:
        q, qt = v, t
    a = Anchors(q, v, t)
    cut = Cutter(q, qt, np.column_stack([a.mix(field[used])]))
    cut.cut(lambda p, d: d[:, 0], 0, 1, .3)
    used2, t2 = cut.part(1)
    a = Anchors(cut.v[used2], v, t)
    pos = {n: a(d[used], t) for n, d in dense.items()}
    w = a.mix(base.w[used])
    zones = Zones(fig, a.mix(base.v[used]), w)
    return _finish(fig, pos, t2, w, zones, thick, turn, kw)


def _dense(b, relax, drape, lift):
    v = b.clothed(relax)
    n = b.normals(v)
    if drape:
        k = b.p("spine_03")[1]
        low = b.p("thigh_l")[1] - .06
        trunk = b.weight_of("pelvis", "spine") + b.weight_of("thigh") * smoothstep(low - .03, low + .05, v[:, 1])
        trunk = np.clip(trunk, 0, 1) * smoothstep(k + .10, k - .02, v[:, 1])
        r = np.hypot(v[:, 0], v[:, 2] + .012)
        az = np.degrees(np.arctan2(v[:, 0], v[:, 2] + .012))
        far = b.girdle(np.maximum(v[:, 1], low), az)
        grow = np.maximum(np.hypot(far[:, 0], far[:, 2] + .012) - r, 0) * trunk * drape
        v = v + np.column_stack([np.sin(np.radians(az)), 0 * r, np.cos(np.radians(az))]) * grow[:, None]
        m = b._smoother()
        for _ in range(4):
            v = v + trunk[:, None] * .5 * (m @ v - v)
        n = b.normals(v)
    return v + n * lift[:, None]


def _finish(fig, pos, tri, w, zones, thick, turn, kw):
    """Borders with thickness, pattern, weights and shapes."""
    v = pos["base"]
    rims = [r for r in loops(tri) if len(r) > 2]
    lines = [v[r + r[:1]] for r in rims]
    chart, uv = _pattern(fig, v[tri], zones, tri)
    count = len(v)
    extra_t, extra_uv, extra_w, inside = [], [], [], []
    rows = {n: [q] for n, q in pos.items()}
    if thick:
        inward = {}
        for t in tri.tolist():
            for i in range(3):
                for j in range(3):
                    if i != j:
                        inward.setdefault(t[i], []).append(t[j])
        for c, r in enumerate(rims):
            m = len(r)
            for n, q in pos.items():
                nr = vertex_normals(q, tri)
                d = np.array([np.mean(q[inward[i]], 0) - q[i] for i in r])
                e = unit(np.roll(q[r], -1, 0) - np.roll(q[r], 1, 0))
                d = d - (d * e).sum(1, keepdims=True) * e - (d * nr[r]).sum(1, keepdims=True) * nr[r]
                a = q[r] - nr[r] * thick
                rows[n] += [a, a + unit(d) * turn - nr[r] * thick * .3]
            s = np.r_[0, np.cumsum(np.linalg.norm(np.diff(v[r + r[:1]], axis=0), axis=1))]
            for lo, hi, a0, a1 in ((np.array(r), count + np.arange(m), 0, thick), (count + np.arange(m), count + m + np.arange(m), thick, thick + turn)):
                for i in range(m):
                    j = (i + 1) % m
                    extra_t += [[lo[i], hi[i], hi[j]], [lo[i], hi[j], lo[j]]]
                    extra_uv += [[(s[i], a0), (s[i], a1), (s[i + 1], a1)], [(s[i], a0), (s[i + 1], a1), (s[i + 1], a0)]]
                    inside += [c, c]
            extra_w += [w[r], w[r]]
            count += 2 * m
        tri = np.vstack([tri, extra_t])
        uv = np.concatenate([uv, np.array(extra_uv)])
        chart = np.r_[chart, chart.max() + 1 + np.array(inside)]
        w = np.vstack([w, *extra_w])
    pos = {n: np.vstack(q) for n, q in rows.items()}
    return _part(fig, pos, tri, uv, chart, fig.named(w), lines, kw)


def _part(fig, pos, tri, uv, chart, weights, lines, kw):
    src, t, uv, chart = sew(tri, chart, uv)
    kw = dict(kw)
    kw["paint"] = edged(kw.get("paint"), lines)
    q = Part(pos["base"][src], t, kw.pop("mat", "cloth_main"), uv, chart, follow=None, **kw)
    q.w = {b: x[src] for b, x in weights.items()}
    q.morphs = {s: (pos[s] - pos[p])[src] for s, p in fig.parents.items()}
    q.lines = lines
    return q


def edged(paint, lines):
    """Hands the painter `edge` and `along`, measured per texel."""
    if paint is None:
        return None
    if not len(lines):
        return lambda d: paint({**d, "edge": np.full(len(d["pos"]), 1.0), "along": np.zeros(len(d["pos"]))})
    from scipy.spatial import cKDTree
    pts, arc = [], []
    for q in lines:
        s = np.r_[0, np.cumsum(np.linalg.norm(np.diff(q, axis=0), axis=1))]
        x = np.arange(0, s[-1], .001)
        pts.append(np.column_stack([np.interp(x, s, q[:, k]) for k in range(3)])), arc.append(x)
    tree, arc = cKDTree(np.vstack(pts)), np.concatenate(arc)

    def run(d):
        far, i = tree.query(d["pos"])
        return paint({**d, "edge": far.astype(np.float32), "along": arc[i].astype(np.float32)})
    return run


def _pattern(fig, corner, z, tri):
    """Trunk, sleeves and legs, each unrolled around its own axis with the seam behind."""
    c = corner.mean(1)
    side = np.where(c[:, 0] > 0, 1.0, -1.0)
    arm, leg = z.arm[tri].mean(1) > .5, c[:, 1] < fig.p("thigh_l")[1] - .070
    chart = np.zeros(len(tri), int)
    uv = around(corner, [0, 0, -.01], [0, -1.0, 0], [0, 0, 1.0], .14)
    uv[..., 1] -= .6 * np.hypot(corner[..., 0], corner[..., 2] + .02)
    p = fig.p
    for k, s in ((1, 1), (3, -1)):
        m = [s, 1, 1]
        a = arm & (side == s)
        uv[a] = around(corner[a], p("upperarm_l") * m, (p("hand_l") - p("upperarm_l")) * m, [.2 * s, .2, 1.0], .055)
        chart[a] = k
        b = leg & ~arm & (side == s)
        uv[b] = around(corner[b], p("thigh_l") * m, (p("foot_l") - p("thigh_l")) * m, [0, 0, 1.0], .080)
        chart[b] = k + 1
    return chart, uv


# --- grids -----------------------------------------------------------------------------------------

def solid(fig, make, weights, thick=.003, closed=False, lining=True, **kw):
    """Cloth or leather with two sides from `make(body)` -> grid (around, down, 3), seen from outside.

    weights  {bone: ...} or a function of the points on the base body
    closed   the first column follows the last one
    lining   False leaves the inside out where nobody can look at it"""
    grids = {n: np.asarray(make(b), float) for n, b in fig.bodies.items()}
    g = grids["base"]
    nu, nv = g.shape[:2]
    axis = g.mean((0, 1)) * [1, 0, 1]
    n = bgeo.grid_normals(g, closed)
    flip = ((g - axis) * [1, .2, 1] * n).sum() < 0
    outer = grid_tris(nu, nv, flip, closed)
    pos = {}
    for k, q in grids.items():
        m = bgeo.grid_normals(q, closed) * (-1 if flip else 1)
        pos[k] = np.vstack([q.reshape(-1, 3), (q - m * thick).reshape(-1, 3)])
    # Pattern: mean widths across, true lengths down.
    ring = np.concatenate([g, g[:1]]) if closed else g
    down = np.r_[0, np.cumsum(np.linalg.norm(np.diff(g, axis=1), axis=2).mean(0))]
    across = np.r_[0, np.cumsum(np.linalg.norm(np.diff(ring, axis=0), axis=2).mean(1))]
    where = lambda i, j: (across[i], -down[j])
    tris, uv, chart = [], [], []
    N = nu * nv
    cols = nu if closed else nu - 1

    def quad(a, b, c, d, ch):
        """Corners as (vertex, uv) counter-clockwise from outside unless flipped."""
        for t in ((a, b, c), (a, c, d)):
            t = t[::-1] if flip else t
            tris.append([x[0] for x in t]), uv.append([x[1] for x in t]), chart.append(ch)

    # The winding of grid_tris(flip=False) is taken as reference for all sides.
    probe = grid_tris(2, 2, False, False)[0].tolist()
    turned = probe in ([0, 1, 3], [1, 3, 0], [3, 0, 1], [0, 1, 2], [1, 2, 0], [2, 0, 1])
    def face(i, j, base, ch, back):
        i1 = (i + 1) % nu
        q = [(base + i * nv + j, where(i, j)), (base + i * nv + j + 1, where(i, j + 1)), (base + i1 * nv + j + 1, where(i + 1, j + 1)), (base + i1 * nv + j, where(i + 1, j))]
        q = q if turned != back else q[::-1]
        quad(*q, ch)
    for i in range(cols):
        for j in range(nv - 1):
            face(i, j, 0, 0, False)
            if lining:
                face(i, j, N, 1, True)
    lines = []

    def rim(ids, s, ch, back):
        for k in range(len(ids) - 1):
            a, b = ids[k], ids[k + 1]
            q = [(a, (s[k], 0)), (b, (s[k + 1], 0)), (b + N, (s[k + 1], thick)), (a + N, (s[k], thick))]
            quad(*(q[::-1] if turned != back else q), ch)
        lines.append(pos["base"][ids])
    around_ids = np.r_[np.arange(nu), 0] if closed else np.arange(nu)
    rim(around_ids * nv, across, 2, False)
    rim(around_ids * nv + nv - 1, across, 3, True)
    if not closed:
        rim(np.arange(nv), down, 4, True)
        rim((nu - 1) * nv + np.arange(nv), down, 5, False)
    if callable(weights):
        w = weights(g.reshape(-1, 3))
    else:
        w = {b: np.broadcast_to(np.asarray(x, float), (N,)) for b, x in weights.items()}
    w = {b: np.r_[x, x] for b, x in w.items()}
    return _part(fig, pos, np.array(tris), np.array(uv, float), np.array(chart), w, lines, kw)


def skirt(fig, top=1.03, hem=.45, off=.010, flare=.06, folds=11, depth=.020, columns=96, rows=14, opening=None, start=0.0, thick=.003, tilt=0.0, **kw):
    """A skirt or the lower part of a coat on the springs `spring_coat_*`.

    top, hem   heights on the base body; the cloth is fixed to the hips above .945
    flare      how much further out the hem hangs, metres
    folds      number of folds around, `depth` = their amplitude at the hem
    opening    None for a closed skirt, or degrees left open on each side of the front
    tilt       metres the hem drops from front to back"""
    a0 = 180.0 if opening is None else 180.0 - opening
    az = np.linspace(-a0, a0, columns, endpoint=opening is not None)
    # Seen from behind the seam of the grid; an open coat is open in front.
    az = az + 180.0
    s = np.linspace(0, 1, rows)
    A, S = np.meshgrid(az, s, indexing="ij")
    th = np.radians(A)
    # Narrow valleys between broad folds of uneven width, which grow out of the waist.
    p = folds * th + 1.1 * np.sin(2 * th + .4) + .6 * np.sin(3 * th + 2.0)
    wave = 1 - 2 * (.5 + .5 * np.cos(p)) ** 1.8
    wave = wave * (.75 + .25 * np.sin(2 * th + 1.0))

    def make(b):
        k = b.p("pelvis")[1] / FEMALE["pelvis"][1]
        y = (lerp(top, hem, S) - tilt * S * (.5 - .5 * np.cos(th))) * k
        p = b.girdle(np.maximum(y, .80 * k), A, 0.0)
        r = np.hypot(p[..., 0], p[..., 2] + .012)
        r = np.maximum.accumulate(r, axis=1) + off + flare * S ** 1.2 + depth * S ** .7 * wave
        return np.stack([r * np.sin(th), y, -.012 + r * np.cos(th)], -1)

    front = "closed" if opening is None else "open"
    return solid(fig, make, lambda p: skirt_weights(fig, p, front, start), thick, closed=opening is None, **kw)


def skirt_weights(fig, p, front="closed", start=0.0, hold=.055):
    """Trunk above the hinge of the coat, springs below it."""
    swing = fig.coat_weights(p - [0, start, 0], hold, front)
    keep = swing.pop("pelvis")
    body = fig.weights(p, ("pelvis", "spine_01", "spine_02", "spine_03"))
    for b, x in body.items():
        swing[b] = x * keep
    return swing


def cape_weights(fig, p, hold=.06, bones=None):
    """Shoulders above, `spring_cape_*` below. For capes and long shawls behind the back."""
    chains = [c for c in fig.chains if c.startswith("spring_cape")]
    w = fig.chain_weights(p, chains, hold, "spine_03", 1.5)
    keep = np.maximum(w.pop("spine_03"), smoothstep(figure.CAPE_TOP - .06, figure.CAPE_TOP + .01, p[:, 1]))
    w = {b: x * (1 - keep) / np.maximum(sum(w.values()), 1e-9) for b, x in w.items()}
    for b, x in fig.weights(p, bones).items():
        w[b] = w.get(b, 0) + x * keep
    return w


def scarf_weights(fig, p, side, hold=.03):
    """One end of a scarf on the chest. `side`: 0 right, 1 left."""
    w = fig.chain_weights(p, [f"spring_scarf_{side}"], hold, "spine_03")
    keep = w.pop("spine_03")
    for b, x in fig.weights(p).items():
        w[b] = w.get(b, 0) + x * keep
    return w


def belt(fig, y=1.00, height=.035, off=.012, thick=.004, slope=0.0, columns=64, **kw):
    """A closed band around the trunk. `slope`: metres it hangs lower on the left side."""
    az = np.linspace(-180, 180, columns, endpoint=False) + 180.0
    A, S = np.meshgrid(az, np.linspace(.5, -.5, 4), indexing="ij")

    def make(b):
        k = b.p("spine_01")[1] / FEMALE["spine_01"][1]
        h = (y + S * height - slope * np.sin(np.radians(A))) * k
        bones = ("pelvis", "spine", "thigh")
        # One radius for the whole height, so that it does not cut into the cloth.
        r = np.max([np.linalg.norm(b.girdle(h + d, A, off + thick, bones=bones)[..., [0, 2]] + [0, .012], axis=-1) for d in (-height / 2, 0, height / 2)], 0)
        return np.stack([r * np.sin(np.radians(A)), h, -.012 + r * np.cos(np.radians(A))], -1)
    return solid(fig, make, lambda p: fig.weights(p, ("pelvis", "spine_01", "spine_02", "spine_03")), thick, closed=True, **{"mat": "cloth_leather", **kw})


def collar(fig, rows=((0.0, .008), (.22, .012), (.36, .010)), opening=None, thick=.003, columns=48, **kw):
    """A band around the neck. `rows`: (place on the neck 0..1, distance to the skin) from the bottom
    up; a turned collar comes back down. `opening`: None or degrees left open in front."""
    a0 = 180.0 if opening is None else 180.0 - opening
    az = np.linspace(-a0, a0, columns, endpoint=opening is not None) + 180.0
    rows = np.asarray(rows, float)[::-1]
    A, T = np.meshgrid(az, rows[:, 0], indexing="ij")
    O = np.broadcast_to(rows[:, 1], T.shape)
    return solid(fig, lambda b: b.neck(A, T, O), lambda p: fig.weights(p, ("neck_01", "spine_03", "Head", "clavicle_l", "clavicle_r")), thick,
                 closed=opening is None, **kw)

"""The skin, cut into regions that share their border vertices, with a fitted vest and shorts."""

import numpy as np

import fabric
from atlas import fbm
from figure import loft_neck, vertex_normals
from kits import bgeo
from piece import Part, Piece
from surface import Anchors, Cutter, around, decimate, flat, loops, sew

unit, smoothstep, lerp = bgeo.unit, bgeo.smoothstep, bgeo.lerp
BUDGET = (2300, 760, 4800)     # triangles of hands, feet and the rest
CLOTH = .0024           # thickness of the vest and shorts
SKIN = .945             # brightness of plain skin in the texture, shared with the face
LABELS = dict(trunk=0, neck=1, belly=2, hips=3, thigh=4, calf=5, foot=6, arm=7, lower=8, hand=9, vest=10, drop=11, gone=12, knee=13)
REGION = {"neck": ("neck",), "chest": ("trunk", "vest"), "belly": ("belly",), "hips": ("hips",), "upper_arms": ("arm",), "lower_arms": ("lower",),
          "hands": ("hand",), "thighs": ("thigh",), "knees": ("knee",), "calves": ("calf",), "feet": ("foot",)}
WOVEN = ("vest", "belly", "hips")
WAIST_RING, HIP_RING, LEG_RING, KNEE_RING, SHIN_RING, ANKLE_RING = 1.150, .985, .800, .462, .360, .098


def build(fig):
    base = fig.base
    tri = base.tri
    dense = {n: b.modest(None) for n, b in fig.bodies.items()}
    v = dense["base"]
    keep = (fig.neck_gap(v, -.012) > 0)[tri].any(1)
    v2, t2 = _coarse(fig, v, _component(tri[keep], base.weight_of("pelvis").argmax()))
    a = Anchors(v2, v, tri)
    weights = a.mix(base.w)
    cut = Cutter(v2, t2, weights)
    _rings(fig, cut)
    # Every final vertex hangs from the dense skin of all bodies.
    a = Anchors(cut.v, v, tri)
    at = {n: a(d, tri) for n, d in dense.items()}
    w = cut.data
    w = w / w.sum(1, keepdims=True)
    normal = vertex_normals(cut.v, cut.tri)
    return [_region(fig, name, cut, at, w, normal) for name in REGION]


def _component(tri, seed):
    """Triangles connected to the vertex `seed`."""
    from scipy.sparse import coo_matrix
    from scipy.sparse.csgraph import connected_components
    n = tri.max() + 1
    a = coo_matrix((np.ones(2 * len(tri)), (np.r_[tri[:, 0], tri[:, 1]], np.r_[tri[:, 1], tri[:, 2]])), (n, n))
    part = connected_components(a, directed=False)[1]
    return tri[part[tri[:, 0]] == part[seed]]


def _coarse(fig, v, tri):
    """Fewer triangles, spent where the eye looks: hands in front of the feet and of everything else."""
    used, inv = np.unique(tri, return_inverse=True)
    v, tri = v[used], inv.reshape(-1, 3)
    kinds = np.stack([fig.weight_of("hand", "thumb", "index", "middle", "ring", "pinky"), fig.weight_of("ball", "foot")], 1)[used]
    kinds = np.column_stack([kinds, 1 - kinds.sum(1)])
    for k, budget in enumerate(BUDGET):
        own = (kinds[tri].mean(1).argmax(1) == k).sum()
        q, t = decimate(v, tri, (len(tri) - own + budget) / len(tri), kinds[:, k])
        # Carry the kinds over to the vertices that are left.
        kinds = Anchors(q, v, tri).mix(kinds)
        v, tri = q, t
    return v, tri


def _rings(fig, cut):
    names = [b.name for b in fig.rig.bones[:fig.w.shape[1]]]
    pick = lambda d, *start: d[:, [j for j, n in enumerate(names) if n.startswith(start)]].sum(1)
    p, L = fig.p, LABELS
    arm = ("upperarm", "lowerarm", "hand", "thumb", "index", "middle", "ring", "pinky")
    cut.cut(lambda v, d: np.minimum(pick(d, *arm) - .60, 6 * (np.abs(v[:, 0]) - .124)), L["trunk"], L["arm"])

    def limb(a, b, extra):
        """Metres past the joint `b` along the limb of either side."""
        def f(v, d):
            q = np.where(v[:, :1] > 0, v, v * [-1, 1, 1])
            x = unit(p(b) - p(a))
            return (q - p(b)) @ x - extra
        return f

    cut.cut(limb("upperarm_l", "lowerarm_l", .012), L["arm"], L["lower"])
    cut.cut(limb("lowerarm_l", "hand_l", -.006), L["lower"], L["hand"])
    cut.cut(lambda v, d: -fig.neck_gap(v, .010), L["trunk"], L["neck"])
    cut.cut(lambda v, d: -fig.neck_gap(v), L["neck"], L["gone"])
    cut.cut(lambda v, d: WAIST_RING - v[:, 1], L["trunk"], L["belly"])
    cut.cut(lambda v, d: HIP_RING - v[:, 1], L["belly"], L["hips"])
    cut.cut(lambda v, d: LEG_RING - v[:, 1], L["hips"], L["thigh"])
    cut.cut(lambda v, d: KNEE_RING - v[:, 1], L["thigh"], L["knee"])
    cut.cut(lambda v, d: SHIN_RING - v[:, 1], L["knee"], L["calf"])
    cut.cut(lambda v, d: ANKLE_RING - v[:, 1], L["calf"], L["foot"])

    # Vest: inside the armholes and below the neckline.
    hole = lambda v, d: .118 + .070 * smoothstep(1.310, 1.200, v[:, 1]) - np.abs(v[:, 0])
    line = lambda v, d: lerp(1.330, 1.292, smoothstep(-.03, .03, v[:, 2])) + 15.0 * v[:, 0] ** 2 - v[:, 1]
    cut.cut(hole, L["trunk"], L["drop"], .3)
    cut.cut(line, L["drop"], L["vest"], .3)
    cut.label[cut.label == L["drop"]] = L["trunk"]


def _region(fig, name, cut, at, w, normal):
    parts, hem = [], None
    for mat in ("skin", "cloth"):
        labels = [LABELS[k] for k in REGION[name] if (k in WOVEN) == (mat == "cloth")]
        if not labels:
            continue
        used, t = cut.part(*labels)
        if not len(t):
            continue
        pos = {n: q[used].copy() for n, q in at.items()}
        ww = w[used]
        if mat == "cloth":
            pos = {n: q[used] + vertex_normals(q, cut.tri)[used] * CLOTH for n, q in at.items()}
            # The hem steps down to the skin wherever the cloth ends.
            ring = _hem(cut, used, t)
            if len(ring):
                k = np.arange(len(used), len(used) + len(ring))
                new = dict(zip(ring, k))
                pos = {n: np.vstack([q, at[n][used[ring]] - vertex_normals(at[n], cut.tri)[used[ring]] * .0006]) for n, q in pos.items()}
                ww = np.vstack([ww, ww[ring]])
                extra, hem, u = [], [], 0.0
                for a, b in _hem_edges(cut, used, t):
                    e = u + np.linalg.norm(cut.v[used[a]] - cut.v[used[b]])
                    extra += [[a, new[b], b], [a, new[a], new[b]]]
                    hem += [[(u, .004), (e, 0), (e, .004)], [(u, .004), (u, 0), (e, 0)]]
                    u = e
                t = np.vstack([t, extra])
        if name == "neck":
            pos, ww, t = _throat(fig, pos, ww, t)
            skin_n = vertex_normals(pos["base"], t)
            # The lower border is shared with the chest.
            low = fig.neck_gap(pos["base"][:len(used)], .009) > 0
            skin_n[:len(used)][low] = normal[used][low]
        else:
            skin_n = normal[used]
        parts.append(_pattern(fig, name, mat, pos, ww, t, skin_n if mat == "skin" else None, hem if mat == "cloth" else None))
    return Piece(f"skin:{name}", parts)


def _hem_edges(cut, used, t):
    """Open edges of the cloth that border on bare skin."""
    woven = np.isin(cut.label, [LABELS[k] for k in WOVEN])
    bare = set(np.unique(cut.tri[~woven]).tolist())
    out = []
    for loop in loops(t):
        for a, b in zip(loop, loop[1:] + loop[:1]):
            if used[a] in bare and used[b] in bare:
                out.append((a, b))
    return out


def _hem(cut, used, t):
    return np.unique([i for e in _hem_edges(cut, used, t) for i in e]).astype(int)


def _throat(fig, pos, w, t):
    """Continues the neck into the head: from the cut to an ellipse inside the skull."""
    rim = max(loops(t), key=lambda q: pos["base"][q][:, 1].mean())
    n0, m = len(w), len(rim)
    names = [b.name for b in fig.rig.bones[:w.shape[1]]]
    tris, steps = [], (.15, .3, .45, .6, .8, 1.0)
    for n, q in pos.items():
        ring = q[rim]
        pos[n] = np.vstack([q] + [loft_neck(fig.bodies[n], ring, np.full((m, 1), k)) for k in steps])
    rows = [np.array(rim)] + [n0 + m * k + np.arange(m) for k in range(len(steps))]
    for a, b in zip(rows, rows[1:]):
        for i in range(m):
            j = (i + 1) % m
            tris += [[a[i], b[j], a[j]], [a[i], b[i], b[j]]]
    ww = [w]
    for level in steps:
        k = w[rim] * (1 - level)
        k[:, names.index("Head")] += level * w[rim].sum(1)
        ww.append(k)
    return pos, np.vstack(ww), np.vstack([t, tris])


def _pattern(fig, name, mat, pos, w, t, normals, hem):
    v = pos["base"]
    c = v[t].mean(1)
    left = np.where(c[:, 0] > 0, 0, 1)
    flip = np.where(left[:, None] == 1, [[-1.0, 1, 1]], [[1.0, 1, 1]])
    corner = v[t] * flip[:, None]       # Both limbs use the pattern of the left one.
    p = fig.p
    n = np.cross(corner[:, 1] - corner[:, 0], corner[:, 2] - corner[:, 0]) * np.where(left == 1, -1, 1)[:, None]
    density = 1.0
    if name in ("chest", "belly", "hips", "neck"):
        corner, left = v[t], np.zeros(len(t), int)
        uv = around(corner, [0, 0, -.01], [0, -1.0, 0], [0, 0, 1.0], .055 if name == "neck" else .13)
        if name == "chest":
            # Shoulders lie almost flat: unroll them outwards.
            uv[..., 1] -= .9 * np.hypot(corner[..., 0], corner[..., 2] + .02)
        if name == "hips":
            # Below the crotch every leg has its own chart, or the inner sides would lie on the outer ones.
            for k, s in enumerate((1, -1), 1):
                leg = (c[:, 1] < p("thigh_l")[1] - .070) & (c[:, 0] * s > 0)
                uv[leg] = around(corner[leg], p("thigh_l") * [s, 1, 1], [0, -1.0, 0], [0, 0, 1.0], .085)
                left[leg] = k
    elif name in ("upper_arms", "lower_arms"):
        uv = around(corner, p("upperarm_l"), p("hand_l") - p("upperarm_l"), [1.0, .2, -.2], .045)
    elif name in ("thighs", "knees", "calves"):
        uv = around(corner, p("thigh_l"), p("foot_l") - p("thigh_l"), [.6, 0, 1.0], .065)
    elif name == "hands":
        palm = fig.posed["hand_l"][:3, 0]
        down = unit(p("hand_l") - p("lowerarm_l"))
        uv = flat(corner, np.cross(palm, down), -down)
        left = (n @ palm > 0).astype(int)
        density = 1.8
    else:
        left = (unit(n)[:, 1] < -.35).astype(int)
        uv = flat(corner, [1.0, 0, 0], [0, 0, 1.0])
        side = left == 0
        # The instep is steep: unroll its height as well.
        uv[side, :, 0] += .55 * np.where(corner[side][..., 0] > p("foot_l")[0], 1, -1) * (.05 - corner[side][..., 1])
        density = 1.3
    # Limbs of both sides lie on top of each other in the atlas.
    limb = name not in ("chest", "belly", "hips", "neck")
    chart = left if name in ("hands", "feet", "hips") else np.zeros(len(t), int)
    if hem:
        # The step of the hem is a strip of its own.
        uv[-len(hem):] = hem
        chart[-len(hem):] = chart.max() + 1
    src, tri, uv, chart = sew(t, chart, uv)
    q = Part(v[src], tri, "skin_body" if mat == "skin" else "cloth_main", uv, chart, paint=(lambda d: _skin(fig, d, name)) if mat == "skin" else _knit,
             angle=180 if mat == "skin" else 60, density=density, outline=.75, n=None if normals is None else normals[src])
    q.w = fig.named(w[src])
    q.morphs = {s: (pos[s] - pos[p_])[src] for s, p_ in fig.parents.items()}
    # Painted once for both sides, in the place of the left one.
    q.attrs["flip"] = np.where(q.v[:, 0] < 0, -1.0, 1.0) if limb else np.ones(len(q.v))
    return q


# --- painting --------------------------------------------------------------------------------------

def _knit(d):
    """Plain fine knit, almost white."""
    f = fabric.cloth(d, "knit", creases=.25)
    f["base"] = f["base"] * .97
    return f


def _skin(fig, d, name):
    k = np.sign(d["flip"])[:, None] * [1, 0, 0] + [0, 1, 1]
    p, n = d["pos"] * k, d["nrm"] * k
    c = np.full((len(p), 3), SKIN, np.float32)
    spot = lambda q, r: np.exp(-((np.linalg.norm(p - np.asarray(q), axis=1) / r) ** 2))
    def tint(rgb, a):
        c[:] = c * (1 + (np.asarray(rgb, np.float32) - 1) * np.clip(a, 0, 1)[:, None])
    rose = (1.0, .88, .86)
    warm = (.90, .78, .75)
    j = fig.p
    at = lambda b, o: j(b) + np.asarray(o)
    tint(rose, .55 * spot(at("lowerarm_l", (.012, 0, -.03)), .035))
    tint(rose, .50 * spot(at("calf_l", (0, .005, .05)), .045))
    tint(rose, .30 * spot(at("upperarm_l", (.03, .02, .01)), .05))
    tint(warm, .30 * np.clip(1 - d["ao"], 0, 1) ** .8)
    if name in ("chest", "neck"):
        # Collarbones and the hollow between them, drawn as soft lines.
        a, b = np.array([.016, 1.344, .0]), np.array([.120, 1.366, .0])
        x = np.abs(p[:, 0])
        line = lerp(a[1], b[1], np.clip((x - a[0]) / (b[0] - a[0]), 0, 1)) - .004 * np.sin(np.pi * np.clip((x - .016) / .1, 0, 1))
        k = np.exp(-(((p[:, 1] - line) / .0045) ** 2)) * smoothstep(.012, .03, x) * smoothstep(.135, .09, x) * (n[:, 2] > .1)
        tint(warm, .42 * k)
    if name == "neck":
        k = p - j("neck_01")
        tint((.88, .76, .73), .62 * smoothstep(.030, .068, k[:, 1]) * smoothstep(-.01, .05, k[:, 2]))
    if name == "hands":
        palm = fig.posed["hand_l"][:3, 0]
        tint((1.0, .93, .90), .8 * smoothstep(-.1, .5, n @ palm))
        for f in ("thumb", "index", "middle", "ring", "pinky"):
            for k in (1, 2, 3):
                tint(rose, .32 * spot(j(f"{f}_0{k}_l") - palm * .006, .0085))
            a, b = j(f"{f}_03_l"), j(f"{f}_04_leaf_l")
            tint(rose, .55 * spot(b, .013))
            along = unit(b - a)
            # The thumb nail looks sideways.
            back = unit(-palm - (-palm @ along) * along) if f != "thumb" else _thumb_back(fig, along)
            side = np.cross(along, back)
            q = p - lerp(a, b, .74)
            size = .0052 if f == "thumb" else .0043
            r = np.sqrt(((q @ along) / (size * 1.45)) ** 2 + ((q @ side) / size) ** 2 + 1e-9)
            up = smoothstep(.0, .25, n @ back) * (np.abs(q @ back) < .012) * (np.linalg.norm(q, axis=1) < .02)
            nail = np.clip((1 - r) * 6, 0, 1) * up
            c[:] = c + (np.array([1.0, .93, .91]) - c) * nail[:, None]
            tint((.72, .52, .50), .75 * np.exp(-(((r - 1.02) / .10) ** 2)) * up)
    if name == "feet":
        tint(rose, .5 * smoothstep(.10, .13, p[:, 2]) + .5 * spot((.086, .02, -.075), .04))
        tint(warm, .5 * smoothstep(-.3, -.9, n[:, 1]) * (p[:, 1] < .03))
    c *= (.992 + .016 * fbm(p, 60, 2, 3))[:, None]
    return {"base": c}


def _thumb_back(fig, along):
    m = fig.posed["thumb_03_l"][:3, :3]
    palm = fig.posed["hand_l"][:3, 0]
    # Out of the axes of the bone, the one that points away from palm and fingers.
    away = unit(-palm + .9 * unit(fig.p("thumb_03_l") - fig.p("middle_01_l")))
    axes = [s * m[:, k] for k in range(3) for s in (1, -1)]
    best = max(axes, key=lambda x: x @ away - 2 * abs(x @ along))
    return unit(best - (best @ along) * along)

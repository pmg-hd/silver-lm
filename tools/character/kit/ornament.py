"""Reusable jewellery and wing motifs."""

import numpy as np

from .geo import (
    Part,
    curve,
    feather_width,
    frame_plate,
    gem,
    grid_tris,
    join,
    leaf,
    lerp,
    resample,
    rhombus,
    sweep,
    tube_profile,
    unit,
)


def diamond_mount(w, h, height=0.006, rim=0.72, pinch=0.0, gold=None, silver=None, crystal=True, inner_ring=True):
    """Diamond bezel in local xy facing +Z: gold rim, silver step and faceted crystal."""
    o = rhombus(w, h, pinch)
    parts = [frame_plate(o, rim, height, rect=gold)]
    if inner_ring:
        parts.append(frame_plate(o * rim, 0.80, height * 0.75, rect=silver))
        k = rim * 0.80
    else:
        k = rim
    if crystal:
        g = gem(rhombus(w * k * 1.02, h * k * 1.02), height * 1.25, table=0.40)
        parts.append(g)
    return parts


def wing(feathers, root, along, up, normal, thick=0.0018, rect=None, layer_gap=0.0016, mat="metal_armor", curl=0.12, nseg=7):
    """Fan of feathers. `feathers`: (angle deg from `along` towards `up`, length, width, bend[, start]).

    Later feathers are drawn above earlier ones.
    """
    root = np.asarray(root, float)
    a, n = unit(along), unit(normal)
    b = unit(np.asarray(up, float) - (np.asarray(up, float) @ a) * a)
    parts = []
    for i, f in enumerate(feathers):
        ang, length, width, bend = f[:4]
        start = f[4] if len(f) > 4 else 0.0
        t = np.radians(ang)
        d = a * np.cos(t) + b * np.sin(t)
        s = -a * np.sin(t) + b * np.cos(t)
        k = np.linspace(0, 1, nseg + 1)
        sp = root + d * (start + k * length)[:, None] + s * (bend * length * k ** 2)[:, None] + n * (layer_gap * i)
        parts.append(leaf(sp, n, feather_width(width), thick, nseg=nseg, ridge=0.6, curl=curl, rect=rect, mat=mat))
    return parts


def chain(points, link=0.0075, wire=0.0011, rect=None, up=(0, 0, 1)):
    """Alternating oval links along a polyline."""
    p = np.asarray(points, float)
    length = np.linalg.norm(np.diff(p, axis=0), axis=1).sum()
    n = max(2, int(round(length / (link * 0.78))))
    q = resample(p, n + 1)
    parts = []
    a = np.linspace(0, 2 * np.pi, 7, endpoint=False)
    for i in range(n):
        c, d = (q[i] + q[i + 1]) / 2, unit(q[i + 1] - q[i])
        u = np.asarray(up, float)
        s = unit(np.cross(d, u))
        w = unit(np.cross(s, d))
        if i % 2:
            s, w = unit(s * 0.35 + w), unit(w * 0.35 - s)
        ring = c + np.outer(np.cos(a), d) * link * 0.55 + np.outer(np.sin(a), s) * link * 0.32
        parts.append(sweep(ring, np.broadcast_to(w, ring.shape), tube_profile(wire, 3), closed=True, rect=rect, uv=(0.5, 0.5), angle=80, outline=0.35))
    return join(parts)


def blade(points, normals, width, thick, rect=None, mat="metal_armor", root=0.42, belly=0.42, outline=0.75):
    """Clean feather: two flat facets that meet on a midrib, narrow quill, full belly and a sharp tip."""
    p = np.asarray(points, float)
    s = np.linspace(0, 1, len(p))
    n = np.broadcast_to(np.asarray(normals, float), p.shape)
    tan = unit(np.gradient(p, axis=0))
    side = unit(np.cross(n, tan))
    n = unit(np.cross(tan, side))
    f = curve([0, belly * 0.5, belly, lerp(belly, 1, 0.45), lerp(belly, 1, 0.78), 1.0], [root, lerp(root, 1, 0.66), 1.0, 0.80, 0.42, 0.0])
    half = np.maximum(f(s), 0.0) * width / 2
    x = np.array([-1.0, 0.0, 1.0])
    up = np.array([0.0, 1.0, 0.0])
    rise = thick * np.minimum(1, half / half.max() * 1.6)
    top = p[:, None] + side[:, None] * (x[None, :, None] * half[:, None, None]) + n[:, None] * (up[None, :, None] * rise[:, None, None])
    low = p - n * (0.6 * rise)[:, None]
    m = len(p)
    u, v = np.meshgrid(s, [0.0, 0.5, 1.0], indexing="ij")
    a = Part(top.reshape(-1, 3), grid_tris(m, 3), np.stack([u, v], -1).reshape(-1, 2), mat=mat, angle=14.0, rect=rect, outline=outline)
    g = np.stack([top[:, 0], low, top[:, 2]], 1)
    b = Part(g.reshape(-1, 3), grid_tris(m, 3, True), np.stack([u, v], -1).reshape(-1, 2), mat=mat, angle=14.0, rect=rect, outline=outline)
    q = join([a, b])
    if (np.cross(a.v[a.tri[:, 1]] - a.v[a.tri[:, 0]], a.v[a.tri[:, 2]] - a.v[a.tri[:, 0]]).sum(0) @ n.sum(0)) < 0:
        q.tri = q.tri[:, ::-1]
    return q


def open_link(w, h, wire, rect=None, stone=False):
    """Slender rhombic link of a chain in local xy facing +Z, optionally holding a small crystal."""
    o = rhombus(w, h)
    p = np.column_stack([o, np.zeros(4)])
    parts = [sweep(p, np.broadcast_to([0, 0, 1.0], p.shape), [(-wire, -wire * 0.6), (0, wire), (wire, -wire * 0.6)], closed=True, rect=rect, uv=(0.5, 0.5), angle=40, outline=0.45)]
    if stone:
        parts.append(gem(o * 0.62, wire * 1.4, table=0.35))
    return parts


def paint_blade(c):
    """Feather face: u from quill to tip, v across. A fine midrib and thin ink along both borders."""
    m = c.h / 2
    c.layer("silver_edge").fill(1.0)
    c.stroke([(0.0, m), (c.w, m)], c.h * 0.045, "groove", 0, (0.0, 0.5), 0.55)
    for y in (0.0, c.h):
        c.stroke([(0, y), (c.w, y)], c.h * 0.13, "dark", 0, strength=0.75)

"""Swept, tapered locks for Aurelia's named residents, in bind space."""
import numpy as np

from iria import TAU, HEAD, HAIR, Z, curve, unit


def sweep(points, radii, count):
    """Fair position and thickness together, then space the rings by arc length."""
    r = np.atleast_1d(radii)
    p = np.c_[points, np.interp(np.linspace(0, 1, len(points)), np.linspace(0, 1, len(r)), r)]
    # Insert midpoints before rounding. This keeps the part and the tip in
    # place and allows a tight curl without a kink at each control point.
    dense = curve(p, 2*len(p)-1)
    for _ in range(2):
        dense[1:-1] = (dense[:-2] + 2*dense[1:-1] + dense[2:])*.25
    path = curve(dense, 4*count)
    length = np.r_[0., np.cumsum(np.linalg.norm(np.diff(path[:,:3], axis=0), axis=1))]
    samples = np.linspace(0, length[-1], count)
    x,y,z,r = (np.interp(samples, length, col) for col in path.T)
    return np.c_[x,y,z], np.maximum(r, .0001)


def lock(tailor, points, radii, bind=HEAD, width=1.3, axis=Z, count=22, sides=8,
         ink=.31, shade=0., silver=0.):
    """Orient the ridge toward the viewer at the root, carry it through the curl."""
    path, radius = sweep(points, radii, count)
    tangent = unit(np.gradient(path, axis=0))
    normal = np.asarray(axis, float)
    start = np.cross(tangent[0], normal)
    if np.linalg.norm(start) < .05:
        start = np.cross(tangent[0], np.eye(3)[np.argmin(abs(tangent[0]))])
    u = [unit(start)]
    # Parallel transport avoids the half-turn produced by a fixed reference
    # axis when a strand sweeps from forehead to ear and points into the nape.
    for prev, t in zip(tangent, tangent[1:]):
        bisector = prev+t
        u.append(unit(u[-1]-bisector*np.dot(t,u[-1])/max(1+np.dot(prev,t), .001)))
    u = np.array(u)
    v = np.cross(tangent,u)
    a = np.arange(sides)*TAU/sides
    cross = width*u[:,None]*np.cos(a)[None,:,None] + v[:,None]*np.sin(a)[None,:,None]
    tailor.sheet(HAIR, path[:,None]+radius[:,None,None]*cross, bind, ink, shade=shade, silver=silver)

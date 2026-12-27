"""The head as a surface and as a set of deformations.

Everything here is written in *face space*, the space of the head of Silver (tools/character):
metres, chin at y = 1.455, crown at y = 1.709. `to_design` places it on the skeleton. The shapes of
the face are displacement fields, so skin, eyes, hair, hats and glasses can all follow them."""

import numpy as np

from kits import bgeo

curve, lerp, smoothstep, unit = bgeo.curve, bgeo.lerp, bgeo.smoothstep, bgeo.unit

HEAD = np.array([0.0, 1.489, -0.015])       # joint of the head in face space
SCALE = 1.0
MALE_SCALE = 1.025
CENTER = np.array([0.0, 1.560, 0.0])
EYE = np.array([0.0462, 1.5568])
MOUTH_Y = 1.4965

FACE_SHAPES = ("face_round", "face_long", "face_square", "face_sharp", "cheeks", "jaw", "eyes_big", "eyes_narrow", "eyes_up", "eyes_down",
               "eyes_apart", "nose_big", "nose_long", "lips_full", "mouth_wide", "brow_low")

# --- profile (y, value) ---------------------------------------------------------------------------
_front = curve([1.440, 1.4550, 1.460, 1.468, 1.478, 1.490, 1.505, 1.520, 1.540, 1.560, 1.580, 1.600, 1.622, 1.643, 1.665, 1.685, 1.699, 1.7058, 1.709],
               [0.056, 0.0770, 0.0845, 0.0880, 0.0905, 0.0945, 0.0980, 0.0985, 0.0985, 0.0988, 0.0988, 0.0978, 0.0938, 0.0862, 0.0735, 0.0555, 0.0345, 0.0185, 0.0010])
# Widest at the temples; the cheeks taper to a small round chin.
_width = curve([1.440, 1.4540, 1.4560, 1.4595, 1.4640, 1.4720, 1.4805, 1.4870, 1.4940, 1.5050, 1.5210, 1.5350, 1.5550, 1.580, 1.600, 1.632, 1.6585, 1.681, 1.697, 1.7055, 1.709],
               [0.0044, 0.0088, 0.0123, 0.0168, 0.0220, 0.0318, 0.0414, 0.0478, 0.0538, 0.0608, 0.0673, 0.0711, 0.0746, 0.0768, 0.0770, 0.0738, 0.0676, 0.0552, 0.0372, 0.0200, 0.0010])
_back = curve([1.440, 1.500, 1.550, 1.600, 1.643, 1.672, 1.694, 1.705, 1.709], [0.050, 0.064, 0.087, 0.098, 0.092, 0.074, 0.046, 0.022, 0.001])
_zc = curve([1.440, 1.470, 1.495, 1.530, 1.60], [0.052, 0.040, 0.022, 0.012, 0.008])
_pf = curve([1.440, 1.475, 1.500, 1.540, 1.580, 1.640], [2.30, 2.40, 2.38, 2.35, 2.35, 2.10])


def _g(u, s):
    return np.exp(-0.5 * (u / s) ** 2)


def _bumps(x, y, detail):
    """Forward displacement of the features."""
    ax = np.abs(x)
    nose_v = np.where(y > 1.5225, np.clip(1 - (y - 1.5225) / 0.034, 0, 1) ** 1.45, np.clip(1 - (1.5225 - y) / 0.0140, 0, 1) ** 0.9)
    nose_w = 0.0042 + 0.0038 * smoothstep(1.545, 1.519, y)
    b = 0.0170 * nose_v * np.exp(-((ax / nose_w) ** 1.6) * 0.5) * (0.30 + 0.70 * detail)
    b = b + detail * (0.0015 * _g(y - 1.5003, 0.0024) * _g(x, 0.0085) - 0.0008 * _g(y - 1.4965, 0.0020) * _g(x, 0.012)
                      + 0.0014 * _g(y - 1.4922, 0.0030) * _g(x, 0.0085) - 0.0012 * _g(y - 1.4845, 0.0035) * _g(x, 0.010))
    b = b + 0.0020 * _g(y - 1.470, 0.008) * _g(x, 0.013)
    b = b - detail * 0.0034 * _g(ax - 0.044, 0.016) * _g(y - 1.557, 0.011)
    return b + 0.0022 * _g(ax - 0.040, 0.017) * _g(y - 1.520, 0.014)


def field(p, detail=1.0):
    """Implicit head: negative inside. `detail` = 0 leaves the features out."""
    x, y, z = p[..., 0], p[..., 1], p[..., 2]
    yy = np.clip(y, 1.441, 1.7085)
    zc = _zc(yy)
    f = np.where(z > zc, _front(yy) - zc, _back(yy) + zc)
    zz = z - np.where(z > 0.02, _bumps(x, y, detail), 0.0)
    q = np.where(z > zc, _pf(yy), 2.2)
    s = ((np.abs(x) / _width(yy)) ** q + (np.abs(zz - zc) / np.maximum(f, 1e-4)) ** q) ** (1 / q)
    side = np.maximum((s - 1) * 0.06, y - 1.7085)
    # Underside of the jaw, rising from the chin to the ears.
    jaw = 1.4548 + 0.30 * np.clip(0.080 - z, 0, 0.2) + 1.0 * x ** 2
    k = lerp(0.0075, 0.018, smoothstep(0.04, -0.02, z))
    h = np.clip(0.5 + 0.5 * (side - (jaw - y)) / k, 0, 1)
    return lerp(jaw - y, side, h) + k * h * (1 - h)


def cast(origin, d, detail=1.0, far=0.19):
    """Distance along rays that start inside (bisection, vectorised)."""
    lo, hi = np.zeros(d.shape[:-1]), np.full(d.shape[:-1], far)
    for _ in range(34):
        m = (lo + hi) / 2
        inside = field(origin + d * m[..., None], detail) < 0
        lo, hi = np.where(inside, m, lo), np.where(inside, hi, m)
    return (lo + hi) / 2


def face_point(x, y, detail=1.0):
    """Surface point seen from the front at (x, y)."""
    x, y = np.broadcast_arrays(np.asarray(x, float), np.asarray(y, float))
    o = np.stack([x, y, np.full(x.shape, 0.012)], -1)
    d = np.zeros_like(o)
    d[..., 2] = 1
    return o + d * cast(o, d, detail)[..., None]


def temple(x, y, detail=1.0):
    """Like `face_point`, but past the edge of the face it continues backwards over the temple."""
    x, y = np.broadcast_arrays(np.asarray(x, float), np.asarray(y, float))
    edge = 0.94 * _width(np.clip(y, 1.441, 1.7085))
    inner = np.clip(x, -edge, edge)
    p = face_point(inner, y, detail)
    p[..., 2] -= 1.1 * np.abs(x - inner)
    p[..., 0] = x
    return p


def normal(p, detail=1.0, h=0.0012):
    return unit(np.stack([field(p + h * np.eye(3)[k], detail) - field(p - h * np.eye(3)[k], detail) for k in range(3)], -1))


def shading_normal(p):
    """Cel shading wants a calmer surface than the silhouette."""
    return unit(0.30 * normal(p, 1.0, 0.0015) + 0.70 * normal(p, 0.0, 0.006))


def around(azimuth, elevation, off=0.0):
    """Point and normal of the bare skull by azimuth (degrees, 0 = face, 90 = left ear) and elevation
    seen from `CENTER`, lifted by `off` metres. Face space."""
    a, e = np.broadcast_arrays(np.radians(np.asarray(azimuth, float)), np.radians(np.asarray(elevation, float)))
    d = np.stack([np.sin(a) * np.cos(e), np.sin(e), np.cos(a) * np.cos(e)], -1)
    p = CENTER + d * cast(CENTER, d, 0.0)[..., None]
    n = normal(p, 0.0, 0.004)
    return p + n * np.broadcast_to(np.asarray(off, float), p.shape[:-1])[..., None], n


# --- shapes ----------------------------------------------------------------------------------------

def _outline(name, x, y, z):
    """Fields that change the outline of the head; hair and hats follow them too."""
    front = smoothstep(-0.075, 0.015, z)
    low = smoothstep(1.505, 1.460, y)
    ax = np.abs(x)
    o = np.zeros_like(x)
    if name == "face_round":
        return x * front * (0.105 * _g(y - 1.490, 0.022) + 0.022 * _g(y - 1.53, 0.03)), 0.0060 * low, -0.0015 * low * front
    if name == "face_long":
        return -x * 0.055 * _g(y - 1.52, 0.05), -0.0125 * smoothstep(1.545, 1.462, y) + 0.004 * smoothstep(1.57, 1.68, y), o
    if name == "face_square":
        return x * front * (0.15 * _g(y - 1.470, 0.012) + 0.07 * _g(y - 1.492, 0.018)), 0.0008 * low, o
    if name == "face_sharp":
        return -x * front * (0.095 * _g(y - 1.482, 0.021) + 0.03 * _g(y - 1.52, 0.02)), -0.0050 * low, 0.0010 * low * front
    if name == "cheeks":
        return x * front * 0.060 * _g(y - 1.512, 0.017), o, 0.0045 * _g(ax - 0.046, 0.017) * _g(y - 1.514, 0.014) * front
    if name == "jaw":
        return x * front * 0.060 * _g(y - 1.476, 0.018), -0.0055 * low, 0.0050 * low * front
    if name == "jowls":
        return x * front * 0.085 * _g(y - 1.477, 0.013), -0.0022 * _g(ax - 0.036, 0.015) * _g(y - 1.475, 0.014) * front, o
    if name == "double_chin":
        under = smoothstep(1.480, 1.455, y) * smoothstep(-0.02, 0.05, z)
        return o, -0.0050 * under * smoothstep(0.085, 0.055, z), 0.002 * under
    return o, o, o


def _features(name, x, y, z, kind):
    """Fields of eyes, nose, mouth and brows, in the frontal plane. `kind` says what is being moved."""
    ax, sx = np.abs(x), np.sign(x)
    o = np.zeros_like(x)
    front = smoothstep(0.0, 0.03, z)
    ex, ey = ax - EYE[0], y - EYE[1]
    if name.startswith("eye"):
        if kind == "brow":
            m = 0.65 + o
        elif kind in ("lash", "iris"):
            m = 1.0 + o
        else:
            m = smoothstep(1.60, 1.0, np.hypot(ex / 0.0275, ey / 0.0230)) * front
        kx = ky = slope = shift = 0.0
        if name == "eyes_big":
            kx, ky = 0.100, 0.205
        elif name == "eyes_narrow":
            kx, ky = 0.030, -0.30
        elif name == "eyes_up":
            slope = 0.215
        elif name == "eyes_down":
            slope = -0.200
        elif name == "eyes_apart":
            shift = 0.0044
        elif name == "eyes_male":
            kx, ky = -0.030, -0.25
        if kind == "iris":
            kx, ky = {"eyes_big": (0.11, 0.13), "eyes_narrow": (-0.05, -0.10), "eyes_male": (-0.09, -0.13)}.get(name, (0.0, 0.0))
            slope = 0.0
        if kind == "brow":
            kx, ky = 0.0, {"eyes_big": 0.10, "eyes_narrow": -0.07, "eyes_male": -0.10}.get(name, 0.0)
            slope *= 0.8
        # The inner corner stays, the outer one swings.
        return m * (kx * ex + shift) * sx, m * (ky * ey + slope * (ex + 0.008)), o
    if name == "nose_big":
        w = np.exp(-(ax / 0.0095) ** 2) * front
        return x * 0.45 * _g(y - 1.519, 0.008) * np.exp(-(ax / 0.014) ** 2) * front, o, 0.0058 * _g(y - 1.5235, 0.0105) * w
    if name == "nose_long":
        return o, -0.0068 * _g(y - 1.517, 0.0095) * _g(ax, 0.014) * front, 0.0024 * _g(y - 1.530, 0.013) * _g(ax, 0.006) * front
    if name == "lips_full":
        k = _g(y - MOUTH_Y, 0.0085) * _g(ax, 0.017) * front
        return o, (y - MOUTH_Y) * 0.85 * k, 0.0026 * _g(y - MOUTH_Y, 0.006) * _g(ax, 0.014) * front
    if name == "mouth_wide":
        return x * 0.30 * _g(y - MOUTH_Y, 0.010) * _g(ax, 0.022) * front, o, o
    if name == "brow_low":
        if kind == "brow":
            return -0.0012 * sx * smoothstep(0.05, 0.015, ax), -0.0046 + 0.0008 * smoothstep(0.02, 0.07, ax), o
        return o, -0.0016 * _g(ax - 0.044, 0.018) * _g(y - 1.580, 0.007) * front, o
    return o, o, o


OUTLINES = ("face_round", "face_long", "face_square", "face_sharp", "cheeks", "jaw", "jowls", "double_chin")
# What the shapes of the body do to the head.
MIXES = {
    "male": {"face_long": 0.34, "face_square": 0.42, "jaw": 0.42, "eyes_male": 0.75, "nose_big": 0.35, "nose_long": 0.60, "brow_low": 0.62, "mouth_wide": 0.5},
    "heavy_f": {"face_round": 0.65, "cheeks": 0.60, "jowls": 0.20, "double_chin": 0.7},
    "heavy_m": {"face_round": 0.55, "cheeks": 0.65, "jowls": 0.25, "double_chin": 1.0},
    "slim_f": {"face_round": -0.28, "cheeks": -0.45},
    "slim_m": {"face_round": -0.25, "cheeks": -0.60},
    "strong_f": {"jaw": 0.25, "face_square": 0.15},
    "strong_m": {"jaw": 0.40, "face_square": 0.15, "nose_big": 0.2},
    "elder_f": {"jowls": 0.55, "cheeks": -0.40, "eyes_narrow": 0.50, "eyes_down": 0.45, "nose_long": 0.40, "lips_full": -0.45},
    "elder_m": {"jowls": 0.65, "cheeks": -0.55, "eyes_narrow": 0.40, "eyes_down": 0.40, "nose_long": 0.35, "nose_big": 0.35, "lips_full": -0.45, "brow_low": 0.25},
}


def shape(name, p, kind="skin"):
    """Displacement of the points `p` by a shape of the face or of the body, without the movement of
    the head joint. `kind`: skin, lash, iris, brow, or free for hair and hats (outline only)."""
    p = np.asarray(p, float)
    x, y, z = p[..., 0], p[..., 1], p[..., 2]
    parts = MIXES.get(name, {name: 1.0})
    d = np.zeros(p.shape)
    if name in MIXES or name in OUTLINES:
        for k, w in parts.items():
            if k in OUTLINES:
                d += w * np.stack(np.broadcast_arrays(*_outline(k, x, y, z)), -1)
    if kind != "free":
        plane = np.zeros(p.shape)
        for k, w in parts.items():
            if k not in OUTLINES:
                plane += w * np.stack(np.broadcast_arrays(*_features(k, x, y, z, kind)), -1)
        moved = (np.abs(plane).sum(-1) > 1e-7) & (z > 0.0)
        if moved.any():
            # What slides in the frontal plane stays on the face.
            a = temple(x[moved], np.clip(y[moved], 1.464, 1.66), 0.0)
            b = temple((x + plane[..., 0])[moved], np.clip((y + plane[..., 1])[moved], 1.464, 1.66), 0.0)
            reach = 1.5 * np.hypot(plane[..., 0], plane[..., 1])[moved]
            plane[moved, 2] += np.clip(b[..., 2] - a[..., 2], -reach, reach)
        d += plane
    if name == "male":
        d += (p - HEAD) * (MALE_SCALE - 1)
    return d


def to_design(p, joint):
    """Face space to design space; `joint` is the position of the head joint."""
    return (np.asarray(p, float) - HEAD) * SCALE + joint


def to_face(p, joint):
    return (np.asarray(p, float) - joint) / SCALE + HEAD

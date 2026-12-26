"""Woven, padded and tanned materials: the cloth atlas."""

import numpy as np

from kits import paint

fbm, noise, smooth, mix = paint.fbm, paint.noise, paint.smooth, paint.mix


def srgb(h):
    return np.array([int(h[i:i + 2], 16) / 255 for i in (1, 3, 5)], "f4")


FABRICS = {  # colour, deep tone, worn tone, roughness, weave (m), relief of the folds (m)
    "padding": ("#4A4A52", "#2B2A31", "#6E6C72", 0.86, 0.0042, 0.0018),
    "felt": ("#33333B", "#201F26", "#4B4A53", 0.90, 0.0030, 0.0030),
    "wool": ("#3A393F", "#222126", "#54525A", 0.82, 0.0032, 0.0034),
    "lining": ("#7E2A2C", "#4A171C", "#97403C", 0.66, 0.0024, 0.0030),
    "leather": ("#6B4836", "#3D2821", "#94684D", 0.60, 0.0, 0.0008),
    "hide": ("#37343A", "#1F1D22", "#5A555C", 0.48, 0.0, 0.0010),
    "piping": ("#A06C4B", "#5D3829", "#C29067", 0.50, 0.0, 0.0),
}
QUILT = 0.058       # height of one padded channel


def _folds(p, look):
    """Creases that gather around the joints, almost horizontal and never evenly spaced."""
    amount = np.full(len(p), 0.25, "f4")
    for centre, radius in look.get("folds", ()):
        d = np.linalg.norm(p - np.asarray(centre, "f4"), axis=1)
        amount = np.maximum(amount, smooth(radius, radius * 0.35, d))
    warp = p + (noise(p, 7, 301)[..., None] - 0.5) * 0.05
    a = noise(warp * np.array([5, 26, 5], "f4") + warp[:, :1] * 9, 1.0, 303)
    return (1 - np.abs(2 * a - 1)) ** 2 * amount


def paint(name, art, d, look):
    """Colour, roughness, metalness and height of the points `d`."""
    p, ao, crevice, edge, pat = (d[k] for k in ("pos", "ao", "crevice", "edge", "pat"))
    colour, deep, worn, rough, weave, relief = FABRICS[name]
    colour, deep, worn = srgb(colour), srgb(deep), srgb(worn)
    mid, fine = fbm(p, 11, 3, 205), noise(p, 420, 207)
    c = colour * (0.93 + 0.14 * mid)[..., None] * (0.97 + 0.06 * fine * bool(weave))[..., None]
    height = (fine - 0.5) * (0.00010 if weave else 0.00002)
    r = np.full(len(p), rough, "f4") + (mid - 0.5) * 0.10
    if relief:
        f = _folds(p, look) if weave else fbm(p, 24, 3, 211) ** 2
        height += f * relief
        c = mix(c, worn, smooth(0.55, 1.0, f) * 0.22)
        c = mix(c, deep, smooth(0.30, 0.0, f) * (0.18 if weave else 0.05))
    if art == "quilt":
        # Channels stitched every few centimetres: a round tube between two dark seams.
        t = pat[:, 1] / QUILT + (noise(p, 14, 213) - 0.5) * 0.10
        k = np.abs((t % 1) - 0.5) * 2
        height += 0.0075 * np.sqrt(np.clip(1 - k ** 2, 0, 1))
        c = mix(c, deep, smooth(0.80, 0.97, k) * 0.85)
        c = mix(c, worn, smooth(0.45, 0.0, np.abs((t % 1) - 0.62) * 2) * 0.20)
    dirt = smooth(0.12, 0.60, crevice + (mid - 0.5) * 0.4)
    c = mix(c, deep, dirt * 0.80)
    rub = smooth(0.20, 0.60, edge + (mid - 0.5) * 0.5)
    c = mix(c, worn, rub * 0.55)
    # Dust of the road on the hems and boots.
    dust = smooth(0.62, 0.02, p[:, 1]) * look.get("dust", 0.0) * (0.45 + 0.9 * fbm(p, 9, 3, 217))
    c = mix(c, np.array([0.47, 0.42, 0.37], "f4"), np.clip(dust, 0, 0.6))
    c = c * mix(np.full(3, 0.58, "f4"), np.ones(3, "f4"), smooth(0.10, 0.85, ao))
    return c, r, np.zeros(len(p), "f4"), height

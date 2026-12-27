"""Painters for the cloth, leather and metal atlases.

A painter gets the texels of one part as a dictionary: `pos` and `nrm` in design pose, `uv` (pattern in
metres), `ao`, and the `attrs` of the part, and returns `base` (nearly white: the look multiplies it
with a colour), `rough`, `metal`, `height` in metres. Layers below work on that result."""

import numpy as np

from atlas import fbm, noise
from kits import bgeo

smoothstep, lerp = bgeo.smoothstep, bgeo.lerp

# name: (light, deep, roughness, threads per metre, weave height, relief of small creases)
CLOTHS = {
    "linen": ((.95, .945, .93), (.70, .685, .67), .86, 900, .00002, .0006),
    "cotton": ((.96, .955, .95), (.72, .71, .71), .84, 1400, .00001, .0005),
    "wool": ((.90, .895, .885), (.60, .59, .59), .92, 620, .00003, .0006),
    "knit": ((.95, .945, .94), (.74, .73, .73), .90, 420, .00004, .0002),
    "silk": ((.98, .975, .97), (.70, .69, .72), .42, 2400, .000005, .0005),
    "canvas": ((.91, .90, .88), (.62, .60, .58), .90, 480, .00004, .0004),
    "leather": ((.90, .885, .87), (.52, .49, .47), .55, 0, .0, .0004),
    "suede": ((.90, .885, .87), (.62, .60, .58), .92, 0, .0, .0006),
}


def cloth(d, kind="cotton", creases=1.0, grain=1.0):
    """Woven or tanned base material with painted shade in folds and hollows."""
    light, deep, rough, threads, weave, relief = CLOTHS[kind]
    uv, p = d["uv"], d["pos"]
    light, deep = np.array(light, np.float32), np.array(deep, np.float32)
    h = np.zeros(len(uv), np.float32)
    tone = .985 + .03 * (fbm(p, 14, 3, 11) - .5)
    if threads:
        # Thread by thread it would alias, so the weave is a blend of ribs and noise.
        ribs = .5 + .25 * np.sin(uv[:, 0] * threads * 2 * np.pi / 3) + .25 * np.sin(uv[:, 1] * threads * 2 * np.pi / 3)
        slub = noise(uv * [1, 14], 60, 3) * .5 + noise(uv * [14, 1], 60, 4) * .5
        h += grain * weave * (ribs + slub).astype(np.float32)
        tone = tone * (.975 + .05 * slub * grain)
    else:
        pores = fbm(p, 420, 2, 5)
        h += grain * .00003 * pores
        tone = tone * (.96 + .06 * fbm(p, 38, 3, 6))
    fold = 1 - np.abs(2 * noise(p * [1, 1.8, 1] + .02 * noise(p, 9, 21)[:, None], 9, 22) - 1)
    h += creases * relief * smoothstep(.1, 1.0, fold)
    shade = smoothstep(.95, .35, d["ao"]) * .85 + creases * .10 * smoothstep(.5, .0, fold)
    c = lerp(light, deep, np.clip(shade, 0, 1)[:, None]) * tone[:, None]
    return {"base": c.astype(np.float32), "rough": np.full(len(uv), rough, np.float32), "metal": np.zeros(len(uv), np.float32), "height": h}


def metal(d, rough=.32, wear=1.0):
    """Polished trim: bright, darker in hollows, finely scratched."""
    p = d["pos"]
    k = smoothstep(.95, .35, d["ao"])
    c = np.full((len(p), 3), .97, np.float32) * (1 - .55 * k[:, None]) * (.97 + .05 * fbm(p, 90, 2, 31)[:, None])
    return {"base": c, "rough": (rough + .18 * k + wear * .10 * (fbm(p, 60, 3, 32) - .5)).astype(np.float32), "metal": np.ones(len(p), np.float32),
            "height": (.00003 * noise(p, 900, 33)).astype(np.float32)}


def tint(out, colour, amount):
    """Mixes a colour over the base. Keep colours light; the look multiplies the result."""
    out["base"] = lerp(out["base"], np.asarray(colour, np.float32), np.clip(amount, 0, 1)[:, None])
    return out


def shade(out, amount, colour=(.62, .60, .62)):
    """Multiplies the base with a shadow colour."""
    out["base"] = out["base"] * (1 + (np.asarray(colour, np.float32) - 1) * np.clip(amount, 0, 1)[:, None])
    return out


def line(x, at, width):
    """Anti-aliased band around the value `at` of a coordinate in metres."""
    return smoothstep(width * .5 + .0005, width * .5 - .0005, np.abs(np.asarray(x) - at))


def seam(out, x, at=0.0, width=.0016, depth=.0007):
    """A sewn seam where the coordinate `x` equals `at`: a groove between two soft ridges."""
    g = np.abs(np.asarray(x) - at)
    out["height"] = out["height"] - depth * np.exp(-((g / width) ** 2)) + depth * .5 * np.exp(-(((g - 2.6 * width) / (1.3 * width)) ** 2))
    return shade(out, .55 * np.exp(-((g / width) ** 2)))


def stitches(out, x, along, at=0.0, pitch=.0055, width=.0011, colour=(1.0, 1.0, 1.0)):
    """A row of stitches at x = `at`; `along` is the coordinate that runs with the row."""
    s = (np.asarray(along) / pitch) % 1
    k = line(x, at, width) * smoothstep(.12, .22, s) * smoothstep(.88, .78, s)
    out["height"] = out["height"] + .0004 * k
    shade(out, .5 * line(x, at - .0004, width * 1.7) * (1 - k))
    return tint(out, colour, .7 * k)


def hem(out, edge, along, width=.018):
    """Turned hem: `edge` = metres from the border of the cloth. Raised band, crease and stitches."""
    edge = np.asarray(edge)
    out["height"] = out["height"] + .0009 * smoothstep(width + .0008, width - .0008, edge)
    shade(out, .45 * np.exp(-(((edge - width - .0008) / .0011) ** 2)))
    return stitches(out, edge, along, width * .80)


def band(out, x, lo, hi, colour, relief=.0004):
    """A stripe or woven ribbon between two values of a coordinate."""
    k = smoothstep(lo - .0005, lo + .0005, x) * smoothstep(hi + .0005, hi - .0005, x)
    out["height"] = out["height"] + relief * k
    return tint(out, colour, k)


def embroider(out, u, v, motif, colour=(1.0, 1.0, 1.0), relief=.0006, amount=.9):
    """`motif(u, v)` returns the coverage 0..1 of a drawing in pattern coordinates (metres)."""
    k = np.clip(motif(np.asarray(u), np.asarray(v)), 0, 1)
    thread = .5 + .5 * np.sin((np.asarray(u) + np.asarray(v)) * 2 * np.pi / .0014)
    out["height"] = out["height"] + relief * k * (.8 + .2 * thread)
    return tint(out, colour, amount * k * (.92 + .08 * thread))


# --- motifs: functions of metres that repeat every `size` ------------------------------------------

def _cell(u, v, size):
    return (u / size + .5) % 1 - .5, (v / size + .5) % 1 - .5


def diamonds(size=.024, thick=.10):
    def f(u, v):
        x, y = _cell(u, v, size)
        r = np.abs(x) + np.abs(y)
        return np.maximum(smoothstep(thick, thick * .6, np.abs(r - .38)), smoothstep(.14, .10, r))
    return f


def waves(size=.030, thick=.07):
    """Rolling waves, for people of the canals."""
    def f(u, v):
        x, y = _cell(u, v, size)
        a = np.arctan2(y, x)
        r = np.hypot(x, y)
        curl = np.abs(((r * 6 - a / (2 * np.pi)) + .5) % 1 - .5) / 6
        return np.maximum(smoothstep(thick * .6, thick * .3, curl) * (r < .34), smoothstep(thick, thick * .5, np.abs(y + .38 - .06 * np.cos(2 * np.pi * x))))
    return f


def leaves(size=.028):
    def f(u, v):
        x, y = _cell(u, v, size)
        side = np.abs(x) - .20
        q = (y - .5 * np.abs(x))
        leaf = smoothstep(1.0, .8, np.hypot(side / .17, q / .085))
        return np.maximum(leaf, smoothstep(.035, .02, np.abs(x)))
    return f

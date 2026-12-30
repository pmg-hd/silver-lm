"""Bakes the texture atlases and declares the glTF materials."""

import numpy as np

from kit.geo import lin
from kit.paint import Canvas, blur, hexrgb, normal_map, png, value_noise
from .swatches import GOLD, SILVER


def bake(ctx):
    textures, extra = {}, {}
    for a, fn in ((ctx.armor, _metal), (ctx.cloth, _cloth)):
        a.pack()
        for p in ctx.model.parts:
            if p.rect in a.rects:
                p.uv = a.map(p.rect, p.uv)
                p.rect = None
        textures.update(fn(a))
    for name, tex, mats in getattr(ctx, "extra_materials", []):
        textures.update(tex)
        extra.update(mats)
    m = {
        "skin_body": _mat((1, 1, 1), 0, 0.55),
        "cloth_black": _mat((1, 1, 1), 0, 0.75, base="cloth_base", normal="cloth_normal"),
        "cloth_blue": _mat((1, 1, 1), 0, 0.8, base="cloth_base", normal="cloth_normal", two_sided=True),
        "metal_armor": _mat((1, 1, 1), 1, 1, base="metal_base", normal="metal_normal", orm="metal_orm"),
        "crystal_blue": _mat(lin("#24A6CE"), 0, 0.08, emissive=(0.01, 0.15, 0.24)),
    }
    m.update(extra)
    return m, textures


def _mat(rgb, metallic, rough, base=None, normal=None, orm=None, emissive=None, two_sided=False):
    pbr = {"baseColorFactor": [*map(float, rgb), 1.0], "metallicFactor": metallic, "roughnessFactor": rough}
    if base:
        pbr["baseColorTexture"] = base
    if orm:
        pbr["metallicRoughnessTexture"] = orm
    m = {"pbrMetallicRoughness": pbr}
    if normal:
        m["normalTexture"] = normal
    if orm:
        m["occlusionTexture"] = orm
    if emissive:
        m["emissiveFactor"] = list(emissive)
    if two_sided:
        m["doubleSided"] = True
    return m


def _paste(dst, r, a, pad):
    """Writes a tile and extrudes its border into the padding to avoid bleeding in the mips."""
    x, y, w, h = r.box
    t = np.pad(a, ((pad, pad), (pad, pad)) + ((0, 0),) * (a.ndim - 2), mode="edge")
    dst[y - pad:y + h + pad, x - pad:x + w + pad] = t


def _metal(atlas):
    n = atlas.size
    base = np.zeros((n, n, 3), np.float32) + hexrgb(SILVER)
    orm = np.zeros((n, n, 3), np.float32) + np.array([255, 80, 255], np.float32)
    nrm = np.zeros((n, n, 3), np.float32) + np.array([0, 0, 1], np.float32)
    rng = np.random.default_rng(11)
    silver, gold = hexrgb(SILVER), hexrgb(GOLD)
    dark, groove = hexrgb("#4A4D59"), hexrgb("#6F7686")
    edge, blue = hexrgb("#EEF2FC"), hexrgb("#3FB4F2")
    satin, polished, recessed = hexrgb("#C4CFE7"), hexrgb("#F5F8FF"), hexrgb("#61749C")
    mail = hexrgb("#7C808C")
    for r in atlas.rects:
        c = Canvas(r)
        if r.paint:
            r.paint(c)
        L = lambda k: c.layers.get(k, np.zeros((c.ph, c.pw), np.float32))[..., None]
        # Broad tonal variation keeps large plates from looking like flat plastic.
        cloud = value_noise(c.ph, c.pw, 5, rng)[..., None] - 0.5
        brush = value_noise(c.ph, c.pw, 48, rng)[..., None] - 0.5
        # The atlas also carries enamel, gold settings, mail and ink. Only
        # exposed silver receives the cold tint and the polished finish.
        g, b = L("gold"), L("blue")
        plate = (1 - g) * (1 - b) * (1 - L("mail")) * (1 - L("dark")) * (1 - L("ink"))
        col = (silver + (satin - silver) * plate) * (1 + 0.05 * cloud + 0.025 * brush)
        col = col + (edge + (polished - edge) * plate - col) * L("silver_edge") * 0.8
        col = col + (dark - col) * L("dark")
        col = col + (mail - col) * L("mail")
        occ = blur(L("groove")[..., 0], 2.2 * c.ppm / 6000 + 1)[..., None]
        col = col * (1 - 0.28 * np.clip(occ * 1.4, 0, 1))
        col = col + (groove + (recessed - groove) * plate - col) * L("groove") * 0.75
        # A dark halo like an ink line keeps the filigree readable on bright silver.
        halo = np.clip(blur(g[..., 0], 0.0011 * c.ppm)[..., None] * 1.7, 0, 1) * (1 - g)
        col = col * (1 - 0.24 * halo)
        # Near-black line work between plates, as on the sheets.
        col = col + (hexrgb("#2A2B33") - col) * L("ink") * 0.9 * (1 - g)
        col = col + (gold * (1 + 0.06 * cloud) - col) * g
        col = col + (blue - col) * b
        rough = 0.54 + 0.10 * cloud + 0.05 * brush + 0.25 * L("groove") * (1 - g) + 0.22 * L("dark") + 0.2 * L("mail") - 0.02 * g - 0.12 * b
        rough = rough - 0.06 * L("silver_edge")
        metal = 0.55 - 0.45 * b
        # Broad reflections on the plates, finer highlights on the rolled
        # lips and subdued specular response inside the engraved lines.
        finish = 0.34 + 0.075 * cloud + 0.042 * brush + 0.20 * L("groove") - 0.055 * L("silver_edge")
        rough += (np.maximum(finish, 0.24) - rough) * plate
        metal += (0.94 - 0.09 * L("groove") - metal) * plate
        ao = 1 - 0.55 * np.clip(occ * 1.3, 0, 1) * (1 - g)
        _paste(base, r, col, atlas.pad)
        _paste(orm, r, np.dstack([ao[..., 0], rough[..., 0], metal[..., 0]]) * 255, atlas.pad)
        _paste(nrm, r, normal_map(c.height, c.pw / c.w, c.ph / c.h, 0.9), atlas.pad)
    return {"metal_base": png(base), "metal_orm": png(orm), "metal_normal": png(nrm * 127.5 + 127.5)}


def _cloth(atlas):
    n = atlas.size
    black = hexrgb("#3B3942")
    base = np.zeros((n, n, 3), np.float32) + black
    nrm = np.zeros((n, n, 3), np.float32) + np.array([0, 0, 1], np.float32)
    rng = np.random.default_rng(12)
    cols = {"blue": "#2F8BE0", "blue_deep": "#2173C6", "gold": GOLD, "seam": "#6A6672", "lace": "#77737F", "ribbon": "#9FA8F0"}
    for r in atlas.rects:
        c = Canvas(r)
        if r.paint:
            r.paint(c)
        cloud = value_noise(c.ph, c.pw, 6, rng)[..., None] - 0.5
        col = black * (1 + 0.10 * cloud)
        for k in ("blue", "blue_deep", "ribbon", "lace", "seam"):
            if k in c.layers:
                col = col + (hexrgb(cols[k]) * (1 + 0.05 * cloud) - col) * c.layers[k][..., None]
        g = c.layers.get("groove", np.zeros((c.ph, c.pw), np.float32))[..., None]
        col = col * (1 - 0.42 * g)
        if "gold" in c.layers:
            col = col + (hexrgb(cols["gold"]) - col) * c.layers["gold"][..., None]
        _paste(base, r, col, atlas.pad)
        _paste(nrm, r, normal_map(c.height, c.pw / c.w, c.ph / c.h, 0.7), atlas.pad)
    return {"cloth_base": png(base), "cloth_normal": png(nrm * 127.5 + 127.5)}

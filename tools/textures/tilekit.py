"""Periodic image building blocks used by generate.py.

Everything works on square float arrays whose opposite borders match, with row 0 at the top.
Heights are metres; colours are sRGB in 0..1.
"""

import numpy as np
from PIL import Image, ImageDraw
from scipy import ndimage
from scipy.spatial import cKDTree

N = 1024


def rng(*key):
    return np.random.default_rng([abs(hash_str(k)) if isinstance(k, str) else k for k in key])


def hash_str(text):
    value = 2166136261
    for ch in text.encode():
        value = (value ^ ch) * 16777619 & 0xFFFFFFFF
    return value


def smoothstep(a, b, x):
    t = np.clip((x - a) / (b - a), 0.0, 1.0)
    return t * t * (3.0 - 2.0 * t)


def lerp(a, b, t):
    return a + (b - a) * t


def mix(a, b, t):
    """Mixes two colours (or colour images) by a scalar image."""
    return np.asarray(a) + (np.asarray(b) - np.asarray(a)) * t[..., None]


def blur(img, sigma):
    if img.ndim == 3:
        return np.stack([blur(img[..., c], sigma) for c in range(img.shape[2])], -1)
    return ndimage.gaussian_filter(img, sigma, mode="wrap")


def noise(seed, size, stretch=(1.0, 1.0), octaves=1, gain=0.5):
    """Smooth periodic noise with features of about `size` pixels, unit deviation, zero mean.

    `stretch` elongates the features along (x, y).
    """
    fy, fx = np.meshgrid(np.fft.fftfreq(N), np.fft.fftfreq(N), indexing="ij")
    out = np.zeros((N, N))
    amplitude = 1.0
    for octave in range(octaves):
        white = np.fft.fft2(rng(seed, octave, "noise").standard_normal((N, N)))
        s = size / (2**octave) * 0.42
        mask = np.exp(-0.5 * (2 * np.pi * s) ** 2 * ((fx * stretch[0]) ** 2 + (fy * stretch[1]) ** 2))
        layer = np.fft.ifft2(white * mask).real
        layer -= layer.mean()
        out += layer / layer.std() * amplitude
        amplitude *= gain
    return out / out.std()


def unit(img):
    """Unit-deviation noise to a soft 0..1 range."""
    return np.clip(img * 0.22 + 0.5, 0.0, 1.0)


def grid():
    y, x = np.mgrid[0:N, 0:N].astype(float) + 0.5
    return x, y


def warped(seed, size, amount, octaves=2):
    x, y = grid()
    return x + noise((seed) * 7 + 1, size, octaves=octaves) * amount, y + noise(seed * 7 + 2, size, octaves=octaves) * amount


class Cells:
    """Voronoi partition of the tile.

    `edge` is the distance in pixels to the closest border, `id` the cell and `(dx, dy)` the offset
    from its site. `squash` < 1 measures distances with y compressed, which gives tall cells.
    """

    def __init__(self, seed, columns, rows, jitter=0.8, x=None, y=None, sites=None, squash=1.0):
        r = rng(seed, "cells")
        if sites is None:
            gx, gy = np.meshgrid(np.arange(columns), np.arange(rows))
            offset = (gy % 2) * 0.5
            px = (gx + 0.5 + offset + (r.random(gx.shape) - 0.5) * jitter) * N / columns
            py = (gy + 0.5 + (r.random(gx.shape) - 0.5) * jitter) * N / rows
            sites = np.stack([px.ravel() % N, py.ravel() % N], 1)
        sites = sites * (1.0, squash)
        self.count = len(sites)
        shifts = [(sx * N, sy * N * squash) for sy in (-1, 0, 1) for sx in (-1, 0, 1)]
        tiled = np.concatenate([sites + s for s in shifts])
        if x is None:
            x, y = grid()
        points = np.stack([x.ravel(), y.ravel() * squash], 1)
        _, index = cKDTree(tiled).query(points, k=5)
        nearest = tiled[index[:, 0]]
        edge = np.full(len(points), 1e9)
        for k in range(1, 5):
            other = tiled[index[:, k]]
            normal = other - nearest
            length = np.maximum(np.linalg.norm(normal, axis=1), 1e-6)
            edge = np.minimum(edge, ((nearest + other) * 0.5 - points)[:, 0] * normal[:, 0] / length
                              + ((nearest + other) * 0.5 - points)[:, 1] * normal[:, 1] / length)
        self.edge = edge.reshape(N, N)
        self.id = (index[:, 0] % self.count).reshape(N, N)
        self.dx = (points[:, 0] - nearest[:, 0]).reshape(N, N)
        self.dy = (points[:, 1] - nearest[:, 1]).reshape(N, N)

    def random(self, seed, low=0.0, high=1.0):
        return rng(seed, "cell-value").uniform(low, high, self.count)[self.id]


class Courses:
    """Rows of rectangular stones in running bond.

    `edge` is the rounded distance in pixels to the joint, `(u, v)` run -1..1 inside each stone
    (v = -1 at the top).
    """

    def __init__(self, seed, heights, widths, warp=2.0, radius=10.0):
        r = rng(seed, "courses")
        x, y = warped(seed, 90, warp)
        x, y = x % N, y % N
        rows = np.cumsum([0] + list(heights)).astype(float)
        rows *= N / rows[-1]
        row = np.clip(np.searchsorted(rows, y, side="right") - 1, 0, len(heights) - 1)
        self.id = np.zeros((N, N), int)
        left = np.zeros((N, N))
        right = np.zeros((N, N))
        next_id = 0
        previous = np.array([])
        for i in range(len(heights)):
            # Avoid joints that line up with the course above.
            for _ in range(60):
                w = r.uniform(widths[0], widths[1], 64)
                count = max(2, int(round(N / np.mean(widths))))
                bounds = np.cumsum(w[:count])
                bounds = bounds / bounds[-1] * N
                bounds = np.sort((bounds + r.uniform(0, N)) % N)
                if len(previous) == 0:
                    break
                gap = np.abs(((bounds[:, None] - previous[None]) + N / 2) % N - N / 2)
                if gap.min() > 0.16 * widths[0]:
                    break
            previous = bounds
            extended = np.concatenate([[bounds[-1] - N], bounds, [bounds[0] + N]])
            mask = row == i
            k = np.searchsorted(extended, x[mask], side="right") - 1
            left[mask] = extended[k]
            right[mask] = extended[np.minimum(k + 1, len(extended) - 1)]
            self.id[mask] = next_id + k % count
            next_id += count
        self.count = next_id
        top, bottom = rows[row], rows[row + 1]
        half_w, half_h = (right - left) / 2, (bottom - top) / 2
        cx, cy = x - (left + right) / 2, y - (top + bottom) / 2
        self.u, self.v = cx / half_w, cy / half_h
        qx, qy = np.abs(cx) - half_w + radius, np.abs(cy) - half_h + radius
        outside = np.hypot(np.maximum(qx, 0), np.maximum(qy, 0)) + np.minimum(np.maximum(qx, qy), 0)
        self.edge = radius - outside

    def random(self, seed, low=0.0, high=1.0):
        return rng(seed, "course-value").uniform(low, high, self.count)[self.id]


def crags(seed, columns, rows, slope, jitter=1.0, squash=1.0, x=None, y=None, neighbours=9):
    """Upper envelope of random pyramids: chiselled rock with crisp ridges and creases.

    Returns `(height in pixels, id of the winning pyramid)`.
    """
    r = rng(seed, "crags")
    gx, gy = np.meshgrid(np.arange(columns), np.arange(rows))
    px = (gx + 0.5 + (gy % 2) * 0.5 + (r.random(gx.shape) - 0.5) * jitter) * N / columns
    py = (gy + 0.5 + (r.random(gx.shape) - 0.5) * jitter) * N / rows
    sites = np.stack([px.ravel() % N, py.ravel() % N * squash], 1)
    count = len(sites)
    shifts = [(sx * N, sy * N * squash) for sy in (-1, 0, 1) for sx in (-1, 0, 1)]
    tiled = np.concatenate([sites + s for s in shifts])
    if x is None:
        x, y = grid()
    points = np.stack([x.ravel() % N, y.ravel() % N * squash], 1)
    _, index = cKDTree(tiled).query(points, k=neighbours)
    cell = N / columns
    lift = r.uniform(-0.45, 0.45, count) * cell * slope
    # Every pyramid has five random faces.
    angles = np.arange(5) * 2 * np.pi / 5 + r.uniform(-0.5, 0.5, (count, 5))
    steep = r.uniform(0.45, 1.5, (count, 5)) * slope
    best = np.full(len(points), -1e9)
    owner = np.zeros(len(points), int)
    face = np.zeros(len(points), int)
    for k in range(neighbours):
        site = index[:, k] % count
        d = points - tiled[index[:, k]]
        planes = np.stack([(np.cos(angles[site, f]) * d[:, 0] + np.sin(angles[site, f]) * d[:, 1]) * steep[site, f]
                           for f in range(5)])
        which = planes.argmax(0)
        h = lift[site] - planes.max(0)
        better = h > best
        best = np.where(better, h, best)
        owner = np.where(better, site, owner)
        face = np.where(better, which, face)
    return best.reshape(N, N), (owner * 5 + face).reshape(N, N)


def strokes(seed, count, length, width, wander=0.35, direction=None, spread=np.pi, taper=True, scale=2):
    """Hand-drawn looking wandering lines (cracks, brush strokes) as a 0..1 mask."""
    r = rng(seed, "strokes")
    size = N * scale
    image = Image.new("L", (size, size), 0)
    draw = ImageDraw.Draw(image)
    for _ in range(count):
        p = r.uniform(0, N, 2)
        angle = (direction if direction is not None else 0.0) + r.uniform(-spread, spread)
        steps = max(3, int(length * r.uniform(0.5, 1.3) / 14))
        points = [p]
        for _ in range(steps):
            angle += r.normal(0, wander)
            p = p + 14 * np.array([np.cos(angle), np.sin(angle)])
            points.append(p)
        for i in range(steps):
            t = i / steps
            w = width * ((1 - abs(2 * t - 1) ** 2) if taper else 1.0) * scale
            for sx in (-N, 0, N):
                for sy in (-N, 0, N):
                    a, b = (points[i] + (sx, sy)) * scale, (points[i + 1] + (sx, sy)) * scale
                    if max(a[0], b[0]) < -20 or min(a[0], b[0]) > size + 20:
                        continue
                    if max(a[1], b[1]) < -20 or min(a[1], b[1]) > size + 20:
                        continue
                    draw.line([*a, *b], fill=255, width=max(1, int(round(w))))
    return np.asarray(image.resize((N, N), Image.BOX), float) / 255.0


def normal_from_height(height, metres, strength=1.0):
    """OpenGL (+Y up) tangent-space normal of a height field covering `metres`."""
    step = metres / N
    dx = (np.roll(height, -1, 1) - np.roll(height, 1, 1)) / (2 * step) * strength
    dy = (np.roll(height, -1, 0) - np.roll(height, 1, 0)) / (2 * step) * strength
    n = np.stack([-dx, dy, np.ones_like(dx)], -1)
    n /= np.linalg.norm(n, axis=-1, keepdims=True)
    return n * 0.5 + 0.5


def occlusion(height, metres, strength=1.0):
    """Multi-scale cavity estimate, 1 = open."""
    step = metres / N
    total = np.zeros_like(height)
    for radius in (3, 8, 20):
        total += np.clip((blur(height, radius) - height) / (radius * step), 0, None)
    return np.clip(1.0 - total * 0.9 * strength, 0.15, 1.0)


def edge_light(height, metres, radius=2.5):
    """Positive on convex edges, negative in creases, roughly -1..1."""
    return np.clip((height - blur(height, radius)) / (radius * metres / N) * 2.2, -1, 1)

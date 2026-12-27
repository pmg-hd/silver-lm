"""What hairstyles are made of: the volume of a head of hair, the combed cap, clumps, plaits, ties and
the drawing of the strands. Points are in face space (skull.py); `Head.body` converts design space."""

import numpy as np

import fabric
import skull
import strands
from kits import bgeo, bpaint
from piece import Part

catmull, grid_tris, lerp, smoothstep, unit = bgeo.catmull, bgeo.grid_tris, bgeo.lerp, bgeo.smoothstep, bgeo.unit
BACK = ("spring_hair_back_a", "spring_hair_back_b", "spring_hair_back_c")
MIDDLE = ("spring_hair_back_b",)
LEFT, RIGHT = ("spring_hair_front_l",), ("spring_hair_front_r",)
TAIL_LEFT = ("spring_hair_tail_l_a",)
NARROW = 8              # tiles of single locks in the texture, followed by two broad ones


def front(side):
    return LEFT if side > 0 else RIGHT


class Volume:
    """The closed shape that the combed hair fills: a dome above `y`, below it a wall that closes
    towards the nape. Radii in metres; the bare skull is .077 wide, .098 deep, 1.709 high."""

    def __init__(self, wide=.092, high=.123, ahead=.115, behind=.115, y=1.600, nape=.30, side=.06, square=2.2, dome=2.15):
        self.r, self.y, self.nape, self.side, self.q, self.e = (wide, high, ahead, behind), y, nape, side, square, dome
        self.c = np.array([0, y, 0.0])

    def gauge(self, p):
        """1 on the surface, less inside."""
        d = np.asarray(p, float) - self.c
        rx, ry, zf, zb = self.r
        rz = np.where(d[..., 2] > 0, zf, zb)
        x, z = np.abs(d[..., 0]) / rx, np.abs(d[..., 2]) / rz
        h = (x ** self.q + z ** self.q) ** (1 / self.q)
        up = np.clip(d[..., 1] / ry, 0, None)
        drop = np.clip(-d[..., 1], 0, .16)
        s = x / np.maximum(np.hypot(x, z), 1e-6)
        behind = smoothstep(.35, -.8, np.where(d[..., 2] > 0, 1, -1) * z / np.maximum(np.hypot(x, z), 1e-6))
        reach = 1 - self.side * s * drop / .1 - self.nape * behind * smoothstep(.02, .15, drop)
        return np.where(d[..., 1] >= 0, (up ** self.e + h ** self.e) ** (1 / self.e), h / reach)

    def cast(self, o, d):
        o, d = np.broadcast_arrays(np.asarray(o, float), np.asarray(d, float))
        lo, hi = np.zeros(d.shape[:-1]), np.full(d.shape[:-1], .3)
        for _ in range(30):
            m = (lo + hi) / 2
            inside = self.gauge(o + d * m[..., None]) < 1
            lo, hi = np.where(inside, m, lo), np.where(inside, hi, m)
        return o + d * lo[..., None]

    def normal(self, p, h=.004):
        p = np.asarray(p, float)
        return unit(np.stack([self.gauge(p + h * e) - self.gauge(p - h * e) for e in np.eye(3)], -1))

    def _lift(self, p, lift):
        return p + self.normal(p) * np.asarray(lift, float)[..., None]

    # Three ways to name a point: by direction, as seen from the front, as seen from one side.
    def dome(self, az, el, lift=0.0):
        a, e = np.radians(np.asarray(az, float)), np.radians(np.asarray(el, float))
        d = np.stack(np.broadcast_arrays(np.sin(a) * np.cos(e), np.sin(e), np.cos(a) * np.cos(e)), -1)
        return self._lift(self.cast(skull.CENTER, d), lift)

    def face(self, x, y, lift=0.0):
        return self._lift(self.cast([x, y, 0], [0, 0, 1.0]), lift)

    def flank(self, side, z, y, lift=0.0):
        return self._lift(self.cast([0, y, z], [side, 0, 0.0]), lift)

    def back(self, x, y, lift=0.0):
        return self._lift(self.cast([x, y, 0], [0, 0, -1.0]), lift)


def clear(p, gap):
    """Pushes points out until they are `gap` in front of the bare head."""
    d = p - skull.CENTER
    r = np.linalg.norm(d, axis=-1, keepdims=True)
    e = d / np.maximum(r, 1e-6)
    need = skull.cast(skull.CENTER, e, 1.0)[..., None] + np.asarray(gap, float)[..., None]
    return np.where((p[..., 1:2] > 1.450) & (r < need), skull.CENTER + e * need, p)


def comb_light(n, tan, s, x, k):
    """Leans the normals of lock `k` along the strand, so that the ring of light of the shader breaks
    into short arcs at different heights instead of running around the head as one band."""
    lean = .20 * np.sin(k * 2.399 + 1) + (.17 + .12 * np.sin(k * 5.1)) * (np.abs(x) ** 1.6 - .35)[None] + np.clip(.8 * (s - .32), -.18, .18)[:, None]
    return unit(n + tan * lean[..., None])


def _tile(k, x):
    """Place in the texture of the coordinate x = -1..1 across tile `k`; tiles 8 and 9 are broad."""
    k = int(k)
    lo, w = (k % NARROW / 16, 1 / 16) if k < NARROW else (.5 + (k % 2) / 4, 1 / 4)
    return lo + w * (.5 + .47 * np.asarray(x))


class Head:
    """Collects the parts of one hairstyle."""

    def __init__(self, fig, seed=1, volume=None, tip=1.0):
        self.fig, self.v, self.parts, self.tip = fig, volume or Volume(), [], tip
        self.rng = np.random.default_rng(seed)
        self.count = 0

    def body(self, x, y, z):
        """A point given in design space, where the shoulders are."""
        return skull.to_face(np.array([x, y, z], float), self.fig.p("Head"))

    def add(self, v, tri, uv, n, s, ink, chains=(), start=0.0, t=(0.0, 1.0), limp=None):
        p = self.fig.head(v)
        q = Part(p, tri, "hair_main", np.clip(uv, .001, .999), area=True, follow="hair", n=n, outline=ink)
        if chains:
            q.w = self.fig.chain_weights(p, chains, start)
            if limp is not None:            # Roots that stay with the head whatever hangs next to them.
                for b in q.w:
                    q.w[b] = q.w[b] * limp
                q.w["Head"] = q.w["Head"] + 1 - limp
        q.rgb[:] = 1
        q.rgb[:, 0] = np.clip(lerp(t[0], t[1], np.clip(s, 0, 1)), 0, 1)
        self.parts.append(q)
        return q

    # --- cap ---------------------------------------------------------------------------------------

    def cap(self, hairline, whorl=(180, 76), lobes=18, relief=.0045, parting=None, rise=.30, reverse=False, t=(0.0, .35), rows=15, cols=6, pinch=0.0, jag=1.6,
            level=0.0, neat=.35, edge=.25, middle=0, bow=0.0):
        """The combed hair from the whorl to the hairline, drawn and modelled as `lobes` locks.

        hairline   function azimuth -> elevation on the skull
        whorl      where the strands meet; with `reverse` they run towards it, into a knot
        parting    azimuth of a deeper groove
        rise       part of the way over which it climbs from the skin to the volume
        pinch      metres the strands sink towards the whorl
        jag        degrees the hairline climbs between two locks
        bow        how far long strands arch upwards, over the ears, on their way
        middle     1 or -1: only that side, from the middle of the head to the knot"""
        rng = self.rng
        cut = np.cumsum(rng.uniform(1 - neat, 1 + neat, lobes))
        cut = np.r_[0, cut / cut[-1]] * 360 - 180
        if parting is not None:
            cut = cut - cut[np.abs(cut - parting).argmin()] + parting
        ray = lambda a, e: np.stack(np.broadcast_arrays(np.sin(a) * np.cos(e), np.sin(e), np.cos(a) * np.cos(e)), -1)
        x = np.linspace(-1, 1, cols + 1)
        d0 = ray(*np.radians(whorl))
        s = np.linspace(0, 1, rows)
        if middle:
            # Along the middle from the forehead over the crown to the nape, back along the hairline.
            split = lobes // 2
            cut = np.r_[np.linspace(hairline(0.0), 180 - hairline(180.0), split + 1), np.linspace(180, 0, lobes - split + 1)[1:]]
        for i in range(lobes):
            az = lerp(cut[i], cut[i + 1], (x + 1) / 2)
            inner = middle and i < split
            if inner:
                d1 = ray(np.zeros(cols + 1), np.radians(az))
            else:
                az = az * middle if middle else (az + 180) % 360 - 180
                d1 = ray(np.radians(az), np.radians(hairline(az) + jag * (x ** 2 - .4)))
            ang = np.arccos(np.clip(d1 @ d0, -1, 1))[None, :, None]
            S = np.maximum(s, 1e-3)[:, None, None]
            d = unit((np.sin((1 - S) * ang) * d0 + np.sin(S * ang) * d1) / np.maximum(np.sin(ang), 1e-3))
            d = unit(d + np.array([0, 1.0, 0]) * bow * np.sin(np.pi * S) * (ang / 1.6) ** 2)
            low = skull.CENTER + d * (skull.cast(skull.CENTER, d, 0.0)[..., None] + .0045)
            high = self.v.cast(skull.CENTER, d)
            # Never below the skull, whatever the volume says.
            r = lambda q: np.linalg.norm(q - skull.CENTER, axis=-1, keepdims=True)
            high = np.where(r(high) < r(low) + .003, low + d * .003, high)
            k = np.ones((rows, 1, 1)) if inner else smoothstep(0, rise, (1 - s)[:, None] * ang[0, :, 0] / 1.6)[..., None]
            p = lerp(low, high, k * (1 - level))
            deep = relief * np.interp(x, [-1, 1], [1.0, 1.0])
            if parting is not None and not middle:
                for j, side in ((0, -1), (-1, 1)):
                    if abs((az[j] - parting + 180) % 360 - 180) < 1:
                        deep = deep + .0035 * smoothstep(.9, 0, np.abs(x - side))
            nr = self.v.normal(p)
            groove = (np.abs(x) ** 2.6)[None] * deep * smoothstep(.03, .35, s)[:, None] * lerp(1, .5, s)[:, None]
            if inner:
                groove = groove + (.0045 * smoothstep(.86, 1, s))[:, None]
            # Grooves stop above the skin.
            groove = np.minimum(groove, .55 * (r(p) - r(low))[..., 0])
            p = p - nr * groove[..., None] - nr * (pinch * smoothstep(.22, 0, s))[:, None, None]
            p = np.where(r(p) < r(low), low, p)
            under = skull.CENTER + (low[-1] - skull.CENTER) * .955
            p = np.concatenate([p, under[None]], 0)
            own = bgeo.grid_normals(p)
            own = own * np.sign((own[:-1] * nr).sum())
            n = unit(lerp(own, np.concatenate([nr, nr[-1:]], 0), .62))
            strand = unit(np.gradient(p, axis=0))
            n = comb_light(n, -strand if reverse else strand, 1 - np.r_[s, 1.0] if reverse else np.r_[s, 1.0], x, i)
            m = cols + 1
            tri = grid_tris(rows + 1, m)
            v = p.reshape(-1, 3)
            f = np.cross(v[tri[:, 1]] - v[tri[:, 0]], v[tri[:, 2]] - v[tri[:, 0]])
            if (f * n.reshape(-1, 3)[tri[:, 0]]).sum() < 0:
                tri = tri[:, ::-1]
            ss = np.r_[s, 1.0]
            run = 1 - ss if reverse else ss
            uv = np.stack(np.broadcast_arrays(_tile(rng.integers(NARROW), x)[None], .02 + (.94 if reverse else .62) * run[:, None]), -1).reshape(-1, 2)
            ink = np.repeat(np.r_[np.full(rows - 1, .8), edge, 0.0], m)
            self.add(v, tri, uv, n.reshape(-1, 3), np.repeat(run, m), ink, t=t)

    # --- clumps ------------------------------------------------------------------------------------

    def clump(self, points, width, shape=(.55, .95, 1.0, .62, .0), thick=.0065, n=15, cols=6, ribs=1, wrap=.10, tile=None, lift=0.0, gap=.0035, roll=(0,), up=None,
              chains=(), start=0.0, t=None, wave=(0, 0, 0), rounding=.6, sink=.004, ink=.8, limp=None, free=False):
        """A lock with a domed top and a flat inside.

        points   keys of its middle line, root first
        shape    width at even steps from root to tip
        ribs     strands modelled across it
        wrap     radius of the head under it: broad locks bend around
        lift     metres above the volume that the line is kept at while it lies on the head
        gap      least distance to the skin
        roll     degrees it turns around its line, at even steps
        wave     (metres sideways, number of waves, phase)
        free     True for locks that may cross the volume: they are only kept out of the skin"""
        keys = np.array(points, float)
        p = catmull(keys, n)
        s = np.linspace(0, 1, n)
        at = lambda q: np.interp(s, np.linspace(0, 1, len(q)), q)
        fine = lambda q: np.interp(s, np.linspace(0, 1, 40), catmull(np.column_stack([np.linspace(0, 1, len(q)), q]), 40)[:, 1]) if len(q) > 2 else at(q)
        if not free:
            g = self.v.gauge(p)
            low = 1 + (lift + sink) / .11 * smoothstep(0, .25, s) - sink / .11
            hold = (p[:, 1] > self.v.y - .02) & (g < low)
            c = np.where((p[:, 1] > self.v.y)[:, None], self.v.c, np.column_stack([np.zeros(n), p[:, 1], np.zeros(n)]))
            p = np.where(hold[:, None], c + (p - c) * (low / np.maximum(g, 1e-3))[:, None], p)
        emerge = np.ones(n) if free else smoothstep(0, .20, s)
        p = p - self.v.normal(p) * ((1 - emerge) * (sink + thick * .5))[:, None]
        u = self.v.normal(p) if up is None else unit(np.broadcast_to(np.asarray(up, float), p.shape) if np.ndim(up) < 2 else catmull(up, n))
        tan = unit(np.gradient(p, axis=0))
        side = unit(np.cross(tan, u))
        if wave[0]:
            p = p + side * (wave[0] * np.sin(2 * np.pi * (wave[1] * s + wave[2])) * smoothstep(.12, .45, s))[:, None]
            tan = unit(np.gradient(p, axis=0))
            side = unit(np.cross(tan, u))
        u = np.cross(side, tan)
        r = np.radians(at(roll))[:, None]
        side, u = side * np.cos(r) + u * np.sin(r), u * np.cos(r) - side * np.sin(r)
        k = np.clip(fine(shape), 0, None)
        k[-1] = max(shape[-1], .015)
        half = width * k / 2
        x = np.sin(np.linspace(-1, 1, cols + 1) * 1.25) / np.sin(1.25)
        bump = (1 - np.abs(x) ** 2.4) ** .75
        if ribs > 1:
            bump = bump * (.72 + .28 * np.abs(np.cos(np.pi * ribs * (x + 1) / 2 + (0 if ribs % 2 else np.pi / 2))))
        body = thick * np.minimum(1, k / .55) ** .8 * lerp(.4, 1, emerge)
        bend = lambda q: q ** 2 * (half ** 2)[:, None] / (2 * wrap)
        top = p[:, None] + side[:, None] * (x * half[:, None])[..., None] + u[:, None] * (body[:, None] * bump - bend(x))[..., None]
        xb = np.array([1, .45, -.45, -1])
        low = p[:, None] + side[:, None] * (xb * half[:, None])[..., None] + u[:, None] * (-.35 * body[:, None] * np.array([0, 1, 1, 0]) - bend(xb))[..., None]
        if gap is not None:
            y = np.broadcast_to((gap * smoothstep(-.02, .10, s))[:, None], top.shape[:2])
            moved = clear(low, y[:, :4])
            push = np.linalg.norm(moved - low, axis=-1)
            # The lock as a whole goes where its inside had to go.
            way = (moved - low)[np.arange(n), push.argmax(1)]
            for _ in range(2):
                e = np.pad(way, ((1, 1), (0, 0)), mode="edge")
                way = np.where((np.linalg.norm(way, axis=1) > 1e-5)[:, None], way, (e[:-2] + e[2:]) / 2)
            top, low = top + way[:, None], low + way[:, None]
            top, low = clear(top, y + .0015), clear(low, y[:, :4])
        own = bgeo.grid_normals(top)
        own = own * np.sign((own * u[:, None]).sum())
        round_ = self.v.normal(top) if up is None else np.broadcast_to(u[:, None], top.shape)
        nt = comb_light(unit(lerp(own, round_, rounding)), tan[:, None], s, x, self.count + 5)
        nl = unit(lerp(-u[:, None], side[:, None] * xb[:, None], .3))
        m, mb = cols + 1, 4
        v = np.vstack([top.reshape(-1, 3), low.reshape(-1, 3)])
        nn = np.vstack([nt.reshape(-1, 3), nl.reshape(-1, 3)])
        t1, t2 = grid_tris(n, m), grid_tris(n, mb) + n * m
        fix = []
        for tr in (t1, t2):
            f = np.cross(v[tr[:, 1]] - v[tr[:, 0]], v[tr[:, 2]] - v[tr[:, 0]])
            fix.append(tr if (f * nn[tr[:, 0]]).sum() > 0 else tr[:, ::-1])
        tri = np.vstack(fix)
        if tile is None:
            tile = self.rng.integers(NARROW) if width < .042 else NARROW + self.count % 2
        self.count += 1
        lay = lambda q: np.stack(np.broadcast_arrays(_tile(tile, q)[None], .02 + .96 * s[:, None]), -1).reshape(-1, 2)
        w = np.clip(ink * np.minimum(1, half * 2 / .012), .06, 1) * smoothstep(-.02, .12, s)
        return self.add(v, tri, np.vstack([lay(x), lay(xb)]), nn, np.r_[np.repeat(s, m), np.repeat(s, mb)], np.r_[np.repeat(w, m), np.repeat(w, mb)], chains, start,
                        t or (0.0, self.tip), None if limp is None else smoothstep(limp[0], limp[1], np.r_[np.repeat(s, m), np.repeat(s, mb)]))

    # --- plaits, coils and knots -------------------------------------------------------------------

    def plait(self, points, width, turns, chains=(), start=0.0, t=(0.0, 1.0), up=None, sides=8, steps=10, shape=(.8, 1.0, 1.0, .9, .7), ink=.75, end=.04, tail=.05):
        """Three strands crossing each other `turns` times, closed by a tuft of `tail` metres."""
        n = int(turns * steps) + 1
        p = catmull(np.array(points, float), n)
        s = np.linspace(0, 1, n)
        k = np.interp(s, np.linspace(0, 1, len(shape)), shape) * width / 2
        tan = unit(np.gradient(p, axis=0))
        u = self.v.normal(p) if up is None else unit(np.broadcast_to(np.asarray(up, float), p.shape))
        side = unit(np.cross(tan, u))
        u = np.cross(side, tan)
        a = np.linspace(0, 2 * np.pi, sides + 1)
        for j in range(3):
            th = 2 * np.pi * (turns / 1.5 * s + j / 3)
            c = p + side * (k * .56 * np.sin(th))[:, None] + u * (k * .30 * np.sin(2 * th))[:, None]
            ct = unit(np.gradient(c, axis=0))
            cs = unit(np.cross(ct, u))
            cu = np.cross(cs, ct)
            fat = .92 + .18 * np.abs(np.cos(th))
            g = c[:, None] + cs[:, None] * (np.cos(a) * (k * .54 * fat)[:, None])[..., None] + cu[:, None] * (np.sin(a) * (k * .40 * fat)[:, None])[..., None]
            nr = unit(cs[:, None] * np.cos(a)[None, :, None] + cu[:, None] * np.sin(a)[None, :, None] * 1.2)
            nr = unit(lerp(nr, np.broadcast_to(u[:, None], nr.shape), .30 * np.clip(np.sin(a), 0, 1)[None, :, None]))
            v, tri = g.reshape(-1, 3), grid_tris(n, sides + 1)
            f = np.cross(v[tri[:, 1]] - v[tri[:, 0]], v[tri[:, 2]] - v[tri[:, 0]])
            if (f * nr.reshape(-1, 3)[tri[:, 0]]).sum() < 0:
                tri = tri[:, ::-1]
            # The drawing repeats with every crossing, so each bulge gets its own light.
            uv = np.stack(np.broadcast_arrays(_tile(j + 2, 1 - 2 * np.abs(((a / np.pi + .5) % 2) - 1))[None], .15 + .6 * np.abs(((turns * s / 1.5 + j / 3) % 1)[:, None] * 2 - 1)), -1)
            self.add(v, tri, uv.reshape(-1, 2), nr.reshape(-1, 3), np.repeat(s, sides + 1), np.full(len(v), ink), chains, start, (t[0], lerp(t[0], t[1], .9)))
        if tail:
            self.tuft(p[-1], tan[-1], width * .55, tail, chains, start, (lerp(t[0], t[1], .9), t[1]), u[-1])
        return p[-1], tan[-1], u[-1]

    def rope(self, points, width, pitch, chains=(), start=0.0, t=(0.0, 1.0), sides=6, steps=4, up=None, shape=(1, 1, 1, .85), ink=.6, limp=None):
        """A thin plait as one body: bulges on both sides take turns every `pitch` metres."""
        dense = catmull(np.array(points, float), 120)
        turns = np.linalg.norm(np.diff(dense, axis=0), axis=1).sum() / pitch
        n = int(turns * steps) + 1
        p = bgeo.resample(dense, n)
        s = np.linspace(0, 1, n)
        k = np.interp(s, np.linspace(0, 1, len(shape)), shape) * width / 2
        tan = unit(np.gradient(p, axis=0))
        u = self.v.normal(p) if up is None else unit(np.broadcast_to(np.asarray(up, float), p.shape))
        side = unit(np.cross(tan, u))
        u = np.cross(side, tan)
        a = np.linspace(0, 2 * np.pi, sides + 1) + np.pi / 6
        ca, sa = np.cos(a)[None], np.sin(a)[None]
        phase = np.pi * (turns * s[:, None] + .5 * (.5 + .5 * np.sign(ca) * np.abs(ca) ** .6) - .25 * np.abs(sa))
        fat = .70 + .42 * np.abs(np.sin(phase))
        g = p[:, None] + side[:, None] * (ca * fat * k[:, None])[..., None] + u[:, None] * (sa * fat * k[:, None] * .8)[..., None]
        g[:, -1] = g[:, 0]
        nr = bgeo.grid_normals(g)
        o = side[:, None] * ca[..., None] + u[:, None] * sa[..., None]
        nr = nr * np.sign((nr * o).sum())
        nr[:, 0] = nr[:, -1] = unit(nr[:, 0] + nr[:, -1])
        v, tri = g.reshape(-1, 3), grid_tris(n, sides + 1)
        f = np.cross(v[tri[:, 1]] - v[tri[:, 0]], v[tri[:, 2]] - v[tri[:, 0]])
        if (f * o.reshape(-1, 3)[tri[:, 0]]).sum() < 0:
            tri = tri[:, ::-1]
        # Dark between the bulges, where the drawing reaches the edge of a lock.
        uv = np.stack([_tile(2, np.clip(ca * (.35 + .62 * (1 - np.abs(np.sin(phase))) ** 2), -1, 1)), np.broadcast_to(.05 + .85 * s[:, None], phase.shape)], -1)
        self.add(v, tri, uv.reshape(-1, 2), nr.reshape(-1, 3), np.repeat(s, sides + 1), np.full(len(v), ink), chains, start, t, None if limp is None else np.repeat(smoothstep(*limp, s), sides + 1))
        return p[-1], tan[-1], u[-1]

    def tuft(self, at, d, width, length, chains=(), start=0.0, t=(.8, 1.0), up=(0, 0, 1), count=4, n=7, cols=4):
        """The brush below a tie."""
        d, up = unit(np.asarray(d, float)), unit(np.asarray(up, float))
        side = np.cross(d, up)
        for i in range(count):
            a = 2 * np.pi * (i + .3) / count
            o = side * np.cos(a) + up * np.sin(a)
            L = length * self.rng.uniform(.8, 1.1)
            q = [at - d * .006 + o * width * .10, at + d * L * .35 + o * width * .42, at + d * L * .7 + o * width * .36, at + d * L + o * width * self.rng.uniform(-.1, .3)]
            self.clump(q, width * 1.0, (.55, 1, .8, .4, 0), width * .30, n=n, cols=cols, up=o, chains=chains, start=start, t=t, gap=None, free=True, rounding=.3)

    def curl(self, points, radius, fat, turns, chains=(), start=0.0, t=(0.0, 1.0), sides=6, steps=9, phase=0.0, flat=.8, hand=1, u=None):
        """A corkscrew around a line."""
        n = max(6, int(turns * steps) + 1)
        p = catmull(np.array(points, float), n)
        s = np.linspace(0, 1, n)
        tan = unit(np.gradient(p, axis=0))
        up = self.v.normal(p)
        side = unit(np.cross(tan, up))
        up = np.cross(side, tan)
        th = 2 * np.pi * (turns * s + phase) * hand
        r = radius * np.interp(s, [0, .25, .8, 1], [.35, 1, .9, .45])
        c = p + side * (r * np.cos(th))[:, None] + up * (r * flat * np.sin(th))[:, None]
        ct = unit(np.gradient(c, axis=0))
        out = unit(c - p + up * radius * .6)
        cs = unit(np.cross(ct, out))
        out = np.cross(cs, ct)
        k = fat / 2 * np.interp(s, [0, .2, .7, 1], [.5, 1, .9, .12])
        a = np.linspace(0, 2 * np.pi, sides + 1)
        g = c[:, None] + cs[:, None] * (np.cos(a) * k[:, None])[..., None] + out[:, None] * (np.sin(a) * k[:, None] * .72)[..., None]
        nr = unit(cs[:, None] * np.cos(a)[None, :, None] + out[:, None] * np.sin(a)[None, :, None])
        nr = unit(lerp(nr, self.v.normal(g), .45))
        v, tri = g.reshape(-1, 3), grid_tris(n, sides + 1)
        f = np.cross(v[tri[:, 1]] - v[tri[:, 0]], v[tri[:, 2]] - v[tri[:, 0]])
        if (f * unit(cs[:, None] * np.cos(a)[None, :, None] + out[:, None] * np.sin(a)[None, :, None]).reshape(-1, 3)[tri[:, 0]]).sum() < 0:
            tri = tri[:, ::-1]
        uv = np.stack(np.broadcast_arrays(_tile(self.rng.integers(NARROW), 1 - 2 * np.abs(((a / np.pi + .5) % 2) - 1))[None], .05 + .9 * s[:, None]), -1)
        self.add(v, tri, uv.reshape(-1, 2), nr.reshape(-1, 3), np.repeat(s, sides + 1), np.full(len(v), .7), chains, start, t)

    def knot(self, at, axis, radius, squash=.82, coils=5, t=(.15, .8), fat=.55):
        """A bun: coils of hair wound around `axis`, closed by a turn on top."""
        at, axis = np.asarray(at, float), unit(np.asarray(axis, float))
        a0 = unit(np.cross(axis, [1.0, .2, .1]))
        b0 = np.cross(axis, a0)
        # Dark core that closes the gaps between the coils.
        th, ph = np.linspace(0, 2 * np.pi, 17), np.linspace(0, np.pi, 9)
        ball = lambda r: at + r * (np.sin(ph)[:, None, None] * (np.cos(th)[None, :, None] * a0 + np.sin(th)[None, :, None] * b0) + np.cos(ph)[:, None, None] * axis * squash)
        g = ball(radius * .80)
        n = unit(g - at)
        tri = grid_tris(9, 17)
        v = g.reshape(-1, 3)
        f = np.cross(v[tri[:, 1]] - v[tri[:, 0]], v[tri[:, 2]] - v[tri[:, 0]])
        tri = tri if (f * n.reshape(-1, 3)[tri[:, 0]]).sum() > 0 else tri[:, ::-1]
        self.add(v, tri, np.tile([.6, .1], (len(v), 1)), n.reshape(-1, 3), np.zeros(len(v)), np.full(len(v), .3), t=(t[0], t[0]))
        for i in range(coils):
            # Tilted turns, like wool on a ball.
            tilt, turn = np.radians(self.rng.uniform(16, 30)), 2 * np.pi * (i / coils + self.rng.uniform(-.05, .05))
            polar = np.radians(lerp(100, 48, i / max(coils - 1, 1)))
            n0 = unit(axis * np.cos(tilt) + (a0 * np.cos(turn) + b0 * np.sin(turn)) * np.sin(tilt))
            e1 = unit(np.cross(n0, a0 + .3 * b0))
            e2 = np.cross(n0, e1)
            w = np.linspace(0, 1.75 * np.pi, 9) + turn
            q = np.cos(w)[:, None] * e1 + np.sin(w)[:, None] * e2
            q = unit(q * np.sin(polar) + n0 * np.cos(polar))
            flat = q - axis * (q @ axis)[:, None] * (1 - squash)
            self.clump(at + flat * radius * .84, radius * fat * 1.5, (.35, .9, 1, .9, .25), radius * .24, n=20, cols=6, up=q, wrap=radius * .9, gap=None, free=True, t=t, rounding=.35, ribs=2)

    def tie(self, at, axis, radius, height=.010, chains=(), start=0.0, mat="cloth_accent", rigid=True):
        """A ribbon wound around a tail."""
        at, axis = np.asarray(at, float), unit(np.asarray(axis, float))
        a0 = unit(np.cross(axis, [1.0, .1, .2]))
        b0 = np.cross(axis, a0)
        th = np.linspace(0, 2 * np.pi, 19)
        prof = np.array([(-.5, .82), (-.45, 1.02), (-.15, 1.12), (.15, 1.12), (.45, 1.02), (.5, .82)])
        ring = np.cos(th)[:, None] * a0 + np.sin(th)[:, None] * b0
        g = at + ring[:, None] * (prof[:, 1] * radius)[None, :, None] + axis * (prof[:, 0] * height)[None, :, None]
        uv = np.stack(np.broadcast_arrays((th * radius)[:, None], prof[None, :, 0] * height), -1)
        return self.cloth(g, uv, ring[:, None], mat, chains, start, at if rigid else None)

    def cloth(self, g, uv, out, mat, chains=(), start=0.0, rigid=None, paint=None):
        v, tri = self.fig.head(g.reshape(-1, 3)), grid_tris(*g.shape[:2])
        f = np.cross(v[tri[:, 1]] - v[tri[:, 0]], v[tri[:, 2]] - v[tri[:, 0]])
        o = np.broadcast_to(out, g.shape).reshape(-1, 3)
        if (f * o[tri[:, 0]]).sum() < 0:
            tri = tri[:, ::-1]
        paint = paint or (lambda d: fabric.metal(d) if mat.startswith("metal") else fabric.cloth(d, "silk"))
        q = Part(v, tri, mat, uv.reshape(-1, 2), follow="hair", paint=paint, outline=.6)
        if chains:
            if rigid is None:
                q.w = self.fig.chain_weights(v, chains, start)
            else:
                q.w = {b: np.full(len(v), x[0]) for b, x in self.fig.chain_weights(self.fig.head(np.array([rigid], float)), chains, start).items()}
        self.parts.append(q)
        return q

    def ribbon(self, points, width, side, chains=(), start=0.0, mat="cloth_accent", thick=.0016, n=12, shape=(1, 1, 1, 1), rigid=None):
        """A flat band with two faces: bows and their ends."""
        p = catmull(np.array(points, float), n)
        k = np.interp(np.linspace(0, 1, n), np.linspace(0, 1, len(shape)), shape) * width / 2
        tan = unit(np.gradient(p, axis=0))
        sd = np.asarray(side, float)
        sd = unit(sd - tan * (tan @ sd)[:, None])
        nr = np.cross(sd, tan)
        x = np.array([-1, -.5, 0, .5, 1])
        run = np.r_[0, np.cumsum(np.linalg.norm(np.diff(p, axis=0), axis=1))]
        for sgn in (1, -1):
            g = p[:, None] + sd[:, None] * (x * k[:, None])[..., None] + nr[:, None] * (sgn * thick / 2 * np.array([.05, .8, 1, .8, .05]))[None, :, None]
            uv = np.stack(np.broadcast_arrays(x * k[:, None], run[:, None]), -1)
            self.cloth(g, uv, nr[:, None] * sgn, mat, chains, start, rigid)

    def bow(self, at, out, size, chains=(), start=0.0, tails=.09, down=(0, -1, 0)):
        """Two loops, a knot and two ends."""
        at, out = np.asarray(at, float), unit(np.asarray(out, float))
        dn = unit(np.asarray(down, float) - out * (np.asarray(down, float) @ out))
        sd = np.cross(out, dn)
        for s in (1, -1):
            loop = [at + out * .004, at + sd * s * size * .45 + out * .016 - dn * size * .20, at + sd * s * size + out * .008 - dn * size * .22, at + sd * s * size * .95 + out * -.002 - dn * .0,
                    at + sd * s * size * .45 + out * .000, at + out * .002]
            self.ribbon(loop, size * .62, dn, chains, start, n=16, shape=(.35, .9, 1.1, 1.0, .7, .35), rigid=at)
            if tails:
                end = [at + out * .004, at + sd * s * tails * .22 + dn * tails * .4 + out * .012, at + sd * s * tails * .36 + dn * tails * .75 + out * .008, at + sd * s * tails * .52 + dn * tails + out * .012]
                self.ribbon(end, size * .36, sd, chains, start, n=9, shape=(.4, .85, 1, 1.1), rigid=None if chains else at)
        g = np.linspace(0, 2 * np.pi, 11)
        prof = np.array([(-1, .55), (-.6, .95), (0, 1.1), (.6, .95), (1, .55)])
        r = size * .15
        knot = at + out * .006 + (np.cos(g)[:, None] * sd + np.sin(g)[:, None] * out)[:, None] * (prof[:, 1] * r)[None, :, None] + dn * (prof[:, 0] * r * 1.2)[None, :, None]
        self.cloth(knot, np.stack(np.broadcast_arrays((g * r)[:, None], prof[None, :, 0] * r), -1), (np.cos(g)[:, None] * sd + np.sin(g)[:, None] * out)[:, None], "cloth_accent", chains, start, at)


def images(scale=1, seed=11):
    """The strands: eight tiles for single locks and two broad ones. Every tile is edged like an inked
    lock, combed towards its tip and carries painted lights."""
    h, w = 1920, 2048
    rng = np.random.default_rng(seed)
    v = (np.arange(h, dtype=np.float32) / h)[:, None]
    out = np.ones((h, w), np.float32)
    for k in range(NARROW + 2):
        wide = k >= NARROW
        size = 512 if wide else 128
        x0 = 1024 + (k - NARROW) * 512 if wide else k * 128
        x = ((np.arange(size) + .5) / size * 2 - 1)[None].astype(np.float32) / .94
        lines = 5 if wide else 1
        q = x * (1 + .03 * np.sin(5 * v + k))
        tone = np.full((h, size), .90, np.float32)
        # Soft strands, each with its own height of light.
        n = 11 if wide else 4
        cuts = np.sort(np.r_[-1.1, (np.arange(1, n) + rng.uniform(-.3, .3, n - 1)) / n * 2 - 1, 1.1])
        for a, b in zip(cuts[:-1], cuts[1:]):
            f = np.clip((q - a) / (b - a), 0, 1)
            inside = (q >= a) & (q < b)
            hump = np.clip(np.sin(np.pi * f), 0, 1) ** .7
            tone += inside * (rng.uniform(-.045, .03) + .05 * (hump - .6))
            c, r = rng.uniform(.24, .34), rng.uniform(.05, .10)
            streak = np.exp(-((v - c - .02 * np.cos(np.pi * f)) / r) ** 4) * smoothstep(.25, .75, hump)
            low = np.exp(-((v - c - rng.uniform(.33, .42)) / (r * .8)) ** 4) * smoothstep(.45, .95, hump)
            tone += inside * (.12 * streak + .07 * low)
        # Ink between strands: thin, tapering at both ends.
        for _ in range(9 if wide else 3):
            at, y0, y1 = rng.uniform(-.8, .8), rng.uniform(-.1, .45), rng.uniform(.6, 1.1)
            s = np.clip((v - y0) / (y1 - y0), 0, 1)
            fine = np.clip(np.sin(np.pi * s), 0, 1) ** .7 * rng.uniform(.8, 1.4) * 2.2 / size
            line = smoothstep(fine * 1.6 + 1e-4, fine * .5, np.abs(q - at - .05 * np.sin(np.pi * s) * np.sign(at)))
            tone = lerp(tone, .52, .62 * line * (s > 0) * (s < 1))
        for _ in range(8 if wide else 2):
            at, y0 = rng.uniform(-.8, .8), rng.uniform(.0, .6)
            s = np.clip((v - y0) / rng.uniform(.2, .4), 0, 1)
            tone += .08 * np.exp(-((q - at) / (3.0 / size)) ** 2) * np.sin(np.pi * s)
        side = 1 - np.abs(x)
        m = size / 128
        tone *= 1 - .20 * np.exp(-np.clip(side, 0, 2) * m / .16) * smoothstep(.05, .35, v)
        tone = lerp(tone, .42, .75 * smoothstep(.075 / m, .02 / m, side) * smoothstep(.12, .45, v))
        tone *= lerp(.86, 1, smoothstep(0, .16, v)) * lerp(1, .93, smoothstep(.75, 1, v))
        out[:, x0:x0 + size] = tone
    out += .012 * bpaint.value_noise(h, w, 30, rng)
    # Shadows lean towards violet, like the hair of the heroine.
    c = np.clip(out, .25, 1)
    return {"hair": {"base": np.stack([c, c ** 1.14, c ** 1.03], -1).astype(np.float32)}}


__all__ = ["BACK", "MIDDLE", "LEFT", "RIGHT", "TAIL_LEFT", "Head", "Volume", "front", "images", "skull", "strands", "catmull", "lerp", "smoothstep", "unit"]

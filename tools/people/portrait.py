"""Bind facial details to the same animated surface as the underlying skin."""
import numpy as np

from iria import HEAD, MAIN


class Cheeks:
    """Cast the detail in the neutral head. Reuse its barycentric coordinates for
    every expression and body shape so changing a recipe cannot detach it.
    """

    def __init__(self, tailor):
        self.tailor = tailor
        node = next(n for n in tailor.g['nodes'] if n['name'] == 'head')
        mesh = tailor.g['meshes'][node['mesh']]
        skin = next(p for p in mesh['primitives'] if tailor.materials[p['material']] == 'face_head')
        read = tailor.kit.rows
        self.targets = dict(zip(mesh['extras']['targetNames'], skin['targets']))
        xyz = read(skin['attributes']['POSITION'])
        tri = read(skin['indices']).astype(int).reshape(-1, 3)
        tri = tri[(xyz[tri, 2].min(1) > .045) & (xyz[tri, 1].max(1) > 1.43)]
        m = np.concatenate((xyz[tri, :2], np.ones((*tri.shape, 1))), axis=-1)
        good = np.abs(np.linalg.det(m)) > 1e-11
        self.inv = np.linalg.inv(m[good])
        self.tri = tri[good]
        self.depth = xyz[self.tri, 2]
        self.samples = []

    def patch(self, xy, wrap=False):
        points = []
        for x, y in xy.reshape(-1, 2):
            w = np.array([x, y, 1.]) @ self.inv
            z = (w * self.depth).sum(axis=1)
            z[w.min(axis=1) < -1e-6] = -1
            i = np.argmax(z)
            if z[i] < 0:
                raise ValueError('Mark outside the cheek')
            points.append([x, y, z[i] + .00071])
            self.samples.append((self.tri[i], w[i]))
        self.tailor.sheet(MAIN, np.array(points).reshape(*xy.shape[:2], 3), HEAD, ink=0, wrap=wrap)

    def finish(self, name):
        tailor = self.tailor
        tailor.finish(name)
        mesh = tailor.g['meshes'][-1]
        primitive, = mesh['primitives']
        assert len(self.samples) == tailor.g['accessors'][primitive['attributes']['POSITION']]['count']
        names, targets = [], []
        ids, weights = map(np.asarray, zip(*self.samples))
        for key, target in self.targets.items():
            delta = tailor.kit.rows(target['POSITION'])
            move = np.einsum('ij,ijk->ik', weights, delta[ids])
            if np.max(np.abs(move)) > 1e-6:
                names.append(key)
                targets.append(dict(POSITION=tailor.accessor(move)))
        mesh['extras'] = dict(targetNames=names)
        primitive['targets'] = targets

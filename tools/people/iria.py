"""Signature pieces for Iria. Run after the standard kit export, or directly on
the checked-in kit. Works in bind space so neither the original animation library
nor a new body bake is needed. Requires NumPy. See docs/concept/iria.jpeg.
"""
import argparse
import json
from collections import defaultdict
from math import pi, sin, cos
from pathlib import Path

import numpy as np

from check import Kit

X, Y, Z = np.eye(3)
TAU = 2 * pi
HEAD = 'Head'
GOLD = 'metal_trim'
HAIR = 'hair_main'
MAIN, SECOND, RED, LEATHER = 'cloth_main', 'cloth_second', 'cloth_accent', 'cloth_leather'


def unit(v):
    return v / np.maximum(np.linalg.norm(v, axis=-1, keepdims=True), 1e-10)


def curve(points, count):
    """Catmull-Rom through the design points."""
    p = np.array([points[0], *points, points[-1]], float)
    s = np.linspace(0, len(points)-1, count)
    i = np.minimum(s.astype(int), len(points)-2)
    t = (s-i)[:, None]
    a,b,c,d = (p[i+k] for k in range(4))
    return b + t*.5*(c-a + t*(2*a-5*b+4*c-d + t*(3*(b-c)+d-a)))


def blend(a, b, t):
    t = max(0, min(1, t))
    return {a:1-t, b:t}


def torso(p):
    y = p[1]
    if y < 1.04:
        return blend('pelvis','spine_01',(y-.94)/.10)
    if y < 1.16:
        return blend('spine_01','spine_02',(y-1.04)/.12)
    return blend('spine_02','spine_03',(y-1.16)/.10)


def coat(p):
    x,y,z = p
    if y >= .99:
        return torso(p)
    a = np.arctan2(-x, z)
    # Eight existing coat chains surround the hips in clockwise order.
    angles = np.array([-15,15,57,106,157,203,254,303,345,375])
    h = np.interp(np.degrees(a)%360, angles, np.arange(-1,9))
    j = int(np.floor(h))
    t = h-j
    level = np.interp(y,[.29,.46,.62,.78,.94,.99],[4,3,2,1,0,-1])
    k = int(np.floor(level))
    out = defaultdict(float)
    for side,w in [(j,1-t),(j+1,t)]:
        for n,f in [(k,1-(level-k)),(k+1,level-k)]:
            if f*w > .00001:
                bone = 'pelvis' if n < 0 else f'spring_coat_{side%8}_{n+1 if n<4 else "end"}'
                out[bone] += w*f
    return out


class Tailor:
    signature = 'iria'
    sex = 'f'

    def __init__(self, path, draft):
        self.path = path
        self.draft = draft
        self.cut = json.loads(Path(__file__).with_name('iria_pattern.json').read_text())
        self.kit = Kit(path)
        self.g = g = self.kit.g
        self.joints = [g['nodes'][i]['name'] for i in g['skins'][0]['joints']]
        self.materials = [m['name'] for m in g['materials']]
        self.pending = defaultdict(list)
        self.data = bytearray()
        self.armature = g['nodes'][g['scenes'][0]['nodes'][0]]
        # Replace only our own appendices on subsequent runs.
        if self.signature == 'iria' and any(b['uri']=='iria.bin' for b in g['buffers']):
            # All signature buffers are appended in the order in signatures.py.
            first_buffer = next(i for i,b in enumerate(g['buffers']) if b['uri']=='iria.bin')
            del g['buffers'][first_buffer:]
            start = next(i for i,v in enumerate(g['bufferViews']) if v['buffer']==len(g['buffers']))
            first = next(i for i,v in enumerate(g['accessors']) if v.get('bufferView',-1)>=start)
            node = next(i for i,n in enumerate(g['nodes']) if n['name']=='hair:iria')
            if any('signature' not in n.get('extras',{}).get('tags',[]) for n in g['nodes'][node:]):
                raise ValueError('Unexpected kit pieces after Iria. Rebuild from the base kit.')
            del g['meshes'][g['nodes'][node]['mesh']:]
            del g['nodes'][node:]
            del g['bufferViews'][start:]
            del g['accessors'][first:]
            self.armature['children'] = [i for i in self.armature['children'] if i<node]

    def accessor(self, x, dtype='<f4', bounds=False):
        g = self.g
        x = np.asarray(x, dtype=dtype).reshape(len(x),-1)
        self.data.extend(bytes(-len(self.data)%4))
        view = dict(buffer=len(g['buffers']), byteOffset=len(self.data), byteLength=x.nbytes)
        self.data.extend(x.tobytes())
        g['bufferViews'].append(view)
        a = dict(bufferView=len(g['bufferViews'])-1, componentType={'<f4':5126,'<u2':5123,'u1':5121}[dtype],
                 count=len(x), type=['SCALAR','VEC2','VEC3','VEC4'][x.shape[1]-1])
        if bounds:
            a.update(min=x.min(0).tolist(),max=x.max(0).tolist())
        g['accessors'].append(a)
        return len(g['accessors'])-1

    def finish(self, name, hides=()):
        g = self.g
        prim = []
        for material, parts in self.pending.items():
            v,tri,col,uv,bones = zip(*parts)
            idx = np.concatenate([t+offset for t,offset in zip(tri,np.cumsum([0]+list(map(len,v))))])
            v = np.concatenate(v)
            a,b,c = v[idx].transpose(1,0,2)
            face = unit(np.cross(b-a,c-a))
            normals = np.zeros_like(v)
            for i in range(3):
                np.add.at(normals,idx[:,i],face)
            normals = unit(normals)
            normals[np.linalg.norm(normals,axis=1)<.5] = Z
            j = np.zeros((len(v),4),int)
            w = np.zeros((len(v),4))
            for i,weights in enumerate(sum(bones,[])):
                for n,(joint,f) in enumerate(weights.items()):
                    j[i,n] = self.joints.index(joint)
                    w[i,n] = f
            attr = dict(POSITION=self.accessor(v,bounds=True),NORMAL=self.accessor(normals),
                        TEXCOORD_0=self.accessor(np.concatenate(uv)),COLOR_0=self.accessor(np.concatenate(col)),
                        JOINTS_0=self.accessor(j,'u1'),WEIGHTS_0=self.accessor(w))
            prim.append(dict(attributes=attr,material=self.materials.index(material),mode=4,
                             indices=self.accessor(idx.ravel(),'<u2')))
        self.pending.clear()
        self.armature['children'].append(len(g['nodes']))
        g['nodes'].append(dict(name=name,mesh=len(g['meshes']),skin=0,
                               extras=dict(tags=['signature',self.sex],hides=list(hides))))
        g['meshes'].append(dict(name=name,primitives=prim))

    def write(self):
        data = self.path.with_name(self.signature + '.bin')
        data.write_bytes(self.data)
        self.g['buffers'].append(dict(uri=data.name,byteLength=len(self.data)))
        lines = [f'"{k}":[\n'+',\n'.join(json.dumps(x,separators=(',',':')) for x in v)+'\n]'
                 if isinstance(v,list) else f'"{k}":{json.dumps(v)}' for k,v in self.g.items()]
        self.path.write_bytes(('{\n'+',\n'.join(lines)+'\n}\n').encode())

    def sheet(self, mat, points, bind, ink=.45, flip=False, wrap=True, shade=.0, silver=0.):
        """The grid winds along the row first, then between rows."""
        p = np.array(points, float)
        rows,cols,_ = p.shape
        n = cols if wrap else cols-1
        i,j = np.mgrid[0:rows-1,0:n]
        a = (i*cols+j).ravel()
        b = (i*cols+(j+1)%cols).ravel()
        tri = np.r_[np.c_[a,b,b+cols],np.c_[a,b+cols,a+cols]]
        if flip:
            tri = tri[:,::-1]
        v = p.reshape(-1,3)
        col = np.ones((rows,cols,4))
        col[:,:,3] = ink
        # Neutral swatches of the exported cloth and brass atlases.
        uv = np.empty((rows,cols,2))
        uv[:] = (.363525,.011963) if mat==GOLD else (.685669,.11145)
        if mat == HAIR:
            t = np.linspace(0,1,rows)[:,None]
            # A lock samples a distinct part of the shared hand-drawn atlas.
            # Project both sides onto one strip, leaving the seam at the edge.
            # Narrow wisps need fewer strokes than the entire crown.
            a = np.arange(cols)*TAU/cols
            radius = np.linalg.norm(p - p.mean(1, keepdims=True), axis=2).max()
            phase = (len(self.pending[HAIR])*.61803398875) % 1.
            width = np.clip(radius*1.47, .008, .105)
            across = np.cos(a + .18*np.sin(t*pi))
            streak = .068*np.cos(a*2 + phase*pi + t*.86)
            col[:,:,0] = np.clip(.09 + shade + .58*t + streak,0,1)
            # Keep the green channel at one on naturally pigmented hair.
            col[:,:,1] = 1. - silver*np.clip(.90 - .15*across + streak, .56, 1.)
            col[:,:,3] *= 1.45
            uv[:,:,0] = .125 + .75*phase + width*across
            uv[:,:,1] = .03 + .87*t
        bones = [{bind:1} if isinstance(bind,str) else bind(point) for point in v]
        self.pending[mat].append((v,tri,col.reshape(-1,4),uv.reshape(-1,2),bones))

    def tube(self, mat, controls, r, bind=HEAD, wide=1, axis=Z, count=15, sides=8, ink=.44, shade=0):
        path = curve(controls,count)
        tangent = unit(np.gradient(path,axis=0))
        u = unit(np.cross(tangent,axis))
        if (np.linalg.norm(u,axis=1)<.5).any():
            u = unit(np.cross(tangent,Y if abs(tangent[0,1])<.9 else X))
        v = np.cross(tangent,u)
        radius = np.interp(np.linspace(0,1,count),np.linspace(0,1,len(r)),r) if isinstance(r,(tuple,list)) else np.full(count,r)
        a = np.arange(sides)*TAU/sides
        surface = path[:,None,:] + radius[:,None,None]*(u[:,None,:]*np.cos(a)[None,:,None]*wide + v[:,None,:]*np.sin(a)[None,:,None])
        self.sheet(mat,surface,bind,ink,shade=shade)

    def oval(self,mat,center,radii,bind,ink=.35,n=14):
        x,y,z = radii
        self.sheet(mat,[[center+np.array([x*cos(b)*sin(a),y*sin(b),z*cos(b)*cos(a)])
                         for a in np.arange(n)*TAU/n] for b in np.linspace(-1.568,1.568,9)],bind,ink)

    def hair(self):
        # A swept shell with a high hairline, low at the nape.
        angles = np.arange(36)*TAU/36
        rows = []
        for t in np.linspace(.001,1,12):
            row = []
            for a in angles:
                h = t*(1.80-.60*cos(a)-.12*cos(2*a))
                row.append([.094*sin(h)*sin(a),1.562+.129*cos(h),.009+.109*sin(h)*cos(a)])
            rows.append(row)
        self.sheet(HAIR,rows,HEAD,.48,flip=True)
        self.oval(HAIR,[.059,1.672,-.073],[.078,.072,.08],HEAD,n=20)
        if self.draft:
            self.locks()
        else:
            self.updo()
        self.finish('hair:iria')

    def locks(self):
        self.tube(HAIR,[[.057,1.64,.058],[.019,1.631,.11],[-.038,1.574,.126],[-.08,1.535,.109],[-.129,1.549,.091]],[.007,.026,.022,.012,.0004],wide=1.55)
        for s in [-1,1]:
            self.tube(HAIR,[[s*x,y,z] for x,y,z in [(.066,1.595,.065),(.09,1.538,.061),(.078,1.48,.072),(.104,1.431,.066),(.081,1.36,.082)]],[.013,.018,.012,.009,.0004])

    def ring(self, mat, center, u, v, r, bind, n=20, sides=6):
        a = np.linspace(0,TAU,n+1)
        path = np.array(center)+np.outer(np.cos(a),u)+np.outer(np.sin(a),v)
        self.tube(mat,path,r,bind,axis=unit(np.cross(u,v)),count=n+1,sides=sides,ink=.32)

    def updo(self):
        # Wide lock spreading from her left temple, finer flyaways framing it.
        def sweep(points,radii,wide=1.35,axis=Z,bind=HEAD,shade=0,n=16):
            self.tube(HAIR,points,radii,bind,wide*1.09,axis,n,8,.30,shade)

        sweep([[.04,1.655,.083],[.007,1.626,.122],[-.042,1.581,.119],
               [-.084,1.555,.089],[-.134,1.568,.06]],[.007,.021,.02,.011,.0005],1.48)
        sweep([[.046,1.629,.075],[.021,1.601,.117],[-.017,1.57,.118],
               [-.048,1.549,.107],[-.099,1.546,.09]],[.008,.013,.010,.007,.0002],shade=.18)
        sweep([[.031,1.639,.089],[.002,1.652,.105],[-.049,1.627,.111],
               [-.088,1.594,.09],[-.146,1.604,.035]],[.007,.016,.017,.008,.0002],1.69)
        sweep([[-.014,1.655,.068],[-.072,1.64,.076],[-.109,1.572,.059],
               [-.137,1.573,.03]],[.011,.012,.008,.0002],shade=.13)
        sweep([[.027,1.662,.051],[.039,1.622,.102],[.069,1.576,.104],
               [.102,1.556,.072],[.118,1.563,.022]],[.008,.02,.018,.011,.0003],1.45)
        sweep([[.026,1.637,.064],[.033,1.605,.112],[.053,1.575,.113],
               [.084,1.56,.103]],[.009,.009,.006,.0003],shade=.19)
        sweep([[.004,1.642,.081],[.024,1.589,.123],[.014,1.562,.121],
               [.002,1.547,.117]],[.008,.005,.003,.00015],shade=.16)
        # Each curl has a shorter loose strand with a slightly different turn.
        for s in [-1,1]:
            def follow(p):
                w = max(0,min(1,(1.527-p[1])/.135))*.92
                return {HEAD:1-w,'spring_hair_front_'+('l' if s>0 else 'r')+'_2':w}
            def side(*points):
                return [[s*x,y,z] for x,y,z in points]
            sweep(side((.078,1.586,.051),(.098,1.528,.06),(.076,1.487,.081),(.1,1.443,.083),
                       (.084,1.406+.008*s,.097),(.106,1.392+.012*s,.095)),
                  [.014,.016,.011,.009,.006,.0002],1.18,bind=follow,n=24)
            sweep(side((.07,1.556,.065),(.078,1.51,.085),(.068,1.473,.09),(.088,1.453,.1),
                       (.08,1.431,.102)),[.004,.006,.003,.003,.0002],bind=follow,shade=.2)
            sweep(side((.068,1.581,.019),(.093,1.536,.022),(.084,1.479,.003),(.11,1.451,-.01),
                       (.084,1.415,.015)),[.011,.016,.011,.005,.0003],bind=follow)
            sweep(side((.092,1.541,.056),(.114,1.502,.065),(.092,1.455,.074),
                       (.115,1.405+.012*s,.063),(.101,1.379+.012*s,.072)),
                  [.002,.004,.002,.002,.0001],bind=follow,shade=.23,n=16)
            for j in range(3):
                d = .029*j
                sweep(side((.021,1.663,.076-d),(.081,1.627+d*.45,.066-d),
                           (.094,1.569+d,.01-d),(.073,1.561+d,-.065),
                           (.024,1.601+d,-.075)),[.01,.016,.016,.012,.0003],1.29,X,shade=.035*j)
            sweep(side((.053,1.551,-.035),(.087,1.485,-.042),(.055,1.45,-.04),
                       (.036,1.43,-.054)),[.015,.016,.009,.0002],axis=X)
        # Draw the nape up in separate ribbons of hair.
        for j in range(-3,4):
            a = .395*j+.053*sin(j*4)
            sweep([[.063*sin(a),1.454+.006*abs(j)+.01*sin(4*j),-.067*cos(a)],
                   [.09*sin(a),1.54,-.094*cos(a)],[.092*sin(a)+.013,1.596,-.1*cos(a)],
                   [.05+.031*sin(a),1.65,-.101]],[.0004,.018,.019,.008],1.47,shade=.04*cos(j*5))
        # Interlocking loops around the off-centre knot.
        center = np.array([.059,1.672,-.073])
        for j in range(9):
            a = TAU*j/9
            points = [center+np.array([sin(a+t*.91)*cos(t)*.081,
                                       cos(a+t*.91)*cos(t)*.074,.087*sin(t)])
                      for t in np.linspace(-1.46,1.46,10)]
            sweep(points,[.01,.021,.022,.021,.007],1.51,[sin(a),cos(a),0],shade=.035*(j%3))
        sweep([[.094,1.621,.044],[.111,1.692,.039],[.076,1.743,.014],[.022,1.746,-.013],
               [.006,1.691,-.008]],[.005,.014,.015,.013,.004],shade=.1)
        sweep([[-.058,1.647,.033],[-.05,1.71,.03],[-.014,1.725,.017],
               [.019,1.689,.01]],[.006,.009,.008,.001])
        sweep([[.024,1.631,.072],[.041,1.659,.047],[.086,1.659,.033],[.127,1.624,.016],
               [.149,1.601,-.053]], [.004,.017,.015,.013,.002],1.47,shade=.11)
        sweep([[.019,1.642,.062],[.045,1.675,.037],[.095,1.69,.024],[.142,1.676,.003],
               [.142,1.648,-.054]], [.004,.015,.012,.011,.002],1.52,shade=.04)
        sweep([[.042,1.663,.04],[.062,1.704,.036],[.101,1.707,.025],
               [.146,1.69,-.038]], [.007,.012,.008,.0003],1.1)
        sweep([[-.044,1.627,.09],[-.112,1.62,.069],[-.126,1.557,.041],
               [-.137,1.538,.065]], [.002,.005,.003,.0002])
        sweep([[-.008,1.644,.117],[-.077,1.609,.131],[-.116,1.564,.099],
               [-.103,1.523,.091],[-.085,1.54,.109]], [.001,.004,.003,.002,.0002],shade=.28)
        sweep([[.045,1.627,.095],[.012,1.583,.122],[-.022,1.546,.115],
               [-.048,1.534,.108]],[.005,.01,.004,.0002],shade=.04)
        # Brass valve pin and streaming silk ties.
        c = np.array([.111,1.634,.067])
        u = unit(X-Z*.57)
        self.ring(GOLD,c,u*.032,Y*.032,.004,HEAD)
        self.ring(GOLD,c+Z*.002,u*.032,Y*.032,.0019,HEAD)
        self.oval(GOLD,c,[.009,.009,.009],HEAD,n=9)
        for a in np.arange(5)*TAU/5:
            self.tube(GOLD,[c,c+.031*(cos(a)*u+sin(a)*Y)],.0026,axis=Z,count=2,sides=5)
        for j in [0,1]:
            def silk(p):
                return blend(HEAD,'spring_hair_tail_l_a_1',min(.62,(p[0]-.145)*5.5))
            self.tube(RED,[[.108,1.635,-.045],[.16,1.62,-.063],[.196,1.585+.024*j,-.08],
                           [.201+.042*j,1.551+.031*j,-.066],[.187+.083*j,1.51+.033*j,-.049],
                           [.198+.068*j,1.476+.045*j,-.062],[.224+.023*j,1.457+.059*j,-.079]],
                      [.002,.003,.0022,.0031,.0021,.0026,.0002],silk,wide=5.4,
                      axis=Z,ink=.29,count=21)

    def train(self):
        # Wrap opens diagonally at the front. The longest pleats hang at the back.
        a = np.linspace(0,TAU,55)
        rows = []
        # Ten flared panels, with an asymmetric cut after assembly.
        expansion = 10*(self.cut['panel_hem']-self.cut['panel_top'])/TAU/.785
        for t in np.linspace(0,1,15):
            end = .798 - .55*abs(np.sin(.5*a))**.75 + .085*np.sin(a)
            y = 1.033*(1-t)+end*t
            angle = a + (.18-.43*t)*np.cos(.5*a)**2
            flare = 1.033-y
            folds = (.031*np.sin(angle*10+.72*t)+.009*np.sin(angle*20+.95*t))*t**.72
            x = (.154+expansion*flare+folds)*np.sin(angle)
            x *= 1-.087*np.exp(-((y-.71)/.16)**2)
            z = (.134+.95*expansion*flare+folds)*np.cos(angle) + .011-.058*flare
            rows.append(np.c_[x,y,z])
        self.sheet(MAIN,rows,coat,.58,flip=True,wrap=False)
        inside = np.array(rows)*[.98,1,.98]
        self.sheet(SECOND,inside,coat,.22,wrap=False)
        self.sheet(MAIN,[rows[-1],inside[-1]],coat,.42,flip=True,wrap=False)
        if not self.draft:
            for side in [0,-1]:
                self.sheet(MAIN,[np.array(q)[:,side] for q in (rows,inside)],coat,.3,flip=side==0,wrap=False)
                self.tube(RED,np.array(rows)[:,side],.004,coat,axis=X,count=24,ink=.28)
            self.tube(RED,rows[-1],.0043,coat,axis=Y,count=109,ink=.29)
            # A second scalloped flounce on top of the train.
            # Sample each pleat at its new height. Moving just its Y coordinate
            # would push the low side of the flounce through the skirt.
            level = np.linspace(0,10,11)[:,None]*(1-.062*np.sin(a)/(1.033-end))
            step = np.floor(level).astype(int)
            col = np.arange(len(a))
            base = np.array(rows)
            outer = base[step,col]+(base[step+1,col]-base[step,col])*(level-step)[:,:,None]
            outer[:,:,[0,2]] *= np.linspace(1.05,1.094,11)[:,None,None]
            self.sheet(MAIN,outer,coat,.44,flip=True,wrap=False)
            self.sheet(SECOND,outer*[.98,1,.98],coat,.27,wrap=False)
            self.tube(RED,outer[-1],.0046,coat,axis=Y,count=109,ink=.3)
            for j in [0,-1]:
                self.tube(RED,outer[:,j],.004,coat,axis=X,count=11,sides=6,ink=.27)
            self.sheet(MAIN,[outer[-1],outer[-1]*[.98,1,.98]],coat,.36,flip=True,wrap=False)
            for side in [0,-1]:
                self.sheet(MAIN,[outer[:,side],outer[:,side]*[.98,1,.98]],coat,.32,
                           flip=side==0,wrap=False)
            self.finish('over:iria')
            # Narrow bound seams follow the grain and the two layers.
            for j in [5,11,17,23,29,35,41,47,52]:
                self.tube(LEATHER,outer[:,j]*[1.006,1,1.006],.0023,coat,count=11,sides=5,ink=.22)
                self.tube(LEATHER,np.array(rows[9:])[:,j]*[1.007,1,1.007],.0024,coat,count=6,sides=5,ink=.22)
            # Twin glints near the long point of the train.
            for j in [6,8,26,28]:
                center = outer[-2,j]*[1.02,1,1.02]
                u = unit(outer[-2,j+1]-outer[-2,j-1])
                v = unit(outer[-3,j]-outer[-1,j])
                self.tube(RED,[center+u*.012*sin(a)+v*.021*cos(a) for a in np.arange(5)*pi*.5],
                          .0028,coat,axis=unit(np.cross(u,v)),count=5,sides=6)
            self.finish('extra:iria_pleats')
        else:
            self.finish('over:iria')

    def band(self,mat,levels,bind=torso,n=32,ink=.35):
        # Rings from bottom to top, specified by lateral radius and back/front.
        rows = []
        for y,x,back,front in levels:
            rows.append([[x*sin(a),y,(front+back+(front-back)*cos(a))*.5] for a in np.arange(n)*TAU/n])
        self.sheet(mat,rows,bind,ink)

    def sleeves(self):
        # The extra width of the two sleeve panels gathers into the rolled cuff.
        cut = self.cut
        wrist = cut['cuff_opening']/TAU
        full = cut['sleeve_opening']/TAU
        excess = full-wrist
        hem = .13+cut['sleeve_length']-.012
        depth = cut['cuff_depth']
        a = np.arange(32)*TAU/32
        for sign,side in [(1,'l'),(-1,'r')]:
            def joint(p):
                x = abs(p[0])
                if x < .17:
                    return blend('spine_03','upperarm_'+side,(x-.091)/.079)
                return blend('upperarm_'+side,'lowerarm_'+side,(x-.322)/.072)

            def section(x, radius, tuck=0, tilt=0):
                phase = 6*a+sign*x*9
                r = radius+tuck*excess*(.46*np.cos(phase)-.13*np.cos(2*phase)+.16*np.sin(3*a))
                return np.c_[sign*(x+tilt*np.sin(2*a+.7)),1.314+r*np.cos(a),
                             -.037+r*np.sin(a)]

            puff = [section(x,r,k) for x,r,k in [
                (.058,.028,0),(.096,.057,0),(.124,.067,.12),(.151,.069,.30),
                (.196,.064,.33),(.236,.062,.5),(.28,full,.65),
                (.31,full+.006,.94),(.332,full+.009,1.1),
                (.346,full,1.32),(.355,wrist+.005,.56),(.365,wrist,0)]]
            self.sheet(MAIN,puff,joint,flip=sign<0)
            cuff = [section(hem+depth*t,wrist+r,0,.004) for t,r in [
                (-1.34,-.002),(-1.39,.009),(-1.30,.014),(-1.12,.014),
                (-.82,.01),(-.64,.011),(-.55,.014),(-.26,.012),
                (-.1,.009),(0,.01),(.06,.004),(.01,-.009)]]
            self.sheet(MAIN,cuff,joint,flip=sign<0)
            # Tapered creases trace the actual valleys between gathers.
            for j in range(6):
                crease = []
                for row in puff[4:11]:
                    radius = np.hypot(row[:,1]-1.314,row[:,2]+.037)
                    k = (round((j+.5)*len(a)/6-sign*abs(row[0,0])*9*len(a)/(6*TAU)))%len(a)
                    index = min([(k+i)%len(a) for i in [-1,0,1]],key=lambda i:radius[i])
                    crease.append(row[index])
                self.tube(RED,crease,[.0002,.0013,.0023,.0006],joint,
                          axis=Y,count=9,sides=5,ink=.13)
            for row,mat in [(cuff[4],RED),(cuff[-2],MAIN),(puff[4],RED)]:
                self.tube(mat,[*row,row[0]],.0019,joint,axis=X,count=33,sides=5,ink=.23)

    def jacket(self):
        # A separate fitted waistcoat and an open, lined bolero. Turn the lining
        # back over the front edges so the binding follows the same deformation.
        self.sleeves()
        self.band(SECOND,[(.985,.15,-.11,.126),(1.03,.148,-.077,.126),
                          (1.09,.123,-.048,.13),(1.14,.116,-.041,.131),
                          (1.18,.115,-.039,.126),(1.23,.112,-.043,.131),
                          (1.285,.103,-.052,.126),(1.36,.08,-.055,.093)])
        rows = []
        for y,r,back,front,opening in [
            (1.185,.135,-.088,.145,.55),(1.197,.131,-.085,.147,.52),
            (1.235,.139,-.093,.156,.47),(1.269,.146,-.10,.155,.34),
            (1.307,.154,-.112,.139,.19),(1.34,.155,-.109,.12,.05),
            (1.365,.15,-.105,.102,0),(1.38,.115,-.09,.082,0),
            (1.389,.046,-.06,.055,0)]:
            a = np.linspace(opening,TAU-opening,45)
            fold = .003*np.sin(a*12+y*6)
            rows.append(np.c_[(r+fold)*np.sin(a), y-.01*np.cos(a*2)*opening,
                              (front+back)*.5+((front-back)*.5+fold)*np.cos(a)])
        rows = np.array(rows)
        lining = rows*[.961,1,.961]
        self.sheet(MAIN,rows,torso,wrap=False)
        self.sheet(SECOND,lining,torso,flip=True,wrap=False)
        self.sheet(SECOND,[lining[0],rows[0]],torso,flip=True,wrap=False)
        self.tube(SECOND,rows[0],.005,torso,axis=Y,count=52,ink=.33)
        self.tube(SECOND,rows[1],.0018,torso,axis=Y,count=52,ink=.19,sides=5)
        for j in [0,-1]:
            self.sheet(SECOND,[lining[:,j],rows[:,j]],torso,wrap=False,flip=j==0)
            self.tube(SECOND,rows[:7,j],.005,torso,wide=1.25,ink=.27)
            self.tube(SECOND,rows[:7,1 if j==0 else -2],.0019,torso,ink=.21)
        self.finish('top:iria',['chest','belly','upper_arms'])

    def trimmings(self):
        # Golden piping, the two flashes of the ferry, and a silk scarf.
        for s in [-1,1]:
            self.tube(MAIN,[[s*x,y,z] for x,y,z in [(.057,1.257,.109),(.046,1.196,.12),(.042,1.157,.127),
                      (.048,1.085,.125),(.061,1.024,.114)]],.0025,torso,ink=.20)
            for i in range(5):
                self.oval(GOLD,[s*.018,1.077+i*.036,.131],[.006,.006,.005],torso,n=8)
        self.band(RED,[(1.336,.07,-.09,.11),(1.351,.105,-.12,.124),
                       (1.366,.099,-.117,.108),(1.372,.103,-.114,.109),
                       (1.395,.086,-.099,.09),(1.408,.073,-.083,.071),
                       (1.412,.046,-.058,.042)],'spine_03')
        # Wrap the neck twice. One fold tucks under a raised knot, the
        # other runs diagonally down to the twin diamond clasp.
        for i in [0,1]:
            dy = i*.017
            self.tube(RED,[[-.089,1.386-dy,.014],[-.066,1.391-dy,.078],
                           [-.026,1.382-dy,.108],[.017,1.368-dy,.121],
                           [.052,1.37,.123]], [.004,.008,.008,.007,.004],
                      'spine_03',wide=1.55,axis=Z,ink=.59)
        self.oval(RED,[.048,1.369,.126],[.029,.026,.019],'spine_03')
        self.tube(RED,[[.028,1.377,.12],[.048,1.384,.137],[.068,1.371,.134],
                       [.059,1.35,.127]], [.005,.009,.008,.002],torso,wide=1.2,ink=.54)
        self.tube(RED,[[.053,1.366,.127],[.081,1.354,.133],[.097,1.324,.128],
                       [.127,1.3,.107],[.119,1.28,.106]],
                  [.004,.008,.005,.007,.0003],torso,wide=2.55,ink=.53)
        self.tube(RED,[[.046,1.36,.129],[.041,1.33,.143],[.057,1.293,.154],
                       [.065,1.267,.156],[.053,1.234,.161]],
                  [.005,.007,.006,.007,.0002],torso,wide=2.44,ink=.53)
        self.tube(SECOND,[[.05,1.356,.139],[.048,1.33,.151],[.063,1.29,.161]],
                  [.0002,.0014,.0002],torso,count=9,sides=5,ink=.2)
        for s in [-1,1]:
            self.tube(GOLD,[[.016*s+.017*sin(a),1.337+.017*cos(a),.151] for a in np.arange(5)*pi*.5],
                      .0036,'spine_03',count=5,sides=6)
        self.finish('extra:iria_silk')

    def signal(self):
        # Belt, square buckle, clover key and the hooded brass signal lamp.
        self.band(LEATHER,[(.994,.16,-.115,.142),(.994,.184,-.169,.173),
                           (1.05,.159,-.132,.159),(1.05,.139,-.082,.131)])
        for y,x,z,b in [(1.049,.159,.16,-.132),(.997,.183,.174,-.169)]:
            self.band(GOLD,[(y-.002,x+.002,b,.002+z),(y+.002,x+.002,b,.002+z)],ink=.15)
        for s in [-1,1]:
            self.tube(GOLD,[[s*.037,1.046,.168],[s*.037,1.001,.178]],.005,torso,count=2)
            self.tube(GOLD,[[.04,1.023+s*.024,.173-.006*s],[-.04,1.023+s*.024,.173-.006*s]],.005,torso,count=2)
            self.ring(GOLD,[s*.11,1.008,.15],X*.014,Y*.022,.004,torso)
            self.tube(LEATHER,[[s*.11,1.045,.13],[s*.11,.99,.16],[s*.127,.955,.193]],.006,
                      torso,wide=1.65)
        # Keep each item rigid and follow the leading pleat when the knee rises.
        def lamp(_): return blend('pelvis','spring_coat_0_1',.86)
        def key(_): return blend('pelvis','spring_coat_7_1',.89)
        # Key on her left.
        x,y,z = .13,.913,.197
        for a in [0,pi*.5,-pi*.5]:
            self.ring(GOLD,[x+.026*sin(a),y+.023*cos(a),z],X*.022,Y*.022,.006,key,n=14)
        self.tube(GOLD,[[x,.912,z],[.152,.688,.247]],.009,key,count=3)
        for y in [.696,.718]:
            self.tube(GOLD,[[.151,y,.245-(y-.696)*.22],[.181,y,.245-(y-.696)*.22]],.006,key,count=2)
        self.oval(GOLD,[.134,.875,.205],[.017,.009,.016],key,n=8)
        # Fresnel housing and empty socket.
        c = np.array([-.13,.858,.207])
        self.ring(GOLD,c+Y*.078,X*.029,Y*.032,.0045,lamp,n=14)
        self.oval(SECOND,c,[.055,.074,.047],lamp)
        for h,r in [(-.067,.057),(-.055,.054),(.052,.055),(.063,.05)]:
            self.ring(GOLD,c+Y*h,X*r,Z*r,.006,lamp,n=16)
        self.oval(MAIN,c+Y*.061,[.051,.022,.05],lamp,n=12)
        self.oval(GOLD,c+Y*.081,[.017,.01,.016],lamp,n=10)
        self.oval(MAIN,c-Y*.064,[.053,.013,.05],lamp,n=10)
        self.oval(GOLD,c-Y*.08,[.015,.008,.014],lamp,n=8)
        for s in [-1,1]:
            self.tube(GOLD,[c+X*.051*s+Y*.055,c+X*.055*s-Y*.056],.005,lamp,count=3)
        self.ring(GOLD,c+Z*.046,X*.045,Y*.044,.007,lamp)
        self.ring(GOLD,c+Z*.046,X*.036,Y*.035,.004,lamp)
        # Deep socket, retaining lip and two tiny brass lugs.
        self.ring(MAIN,c+Z*.053,X*.036,Y*.035,.005,lamp)
        self.ring(GOLD,c+Z*.058,X*.033,Y*.032,.0026,lamp)
        for s in [-1,1]:
            self.oval(GOLD,c+Z*.048+X*.043*s,[.007,.009,.008],lamp,n=8)
        self.oval(SECOND,[.13,.914,.2],[.012,.012,.009],key,n=8)
        self.oval(GOLD,[.13,.914,.207],[.008,.008,.006],key,n=8)
        for y in [.872,.858,.737]:
            t = (.912-y)/.224
            self.ring(MAIN,[.13+t*.022,y,.197+t*.05],X*.011,Z*.011,.004,key,n=10)
        self.finish('extra:iria_signal')

    def leatherwork(self):
        # Keep the kit fingers and their weights on both sides of the cuff.
        palm = next(m for m in self.g['meshes'] if m['name']=='skin:hands')['primitives'][0]
        pos = self.kit.rows(palm['attributes']['POSITION'])
        tri = self.kit.rows(palm['indices']).astype(int).reshape(-1,3)
        right = pos[tri][:,:,0].mean(1)<0
        parts = []
        for mask,material in [(right,LEATHER),(~right,'skin_body')]:
            attrs = {}
            used,indices = np.unique(tri[mask].ravel(),return_inverse=True)
            for key,i in palm['attributes'].items():
                channel = self.kit.rows(i)[used]
                if key=='TEXCOORD_0' and material==LEATHER:
                    channel[:] = [.685669,.11145]
                attrs[key] = self.accessor(channel,'u1' if key=='JOINTS_0' else '<f4',key=='POSITION')
            parts.append(dict(attributes=attrs,material=self.materials.index(material),mode=4,
                              indices=self.accessor(indices.ravel(),'<u2')))
        self.tube(LEATHER,[[-.594,1.311,-.033],[-.570,1.313,-.034],[-.50,1.316,-.036]],
                  [.028,.03,.038],'lowerarm_r',wide=.89,sides=14,count=6)
        for x,r in [(-.512,.038),(-.564,.032)]:
            self.ring(MAIN,[x,1.315,-.035],Y*r*.9,Z*r,.0022,'lowerarm_r')
        for sign,side in [(1,'l'),(-1,'r')]:
            calf = 'calf_'+side
            for y,w,h in [(.398,.068,.073),(.111,.044,.055)]:
                self.ring(MAIN,[sign*.093,y,-.026],X*w,Z*h,.0028,calf)
            self.tube(MAIN,[[sign*(.093+.014*sin(a)),.37+.022*cos(a),.045] for a in np.arange(5)*pi*.5],
                      .0027,calf,count=5,sides=6)
        self.finish('extra:iria_glove',['hands'])
        self.g['meshes'][-1]['primitives'].extend(parts)

    def speckles(self):
        # Fit a handful of tiny freckles to the shaped, skinned cheek surface.
        face = next(m for m in self.g['meshes'] if m['name']=='head')
        p = face['primitives'][0]
        v = self.kit.rows(p['attributes']['POSITION'])
        shape = dict(face_round=.33,cheeks=.22,eyes_big=.24,eyes_narrow=.84,eyes_up=.72)
        for target,name in zip(p['targets'],face['extras']['targetNames']):
            if name in shape:
                v += self.kit.rows(target['POSITION'])*shape[name]
        triangles = v[self.kit.rows(p['indices']).astype(int).reshape(-1,3)]
        triangles = triangles[triangles[:,:,2].min(1)>.05]
        m = np.concatenate([triangles[:,:,:2], np.ones((*triangles.shape[:2],1))],axis=2)
        good = abs(np.linalg.det(m))>1.e-10
        inv = np.linalg.inv(m[good])
        def skin(x,y):
            w = np.array([x,y,1]) @ inv
            hit = w.min(axis=1) >= -1.e-6
            return np.array([x,y,(w[hit]*triangles[good][hit,:,2]).sum(1).max()+.00065])
        rng = np.random.default_rng(11)
        for s in [-1,1]:
            for x,y in [(.008,1.49),(.019,1.493),(.029,1.487),(.038,1.491),(.044,1.485),
                        (.048,1.496),(.053,1.489),(.056,1.482),(.061,1.494)]:
                x = s*x + rng.uniform(-.002,.002)
                y += rng.uniform(-.002,.002)
                r = rng.uniform(.00039,.00088)
                self.sheet(SECOND,[[skin(x+t*sin(a),y+t*cos(a)) for a in np.arange(7)*TAU/7]
                                   for t in [.00002,r]],HEAD,ink=0)
        self.finish('extra:iria_freckles')

    def build(self):
        self.hair()
        self.train()
        if not self.draft:
            self.jacket()
            self.trimmings()
            self.signal()
            self.speckles()
            self.leatherwork()
        self.write()


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('path',type=Path,nargs='?',default=Path('assets/models/people/people.gltf'))
    parser.add_argument('--draft',action='store_true')
    args = parser.parse_args()
    from signatures import assemble
    if args.draft:
        assemble(args.path, names=(), draft=True)
    else:
        assemble(args.path)

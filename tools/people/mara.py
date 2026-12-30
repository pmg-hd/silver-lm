"""Mara A Â· the lamplighter on the south bridge, modelled in kit bind space.

Her staff is a rigid prop standing by the right hip. The bridge animation
puts her forearm across the shaft. The sloping mantle is cut high on this
side so that the lantern hand can lift without carrying the whole train.
"""
from math import cos, sin, pi
import numpy as np

from locks import lock as sculpt
from portrait import Cheeks
from iria import (HEAD, HAIR, GOLD, MAIN, SECOND, RED, LEATHER,
                  X, Y, Z, TAU, Tailor, blend, coat, torso, unit)


class Mara(Tailor):
    signature = "mara"

    def build(self):
        self.bob()
        self.blouse()
        self.mantle()
        self.tails()
        self.tools()
        self.lamp()

    def bob(self):
        a = np.arange(28) * TAU/28
        cap = []
        for t in np.linspace(.001, 1, 11):
            h = t*(1.86 - .65*np.cos(a) - .13*np.cos(2*a))
            cap.append(np.c_[.103*np.sin(h)*np.sin(a), 1.557+.140*np.cos(h),
                             .004+.118*np.sin(h)*np.cos(a)])
        self.sheet(HAIR, cap, HEAD, .31, flip=True)

        def wave(points, radii, bind=HEAD, width=1.3, axis=Z, tint=.0, n=22):
            sides = 6 if max(radii) < .01 else 8
            sculpt(self, points, radii, bind, width, axis,
                      n if not self.draft else 10, sides, .26, tint)

        # A cowlick rising from the part over her left brow. The front curls
        # sweep above one eye, framing the cheekbone as they lift in the wind.
        wave([[.021,1.637,.082],[.003,1.674,.084],[-.036,1.676,.095],
              [-.069,1.616,.111],[-.119,1.568,.073],[-.166,1.536,.044]],
             [.007,.024,.029,.025,.014,.0003],width=1.38,n=28,tint=-.075)
        wave([[.019,1.634,.078],[.002,1.654,.114],[-.037,1.621,.13],
              [-.092,1.568,.112],[-.135,1.564,.09]],
             [.005,.016,.018,.009,.0004],width=1.29,tint=-.095)
        wave([[.011,1.64,.085],[.013,1.653,.119],[-.021,1.598,.137],
              [-.073,1.558,.11],[-.098,1.543,.077],[-.114,1.56,.045]],
             [.003,.009,.009,.006,.003,.0002],n=28,tint=-.16)
        wave([[.016,1.638,.111],[.004,1.604,.132],[-.011,1.569,.136],
              [-.023,1.552,.124]],[.001,.003,.002,.0001],tint=-.23,n=16)
        wave([[.019,1.636,.075],[.054,1.658,.092],[.098,1.596,.073],
              [.137,1.552,.071],[.168,1.554,.046],[.18,1.578,.013]],
             [.007,.027,.023,.014,.008,.0003],n=26,tint=-.18)
        wave([[.018,1.637,.087],[.043,1.64,.104],[.085,1.58,.091],
              [.116,1.556,.083],[.152,1.555,.064],[.175,1.542,.036]],
             [.004,.012,.011,.008,.005,.0003])
        for s in [-1,1]:
            # Springs at the tips only, so the roots never lift from the head.
            side = 'l' if s > 0 else 'r'

            def follow(p):
                return blend(HEAD, f'spring_hair_front_{side}_1', (1.547-p[1])*5.8)

            def mirror(points):
                return np.array(points)*[s,1,1]

            # At eye height the curl passes behind the lashes in profile.
            # Its tip turns forward again just below the cheekbone.
            wave(mirror([[.046,1.612,.081],[.092,1.56,.074],[.083,1.522,.048],
                         [.066,1.502,.069],[.067,1.485,.085],[.076,1.476,.077]]
                        if s>0 else
                        [[.044,1.608,.078],[.087,1.559,.086],[.092,1.516,.063],
                         [.08,1.493,.073],[.064,1.484,.089],[.048,1.492,.091]]),
                 [.004,.013,.008,.005,.003,.0002],follow,1.26,tint=-.23,n=26)
            wave(mirror([[.078,1.582,.034],[.113,1.532,.008],[.121,1.505,-.025],
                         [.106,1.463,-.064],[.083,1.448,-.054],[.095,1.437,-.026]]),
                 [.017,.025,.025,.019,.01,.0003], follow, 1.45,tint=-.16)
            wave(mirror([[.013,1.669,.045],[.083,1.666,.051],[.128,1.591,.015],
                         [.156,1.548,-.039],[.170,1.516,-.064],[.16,1.493,-.081]]),
                 [.008,.025,.018,.012,.006,.00015], width=1.46,n=25)
            # Pale underlayer fans outward before it returns under the ear.
            lift = .018 if s < 0 else .0
            wave(mirror([[.086,1.59,.035],[.122,1.546,.039],[.158,1.516,.02],
                         [.157,1.481,.002],[.121,1.449+lift*.5,.007],
                         [.122,1.419+lift,.02],[.155,1.423+lift,.013]]),
                 [.008,.016,.021,.018,.012,.005,.0002],follow,1.31,tint=.32,n=34)
            if not self.draft:
                wave(mirror([[.091,1.568,.026],[.149,1.544,.013],
                             [.174,1.494,-.005],[.154,1.452,-.018],
                             [.157,1.427,-.028],[.185,1.432,-.043]]),
                     [.002,.012,.013,.009,.004,.00025],follow,width=1.38,tint=.1,n=28)
                wave(mirror([[.041,1.667,.036],[.108,1.629,.047],
                             [.146,1.574,.051],[.19,1.541,.031],
                             [.193,1.497,.012],[.175,1.477,.021]]),
                     [.004,.006,.006,.005,.002,.00025],follow,width=1.25,tint=-.04,n=27)
                wave(mirror([[.094,1.576,.061],[.142,1.535,.062],
                             [.173,1.497,.035],[.16,1.47,.028],
                             [.138,1.438,.017],[.15,1.421,.006]]),
                     [.002,.005,.004,.003,.002,.0002],follow,tint=.27,n=27)
        if not self.draft:
            wave([[-.024,1.654,.118],[-.059,1.623,.126],[-.084,1.58,.129],
                  [-.118,1.561,.098],[-.154,1.562,.067],[-.148,1.578,.041]],
                 [.002,.011,.011,.008,.004,.0001],width=1.4,tint=-.16,n=26)
            wave([[.027,1.658,.085],[.084,1.67,.098],[.11,1.621,.101],
                  [.164,1.597,.072],[.179,1.557,.026],[.16,1.546,-.002]],
                 [.001,.003,.003,.003,.002,.0001],width=1.21,tint=.04,n=26)
        # Fan the back of the bob into broad, overlapping S-curves.
        for i in range(-5,6):
            a = i*.309
            root = np.array([.01,1.679,.061])
            def knot(u,y,delta):
                return np.array([u*sin(a+delta),y,-.005-u*cos(a+delta)])

            def settle(p):
                chain = 'abc'[min(2, max(0,(i+6)//4))]
                return blend(HEAD, f'spring_hair_back_{chain}_1', (1.552-p[1])*4.4)
            # Three large sweeps across the nape. Staggered ridges prevent
            # the highlight from drawing a straight line around the head.
            group = 0 if i < -2 else 1 if i <= 2 else 2
            bend = (-.26, .19, -.13)[group]
            v = (.013,-.008,.017)[group]+.013*sin(i*2.36)
            wide = (1.54,1.74,1.42)[group] + .15*cos(i*2.1)
            wave([root,knot(.057,1.681+.008*sin(i*1.24),.24),
                  knot(.106,1.622+v*.62,.31+bend*.23),
                  knot(.111+.009*cos(i*2),1.555+v,bend-.23),
                  knot(.133+.014*sin(i*3),1.492+v,.02+bend*.53),
                  knot(.124,1.458+v,.31-bend*.95),knot(.127,1.431+v,.15-bend*.53),
                  knot(.143+.015*cos(i),1.416+v,-.14+bend*.65)],
                 [.01,.023,.025,.023+.004*sin(i),.022,.015,.006,.0002],settle,wide,
                 axis=[sin(a),0,-cos(a)], tint=.09*(i%4)-.13, n=24)
        # One wave gathered across the nape by the smaller star. Both the
        # pin and the lock it holds stay bound to the head.
        wave([[-.061,1.639,-.058],[-.087,1.578,-.12],[-.058,1.537,-.155],
              [.017,1.51,-.15],[.092,1.478,-.14],[.054,1.432,-.159]],
             [.009,.019,.017,.013,.013,.0002],width=1.47,tint=-.09,n=27)
        if not self.draft:
            wave([[-.013,1.666,.117],[-.058,1.606,.145],[-.125,1.561,.117],
                  [-.177,1.534,.054],[-.19,1.486,.033]],
                 [.002,.005,.006,.004,.0002],tint=.14,n=24)
            wave([[-.068,1.63,.079],[-.108,1.676,.033],[-.039,1.721,.006],
                  [.035,1.70,-.054],[.068,1.654,-.083]],
                 [.0004,.003,.0023,.003,.001],axis=Z)
            wave([[.007,1.654,.063],[-.049,1.692,.113],[-.111,1.637,.098],
                  [-.158,1.587,.085],[-.157,1.543,.072]],
                 [.003,.0021,.003,.002,.0002],tint=.09)
        self.finish('hair:mara')

    def blouse(self):
        # Rolled lantern sleeves and a separate buttoned waistcoat with
        # shaped princess seams. Keep the sleeve articulation of the kit.
        self.sleeves()
        levels = [(.972,.152,-.106,.11),(1.013,.144,-.093,.114),
                  (1.066,.13,-.071,.115),(1.125,.117,-.063,.123),
                  (1.17,.119,-.061,.131),(1.22,.135,-.08,.163),
                  (1.258,.14,-.082,.156),(1.32,.147,-.097,.125),
                  (1.36,.128,-.091,.083),(1.394,.041,-.072,.053)]
        self.band(SECOND,levels)
        for s in [-1,1]:
            self.tube(RED,[[s*x*.46,y,z*.92] for y,x,_,z in levels[:-2]],
                      .002,torso,count=13,sides=5)
        for y,z in [(1.248,.165),(1.193,.151),(1.14,.13),(1.082,.12)]:
            self.oval(GOLD,[.009,y,z],[.008,.008,.004],torso,n=8)
        # Rolled cream collar peeks through the gap above the brooch.
        for s in [-1,1]:
            self.tube(MAIN,[[0,1.323,.153],[s*.023,1.348,.131],
                            [s*.039,1.387,.093],[s*.034,1.415,.079]],
                      [.006,.012,.01,.007],torso,wide=1.31,count=13)
        bib=[[[x,y,z-.018*abs(x/.043)] for x in np.linspace(-.043,.043,13)]
             for y,z in [(1.321,.146),(1.36,.113),(1.386,.071)]]
        self.sheet(MAIN,bib,torso,wrap=False)
        self.finish('top:mara',['belly','upper_arms','chest'])

    def mantle(self):
        # The same pattern coordinates drive the hems, folded facings,
        # brooches and embroidery. Keep them all on the cloth during posing.
        def collar(a,t):
            opening=.22+.41*t
            b=a+opening*(1-a/pi)
            r=.146-.046*np.sin(t*2.24)
            return np.array([r*np.sin(b),1.338+.107*t+.016*np.cos(b),
                             (.133-.031*np.sin(t*2.51))*np.cos(b)])

        collar_rows=[[collar(a,t) for a in np.linspace(0,TAU,35)]
                     for t in np.linspace(0,1,6)]
        self.lined(np.array(collar_rows),torso,False,GOLD)
        for s in [-1,1]:
            self.flame(lambda u,v: collar(.30+.34*u,.64+.49*v)*[s,1,1]
                       + np.array([s*.003,0,.003]),torso,.0025)

        def cape(a,t):
            side=sin(a)
            face=cos(a)
            rear=max(0,-face)
            high=max(0,-side)
            low=max(0,side)
            # The folds originate at the brooch and flare across the train.
            pleat=.008*sin(10*a+1.6*t)+.003*sin(17*a-2*t)
            x=(.072+.277*t+pleat)*side
            y=1.409-.073*face**4
            y-=t*(.076+.11*low+.251*rear**3+.18*low*max(0,face)**3)
            # Leave radial clearance over the gathered blouse, including
            # the rear portion of the sleeve as the elbow bends.
            hump=sin(a-.087)
            y+=(.092+.108*low)*hump**6*t+.045*high*max(0,face)*t+pleat*.85
            z=(.125+.103*t+.044*sin(pi*t)+pleat)*face-.018-.015*rear
            return np.array([x,y,z])

        def drape(p):
            side='l' if p[0]>0 else 'r'
            lift=(abs(p[0])-.122)*5.55
            return blend('spine_03','upperarm_'+side,lift)

        rows=np.array([[cape(a,t) for a in np.linspace(0,TAU,57)]
                       for t in np.linspace(0,1,12)])
        self.lined(rows,drape,True,GOLD)
        # A rolled double fold at each shoulder.
        for sign in [-1,1]:
            fold=[[cape(sign*a,t)+Y*(.006+.011*sin(a*2.2))+Z*(.009*cos(a))
                   for a in np.linspace(.0,1.61,17)] for t in np.linspace(.01,.47,6)]
            self.sheet(MAIN,fold,drape,.2,flip=sign>0,wrap=False)
            self.tube(MAIN,fold[-1][1:],.0031,drape,count=17,sides=6,ink=.22)
        for a,t in [(0,.34),(-.66,.41)]:
            p=cape(a,t)+Z*.027+Y*.017
            self.oval(GOLD,p,[.022,.02,.011],drape,n=12)
            self.ring(GOLD,p+.004*Z,.022*X,.02*Y,.003,drape,n=14)
        self.flame(lambda u,v: cape(.442+.32*u,.767-.422*v)+Z*.008,drape,.006)
        self.flame(lambda u,v: cape(pi-.34*u,.79-.30*v)-Z*.008,drape,.006)
        self.finish('over:mara')

    def flame(self, position, bind, r):
        # Two opposed strokes, like the flame inside Mara's lantern.
        for s in [-1,1]:
            self.tube(GOLD,[position(s*u,v*s) for u,v in [
                (0,-.47),(.067,-.28),(.162,-.045),(.081,.201),(.10,.415)]],
                [.00025,r*.75,r,r*.55,.00024],bind,wide=1.46,count=12,sides=6,ink=.13)

    def lined(self, rows, bind, flip, edge):
        tangent=np.gradient(rows,axis=1)
        along=np.gradient(rows,axis=0)
        normal=unit(np.cross(tangent,along))
        inside=rows+(.0035 if flip else -.0035)*normal
        self.sheet(MAIN,rows,bind,.34,flip=flip,wrap=False)
        self.sheet(SECOND,inside,bind,.21,flip=not flip,wrap=False)
        self.sheet(MAIN,[rows[-1],inside[-1]],bind,.25,flip=flip,wrap=False)
        self.tube(edge,rows[-1],.0036,bind,axis=Y,count=len(rows[0])*2,sides=5,ink=.26)
        for j in [0,-1]:
            self.sheet(MAIN,[rows[:,j],inside[:,j]],bind,.26,flip=flip==(j==0),wrap=False)
            self.tube(edge,rows[:,j],.0038,bind,axis=X,count=len(rows),sides=6,ink=.25)

    def tails(self):
        # Start the pointed panels inside the belt before they flare out
        # over the hips. The top seam must stay hidden in profile.
        a=np.linspace(.9,TAU-.94,45)
        panels=[np.c_[.144*np.sin(a),np.full_like(a,1.03),.016+.103*np.cos(a)]]
        end=.673+.124*np.sin(4*a+.74)+.06*np.sin(a)-.049*np.cos(a)
        for t in np.linspace(0,1,13):
            y=1.006+(end-1.006)*t
            fold=.021*np.sin(9*a-2*t)*t
            x=(.154+.117*t+fold)*np.sin(a)
            z=(.111+.092*t+fold)*np.cos(a)+.016-.089*t
            panels.append(np.c_[x,y,z])
        self.lined(np.array(panels),coat,True,GOLD)
        # A continuous underfold. It starts tucked under the shoulders,
        # then falls out over the centre back seam and into copper corners.
        drapery=[]
        for t in np.linspace(0,1,14):
            row=[]
            for a in np.linspace(-1,1,33):
                u=abs(a)
                crease=.025*sin(a*11+t)
                x=(.089+.071*t+.172*t**2)*a
                end=.901+.075*a-.166*np.exp(-((u-.725)/.15)**2)+.031*sin(7*a)
                y=1.313+(end-1.313)*t
                z=-.105-.057*t-.122*(1-u*u)*t**5+crease*t**3
                row.append([x,y,z])
            drapery.append(row)
        shell=np.array(drapery)
        lining=shell-Z*.0045
        lining[-1]-=np.outer(.007+.03*np.linspace(-1,1,33)**6,Y)
        self.sheet(RED,shell,coat,flip=True,ink=.2,wrap=False)
        self.sheet(MAIN,lining,coat,ink=.22,wrap=False)
        self.sheet(SECOND,[shell[-1],lining[-1]],coat,flip=True,ink=.22,wrap=False)
        self.tube(GOLD,lining[-1],.003,coat,axis=Z,count=39,sides=5,ink=.17)
        for j in [0,-1]:
            self.tube(RED,lining[:,j],.0028,coat,axis=X,count=17,sides=5,ink=.19)
        self.finish('extra:mara_coat')

    def tools(self):
        self.band(LEATHER,[(1.006,.156,-.098,.132),(1.014,.16,-.10,.134),
                           (1.058,.144,-.093,.13),(1.063,.134,-.076,.118)])
        self.ring(GOLD,[0,1.034,.145],X*.031,Y*.025,.0047,torso,n=15)
        self.tube(GOLD,[[.007,1.034,.144],[.023,1.034,.145],[.038,1.027,.143]],
                  .003,torso,count=5)
        for y,w,z in [(1.012,.16,.136),(1.055,.147,.134)]:
            self.tube(RED,[[w*sin(a),y,.015+(z-.015)*cos(a)]
                           for a in np.linspace(-pi,pi,36)],.0015,torso,axis=Y,
                      count=40,sides=5,ink=.15)
        for s in [-1,1]:
            for x in [.052,.073,.093]:
                self.oval(MAIN,[s*x,1.034,.137-.027*(x/.093)**2],
                          [.003,.0035,.002],torso,n=5)
        anchor=self.satchel()
        # Lantern snuffer on a chain with a rolled rim and a dark mouth.
        # The loop stays on her belt. The weight at the other end rides
        # with the right thigh as it rises, so it clears her knee mid-stride.
        # Use the same weight across each piece of metal. A gradient across
        # the bell itself flattens the cup when the right knee comes up.
        reach=.95
        def swing(_):
            return blend('pelvis','thigh_r',reach)

        p=np.array([-.149,.745,.167])
        start=p+Y*.078
        for t in np.linspace(0,1,8):
            link=(1-t)*start+t*anchor
            weights=blend('pelvis','thigh_r',reach*(1-t))
            self.ring(GOLD,link,X*.005,Y*.01,.002,lambda _,w=weights:w,n=8,sides=4)
        self.band(GOLD,[(-.022,.041,-.041,.041),(-.018,.041,-.041,.041),
                        (-.012,.037,-.037,.037),(.042,.019,-.019,.019),
                        (.053,.014,-.014,.014),(.057,.006,-.006,.006)],bind=swing,n=16)
        self.pending[GOLD][-1][0][:]+=p
        self.oval(SECOND,p-Y*.023,[.039,.003,.039],swing,n=10)
        self.oval(GOLD,p+Y*.064,[.01,.013,.01],swing,n=8)
        self.pin()
        # Pin the waves at the nape with a second, smaller sunburst.
        center=np.array([.014,1.511,-.167])
        self.oval(GOLD,center,[.011,.011,.012],HEAD,n=8)
        for i in range(8):
            v=X*sin(i*pi/4.)+Y*cos(i*pi/4.)
            self.tube(GOLD,[center,center+v*(.024 if i%2 else .037)],
                      [.0055,.00015],count=3,sides=5,ink=.16)
        self.finish('extra:mara_belt')
        self.freckles()

    def satchel(self):
        # A second strap descends from the buckle to the snuffer ring.
        path=np.array([[-.01,1.024,.138],[-.064,.975,.131],[-.116,.929,.126],
                       [-.155,.904,.094],[-.183,.884,.048],[-.183,.865,-.012]])
        # The upper strap stays attached to the belt. Let its lower rim
        # follow the crease of the thigh between the clasp and the satchel.
        def strap_bind(p):
            front=np.clip((p[2]-.047)/.055,0,1)
            return blend('pelvis','thigh_r',np.clip((.926-p[1])/.073,0,1)*front)
        for delta in [0,-.037]:
            strap=path.copy()
            strap[1:]+=Y*delta
            self.tube(LEATHER,strap,.007,strap_bind,wide=2.15,count=19)
            self.tube(RED,strap+Y*.012+Z*.005,.0019,strap_bind,count=19,sides=4)
        self.oval(GOLD,path[2]+Z*.008,[.018,.018,.011],'pelvis',n=10)
        self.ring(GOLD,path[2]+Z*.006,X*.022,Y*.022,.0025,'pelvis',n=14)
        self.ring(GOLD,path[4],Z*.017,Y*.026,.004,'pelvis',n=11)
        u=unit(X*.63+Z)
        v=unit(Z*.63-X)
        def point(x,y,z):
            return np.array([-.18,.806,.046])+u*x+v*z+Y*y

        outline=[(-.052,.035),(-.06,.03),(-.06,-.03),(-.052,-.035),
                 (.052,-.035),(.06,-.03),(.06,.03),(.052,.035)]
        rows=[]
        for y,scale in [(-.061,.002),(-.059,.87),(-.053,1),(.052,1),(.057,.86),(.06,.008)]:
            rows.append([point(x*scale,y,z*scale) for x,z in outline])
        self.sheet(SECOND,rows,'pelvis',flip=True,ink=.46)
        # Soft leather flap sits over the upper seam and ends at a clasp.
        flap=[]
        for y,z in [(-.006,.039),(.045,.04),(.06,.034),(.064,0),(.06,-.035)]:
            flap.append([point(x,y+abs(x)*.21,z) for x in np.linspace(-.058,.058,9)])
        self.sheet(LEATHER,flap,'pelvis',wrap=False)
        self.tube(MAIN,flap[0]+[flap[1][-1],flap[2][-1]],.002,'pelvis',axis=v,count=16)
        self.tube(LEATHER,[point(0,y,.042) for y in [-.028,.01,.057]],
                  .005,'pelvis',wide=2.08,axis=v,count=5)
        self.oval(GOLD,point(0,.009,.046),[.006]*3,'pelvis',n=8)
        self.ring(GOLD,point(0,.007,.049),u*.013,Y*.012,.0025,'pelvis',n=10)
        return path[2]+Z*.008-Y*.01

    def pin(self):
        center=np.array([.106,1.58,.098])
        u=unit(X-Z*.39)
        # Folded, five-pointed brooch. Facets run to one raised centre.
        normal = unit(np.cross(u,Y))
        a = np.arange(10)*TAU/10 - .15
        r = np.tile([.033,.0155],5)
        rays = (r*np.sin(a))[:,None]*u + (r*np.cos(a))[:,None]*Y
        self.sheet(GOLD,[center+rays*.008-normal*.006,center+rays,
                         center+rays*.79+normal*.003, center+rays*.005+normal*.014],
                   HEAD,ink=.46,flip=True)
        for s in [-1,1]:
            self.oval(GOLD,[s*.078,1.488,-.009],[.006,.006,.008],HEAD,n=8)
            self.tube(GOLD,[[s*.078,1.488,-.009],[s*.09,1.488,.001]],
                      .003,count=3,sides=5)
            self.ring(GOLD,[s*.094,1.47,.006],X*.011-s*Z*.007,
                      Y*.018-s*X*.004-Z*.005,.0037,HEAD,n=16)

    def freckles(self):
        cheeks = Cheeks(self)
        angles = np.arange(6)*TAU/6
        ring = np.c_[np.sin(angles), np.cos(angles)]
        rng=np.random.default_rng(17)
        for s in [-1,1]:
            for i in range(22):
                x=s*rng.uniform(.003,.065)
                y=rng.uniform(1.484,1.497)+abs(x)*.037
                r=rng.uniform(.00043,.00098)
                if i==0 and s==1:
                    x,y,r=.057,1.499,.0019
                cheeks.patch(np.array([ring*.00001, ring*r])+[x,y], wrap=True)
        cheeks.finish('extra:mara_freckles')

    def lamp(self):
        p=np.array([-.470,0.,.268])
        grip='pelvis'
        self.tube(MAIN,[p+.009*Y,p+1.58*Y],.014,grip,count=3,sides=12)
        for y in [.054,.369,1.57]:
            self.oval(GOLD,p+y*Y,[.022,.026,.022],grip,n=10)
        # Carry the hook out in front, clear of the face in profile.
        crook = X*cos(.13) - Z*sin(.13)
        self.tube(MAIN,[p+x*crook+y*Y for x,y in [
            (.056,1.698),(.019,1.69),(-.038,1.711),(-.092,1.734),
            (-.153,1.713),(-.159,1.662),(-.142,1.656),(-.147,1.673)]],
            [.002,.009,.011,.009,.006,.004,.004,.001],grip,count=29)
        self.tube(MAIN,[p+Y*1.57,p+Y*1.65,p+Y*1.686-crook*.012,p+Y*1.717-crook*.036],
                  [.016,.012,.009,.001],grip,count=12)
        bulb=p-crook*.148+Y*1.498
        self.ring(GOLD,bulb+Y*.132,X*.015,Y*.019,.004,grip,n=12)
        for y in [-.063,.04]:
            self.ring(MAIN,bulb+Y*y,X*.064,Z*.064,.009,grip,n=21)
        for i in range(6):
            d=cos(i*pi/3)*X+sin(i*pi/3)*Z
            self.tube(MAIN,[bulb-.068*Y+d*.058,bulb+.043*Y+d*.064,
                            bulb+.084*Y+d*.047,bulb+Y*.105],
                      .004,grip,axis=np.cross(Y,d),count=10,sides=6)
        for y,r in [(-.073,.05),(-.084,.023),(.105,.027),(.112,.017)]:
            self.oval(GOLD,bulb+Y*y,[r,.011,r],grip,n=9)
        self.tube(RED,[bulb+Y*y+X*x for x,y in [(0,-.065),(0,-.025),(-.01,.008),(.003,.043),(-.014,.068)]],
                  [.002,.028,.017,.008,.0004],grip,count=12)
        for y,rad in [(-.065,.067),(.042,.069)]:
            self.ring(GOLD,bulb+Y*y,X*rad,Z*rad,.0035,grip,n=16)
        self.tube(SECOND,[p+Y*1.13,p+Y*1.288],.0155,grip,count=3,sides=12)
        for y in [.041,.078,.348,.382,1.13,1.288,1.533,1.594]:
            self.ring(GOLD,p+Y*y,X*.016,Z*.016,.004,grip,n=12,sides=5)
        for s in [-1,1]:
            self.tube(GOLD,[bulb+Y*y+X*x*s for x,y in [(0,-.052),(.024,-.032),
                                                        (.022,.007),(.031,.031)]],
                      [.004,.008,.005,.0003],grip,count=11,sides=5,ink=.12)
        # Lean the straight staff about the centre of the grip. The lantern
        # hangs vertically from the hook and shares only its translation.
        for parts in self.pending.values():
            for v,*_ in parts:
                hanging = v[:,0] < p[0]-.065
                v[:,0] -= .135 * (np.where(hanging,1.665,v[:,1])-1.20)
        self.finish('extra:mara_crook')

"""Alba A. Bell-shaped innkeeper in winter damson wool and a wheat apron.

A fitted crossover bodice is covered by an open cape collar and slashed sleeves.
Three independently cut layers share the spring cage around the legs. The pale
quiff, wheat comb, sash knot and soup ladle all fall on her anatomical right.
"""
from math import cos, sin, pi

import numpy as np

from locks import lock as sculpt
from portrait import Cheeks
from iria import (Tailor, X, Y, Z, TAU, GOLD, HAIR, MAIN, SECOND, RED, HEAD,
                  torso, blend, unit, curve)


def coat(point):
    """Anchor the yoke at the hips; ramp into the spring cage from there.

    The broad skirt projects beyond the spring chains. In particular the
    knee cannot be allowed to rotate a ladle all the way up to the soup.
    Triangular interpolation leaves one joint for the rigid waistband.
    """
    x,y,z = point
    if y >= .94:
        return torso(point)
    amount = np.interp(y,[.17,.31,.48,.68,.83,.94],[.68,.57,.43,.21,.08,0.])
    angle = np.degrees(np.arctan2(-x,z))%360
    around = np.interp(angle,[-15,15,57,106,157,203,254,303,345,375],np.arange(-1,9))
    level = np.interp(y,[.15,.3,.52,.72,.94],[4,3,2,1,0])
    a,b = int(np.floor(around)),int(np.floor(level))
    u,v = around-a,level-b
    out = {'pelvis':1-amount} if amount<1 else {}
    for i,j,f in [(0,0,1-u-v),(1,0,min(u,1-v)),(0,1,min(1-u,v)),(1,1,u+v-1)]:
        if f>0:
            n = b+j
            out[f'spring_coat_{(a+i)%8}_{n+1 if n<4 else "end"}'] = f*amount
    return out


class Alba(Tailor):
    signature = 'alba'

    def build(self):
        self.coiffure()
        self.gown()
        self.smock()
        self.cuffs()
        self.shawl()
        self.sash()
        self.copper()
        self.wheat()
        self.laughter()

    def coiffure(self):
        # Hairline and ears tuck into a round, low chignon.
        polar = np.arange(32)*TAU/32
        cap = []
        for t in np.linspace(.005,1,12):
            h = t*(1.87-.65*np.cos(polar)-.11*np.cos(polar*2))
            cap.append(np.c_[.103*np.sin(h)*np.sin(polar),
                             1.56+.133*np.cos(h),.005+.112*np.sin(h)*np.cos(polar)])
        self.sheet(HAIR,cap,HEAD,.45,flip=True)
        self.bun = np.array([-.055,1.481,-.114])
        self.oval(HAIR,self.bun,[.106,.085,.074],HEAD,n=16)
        if self.draft:
            self.tube(RED,[[0.,1.645,.071],[-.041,1.628,.118],[-.061,1.56,.112],
                           [-.127,1.525,.065]],[.01,.021,.018,.001],wide=1.45)
        else:
            self.curls()
        self.finish('hair:alba')

    @staticmethod
    def drape(angle,h,layer=0.):
        """An elliptical hoop, flared over the hips then folded into gores."""
        t = (1.025-h)/.9
        fold = (np.sin(13*angle-.85*t)*.038+np.sin(7*angle+.36*t)*.009)*t
        radius = .174+.288*t**.91 + fold + layer
        # A short train extends the rear gores beyond the heel on the back kick.
        train = .172*np.minimum(np.cos(angle),0.)**4*np.clip((.89-h)/.51,0.,1.)
        return np.stack((radius*np.sin(angle),h,(radius-.03)*np.cos(angle)-.023*t-train),axis=-1)

    def bound(self,mat,hem,bind=coat,r=.004,closed=False):
        path = np.vstack([hem,hem[0]]) if closed else hem
        self.tube(mat,path,r,bind,axis=Y,count=len(path),sides=5,ink=.21)

    def gown(self):
        a = np.arange(64)*TAU/64
        # Amber ruffle and sage underskirt share folds, but have separate hems.
        for mat,top,end,offset,n in [(SECOND,.31,.169,-.012,4),(MAIN,1.025,.238,0.,13)]:
            net = [self.drape(a,top+(end-top)*t+.011*np.cos(6*a)*t,offset)
                   for t in np.linspace(0,1,n)]
            self.sheet(mat,net,coat,flip=True)
            cuff = np.array(net[-1])*[.976,1,.976]
            self.sheet(mat,[net[-1],cuff],coat,flip=True)
            if not self.draft:
                self.bound(SECOND,net[-1],closed=True)
        self.band(MAIN,[(.979,.186,-.149,.166),(1.047,.172,-.13,.153),
                        (1.112,.155,-.104,.158),(1.151,.162,-.098,.178),
                        (1.224,.184,-.106,.183),(1.278,.177,-.089,.162),
                        (1.288,.158,-.083,.12)])
        # Ease from the neckline down into the bodice. Short raised arcs
        # from the hollow of the neck to each shoulder define the clavicles.
        collar = []
        theta = np.linspace(-pi,pi,49)[:-1]
        for y,width,back,front in [(1.249,.17,-.092,.164),(1.278,.175,-.092,.167),
                                  (1.30,.167,-.092,.138),(1.316,.16,-.09,.115),
                                  (1.327,.154,-.087,.092),(1.34,.142,-.08,.071),
                                  (1.35,.116,-.074,.054),(1.357,.085,-.065,.035),
                                  (1.362,.029,-.026,.018)]:
            x = width*np.sin(theta)
            z = (front+back+(front-back)*np.cos(theta))*.5
            h = y+.022*np.clip((abs(x)-.017)/.054,0,1)*np.exp(-((y-1.335)/.034)**2)
            z += .01*np.exp(-((y-1.316)/.005)**2)*np.clip(abs(x)/.026,0,1)
            collar.append(np.c_[x,h,z])
        self.sheet('skin_body',collar,torso,ink=.09)

        # Two rows of gathered scallops follow the heart-shaped seam.
        x = np.linspace(-.122,.122,49)
        t = abs(x)/.122
        scallop = np.abs(np.sin(t*pi*3))
        edge = 1.266+.047*np.sqrt(t)+.008*scallop
        depth = .184-.069*t**1.45
        lace = [np.c_[x,edge-d,depth+lift+.003*scallop] for d,lift in
                [(.025,-.003),(.011,.007),(.002,.003),(0,-.003),(.002,-.022)]]
        self.sheet(RED,lace,torso,ink=.35,wrap=False)
        if not self.draft:
            self.tube(RED,lace[1],.0035,torso,count=37,sides=4,ink=.23)
            for side in [-1,1]:
                ridge = np.array(collar[3][24:30])
                ridge[0] += (ridge[1]-ridge[0])*.28
                ridge *= [side,1.,1.]
                self.tube('skin_body',ridge,[.0001,.0022,.002,.0017,.001,.0001],
                          torso,count=16,sides=5,ink=.19)
                self.tube(SECOND,[[.133*side,1.323,.084],[.077*side,1.29,.155],
                                  [0,1.239,.192],[-.068*side,1.186,.172],
                                  [-.118*side,1.09,.093]],
                          .005,torso,count=22,sides=5)
        self.bowl()
        self.finish('dress:alba',['belly','chest','hips','thighs','knees'])

        # Damson overdress rises at the back, where the thyme green layers show.
        a = np.linspace(.89,TAU-.99,61)
        end = .375-.19*np.sin(a)**2-.052*np.cos(6*a)+.167*np.maximum(np.cos(a),0)
        rows = [self.drape(a-.011*t*np.sin(a),1.002+(end-1.002)*t,.035+.023*t*np.sin(13*a-.1))
                for t in np.linspace(0,1,13)]
        inner = np.array(rows)*[.978,1,.978]
        self.sheet(MAIN,rows,coat,flip=True,wrap=False)
        # Deep folds get a damson shadow strip to retain the pleating in
        # flat light under the eaves of the inn.
        if not self.draft:
            for i in [4,11,18,25,31,38,45,52,59]:
                panels = []
                for j,row in enumerate(rows[1:]):
                    d = j/12
                    ridge = row[i]
                    tangent = row[i+1]-row[i-1]
                    p = ridge*np.array([1.004,1,1.004])
                    panels.append([p-tangent*.087*d,p+tangent*.047*d])
                self.sheet(SECOND,panels,coat,flip=True,wrap=False,ink=.09)
        self.sheet(SECOND,inner,coat,wrap=False)
        self.sheet(MAIN,[rows[-1],inner[-1]],coat,flip=True,wrap=False)
        if not self.draft:
            self.bound(RED,rows[-1])
            for j in [0,-1]:
                edge = np.array(rows)[:,j]
                self.sheet(MAIN,[edge,inner[:,j]],coat,wrap=False,flip=j==0)
                self.tube(RED,edge,.004,coat,count=21,sides=5,ink=.2)
        self.finish('over:alba')

    def smock(self):
        # Apron held by the knot above the hip with a slight catenary at centre.
        a = np.linspace(-.874,.833,35)
        # Each group of tightly spaced rows sags from the hip into a cowl.
        # The relief is part of the cloth so the raised folds cannot detach.
        rows = []
        for t in np.r_[np.linspace(0,.64,22,endpoint=False),np.linspace(.64,1,7)]:
            wave = np.cos((t-.176)*2*pi/.183)
            pinch = max(0,min(t/.18,1.,(.64-t)/.12))
            h = .976-.575*t+.03*(1-np.cos(a*2.6))*t
            h += .13*np.sin(a*1.9)**2*np.sin(t*pi)**2
            h -= .01*np.sin((t-.176)*2*pi/.183)*pinch
            fold = (.013-.004*np.cos(a*7))*wave*pinch
            rows.append(self.drape(a,h,.042+fold))
        self.sheet(MAIN,rows,coat,flip=True,wrap=False)
        frill = [self.drape(a,.408+.026*(1-np.cos(a*2.6)),.035),
                 self.drape(a,.366+.03*(1-np.cos(a*2.6))+.006*np.cos(39*a),.05)]
        self.sheet(SECOND,frill,coat,flip=True,wrap=False)
        self.bound(RED,rows[-1])
        if not self.draft:
            self.embroidery(rows)
        self.finish('extra:alba_apron')

    def cuffs(self):
        for side,s in [('r',-1),('l',1)]:
            def joint(p):
                x = abs(p[0])
                if x<.18:
                    return blend('spine_03','upperarm_'+side,(x-.088)/.092)
                return blend('upperarm_'+side,'lowerarm_'+side,(x-.315)/.079)

            def ring(x,r,tuck):
                a = np.arange(32)*TAU/32
                rad = r+tuck*(np.cos(7*a+x*7)+.57*np.sin(4*a-x*5))
                return np.c_[s*(x+.002*np.sin(2*a)),1.306+rad*np.cos(a),-.036+rad*np.sin(a)]
            puff = [ring(*r) for r in [(.071,.064,0.),(.16,.094,.003),(.27,.112,.009),
                                      (.299,.115,.013),(.322,.1,.009),(.344,.066,.003),
                                      (.39,.091,.004),(.437,.102,.006),(.468,.117,.011)]]
            self.sheet(MAIN,puff,joint,flip=s<0)
            self.sheet(SECOND,[puff[-1],ring(.458,.105,.004),ring(.335,.056,.002)],joint,flip=s<0)
            self.sheet(RED,[ring(.33,.059,.001),ring(.41,.077,.006),ring(.48,.094,.011),
                            ring(.497,.088,.009),ring(.452,.037,.003)],joint,flip=s<0)
            if not self.draft:
                row = ring(.345,.067,.005)
                self.tube(SECOND,[*row,row[0]],.0023,joint,axis=X,count=33,sides=5)
        self.finish('extra:alba_sleeves',['upper_arms'])

    def shawl(self):
        rows = []
        for t in np.linspace(0,1,9):
            a = np.linspace(.011+.911*(1-t),TAU-.011-.911*(1-t),43)
            x = (.102+.18*t)*np.sin(a)
            y = 1.416-.08*t-.2*t*np.cos(a)**2+.046*np.sin(pi*t)*np.sin(a)**2
            z = .018+(.102+.091*t+.035*np.sin(t*pi))*np.cos(a)
            rows.append(np.c_[x,y,z])
        lining = np.array(rows)*[.965,1,.965]-Y*.008
        self.sheet(MAIN,rows,torso,flip=True,wrap=False)
        self.sheet(SECOND,lining,torso,wrap=False)
        self.sheet(MAIN,[rows[-1],lining[-1]],torso,wrap=False,flip=True)
        self.bound(RED,rows[-1],torso)
        if not self.draft:
            for col in [0,-1]:
                inner = np.array(rows)[:,col]
                self.sheet(SECOND,[inner,lining[:,col]],torso,flip=col==0,wrap=False)
                self.tube(RED,inner,.004,torso,count=19,sides=5)
            self.shawl_motif(rows)
        self.finish('extra:alba_shawl')

    def sash(self):
        # Follow both diagonal folds around the waist. A horizontal strip
        # would poke through their lower edge on the back of the skirt.
        a = np.arange(48)*TAU/48
        belt = []
        for offset,inset in [(-.056,.055),(-.051,0.),(0.,0.),(.051,0.),(.056,.055)]:
            h = 1.003-.032*np.cos(a)+offset
            r = .219+.45*(1.-h)-inset
            belt.append(np.c_[r*np.sin(a),h,(r-.016)*np.cos(a)])
        self.sheet(MAIN,belt,torso)
        self.oval(MAIN,[-.149,.985,.161],[.05,.064,.039],coat)
        if not self.draft:
            self.knots()
        self.finish('extra:alba_ribbons')


    def bowl(self):
        """Glazed serving bowl fixed in the chest frame used by hand IK.

        All measurements are unscaled bind coordinates. The wrists rest
        outside the handles. Keep the thumbs clear of the inner lip and
        the fingers on the glaze on either side of the gilt wheat.
        """
        chest = 'spine_03'
        origin = np.array([0.,0.,.348])
        angle = np.arange(36)*TAU/36
        radial = np.c_[np.sin(angle),np.zeros_like(angle),np.cos(angle)]

        def wheel(material,profile):
            self.sheet(material,[origin+y*Y+r*radial for y,r in profile],chest,ink=.24)

        def rim(material,y,r,thickness):
            self.ring(material,origin+y*Y,r*X,r*Z,thickness,chest,n=32,sides=5)

        # Shallow foot, rounded belly, flared lip, inside glaze and broth.
        contour = [(1.116,.0001),(1.115,.056),(1.122,.06),(1.13,.06),
                   (1.14,.078),(1.156,.092),(1.176,.104),(1.203,.116),
                   (1.219,.122),(1.226,.127),(1.231,.124),(1.23,.116),
                   (1.216,.111)]
        wheel(RED,contour)
        rim(GOLD,1.124,.059,.003)
        rim(SECOND,1.224,.125,.003)
        wheel(GOLD,[(1.218,.114),(1.221,.107),(1.221,.0001)])

        for side in [-1,1]:
            self.tube(RED,[[side*x,y,.348] for x,y in [
                (.114,1.212),(.132,1.218),(.143,1.205),(.135,1.185),(.101,1.176)]],
                [.009,.006,.005,.006,.009],chest,count=13,sides=8)
        if self.draft:
            return
        # The motif follows the curvature of the porcelain rather than a
        # flat decal. Two ears bend outward around the taller centre one.
        levels,radii = np.array(contour[3:10]).T
        for direction in [-1,0,1]:
            def glaze(u,v):
                y = 1.141+v*(.067-.017*abs(direction))
                r = np.interp(y,levels,radii)+.002
                a = direction*.46*v+.082*u
                return origin+[r*sin(a),y,r*cos(a)]
            self.sprig(glaze,GOLD,chest,.61)

        for a,x,z in [(.5,.036,.04),(-.8,-.057,.013),(1.4,.069,-.025),(.06,-.015,-.06)]:
            center = origin+[x,1.222,z]
            along = X*cos(a)+Z*sin(a)
            self.tube(MAIN,[center-.013*along,center+.001*Y,center+.015*along],
                      [.0003,.0036,.0003],chest,wide=1.53,axis=Y,count=6,sides=6)
        for x,z in [(-.044,.038),(-.019,.054),(.034,-.044)]:
            self.oval(SECOND,origin+[x,1.221,z],[.009,.004,.007],chest,ink=.1,n=8)

    def copper(self):
        # The bowl has a turned rim and a hammered shadow inside. Bind it
        # to a single chain sample and let the clasp follow the sash.
        def metal(_):
            return coat([-.284,.75,.305])
        centre = np.array([-.282,.728,.326])
        normal = unit(np.array([-.44,.59,.73]))
        u = unit(np.cross(Y,normal))
        v = np.cross(normal,u)
        a = np.arange(28)*TAU/28
        ring = np.outer(np.cos(a),u)+np.outer(np.sin(a),v)
        def pan(thickness):
            return [centre-(.059-thickness)*np.cos(t)*normal+(.062-thickness)*np.sin(t)*ring
                    for t in np.linspace(.013,1.571,10)]
        self.sheet(MAIN,pan(0),metal)
        self.sheet(SECOND,pan(.006),metal,flip=True)
        self.ring(RED,centre,u*.06,v*.06,.0045,metal,n=28)
        self.ring(MAIN,centre-.024*normal,u*.057,v*.057,.003,metal,n=28)
        handle = [[-.264,.771,.285],[-.25,.796,.265],[-.22,.893,.226],[-.203,.955,.191]]
        def hanger(p):
            return coat([-.284,max(.75,p[1]),.305])
        self.tube(MAIN,handle,[.016,.009,.009,.013],hanger,wide=1.23,count=10)
        self.tube(RED,np.array(handle)+.008*Z,.003,hanger,count=10,sides=5)
        self.ring(RED,handle[-1],X*.015,Y*.017,.004,coat,n=14)
        self.tube(SECOND,[[-.217,.994,.129],[-.208,.966,.209],[-.208,.954,.202],
                          [-.212,.949,.139]],.009,coat,wide=1.3,count=14)
        self.finish('extra:alba_ladle')

    def wheat(self):
        if self.draft:
            self.tube(GOLD,[[-.112,1.521,-.072],[-.16,1.63,-.03]],.006,count=5)
        else:
            base = np.array([-.151,1.55,.037])
            # Fan of three wheat ears above an arched brass comb.
            lateral = unit(np.array([.53,.18,.82]))
            up = unit(np.array([-.38,1.,0.]))
            for j in range(6):
                start = base+lateral*(j-2.5)*.009
                self.tube(GOLD,[start,start-up*.039+X*.013],[.0024,.0013],count=4,sides=5)
            self.tube(GOLD,[base-.028*lateral,base+up*.007,base+.028*lateral],.005,count=8)
            for j in [-1,0,1]:
                direction = unit(up+lateral*j*.745)
                span = (.105-abs(j)*.018)*direction
                side = unit(lateral-np.dot(lateral,direction)*direction)
                self.sprig(lambda x,y:base+.014*x*side+y*span,GOLD,HEAD,.93)
            # Saffron ties under the bun and two teardrop garnets.
            for j in [-1,1]:
                self.tube(MAIN,[[-.127,1.47,-.127],[-.169,1.435,-.148+j*.016],
                                [-.166,1.373+j*.019,-.14+j*.04]],
                          [.003,.007,.009],wide=2.04,axis=X)
                point = np.array([.086*j,1.484,-.008])
                drop = point+j*X*.013+Z*.014-Y*.027
                self.oval(GOLD,point,[.008,.008,.007],HEAD,n=8)
                self.tube(GOLD,[point,drop+.013*Y],.0025,count=5,sides=5)
                self.ring(GOLD,drop,X*.012-j*Z*.006,Y*.016,.0028,HEAD,n=15)
                self.oval(SECOND,drop-.002*Y,[.008,.011,.006],HEAD,n=9)
        self.finish('extra:alba_spelt')

    def curls(self):
        # Pompadour wave rises above a side part. Long pale streak divides
        # into two curls before tucking back under the comb behind her ear.
        def lock(p,r,width=1.5,axis=Z,n=17,tone=0,bind=HEAD,silver=0.):
            sculpt(self,p,r,bind,width,axis,n,6 if max(r)<.01 else 8,.38,tone,silver)

        lock([[.031,1.613,.086],[.009,1.678,.081],[-.05,1.665,.099],
              [-.092,1.592,.065],[-.124,1.573,.022],[-.102,1.549,-.037]],
             [.01,.032,.038,.026,.023,.006])
        lock([[.031,1.607,.097],[.011,1.654,.111],[-.038,1.649,.128],
              [-.073,1.601,.114],[-.122,1.563,.068],[-.108,1.542,.011]],
             [.006,.02,.023,.019,.021,.002],tone=.08)
        lock([[.014,1.642,.094],[.013,1.698,.067],[-.041,1.715,.068],
              [-.083,1.669,.083],[-.111,1.648,.051],[-.136,1.599,.042]],
             [.004,.009,.006,.006,.004,.0001],tone=.12)
        lock([[.028,1.61,.107],[.008,1.642,.129],[-.028,1.644,.143],
              [-.042,1.589,.13],[-.062,1.553,.103],[-.092,1.531,.077]],
             [.004,.01,.012,.016,.013,.001],tone=.095)
        # The ivory lock follows the rolled bang from the part to the
        # temple, turning in towards the brow before curling out at the ear.
        lock([[.032,1.606,.105],[.022,1.627,.137],[.006,1.645,.151],
              [-.022,1.647,.16],[-.042,1.628,.159],[-.035,1.582,.149],
              [-.059,1.552,.124],[-.101,1.535,.105],[-.133,1.517,.076],
              [-.128,1.502,.069],[-.116,1.499,.066],[-.109,1.505,.069]],
             [.0004,.004,.007,.01,.011,.012,.011,.009,.007,.005,.002,.0001],
             1.30,n=45,silver=1.)
        lock([[.027,1.614,.122],[.007,1.641,.151],[-.025,1.633,.163],
              [-.014,1.589,.156],[-.015,1.568,.147],[-.038,1.545,.126]],
             [.001,.003,.004,.003,.002,.00012],n=23,silver=.9)
        lock([[.038,1.605,.091],[.06,1.645,.086],[.097,1.631,.068],
              [.12,1.575,.046],[.106,1.542,.018],[.109,1.512,-.026]],
             [.012,.027,.028,.022,.022,.004])
        lock([[.026,1.615,.084],[.057,1.621,.113],[.091,1.584,.102],
              [.112,1.557,.083],[.157,1.538,.04],[.18,1.499,.023],[.145,1.472,-.018]],
             [.003,.018,.018,.022,.016,.009,.0001],n=27,tone=.07)
        lock([[.039,1.627,.103],[.08,1.668,.074],[.126,1.629,.078],
              [.126,1.58,.073],[.144,1.57,.051]],
             [.002,.006,.005,.004,.0001],tone=.17)
        lock([[.029,1.61,.105],[.007,1.627,.122],[-.014,1.632,.127],
              [-.049,1.607,.118]], [.001,.009,.009,.001],tone=.13)
        # A thin loose filament crosses the crest of each wave.
        lock([[.044,1.637,.099],[.006,1.7,.11],[-.055,1.711,.072],
              [-.093,1.695,.083],[-.114,1.657,.052],[-.129,1.643,.023]],
             [.003,.004,.004,.006,.003,.0001],tone=.17)
        lock([[-.037,1.626,.156],[-.048,1.579,.149],[-.069,1.557,.13],
              [-.104,1.547,.113],[-.132,1.552,.089],[-.14,1.561,.065]],
             [.001,.003,.002,.003,.002,.0001],n=19,silver=.94)
        lock([[-.031,1.652,.123],[-.059,1.622,.128],[-.084,1.576,.1],
              [-.115,1.536,.091],[-.133,1.548,.077]],
             [.008,.008,.006,.003,.0001],tone=.18)
        # Half-pinned side waves flow into the bun. The two loose corkscrews
        # stay rooted at the temple and flex increasingly towards the tips.
        for side,s in [('r',-1),('l',1)]:
            def follow(p):
                return blend(HEAD,'spring_hair_front_'+side+'_2',(1.514-p[1])/.153)

            lock([[s*.047,1.65,-.014],[s*.103,1.628,.001],
                  [s*.121,1.595,-.013],[s*.125,1.575,-.054],
                  [s*.107,1.517,-.08],[s*.039,1.54,-.135]],
                 [.003,.008,.004,.009,.006,.0001],axis=X,tone=.15)
            for j in range(4):
                d = .032*j
                lock([[.014,1.637+d*.46,.064-d],[s*.074,1.628+d*.48,.043-d],
                      [s*(.115-d*.29),1.575+d*.67,-.008-d*.78],
                      [s*(.097-d*.44),1.542+d*.54,-.077-d*.33],
                      [s*.017,1.506,-.118]],
                     [.015,.027,.024,.022,.009],axis=X,tone=.018*j)
            lock([[s*.09,1.571,.043],[s*.145,1.566,.021],[s*.19,1.511,-.012],
                  [s*.18,1.465,-.067],[s*.115,1.451,-.083],[s*.065,1.492,-.104]],
                 [.004,.01,.009,.005,.003,.0001],width=1.25,n=27,tone=.17)
            lock([[s*.084,1.555,.045],[s*.13,1.548,.034],[s*.139,1.498,-.01],
                  [s*.104,1.465,-.039],[s*.06,1.49,-.086]],
                 [.011,.022,.024,.021,.002],1.35)
            lock([[s*.086,1.597,.059],[s*.148,1.572,.061],[s*.134,1.53,.052],
                  [s*.181,1.491,-.004],[s*.127,1.439,-.036],[s*.091,1.464,-.015]],
                 [.004,.01,.012,.005,.008,.0001],tone=.17,n=29)
            lock([[s*.08,1.576,.088],[s*.091,1.538,.071],[s*.105,1.504,.046],
                  [s*.058,1.469,.086],[s*.091,1.419+.011*s,.097],
                  [s*.071,1.386+.011*s,.099],[s*.086,1.379+.011*s,.105]],
                 [.007,.012,.01,.007,.005,.003,.0001],1.13,n=35,bind=follow)
            lock([[s*.087,1.559,.09],[s*.103,1.533,.068],[s*.114,1.506,.047],
                  [s*.061,1.481,.082],[s*.073,1.46,.094]],
                 [.003,.004,.003,.002,.0001],tone=.22,bind=follow)
        # Reflected ridges catch the light at the top and temples.
        lock([[.031,1.621,.116],[.002,1.679,.126],[-.042,1.685,.13],
              [-.083,1.638,.126],[-.114,1.602,.084]],
             [.001,.005,.007,.006,.0001],tone=.35)
        lock([[.036,1.625,.108],[.074,1.636,.123],[.09,1.601,.122],
              [.125,1.552,.106],[.141,1.555,.075]],
             [.001,.004,.006,.003,.0001],tone=.31)
        lock([[-.046,1.659,.135],[-.073,1.608,.121],[-.115,1.586,.108],
              [-.135,1.579,.069],[-.119,1.543,.044]],
             [.002,.005,.004,.004,.0001],tone=.34)
        lock([[.03,1.628,.064],[-.002,1.687,.021],[-.039,1.671,-.061],
              [-.047,1.62,-.115],[-.021,1.579,-.126],[.026,1.548,-.128]],
             [.01,.022,.026,.029,.021,.003],width=1.6,axis=X,n=28,tone=.09)
        # Twisted loops, layered into a rosette over the nape.
        for j in range(7):
            a = j*TAU/7
            points = [self.bun+np.array([x*cos(a)-y*sin(a),.82*(x*sin(a)+y*cos(a)),z])*1.13
                      for x,y,z in [(.02,0,.038),(.087,.024,.015),
                                    (.081,.046,-.032),(.021,.058,-.052),
                                    (-.006,.008,-.072),(-.014,-.025,-.045)]]
            lock(points,[.009,.016,.021,.021,.013,.0001],1.4,n=19,tone=(j%3)*.055)


    @staticmethod
    def stitch(rows,x,y):
        """Sample the cut fabric from the hem up, in pattern grid units."""
        i,j = int(x),int(y)
        f,g = x-i,y-j
        def edge(row):
            return row[i]*(1-f)+row[i+1]*f
        return edge(rows[-1-j])*(1-g)+edge(rows[-2-j])*g

    def sprig(self,plot,mat,bind,weight=1.):
        self.tube(mat,[plot(0,t) for t in np.linspace(0,1,8)],
                  [.0028*weight,.001*weight],bind,count=10,sides=5,ink=.13)
        for i in range(3):
            for sign in [-1,1]:
                t = .37+.147*i
                self.tube(mat,[plot(0,t),plot(sign*.51,t+.123),plot(sign*(1-.1*i),t+.256)],
                          [.0005,.0049*weight,.0002],bind,count=5,sides=6,ink=.2)
        self.tube(mat,[plot(0,.778),plot(0,.91),plot(0,1.096)],
                  [.0004,.0048*weight,.0003],bind,count=5,sides=6,ink=.15)

    def embroidery(self,rows):
        def apron(a,b):
            return self.stitch(rows,17.35+a,b)+Z*.007
        for s in [-1,0,1]:
            self.sprig(lambda x,y:apron(.87*x+s*2.4*y,.325+(4-abs(s))*y),RED,coat,1.23)
        for s in [-1,1]:
            def scroll(*pairs,w=.004):
                self.tube(RED,[apron(x*s,y) for x,y in pairs],w,coat,count=17,sides=6,ink=.14)
            scroll((1,.38),(5,.82),(9,.65),(13,.92),(15,1.42))
            for x,h in [(3.9,1.93),(8,2.22),(12,2.59)]:
                scroll((x-2,.65),(x,1.25),(x+.9,h),(x-.1,h+.18),
                      (x-.36,h-.25),w=[.001,.006,.005,.004,.002])
                scroll((x,.8),(x+1.6,1.26),(x+2,1.62),w=[.0005,.008,.0004])

    def shawl_motif(self,rows):
        for s in [-1,1]:
            def front(x,y):
                return self.stitch(rows,21+s*(20.25-y*4.55),.53+x+.94*y)+Z*.007
            for side in [-1,1]:
                self.sprig(lambda x,y:front(x*.52+y*.92*side,y*(1-.15*side)),RED,torso,.95)
        def back(x,y):
            return self.stitch(rows,21+x,.42+y)-Z*.006
        for d in [-1,0,1]:
            self.sprig(lambda x,y:back(x*.5+d*2.18*y,y*(4-abs(d))),RED,torso)

    def knots(self):
        # Two folds travel diagonally around the waist and gather at right.
        for j in [-1,1]:
            rows = []
            a = np.linspace(-.798,TAU-.798,46)
            for t in np.r_[-1.11,np.linspace(-1,1,6),1.11]:
                sway = np.sin((a+.798)*.5)
                h = 1.003+.047*j*sway+.024*t-.032*np.cos(a)
                r = .226+(1-h)*.47+.016*np.cos(t*pi*.5)
                if abs(t)>1:
                    r -= .075
                rows.append(np.c_[r*np.sin(a),h,(r-.016)*np.cos(a)])
            self.sheet(SECOND if j==-1 else MAIN,rows,torso,wrap=False)

        # The ribbon has a reversible lining, antique-gold edging and a
        # curling turn at the hem, with a shorter end cascading on top.
        for j in [0,1]:
            rows = []
            for t in np.linspace(0,1,16):
                u = np.linspace(-1,1,12)
                a = -.722+(.117-.176*j)*t+(.109+.15*t)*u-.048*np.sin(7*t)
                h = .987-(.55-.34*j)*t-(.065-.018*j)*u*t**3
                r = .079+.023*j+.014*np.sin(5*u-1.1*t)
                rows.append(self.drape(a,h,r))
            lining = np.array(rows)*[.979,1,.979]
            self.sheet(MAIN,rows,coat,wrap=False,flip=True)
            self.sheet(SECOND,lining,coat,wrap=False)
            for col in [0,-1]:
                edge = np.array(rows)[:,col]
                self.sheet(SECOND,[edge,lining[:,col]],coat,wrap=False,flip=col==0)
                self.tube(RED,edge,.003,coat,count=18,sides=5,ink=.2)
            self.bound(RED,rows[-1])
            self.bound(RED,.82*rows[-2]+.18*rows[-3]+.004*Z)
            if not j:
                self.sprig(lambda x,y:self.stitch(rows,5.4+x,y*3.5+1.26)+.009*Z,RED,coat)
                for sign in [-1,1]:
                    points = [self.stitch(rows,5.4+sign*u,y)+.006*Z
                              for u,y in [(0,1.54),(2,1.85),(4,1.6),(4.25,2.13),
                                          (3.15,2.67),(2.84,2.04)]]
                    self.tube(RED,points,[.002,.004,.004,.002],coat,sides=5)
        self.tube(SECOND,[[-.216,.974,.118],[-.185,.992,.171],[-.135,1.024,.174],
                          [-.112,1.025,.15]], [.009,.028,.032,.009],coat,wide=1.41)
        self.tube(MAIN,[[-.137,1.044,.156],[-.149,1.015,.198],[-.152,.962,.198],
                        [-.149,.929,.159]], [.01,.027,.031,.009],coat,wide=1.13)
        self.back_bow()

    def back_bow(self):
        # The trailing ends are folded on the bias and sit above the wool
        # at the back of the left hip. Both hems share the skirt springs.
        for short in [0,1]:
            rows = []
            u = np.linspace(-1.,1.,9)
            for t in np.linspace(0.,1.,11):
                a = 2.58-(.197-.247*short)*t+(.125+.184*t)*u-.07*np.sin(6*t)
                h = 1.016-(.433-.269*short)*t+.068*u*t**3
                r = .062+.022*short+.011*np.sin(5.9*u+t)-.025*(1-t)**5
                rows.append(self.drape(a,h,r))
            lining = np.array(rows)*[.978,1,.978]
            self.sheet(MAIN,rows,coat,wrap=False,flip=True)
            self.sheet(SECOND,lining,coat,wrap=False)
            for col in [0,-1]:
                edge = np.array(rows)[:,col]
                self.sheet(SECOND,[edge,lining[:,col]],coat,wrap=False,flip=col==0)
                self.tube(RED,edge,.003,coat,count=11,sides=5,ink=.18)
            self.bound(RED,rows[-1])
            if not short:
                self.bound(RED,rows[-2]-.005*Z)
                self.sprig(lambda x,y:self.stitch(rows,4+x,1.1+2.41*y)-.008*Z,RED,coat)
        self.tube(SECOND,[[.082,1.015,-.179],[.114,1.04,-.185],[.183,1.018,-.14],
                          [.197,.994,-.128]], [.01,.032,.03,.01],coat,count=9,wide=1.38)
        self.tube(MAIN,[[.146,1.049,-.162],[.133,1.018,-.212],[.121,.976,-.203],
                        [.119,.966,-.152]], [.011,.032,.025,.01],coat,count=9)


    def laughter(self):
        cheeks = Cheeks(self)
        for s in [-1,1]:
            for stroke in [[[.020,1.465],[.022,1.4635],[.023,1.462],[.0235,1.460]],
                           [[.048,1.496],[.053,1.497],[.057,1.498],[.061,1.501]]]:
                center = curve(stroke,10)*[s,1.]
                tangent = unit(np.gradient(center,axis=0))
                width = (.00008+.0005*np.sin(np.linspace(0,pi,len(center))))[:,None]
                shift = tangent[:,::-1]*[1.,-1.]*width
                cheeks.patch(np.stack([center-shift,center+shift],axis=1))
        cheeks.finish('extra:alba_smile')

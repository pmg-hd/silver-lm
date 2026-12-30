"""Teo, the boatwright. Authored in the adult male bind pose, in metres.
The kerchief stripe, vest clasps and apron binding repeat a dovetail joint.
Run tools/people/signatures.py --only teo --out target/teo for a private kit.
"""
from math import cos, pi, sin
import numpy as np

from locks import lock as sculpt, sweep
from iria import (Tailor, X, Y, Z, TAU, HAIR, HEAD, GOLD, MAIN, SECOND, RED,
                  LEATHER, blend, unit)


def trunk(p):
    y = p[1]
    if y < 1.11:
        return blend('pelvis', 'spine_01', (y-1.)/.11)
    if y < 1.22:
        return blend('spine_01', 'spine_02', (y-1.11)/.11)
    return blend('spine_02', 'spine_03', (y-1.22)/.115)


def tress(p):
    return blend(HEAD, 'spring_hair_back_b_1', (1.55-p[1])*5.5)


class Teo(Tailor):
    signature = "teo"
    sex = "m"

    def build(self):
        self.hair()
        self.kerchief()
        self.shirt()
        self.waistcoat()
        self.trousers()
        self.apron()
        self.tools()

    def hair(self):
        angles = np.arange(36)*TAU/36
        skull = []
        for t in np.linspace(.006, 1., 13):
            h = t*(1.67-.69*np.cos(angles)-.07*np.cos(2*angles))
            skull.append(np.c_[.087*np.sin(h)*np.sin(angles), 1.666+.124*np.cos(h),
                               .012+.11*np.sin(h)*np.cos(angles)])
        self.sheet(HAIR, skull, HEAD, ink=.34, flip=True)

        def lock(points, radii, wide=1.4, axis=Z, bind=HEAD, shine=0., count=17):
            sides = 6 if max(radii) < .01 else 8
            sculpt(self, points, radii, bind, wide, axis, count, sides, .34, shine)
        # The locks part at the crown and sweep across the brow in two different arcs.
        lock([[.018,1.751,.075], [-.004,1.772,.113],[-.023,1.732,.141],
              [-.014,1.697,.148],[.003,1.661,.145],[.007,1.639,.136],[.008,1.626,.128]],
             [.012,.020,.016,.014,.008,.003,.00018], 1.12, shine=.15, count=23)
        lock([[-.003,1.755,.08],[-.056,1.741,.107],[-.084,1.699,.101],
              [-.119,1.68,.089],[-.143,1.682,.071],[-.157,1.693,.064]],
             [.014,.026,.021,.012,.005,.00025], 1.29, count=22)
        lock([[-.035,1.723,.106],[-.065,1.677,.112],[-.103,1.628,.056],
              [-.118,1.585,.061],[-.109,1.561,.064],[-.08,1.565,.078]],
             [.013,.014,.014,.009,.004,.0002],1.13,shine=.11,count=24)
        lock([[-.014,1.743,.089],[-.065,1.746,.105],[-.112,1.715,.088],
              [-.142,1.69,.067],[-.156,1.675,.052]],
             [.014,.021,.017,.008,.0003], count=20)
        lock([[-.062,1.695,.089],[-.094,1.64,.058],[-.08,1.589,.056],
              [-.125,1.565,.061],[-.12,1.536,.071],[-.103,1.531,.066]],
             [.009,.01,.007,.005,.002,.00025],1.08,shine=.12,count=25)
        lock([[.004,1.739,.082],[.035,1.747,.115],[.084,1.708,.097],
              [.122,1.688,.061],[.143,1.697,.046]],
             [.014,.021,.016,.008,.0002], count=20)
        lock([[.01,1.724,.075],[.039,1.711,.111],[.063,1.669,.098],
              [.096,1.645,.074],[.119,1.653,.041]],
             [.012,.016,.011,.006,.0002],1.22)
        lock([[.018,1.724,.109],[.059,1.683,.108],[.09,1.636,.061],
              [.082,1.599,.093],[.054,1.582,.092]],
             [.005,.009,.007,.003,.0002],1.17,shine=.1)
        lock([[.05,1.714,.099],[.106,1.677,.064],[.125,1.652,.025],
              [.089,1.662,-.012]], [.011,.013,.009,.0003])
        if not self.draft:
            # Upper wisps kick up into the wind. A broad lock joins the
            # quiff to the temple underneath, hiding the edge of the scarf.
            lock([[-.005,1.772,.095],[-.063,1.757,.107],[-.114,1.733,.09],
                  [-.143,1.736,.066],[-.155,1.751,.049]],
                 [.008,.019,.013,.006,.0001],1.24,shine=.13,count=20)
            lock([[-.005,1.764,.084],[-.051,1.788,.086],[-.093,1.768,.072],
                  [-.114,1.776,.05],[-.12,1.799,.042]],
                 [.007,.013,.009,.004,.0001],1.24,shine=.16,count=20)
            lock([[-.032,1.738,.133],[-.03,1.704,.141],[.003,1.669,.148],
                  [.019,1.653,.133]], [.003,.008,.005,.0001],1.1,shine=.19)
            lock([[-.034,1.74,.13],[-.075,1.708,.128],[-.108,1.699,.118],
                  [-.128,1.707,.111]], [.002,.004,.002,.0001],shine=.31)
            lock([[.015,1.753,.097],[.047,1.741,.118],[.071,1.706,.113],
                  [.104,1.68,.096],[.135,1.677,.072]],
                 [.004,.009,.006,.004,.0002],shine=.19)
            lock([[.086,1.673,.069],[.111,1.641,.043],[.098,1.616,.046],
                  [.101,1.593,.047]], [.005,.007,.003,.0002],1.2,shine=.16)
        for s in [-1,1]:
            def side(points):
                return [[s*x,y,z] for x,y,z in points]
            lock(side([(.065,1.683,.06),(.09,1.643,.046),(.085,1.615,.034),
                       (.074,1.584,.027),(.09,1.567,.032)]),
                 [.011,.019,.012,.007,.0002],1.17)
            lock(side([(.044,1.638,-.054),(.069,1.588,-.049),(.081,1.56,-.057),
                       (.086,1.547,-.069)]), [.015,.013,.007,.0002],1.13,axis=X)
            for j in range(3):
                d=.024*j
                lock(side([(.055,1.694-.5*d,.022-d),(.071,1.66-d,-.046),
                           (.061,1.601-d*.5,-.076),(.027,1.55,-.103)]),
                     [.003,.016,.013,.004],1.3,axis=X,shine=.04*j)
        if not self.draft:
            lock([[.034,1.736,.08],[.008,1.781,.098],[-.038,1.8,.122],
                  [-.053,1.758,.125],[-.039,1.723,.13]], [.014,.013,.009,.005,.001],1.36,shine=.19)
            lock([[-.034,1.768,.124],[-.018,1.727,.142],[-.017,1.701,.144],
                  [-.04,1.657,.152]], [.005,.008,.004,.0002],1.32,shine=.12)
            lock([[-.074,1.69,.084],[-.105,1.645,.067],[-.136,1.62,.046],
                  [-.15,1.598,.067],[-.143,1.575,.054]], [.009,.016,.011,.005,.0002],1.08)
            lock([[-.073,1.699,.083],[-.098,1.66,.071],[-.122,1.629,.054],
                  [-.148,1.628,.054],[-.166,1.645,.05]],
                 [.014,.02,.014,.006,.0002],1.22,shine=.09)
            lock([[-.044,1.715,.075],[-.097,1.687,.047],[-.139,1.654,.036],
                  [-.154,1.622,.022],[-.138,1.602,.016]],
                 [.009,.022,.015,.007,.0002],1.3,count=20)
            lock([[-.041,1.716,.126],[-.084,1.669,.094],[-.115,1.614,.043],
                  [-.121,1.576,.091],[-.112,1.562,.103]], [.004,.006,.007,.003,.0003],1.08,shine=.09)
            lock([[.045,1.703,.1],[.073,1.697,.092],[.103,1.674,.079],
                  [.122,1.678,.03]], [.004,.01,.009,.0002],1.3,shine=.16)
            lock([[.088,1.694,.058],[.11,1.658,.047],[.133,1.66,.007],
                  [.137,1.679,.002]], [.004,.014,.007,.0001],1.1)
            # Dark roots under the quiff meet the broad lock by the temple.
            lock([[-.008,1.718,.086],[-.031,1.721,.109],[-.046,1.694,.111],
                  [-.082,1.65,.079]],[.009,.017,.013,.0002],1.32)
            lock([[.03,1.714,.076],[.063,1.691,.087],[.084,1.669,.062],
                  [.097,1.645,.068]],[.012,.015,.011,.0002],1.23)
            lock([[.005,1.77,.107],[-.011,1.803,.104],[-.056,1.804,.101],
                  [-.075,1.814,.093],[-.067,1.829,.094]],
                 [.007,.006,.005,.002,.0001],1.33,shine=.16,count=20)
            lock([[-.019,1.767,.113],[-.066,1.748,.128],[-.11,1.705,.124],
                  [-.134,1.71,.091],[-.148,1.72,.071]],
                 [.002,.006,.005,.003,.0001],1.27,shine=.2,count=21)
            lock([[-.013,1.767,.105],[-.049,1.798,.12],[-.094,1.782,.094],
                  [-.124,1.751,.075],[-.152,1.76,.039]],
                 [.002,.005,.004,.002,.0001],1.21,shine=.14,count=21)
        # Low ponytail. The lobes grow out of a single knot at the nape.
        root=np.array([.021,1.557,-.106])
        self.oval(HAIR,root,[.04,.038,.044],HEAD)
        for i in range(7):
            a=TAU*i/7
            x=.038*cos(a)
            z=.032*sin(a)
            dy=.021*sin(3*a)
            turn=.044*cos(2*a)
            lock([root,[.048+x*.65,1.514+dy,-.171+z*.64],
                  [.067+x,1.46+dy,-.184+z],[.046+x,1.406+dy,-.171+z],
                  [.056+x+turn*.5,1.363+dy,-.169+z],
                  [.077+x+turn,1.36+dy,-.184+z]],
                 [.011,.025,.024,.016,.006,.0002],1.28,bind=tress,shine=.04*(i%4),count=23)
        lock([root,[.083,1.522,-.162],[.134,1.47,-.178],
              [.141,1.417,-.172],[.117,1.388,-.154]],
             [.009,.014,.008,.004,.0002],bind=tress,shine=.15,count=21)
        self.finish('hair:teo')

    def kerchief(self):
        angles=np.arange(48)*TAU/48
        def dome(t):
            h=t*(1.68-.80*np.cos(angles)+.045*np.sin(angles))
            # Pull the lower rear of the headscarf down towards the knot.
            pleat=.008*np.sin(angles*6+2*t)*t
            side=(.106*t**3+.02)*(1-np.cos(angles))*.5
            # The folded cloth stands proud over the left temple. Lift the
            # stripe with its backing, keeping the fringe in front of both.
            fold=np.sin(t*pi)*np.exp(2.5*(np.cos(angles-.91)-1))
            return np.c_[np.sin(h)*np.sin(angles)*(.117+pleat)+.013*t+.02*fold,
                         1.666+.145*np.cos(h)+pleat+.011*np.sin(3*angles)*np.sin(t*pi)+.016*fold,
                         .013+(.126+pleat)*np.sin(h)*np.cos(angles)-side*.52]
        rows=np.array([dome(t) for t in np.linspace(.001,1.0,16)])
        self.sheet(MAIN,rows,HEAD,flip=True)
        self.sheet(MAIN,[rows[-1],rows[-1]*[.94,1,.94]],HEAD,flip=True)
        # Saffron jacquard stripe edged in ivory.
        def edge(t):
            row=dome(t)
            return row+unit(row-[0,1.666,.013])*.0036
        self.sheet(SECOND,[edge(t) for t in np.linspace(.57,.82,8)],HEAD,flip=True)
        for t in [.57,.82]:
            line=edge(t)
            self.tube(RED,[*line,line[0]],.002,HEAD,axis=Y,sides=5,count=49,ink=.13)
        if not self.draft:
            for j in range(0,48,4):
                for slant in [1,-1]:
                    path=[edge(.695+slant*.085*sin(x*pi/4))[(j+x)%48] for x in range(5)]
                    self.tube(RED,path,.00135,HEAD,axis=Y,count=13,sides=5,ink=.05)
        root=np.array([.021,1.562,-.115])
        self.oval(MAIN,root,[.041,.032,.031],HEAD)
        self.oval(SECOND,root+[.012,0,-.012],[.029,.025,.029],HEAD)
        # A folded face and shallow return, both tapering toward the point.
        # The ends twist away from each other so each reads in profile.
        for i in range(2):
            path, width = sweep([root,[.071,1.598+.013*i,-.15],
                                 [.137,1.58+.046*i,-.168+.072*i],
                                 [.16+.042*i,1.536+.068*i,-.194+.096*i],
                                 [.148+.069*i,1.466+.076*i,-.155+.047*i]],
                                [.009,.02,.03,.023,.00025],22)
            tangent = unit(np.gradient(path,axis=0))
            u = unit(np.cross(tangent,Z))
            v = np.cross(tangent,u)
            angle = np.linspace(-.27, .67 if i else -.79,len(path))[:,None]
            lateral = width[:,None]*(u*np.cos(angle)+v*np.sin(angle))
            lift = width[:,None]*(v*np.cos(angle)-u*np.sin(angle))
            border = np.array([path+x*lateral+y*lift for x,y in
                               [(1.,0.),(.41,.15),(-.25,.1),(-1.,0.),
                                (-.58,-.15),(.26,-.1)]]).transpose(1,0,2)
            self.sheet(MAIN,border,tress,.33)
            for side in [-1,1]:
                mid = path+.03*lateral+side*.206*lift
                stripe = np.array([mid+x*lateral+side*y*lift for x,y in
                                   [(-.68,-.11),(-.38,.01),(.38,.045),(.68,-.09)]])
                self.sheet(SECOND,stripe.transpose(1,0,2),tress,.08,flip=side>0,wrap=False)
                hem = mid+.39*lateral+side*.05*lift
                self.tube(RED,hem,[.0006,.0011,.001,.0001],tress,count=18,sides=4,ink=.07)
        self.oval(SECOND,[.028,1.559,-.156],[.028,.024,.039],HEAD)
        self.oval(MAIN,[.032,1.558,-.168],[.024,.025,.03],HEAD)
        self.finish('extra:teo_kerchief')


    def shirt(self):
        # Match the neck to the underlying body skin swatch at the open collar.
        def neck(p):
            return blend('spine_03',HEAD,(p[1]-1.448)/.12)
        self.band('skin_body',[(1.315,.072,-.06,.144),(1.393,.095,-.066,.126),
                               (1.455,.081,-.066,.083),(1.483,.057,-.066,.063),
                               (1.517,.052,-.063,.055),(1.548,.05,-.06,.053),
                               (1.59,.05,-.06,.051)],neck)
        self.pending['skin_body'][-1][3][:]=[.15570265,.85788375]
        shirt=[]
        for y,r,b,f,open_angle in [
                (1.068,.136,-.078,.138,0),(1.253,.144,-.082,.142,0),
                (1.33,.151,-.093,.149,0),(1.374,.16,-.098,.142,.155),
                (1.414,.166,-.104,.13,.269),(1.456,.142,-.087,.107,.38),
                (1.486,.066,-.077,.071,.8)]:
            a=np.linspace(open_angle,TAU-open_angle,37)
            shirt.append(np.c_[r*np.sin(a),np.full_like(a,y),(b+f+(f-b)*np.cos(a))*.5])
        self.sheet(MAIN,shirt,trunk,wrap=False)
        for s,side in [(1,'l'),(-1,'r')]:
            # Rolled back collar wings, the points lift away from the lapel.
            collar=np.array([
                [[.038,1.407,.142],[.053,1.453,.117],[.052,1.486,.065]],
                [[.067,1.473,.131],[.067,1.484,.104],[.061,1.502,.051]],
                [[.084,1.467,.138],[.081,1.488,.102],[.078,1.5,.044]],
                [[.127,1.405,.139],[.102,1.467,.105],[.088,1.491,.024]],
            ])*[s,1,1]
            for flip in [False,True]:
                self.sheet(MAIN,collar,trunk,flip=flip,wrap=False)
            self.tube(RED,collar[:,0],.003,trunk,count=11,sides=6)
            self.tube(SECOND,collar[-1],.002,trunk,count=8,sides=6)
            self.tube(SECOND,np.array([[.01,1.326,.153],[.027,1.376,.146],[.044,1.41,.135]])*[s,1,1],
                      [.001,.002,.0002],trunk,count=11,sides=5)
            points=np.array(shirt[2:])[:,0 if s>0 else -1]
            self.tube(MAIN,points,[.003,.006,.007,.009,.008],trunk,wide=1.5,count=13)

            def arm(p):
                x=abs(p[0])
                if x<.194:
                    return blend('spine_03','upperarm_'+side,(x-.11)/.084)
                return blend('upperarm_'+side,'lowerarm_'+side,(x-.39)/.06)
            a=np.arange(30)*TAU/30
            def section(x,r,k=0,t=0):
                folds=6*a+s*10*x+1
                radius=r+k*(np.sin(folds)*.009+.003*np.sin(3*a)+.002*np.sin(folds*2))
                return np.c_[s*(x+t*np.sin(2*a+.1)),1.401+radius*np.cos(a),
                             -.039+radius*np.sin(a)]
            puff=[section(*args) for args in [
                (.073,.046),(.126,.065),(.175,.078,.45),(.216,.085,.72),
                (.253,.078,.68),(.304,.073,.52),(.339,.083,.83,.009),
                (.37,.097,.97,.008),(.388,.093,1.16,.008),(.407,.065,.7),(.43,.056)]]
            self.sheet(MAIN,puff,arm,flip=s<0)
            cuff=[section(x,r,.35,.009) for x,r in [
                (.408,.061),(.409,.071),(.426,.078),(.437,.067),(.44,.076),
                (.455,.079),(.47,.075),(.471,.069),(.466,.042)]]
            self.sheet(MAIN,cuff,arm,flip=s<0)
            self.tube(RED,[*cuff[3],cuff[3][0]],.0017,arm,axis=X,count=31,sides=5)
            if not self.draft:
                for j in range(0,len(a),5):
                    points=[ring[(j+1-int(s*(abs(ring[0,0])-.18)*8))%len(a)] for ring in puff[2:-1]]
                    self.tube(RED,points,[.0001,.0013,.0007,.002,.0001],arm,axis=Y,count=9,sides=5)
        self.finish('top:teo',['neck','chest','belly','upper_arms'])

    def tab(self,mat,center,u,v,depth,bind):
        """Short square-ended metal or leather straps, with a bevel at the edge."""
        normal=unit(np.cross(u,v))*depth
        corners=np.array([-u-v,u-v,u+v,-u+v])
        rows=[center+corners*k+normal*d for k,d in [(1,-1),(1,.45),(.92,1),(.01,1)]]
        self.sheet(mat,rows,bind,ink=.21)

    def waistcoat(self):
        vest=[]
        for y,r,b,f,opening in [
                (1.055,.171,-.093,.166,.33),(1.112,.155,-.081,.166,.008),
                (1.167,.146,-.083,.166,.008),(1.228,.151,-.091,.168,.008),
                (1.285,.166,-.102,.168,.008),(1.32,.178,-.115,.161,.214),
                (1.368,.187,-.121,.152,.43),(1.421,.19,-.125,.142,.524),
                (1.459,.162,-.104,.114,.68),(1.474,.12,-.09,.091,.78),
                (1.483,.072,-.081,.063,.98)]:
            a=np.linspace(opening,TAU-opening,49)
            vest.append(np.c_[r*np.sin(a),np.full_like(a,y),(b+f+(f-b)*np.cos(a))*.5])
        vest=np.array(vest)
        self.sheet(MAIN,vest,trunk,wrap=False)
        for j in [0,-1]:
            self.tube(RED,vest[:,j],.0047,trunk,count=29,sides=6)
            self.tube(SECOND,vest[:7,2 if j==0 else -3],.0019,trunk,count=9,sides=5)
        self.tube(RED,vest[0],.004,trunk,axis=Y,count=49,sides=6)
        for s in [-1,1]:
            for x,y,z in [(.066,1.328,.154),(.092,1.362,.14)]:
                u=.019*X+.006*s*Y-.005*s*Z
                self.tab(GOLD,[s*x,y,z],u,.005*Y,.002,trunk)
                self.tab(GOLD,[s*x,y,z]+u*s,.003*X,.011*Y,.003,trunk)
            # The shoulder binding follows the cut exactly on both faces.
            points=[(5,10),(6,6),(7,5),(8,4),(9,5),(9,10),(9,15),
                    (8,16),(7,16),(6,15),(5,12),(5,10)]
            line=np.array([vest[i,j if s>0 else -1-j] for i,j in points])
            self.tube(RED,line,.0042,trunk,axis=X,count=32,sides=6)
        for y in [1.144,1.204,1.266]:
            for s in [-1,1]:
                self.tab(GOLD,[s*.018,y,.17],X*.006,Y*.015,.004,trunk)
            self.tab(GOLD,[0,y,.174],X*.023,Y*.007,.004,trunk)
        self.band(SECOND,[(1.132,.151,-.094,.124),(1.162,.149,-.095,.124)],trunk)
        self.tab(GOLD,[0,1.148,-.096],.029*X,-.008*Y,.005,trunk)
        for s in [-1,1]:
            self.tab(GOLD,[.03*s,1.148,-.094],.008*X,-.016*Y,.005,trunk)
        self.tube(SECOND,vest[2:,24]-Z*.001,.002,trunk,count=10,sides=5)
        self.finish('over:teo')


    def trousers(self):
        # Angled creases gather at the knees and round the laced ankle boots.
        # The crotch changes gradually from separate legs to a single shell.
        a=np.arange(32)*TAU/32
        for s,side in [(1,'l'),(-1,'r')]:
            def bind(p):
                if p[1]>.69:
                    return blend('thigh_'+side,'pelvis',(p[1]-.764)/.188)
                return blend('calf_'+side,'thigh_'+side,(p[1]-.443)/.135)

            def leg(y,r,z,tilt=.0,fold=.0):
                x=.094-.014*np.clip((y-.5)/.37,0,1)
                b=a+s*(y*8+.2)
                w=r+fold*(np.cos(4*b)*.75+np.sin(6*a-2*y)*.65)
                # Keep the inner faces narrow to leave a gap between the shins.
                w=w*(1-.057*np.sin(a)**2)
                return np.c_[s*(x+np.sin(a)*w),y+tilt*np.sin(a-.58),
                             z+np.cos(a)*w*(1.06+.11*np.clip((y-.7)/.22,0,1))]
            cloth=np.array([leg(*args) for args in [
                (.157,.043,-.031),(.166,.055,-.031),(.184,.059,-.031),
                (.197,.06,-.031,.006,.003),(.213,.068,-.031,.012,.006),
                (.232,.071,-.031,.018,.008),(.251,.066,-.031,.017,.006),
                (.271,.074,-.03,.006,.007),(.306,.074,-.03,-.012,.006),
                (.337,.074,-.028,-.021,.007),(.374,.073,-.027,-.026,.005),
                (.401,.073,-.023,-.028,.005),(.422,.076,-.019,-.023,.007),
                (.438,.075,-.016,-.018,.008),(.455,.067,-.012,-.012,.008),
                (.479,.072,-.009,.003,.01),(.49,.084,-.008,.004,.007),
                (.518,.082,-.006,.013,.006),(.554,.075,-.004,.013,.006),
                (.611,.081,.001,.018,.003),(.655,.084,.004,.016,.004),
                (.708,.089,.008,.007,.003),(.753,.089,.012,-.004,.003),
                (.817,.084,.014),(.866,.084,.019),(.917,.081,.017),(.96,.075,.012)]])
            self.sheet(MAIN,cloth,bind,flip=s<0)
            self.tube(RED,cloth[2:,5],.0019,bind,axis=X,count=41,sides=5,ink=.12)
            # The back pocket is stitched to the left leg. Its lower corners
            # follow the thigh and the flap is secured above the hip joint.
            if s>0:
                pattern=cloth[23:27,13:20][::-1].copy()
                pattern[:,:,2]-=.009
                x=pattern[:,:,0]
                # Above the leg the outside edges follow the curved hip band.
                hip_z=.006-.131*np.sqrt(1-(x/.164)**2)
                pattern[:,:,2]=np.minimum(pattern[:,:,2],hip_z+.023*np.linspace(0,1,4)[:,None])
                pattern[0,:,1]=.928
                pattern[-1,:,1]+=.029*np.abs(np.linspace(-1,1,7))
                self.sheet(MAIN,pattern,bind,flip=True,wrap=False)
                for seam in [pattern[0],pattern[-1],pattern[:,0],pattern[:,-1]]:
                    self.tube(RED,seam,.0019,bind,axis=Z,count=8,sides=5)
            if not self.draft:
                for row in [5,9,12,14,17,19]:
                    self.tube(SECOND,cloth[row,np.arange(-7,7)],
                              [.0002,.002,.0017,.0002],bind,axis=Y,count=14,sides=5)
        self.band(MAIN,[(.832,.106,-.047,.073),(.881,.147,-.09,.113),
                       (.948,.163,-.11,.127),(1.035,.143,-.1,.146),
                       (1.083,.139,-.074,.14)],trunk)
        self.finish('bottom:teo',['hips','thighs','knees','calves'])

    def apron(self):
        # Split at the back like a wrap skirt, left panel climbing up the thigh.
        # Across the front the weights blend between legs to allow a full stride.
        legs=self.apron_weights
        panel=self.apron_panel

        # Finish both sides because a long stride reveals the underside.
        a=np.linspace(-2.56,1.06,48)
        apron=np.array([[panel(v,t) for v in a] for t in np.linspace(0,1,10)])
        self.sheet(MAIN,apron,legs,wrap=False,flip=True)
        self.sheet(LEATHER,apron*[.98,1,.98],legs,wrap=False)
        self.tube(SECOND,apron[-1],.007,legs,axis=Y,count=43,sides=6)
        for j in [0,-1]:
            self.tube(SECOND,apron[:,j],.005,legs,count=12,sides=6)
        if not self.draft:
            for v in np.linspace(-2.5,1.,17):
                p=panel(v,.975)
                u=(panel(v+.035,.975)-panel(v-.035,.975))*.5
                self.tab(SECOND,p,u,.012*Y,.003,legs)
                self.tab(SECOND,p+.011*Y,1.58*u,.004*Y,.003,legs)
        # Patch pockets and two brass rivets in each lip.
        for v,w in [(.704,.244),(-1.26,.29)]:
            pocket=np.array([[panel(b,t)*[1.06,1,1.06] for b in np.linspace(v-w,v+w,9)]
                             for t in [.26,.4,.58,.68]])
            self.sheet(MAIN,pocket,legs,wrap=False,flip=True)
            for j in [0,-1]:
                self.tube(SECOND,pocket[:,j],.0029,legs,count=6,sides=5)
                self.oval(GOLD,pocket[0,j]-Y*.008,[.006]*3,legs,n=7)
            self.tube(SECOND,pocket[0],.008,legs,axis=Y,count=9,sides=6)
            self.tube(SECOND,pocket[-1],.0035,legs,axis=Y,count=9,sides=5)
        # Layered belt and orange sash tied on his left side.
        self.band(LEATHER,[(.956,.179,-.132,.176),(.965,.185,-.135,.177),
                           (1.012,.18,-.126,.177),(1.022,.166,-.117,.17)],trunk)
        self.band(RED,[(1.001,.19,-.129,.181),(1.023,.185,-.127,.177),
                       (1.038,.187,-.124,.175),(1.053,.177,-.12,.163)],trunk)
        loop=np.arange(36)*TAU/36
        line=np.c_[.19*np.sin(loop),1.027-.017*np.sin(loop),.026+.154*np.cos(loop)]
        self.tube(MAIN,[*line,line[0]],.004,trunk,axis=Y,count=37,sides=5)
        self.oval(RED,[.166,1.002,.09],[.036,.037,.033],trunk,n=10)
        for i in [0,1]:
            self.tube(RED,[[.166,1.01,.088],[.19,.931,.112],[.211,.854,.073+i*.05],
                           [.219,.768+.068*i,.054+i*.074],[.202,.612+.15*i,.115]],
                      [.007,.01,.012,.009,.0003],legs,wide=3.3,axis=Z if i else X,count=20)
        # Buckle and keeper on the opposite hip.
        for y in [.958,1.007]:
            self.tab(GOLD,[-.044,y,.178],.036*X,.005*Y,.005,trunk)
        for x in [-.077,-.011]:
            self.tab(GOLD,[x,.983,.178],.005*X,.028*Y,.005,trunk)
        self.tab(SECOND,[-.019,.975,.186],.015*X,.06*Y,.004,trunk)
        self.tab(GOLD,[-.019,.92,.19],.015*X,.004*Y,.003,trunk)
        for y in [.946,.997]:
            self.oval(GOLD,[-.019,y,.19],[.005,.005,.003],trunk,n=8)
        self.tab(GOLD,[-.068,.984,.18],.019*X,.003*Y,.002,trunk)
        self.finish('extra:teo_apron')

    @staticmethod
    def apron_weights(p):
        r=np.clip((1.-p[1])/.195,0,1)
        l=np.clip(.5+p[0]*13.6,0,1)
        return {'pelvis':1-r,'thigh_l':l*r,'thigh_r':(1-l)*r}

    @staticmethod
    def apron_panel(a,t):
        x=(.184+.029*t)*sin(a)
        y=.995-t*(.343-.106*sin(a)-.065*max(0,-cos(a)))
        z=.013+(.158+.026*t)*cos(a)+.007*t*sin(6*a+.45*t)
        z+=.023*t*max(0,cos(a))**18
        return np.array([x,y,z])

    def tools(self):
        # Hinged dividers stowed in the shoulder loop. Bind each rigid leg to the
        # upper spine, holding a natural straight silhouette while breathing.
        joint='spine_02'
        pin=np.array([.166,1.318,.115])
        self.tube(LEATHER,[pin,[.157,1.382,.087],[.127,1.465,.033],
                           [.133,1.462,-.054],[.15,1.362,-.086]],.005,trunk,
                  axis=X,wide=3,count=20)
        for tip in [np.array([.077,1.035,.197]),np.array([.178,1.046,.126])]:
            edge=tip-pin
            wide=unit(np.cross(edge,Z))
            rows=[]
            for t,w in [(0,.016),(.1,.018),(.48,.014),(.93,.006),(1,.0003)]:
                p=pin+t*edge
                r=min(.009,w)
                rows.append([p+u*w*wide+z*r*Z for u,z in [(-1,-1),(1,-1),(1,1),(-1,1)]])
            self.sheet(MAIN,rows,joint,flip=True)
            for j in [2,3]:
                self.tube(LEATHER,np.array(rows)[:,j],.0028,joint,count=6,sides=5)
            self.tube(GOLD,[pin+edge*.95,tip],[.007,.0003],joint,count=5,sides=7)
            for t in np.linspace(.18,.9,11):
                p=pin+t*edge+.009*Z
                self.tab(LEATHER,p,.004*X,.0008*Y,.0005,joint)
        self.oval(MAIN,pin,[.044,.044,.022],joint,n=20)
        self.ring(GOLD,pin+.016*Z,.032*X,.032*Y,.005,joint,n=22)
        self.oval(LEATHER,pin+.023*Z,[.017,.017,.009],joint,n=12)
        self.oval(GOLD,pin+.03*Z,[.011,.011,.007],joint,n=12)
        # Folded linen towel tucked under the waist belt.
        # Cut the towel from the same panel as the apron. Following its
        # folds and joint weights keeps the linen clear in a deep stride.
        thigh=self.apron_weights
        def pleat(t):
            a=np.linspace(-1,1,20)
            ang=-.793-.18*t+(.145+.246*t)*a
            dr=.023+.014*t+.010*np.sin(7*a-1.6*t)*(.45+.6*t)
            base=np.array([self.apron_panel(b,.052+t*(.79-.05*sin(5*u)-.05*u))
                           for b,u in zip(ang,a)])
            return base+np.c_[dr*np.sin(ang),np.zeros_like(a),dr*np.cos(ang)]
        ts=[0,.16,.31,.5,.56,.61,.66,.7,.77,.81,.94,1]
        for flip in [False,True]:
            self.sheet(SECOND,[pleat(t) for t in ts],thigh,wrap=False,flip=flip)
            for t in [.61,.77]:
                self.sheet(RED,[pleat(k)+Z*(.002 if flip else -.002) for k in [t,t+.045]],
                           thigh,wrap=False,flip=flip)
        self.tube(LEATHER,pleat(0)+Z*.007,.011,thigh,axis=Y,count=20,sides=6)
        self.tube(SECOND,pleat(1),.0025,thigh,axis=Y,count=20,sides=6)
        self.finish('extra:teo_tools')

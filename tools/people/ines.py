"""Inés A, port registrar. Bind-space pattern from docs/concept/ines-options.png."""
from math import pi
import numpy as np

from locks import lock as sculpt
from iria import (Tailor, TAU, X, Y, Z, HEAD, HAIR, MAIN, SECOND, RED, GOLD,
                  LEATHER, blend, torso, coat, unit)


class Ines(Tailor):
    signature = "ines"

    def hair(self):
        a = np.arange(32)*TAU/32
        rows = []
        for t in np.linspace(.001, 1, 12):
            h = t*(1.82-.69*np.cos(a)-.13*np.cos(2*a))
            swell = .004*np.sin(9*a+1.6*t)
            rows.append(np.c_[.018*(1-t)+(.100+swell)*np.sin(h)*np.sin(a),
                              1.558+.137*np.cos(h), .004+(.115+swell)*np.sin(h)*np.cos(a)])
        self.sheet(HAIR, rows, HEAD, .47, flip=True, shade=-.13)
        # A side part. Broad overlapping waves sweep across her right brow.
        for j in range(3):
            f = j/2
            sculpt(self, [[.042,1.657+.02*f,.054-.03*f],
                            [.006,1.655+.021*f,.089-.015*f],
                            [-.045-.016*f,1.585+.058*f,.108-.014*f],
                            [-.092-.017*f,1.555+.021*f,.080-.054*f],
                            [-.116+.012*f,1.558+.01*f,.008-.058*f],
                            [-.093+.019*f,1.544-.012*f,-.059-.023*f],
                            [-.069+.023*f,1.513,-.079]],
                      [.016,.024,.022,.019,.014,.01,.001],width=1.54,shade=-.08,
                      count=26,axis=[-.85,0,.6])
        for j in range(3):
            sculpt(self,[[.02,1.66+.009*j,.07-.02*j],[.063,1.644+.01*j,.08-.017*j],
                            [.092,1.593+.018*j,.060-.03*j],[.117,1.55+.014*j,.012-.043*j],
                            [.106,1.513+.016*j,-.047-.03*j],[.04,1.522,-.111]],
                      [.014,.022,.019,.015,.011,.002],width=1.55,shade=-.05,count=24,
                      axis=[.86,.0,.5])
        for s,side in [(-1,'r'),(1,'l')]:
            def fringe(p):
                return blend(HEAD,'spring_hair_front_'+side+'_1',(1.486-p[1])*6.)
            # The fuller wave on her right breaks into two curls. Opposite
            # it, a single narrow spiral clears the arm of the spectacles.
            def curl(points,radii,count,width=1.18):
                sculpt(self,np.array(points)*[s,1,1],radii,fringe,width=width,
                          count=count,sides=7,ink=.28,shade=.03)

            if s < 0:
                curl([[.062,1.611,.062],[.1,1.541,.045],[.12,1.49,.038],
                      [.12,1.448,.075],[.074,1.412,.101],[.048,1.389,.116],
                      [.055,1.37,.132],[.084,1.359,.14],[.087,1.34,.133],
                      [.068,1.328,.117]],
                     [.009,.021,.021,.018,.013,.009,.007,.005,.003,.00015],41,1.26)
                curl([[.076,1.576,.044],[.102,1.517,.047],[.087,1.473,.067],
                      [.07,1.441,.081],[.076,1.414,.079],[.087,1.397,.068],
                      [.086,1.38,.055],[.071,1.372,.048]],
                     [.008,.013,.015,.014,.009,.005,.002,.00015],32,1.28)
                curl([[.085,1.565,.077],[.128,1.515,.037],[.164,1.477,.036],
                      [.128,1.449,.069],[.153,1.417,.087],[.158,1.389,.096],
                      [.14,1.363,.09],[.101,1.354,.079]],
                     [.002,.005,.004,.003,.004,.003,.002,.0001],33)
            else:
                curl([[.064,1.618,.063],[.096,1.545,.052],[.086,1.493,.059],
                      [.081,1.459,.076],[.095,1.432,.074],[.128,1.414,.079],
                      [.109,1.374,.103],[.07,1.356,.111],[.068,1.338,.108],
                      [.083,1.328,.094]],
                     [.009,.015,.012,.010,.012,.013,.009,.005,.002,.0001],45,1.24)
                curl([[.083,1.58,.059],[.111,1.531,.039],[.115,1.491,.034],
                      [.121,1.453,.051],[.139,1.425,.065],[.136,1.401,.06],
                      [.106,1.38,.059],[.102,1.36,.073]],
                     [.006,.011,.017,.015,.011,.008,.004,.0001],34,1.4)
            for j in range(3):
                sculpt(self, [[.05*s,1.655,-.031],[.087*s,1.582-.013*j,-.051],
                        [s*.098,1.537-.018*j,-.063],[.079*s,1.505-.011*j,-.085],
                        [.042*s,1.497-.007*j,-.102],[0.,1.51,-.108]],
                        [.009,.021,.019,.015,.011,.002],width=1.42,axis=[s,0,-1],count=18)
            # Sweeps from the crown gather behind the fastening of the plait.
            for j in range(2):
                sculpt(self, [[.012*s,1.662,.015],[s*(.018+.029*j),1.669,-.042],
                          [s*(.026+.044*j),1.619,-.095+.022*j],
                          [s*(.021+.037*j),1.55,-.122+.017*j],[.038*s,1.511,-.11]],
                          [.01,.018,.019,.015,.003],width=1.74,count=19,sides=6,shade=-.16)
        # Loose tapered strands sweep away from the temple in separate arcs.
        sculpt(self,[[.033,1.65,.064],[-.001,1.631,.117],
                  [-.05,1.585,.123],[-.098,1.564,.107],[-.13,1.569,.081],
                  [-.142,1.591,.045],[-.137,1.601,.027]],
                  [.001,.004,.0045,.004,.003,.001,.00012],
                  HEAD,width=1.35,count=38,sides=6,ink=.28,shade=.12)
        sculpt(self,[[.031,1.653,.053],[.002,1.65,.11],[-.054,1.607,.121],
                  [-.092,1.578,.11],[-.131,1.566,.092],[-.159,1.522,.053],
                  [-.16,1.502,.035],[-.132,1.494,.031]],
                  [.0005,.0018,.0022,.0021,.002,.0018,.001,.0001],
                  HEAD,width=1.36,count=39,sides=6,ink=.23,shade=.18)
        sculpt(self,[[.036,1.64,.092],[.023,1.665,.104],[-.013,1.648,.121],
                     [-.037,1.598,.133],[-.066,1.567,.125],[-.103,1.556,.103],
                     [-.134,1.562,.076]],
               [.004,.014,.014,.012,.008,.004,.0002],width=1.6,count=30,shade=-.04)
        sculpt(self,[[.035,1.627,.085],[.061,1.621,.104],[.092,1.565,.084],
                     [.126,1.536,.048],[.14,1.541,-.009],[.129,1.567,-.036]],
               [.003,.01,.009,.007,.004,.0002],width=1.55,count=28,shade=.08)
        sculpt(self,[[.023,1.661,.09],[-.02,1.635,.133],[-.018,1.602,.143],
                     [-.033,1.571,.132],[-.059,1.555,.119]],
               [.002,.006,.005,.002,.0001],width=1.26,count=24,sides=6,shade=.14)
        # One continuous plait loops around the nape. Its lower links sway.
        def plait(p):
            return blend(HEAD,'spring_hair_back_b_1',min(.55,(1.482-p[1])*4))
        for j in range(3):
            t = np.linspace(0,1,87)
            w = j*TAU/3+TAU*t*3.5
            r = .018*np.cos(w)
            self.tube(HAIR,np.c_[(.078+.075*np.sin(pi*t)+r)*np.cos(pi*t),
                                 1.519-(.126+r)*np.sin(pi*t),-.092-.055*np.sin(pi*t)+.011*np.sin(2*w)],
                      .015,plait,count=88,sides=7,shade=-.18,ink=.29)
        self.finish('hair:ines')

    def spectacles(self):
        for s in [-1,1]:
            c = np.array([s*.042,1.494,.112])
            self.ring(GOLD,c,[s*.035,.004,-.011],[0,.013,-.001],.00132,HEAD,n=36,sides=6)
            self.tube(GOLD,[c+[s*.035,.004,-.011],[s*.082,1.506,.087],
                            [s*.086,1.531,.025],[s*.082,1.525,-.012]],.0017,count=8)
            self.oval(GOLD,[s*.081,1.486,-.01],[.005,.007,.005],HEAD,n=8)
            self.oval(GOLD,[s*.081,1.523,-.112],[.023,.025,.017],HEAD,n=10)
        self.tube(GOLD,[[-.008,1.492,.122],[0.,1.496,.125],[.008,1.492,.122]],.0015,count=6)
        # Ivory pen tucked into the bun.
        root = np.array([.076,1.61,.108])
        pen = unit(np.array([.575,.79,-.34]))
        vane = unit(np.cross(pen,Z+.41*X))
        self.oval(GOLD,root,[.008,.011,.013],HEAD,n=8)
        self.tube(GOLD,[root,root+pen*.085+vane*.003,root+pen*.164+vane*.015],
                  [.003,.002,.0004],count=14)
        for s in [-1,1]:
            rows = []
            for t in np.linspace(0,1,19):
                width = (.022 if s==1 else .017)*np.sin(pi*t)**.85
                mid = root + (.018+.144*t)*pen + vane*.018*t*t
                rows.append([mid,mid+vane*width*s+pen*width+.003*Z])
            self.sheet(MAIN,rows,HEAD,.33,wrap=False,flip=s!=1)
            self.sheet(MAIN,np.array(rows)-Z*.001,HEAD,.2,wrap=False,flip=s==1)
            for t in [.32,.56,.72]:
                mid=root+(.018+.144*t)*pen+vane*.018*t*t
                self.tube(GOLD,[mid+.002*Z,mid+.011*vane*s+.015*pen+.004*Z],
                          [.0009,.0001],count=3,sides=4)
        self.finish('extra:ines_quill')

    def shirt(self):
        # Long gathered silk sleeves and a standing, ribbed ivory collar.
        for sign,side in [(1,'l'),(-1,'r')]:
            def arm(p):
                x = abs(p[0])
                if x<.18:
                    return blend('spine_03','upperarm_'+side,(x-.09)/.09)
                return blend('upperarm_'+side,'lowerarm_'+side,(x-.318)/.08)
            a=np.arange(32)*TAU/32
            rows=[]
            for x,r,g in [(.086,.041,0),(.143,.071,0),(.23,.064,.003),(.32,.064,.004),
                          (.392,.067,.004),(.448,.068,.006),(.48,.064,.008),(.496,.052,.008),
                          (.50,.029,.002),(.50,.042,0),(.52,.041,0),(.563,.034,0),
                          (.585,.035,0),(.585,.025,0)]:
                b=r+g*np.sin(a*8+x*12)
                rows.append(np.c_[np.full_like(a,x*sign),1.314+np.cos(a)*b,-.035+np.sin(a)*b])
            self.sheet(MAIN,rows,arm,flip=sign<0)
            for i in [9,12]:
                self.tube(RED,[*rows[i],rows[i][0]],.002,arm,axis=X,count=25,sides=5)
            for x in [.525,.56]:
                self.oval(GOLD,[x*sign,1.315,.004],[.005]*3,arm,n=7)
        self.band(MAIN,[(1.18,.12,-.053,.135),(1.28,.133,-.07,.131),
                        (1.34,.135,-.072,.091),(1.373,.095,-.062,.063),
                        (1.39,.064,-.061,.049),(1.426,.058,-.06,.046),(1.429,.052,-.055,.041)])
        for i in range(-5,6):
            a=.25*i
            self.tube(RED,[[.062*np.sin(a),1.42,.053*np.cos(a)-.007],
                           [.064*np.sin(a),1.386,.055*np.cos(a)-.007],
                           [.083*np.sin(a),1.337,.106*np.cos(a)],
                           [.083*np.sin(a),1.27,.14*np.cos(a)]],.0017,torso,count=7,sides=4,ink=.12)
        self.finish('top:ines',['chest','belly','upper_arms','lower_arms'])

    @staticmethod
    def anchored(weights, anchors, strength):
        # glTF skinning has four influences per vertex.
        result={bone:w*(1-strength) for bone,w in weights.items()}
        for bone,w in anchors.items():
            result[bone]=result.get(bone,0)+strength*w
        strongest=sorted(result.items(),key=lambda b:b[1],reverse=True)[:4]
        total=sum(w for _,w in strongest)
        return {bone:w/total for bone,w in strongest if w>0}

    def drape(self,p):
        # Tuck the upper pleats beneath the ledger, which follows the
        # pelvis. Give the skirt its full swing again above the knee.
        x,y,z=p
        if y<.60 or y>=.99 or z<0:
            return coat(p)
        a=np.arctan2(x,z)
        hold=.63*np.clip((y-.60)/.20,0,1)
        hold*=np.clip((1.55-a)/.45,0,1)*np.clip((a+.85)/.85,0,1)
        return self.anchored(coat(p),{'pelvis':1},hold)

    def coat(self):
        rows=[]
        for y,r,b,f,gap in [( .94,.169,-.125,.15,.33),(1.035,.148,-.092,.145,.03),
                             (1.1,.125,-.071,.141,0),(1.173,.125,-.071,.138,0),
                             (1.237,.143,-.077,.159,.024),(1.282,.146,-.082,.15,.24),
                             (1.332,.155,-.098,.116,.42),(1.369,.154,-.095,.081,.57),
                             (1.391,.095,-.076,.059,.75)]:
            a=np.linspace(gap,TAU-gap,43)
            rows.append(np.c_[r*np.sin(a),np.full_like(a,y),(f+b+(f-b)*np.cos(a))*.5])
        self.sheet(MAIN,rows,torso,wrap=False)
        for i in [0,-1]:
            self.tube(GOLD,np.array(rows)[:,i],.002,torso,count=18,sides=6)
        for y,z in [(1.19,.149),(1.139,.144),(1.086,.145),(1.036,.149)]:
            self.oval(GOLD,[0,y,z],[.009,.009,.004],torso,n=8)
        self.band(SECOND,[(1.006,.16,-.101,.155),(1.047,.149,-.088,.149)])
        for s in [-1,1]:
            self.tube(GOLD,[[.145*s,1.045,.027],[.138*s,.994,.133],[.085*s,.958,.168],
                            [.04*s,.968,.17],[0.,1.016,.152]],.0026,torso,count=18,sides=5)
        # Springs stop 30 cm above the sole. The two rear pleats follow
        # their respective calves beyond that, so a heel lifts the hem.
        def train(p):
            x,y,z=p
            weights=self.drape(p)
            if y>=.58 or z>=-.045:
                return weights
            lift=.90*np.clip((.58-y)/.33,0,1)*np.clip((-z-.045)/.12,0,1)
            left=np.clip(.5+x/.16,0,1)
            return self.anchored(weights,{'calf_l':left,'calf_r':1-left},lift)
        a=np.arange(72)*TAU/72
        rows=[]
        for t in np.linspace(0,1,12):
            r=.153+.108*t+(.003+t*.019)*np.cos(18*a)
            y=1.02*(1-t)+t*(.164+.051*np.cos(a))
            # Nest the skirt below the pleated insert at the hip.
            r-=.012*np.clip(1-abs(y-.81)/.24,0,1)*np.clip(4*np.sin(a)+.3,0,1)*np.clip(2*np.cos(a),0,1)
            # Fullness at the back of each calf lets a lifted heel sweep
            # under the train without widening the waist or the front.
            ease=np.clip((t-.35)/.56,0,1)
            bustle=.045*ease*ease*(3-2*ease)*np.maximum(-np.cos(a),0)**2
            rows.append(np.c_[r*np.sin(a),y,.013+(r-.015)*np.cos(a)-.039*t-bustle])
        # Dark lining remains visible under the swinging hem.
        lining=np.asarray(rows)*[.976,1,.976]
        self.sheet(MAIN,rows,train,flip=True)
        self.sheet(SECOND,lining,train)
        self.sheet(SECOND,[rows[-1],lining[-1]],train,flip=True)
        self.tube(GOLD,[*rows[-1],rows[-1][0]],.003,train,axis=Y,count=96,sides=5)
        self.finish('over:ines')

    def page(self, center, u, v, depth, mat, bind):
        # Closed rectangular volume with a thin spine and a fore edge.
        c=np.array(center)
        z=unit(np.cross(u,v))*depth
        for n,a,b in [(z,u,v),(u,v,z),(v,z,u)]:
            for s in [-1,1]:
                origin=c+s*n
                self.sheet(mat,[[origin+t*a*s+q*b for t in (-1,1)] for q in (-1,1)],
                           bind,ink=.29,wrap=False)

    def letter(self,c,u,v,bind):
        c=np.array(c)
        n=unit(np.cross(u,v))
        self.page(c,u,v,.0035,MAIN,bind)
        self.tube(LEATHER,[c+u+v+n*.004,c+n*.005,c-u+v+n*.004],
                  .0016,bind,count=3,sides=5)
        self.oval(RED,c+n*.007,[.016,.016,.005],bind,n=10)
        self.ring(LEATHER,c+n*.012,.011*unit(u),.011*unit(v),.0015,bind,n=11,sides=4)

    def papers(self):
        # Waterfall of folded pages, from the left hip to the ankle.
        drape=self.drape
        pins = []
        for layer in range(5):
            steps=np.linspace(-1,1,31)
            folds=np.cos(steps*pi*6)
            rows=[]
            for t in np.linspace(0,1,8):
                # Each higher tier overlaps the next. Keep its radius tied
                # to the skirt instead of projecting outward like a shelf.
                h=1.026-.156*layer-t*(.24+.105*steps+.004*layer)-.01*t*folds
                d=(1.02-h)/.84
                angle=.813+.081*layer+.933*steps+.095*t
                r=.166+.115*d+.022*t+.012*folds-.013*(1-t)
                if layer == 0:
                    # Open the pleats around the hip, under the jacket hem.
                    r += (.026-.010*folds)*(1-t)**2
                    # Recess the top flounce under the spine of the ledger.
                    r -= .031*t*np.clip(np.cos(angle), 0, 1)**2
                elif layer == 1:
                    r -= .013*(1-t)*np.clip(np.cos(angle), 0, 1)**2
                rows.append(np.c_[r*np.sin(angle),h,(r-.011)*np.cos(angle)+.019-.018*d])
            rows=np.array(rows)
            if layer in (1, 2, 3):
                # Sew the centre of the envelope to a crest of this tier.
                # All its corners follow the weights of the pin, preserving
                # the rigid seal as the pleat moves underneath it.
                k = (10, 10, 5)[layer - 1]
                pin = rows[5, k]
                normal = unit(pin * [1, 0, 1])
                pins.append((pin, normal))
            inside=rows*[.976,1.,.976]
            self.sheet(MAIN,rows,drape,wrap=False,flip=True)
            self.sheet(SECOND,inside,drape,wrap=False)
            for k in [0,-1]:
                self.sheet(SECOND,[rows[:,k],inside[:,k]],drape,wrap=False,flip=k==0)
                self.tube(SECOND,rows[:,k],.0028,drape,count=11,sides=5)
            self.sheet(SECOND,[rows[-1],inside[-1]],drape,wrap=False,flip=True)
            self.tube(SECOND,rows[-1],.0025,drape,axis=Y,count=25,sides=5)
        self.finish('extra:ines_pages')
        for pin, normal in pins:
            across = np.cross(Y, normal)
            weights = drape(pin)
            self.letter(pin + normal*.004, .045*across - .007*Y,
                        .034*Y + .005*across - .006*normal,
                        lambda p, bound=weights: bound)
        self.finish('extra:ines_mail')

    def mantle(self):
        # Layered cape over the left shoulder, with an open slit under the arm.
        def shoulder(p):
            return blend('spine_03','upperarm_l',(p[0]-.076)/.128)
        rows=[]
        for x,w in [(.053,.057),(.089,.078),(.142,.096),(.181,.105),(.228,.112),(.266,.117),(.29,.122)]:
            a=np.linspace(-2.35,2.46,37)
            b=w+.006*np.cos(a*12)
            rows.append(np.c_[x+.016*np.sin(a),1.303+b*np.cos(a),-.019+b*np.sin(a)])
        rows=np.array(rows)
        lining=rows*[1,.97,.97]+Y*.039
        self.sheet(MAIN,rows,shoulder,wrap=False)
        self.sheet(SECOND,lining,shoulder,wrap=False,flip=True)
        self.sheet(SECOND,[rows[-1],lining[-1]],shoulder,wrap=False)
        self.tube(GOLD,rows[-1],.0026,shoulder,axis=X,count=42,sides=6)
        for j in [0,-1]:
            self.sheet(SECOND,[rows[:,j],lining[:,j]],shoulder,flip=j==0,wrap=False)
        # Back falls to a point on the opposite hip.
        rows=[]
        for t in np.linspace(0,1,9):
            x=np.linspace(-.14,.158,23)
            z=-.105+.009*np.sin(x*120)-.032*t-.031*t*t
            y=1.354-t*(.193+.55*x)
            rows.append(np.c_[x*(1+.36*t),y,z])
        self.sheet(MAIN,rows,torso,wrap=False)
        self.sheet(SECOND,rows+Z*.005,torso,wrap=False,flip=True)
        self.tube(GOLD,rows[-1],.003,torso,axis=Y,count=26,sides=6)
        self.finish('extra:ines_mantle')
        for s in [-1,1]:
            self.letter([s*.112,1.332,.104],np.array([.047,s*.012,-s*.012]),
                        np.array([-s*.012,.032,-.017]),torso)
        p=np.array([.091,1.273,.144])
        for s in [-1,1]:
            self.page(p+np.array([s*.013,-.045,.004]),X*.008,Y*.038,.002,RED,torso)
        self.oval(GOLD,p,[.029,.029,.009],torso)
        self.ring(GOLD,p+Z*.009,X*.023,Y*.023,.003,torso)
        self.ring(LEATHER,p+Z*.011,X*.017,Y*.017,.0016,torso)
        self.finish('extra:ines_post')

    def ledger(self):
        # Book tucked against the left hip. Metal corners, brass spine and wax stamp.
        c=np.array([.115,.972,.212])
        u=np.array([.076,.021,-.016])
        v=np.array([-.034,.113,-.001])
        n=unit(np.cross(u,v))
        self.page(c,u*.97,v*.97,.023,MAIN,'pelvis')
        for s in [-1,1]:
            self.page(c+n*.025*s,u,v,.004,LEATHER,'pelvis')
            for t in [-1,1]:
                self.page(c+n*.031+u*s*.87+v*t*.91,u*.11,v*.084,.002,GOLD,'pelvis')
        self.page(c-u*.947,u*.09,v,.029,LEATHER,'pelvis')
        for t in [-.86,-.74,.74,.86]:
            self.page(c-u*.95+t*v,u*.106,v*.027,.031,GOLD,'pelvis')
        self.page(c+v*.455+n*.032,u,v*.045,.003,SECOND,'pelvis')
        self.oval(RED,c+v*.455+n*.041,[.025,.025,.009],'pelvis')
        self.ring(GOLD,c+v*.455+n*.046,.016*unit(u),.016*unit(v),.0023,'pelvis',n=12)
        self.finish('extra:ines_ledger')

    def build(self):
        self.hair()
        self.shirt()
        self.coat()
        self.spectacles()
        self.papers()
        self.mantle()
        self.ledger()

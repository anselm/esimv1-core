import csv, json, math, numpy as np, proto
from scipy.optimize import least_squares
st,pc=proto.load(); ids=[s['state'] for s in st]; ix={s:i for i,s in enumerate(ids)}
rec={}
for x in csv.DictReader(open(proto.R+'record.csv')): rec[(x['state'],int(x['year']))]=x
N1900=np.array([float(s['people_1900']) for s in st]); wt=np.sqrt(N1900/N1900.sum())
NAMES=[('nr0',5e12,3e11,1e14,True),('income_exp',1.5,0.5,2.5,False),('catch_up',0.01,0.0,0.1,False),('health_spread',0.5,0.0,1.0,False),('life_factor',0.98,0.8,1.3,False),
       ('death_a',1.321,0.8,2.0,False),('birth_k',0.0072,0.004,0.012,False),('yield_a',0.2114,0.05,1.0,False),('from_industry',0.002,0.0002,0.05,True),('life_ind',14.13,10,25,False),('from_farming',0.0002,0.000005,0.005,True)]
def unpack(x): return {n:(math.exp(v) if lg else v) for (n,_,_,_,lg),v in zip(NAMES,x)}
def resid(x, lo=1900, hi=2000, parts=False):
    r=proto.run(unpack(x), y1=hi+1, st=st, pc=pc); by={o['year']:o for o in r['out']}
    a=[];b=[];c=[]
    for y in range(max(lo,1905),hi+1,5):
        o=by[y]; cw=cr=0
        for s in ids:
            x_=rec.get((s,y)); i=ix[s]
            if not x_: continue
            if x_['people']: a.append(wt[i]*math.log(max(o['N'][i],1)/float(x_['people'])))
            if x_['life_expectancy']: b.append(wt[i]*(o['life'][i]-float(x_['life_expectancy']))/10)
            if x_['cropland_ha']: cw+=o['crop_s'][i]; cr+=float(x_['cropland_ha'])
        c.append(0.3*math.log(cw/cr))
    if parts: return np.array(a),np.array(b),np.array(c)
    return np.array(a+b+c)
x0=[math.log(v) if lg else v for _,v,_,_,lg in NAMES]; lo=[math.log(l) if lg else l for _,_,l,_,lg in NAMES]; hi=[math.log(h) if lg else h for _,_,_,h,lg in NAMES]

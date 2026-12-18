import json, math, numpy as np, fit as F
from scipy.optimize import least_squares
import sys
names=[n for n in F.NAMES if n[0]!='nr0']
def go(nr0, hi=2020):
    def res(x,lo=1900,h=hi,parts=False):
        full=[math.log(nr0)]+list(x); return F.resid(full,lo,h,parts)
    x0=[math.log(v) if lg else v for _,v,_,_,lg in names]; lo=[math.log(l) if lg else l for _,_,l,_,lg in names]; hi_=[math.log(h) if lg else h for _,_,_,h,lg in names]
    f=least_squares(res,x0,bounds=(lo,hi_),diff_step=0.02,max_nfev=150)
    a,b,c=res(f.x,parts=True); a2,b2,c2=res(f.x,2005,2020,True)
    p={n[0]:float('%.4g'%(math.exp(v) if n[4] else v)) for n,v in zip(names,f.x)}; p['nr0']=nr0
    print('nr0 %.0e cost %.2f | all: people %.3f life %.1f | 2005-2020: people %.3f life %.1f'%(nr0,2*f.cost,math.sqrt((a**2).sum()/(len(a)/len(F.ids))),10*math.sqrt((b**2).sum()/(len(b)/len(F.ids))),math.sqrt((a2**2).sum()/(len(a2)/len(F.ids))),10*math.sqrt((b2**2).sum()/(len(b2)/len(F.ids)))),flush=True)
    return 2*f.cost,p
best=None
for nr0 in (1e12,2e12,1e13):
    c,p=go(nr0); json.dump(p,open('fit-nr%.0e.json'%nr0,'w'),indent=1)
    if best is None or c<best[0]: best=(c,p)
json.dump(best[1],open('fit.json','w'),indent=1); print(best)

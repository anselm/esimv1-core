# Prototype of the regional model: states hold capital and trade, pieces hold land and people.
import csv, sys, math, numpy as np
import os
R=os.path.join(os.path.dirname(os.path.abspath(__file__)),'..','')
I=np.interp
D=dict(dt=0.5, income_exp=1.5, trade_open=1.0, nr0=1e12, use_max=7.0, use_scale=768.7, use_exp=1.321, ratio=3.0, life_ind=14.13, life_srv=20.0, consumption=0.43,
  want_a=2.931, want_b=0.8928, want_floor=230.0, want_gain=3007.0, want_scale=2113.0, yield_a=0.2114, yield_b=0.696, yield_max=10.0, develop_share=0.802, develop_exp=3.096,
  develop_cost=1000.0, erosion_e=3.653e-7, land_life=6000.0, from_industry=0.02156, from_farming=0.0008938, delay=20.0, unit_1970=1.36e8, pol0=2.5e7,
  life_base=28.0, life_factor=0.9827, death_a=1.321, death_b=0.008356, birth_k=0.007209, subsistence=230.0, health_change=1940.0, K0=2.1e11, S0=1.44e11,
  iopc_max=5000.0, catch_up=0.0, health_spread=0.0, spread_from=1945.0, spread_years=40.0, renewable_from=4000.0, renewable_years=40.0, renewable_max=0.0, renewable_cost=0.1)
def load():
    st=list(csv.DictReader(open(R+'states.csv'))); pc=list(csv.DictReader(open(R+'pieces.csv')))
    return st,pc
def run(p=None, y1=2300, st=None, pc=None):
    q=dict(D); q.update(p or {}); p=q; dt=p['dt']
    if st is None: st,pc=load()
    ids=[s['state'] for s in st]; ix={s:i for i,s in enumerate(ids)}; n=len(ids)
    N=np.array([float(s['people_1900']) for s in st]); C0=np.array([float(s['cropland_1900_ha']) for s in st]); g=np.array([float(s['income_1900']) for s in st])
    ps=np.array([ix[x['state']] for x in pc]); pb=np.array([int(x['bioregion']) for x in pc]); pp=np.array([float(x['people_2020']) for x in pc]); pf=np.array([float(x['farmable_ha']) for x in pc]); pa=np.array([float(x['area_km2']) for x in pc])*100
    ssum=lambda v: np.bincount(ps,weights=v,minlength=n)
    share=pp/np.maximum(ssum(pp)[ps],1)
    w=np.sqrt(pp*np.maximum(pf,1.0)); crop=C0[ps]*w/np.maximum(ssum(w)[ps],1e-9); pot=np.maximum(pf-crop,0.0); pot0=ssum(pot)
    gbar=(g*N).sum()/N.sum(); rel=(g/gbar)**p['income_exp']; K=p['K0']*N*rel/(N*rel).sum(); S=p['S0']*N*(g/gbar)/(N*g/gbar).sum()
    nr=p['nr0']; pol=p['pol0']; stages=None; index=pol/p['unit_1970']
    fert=None; fert0=None; smooth=None; food_pp=np.full(n,270.0)
    health=None; life_seen=np.full(n,28.0); slow=None; fast=None; control=None
    res_share=0.05; out=[]; t=1900.0; world_iopc=41.56
    while t<y1-1e-9:
        Nw=N.sum()
        # resources (world)
        sub=p['renewable_max']*min((t-p['renewable_from'])/p['renewable_years'],1.0) if t>=p['renewable_from'] else 0.0
        use_pp=p['use_max']*(1-math.exp(-(world_iopc/p['use_scale'])**p['use_exp']))*(1-sub)
        used=min(Nw*use_pp*dt,nr); nr-=used; frac=nr/p['nr0']
        res_share=float(I(frac,[0,.1,.2,.3,.4,.5,1],[1,.9,.7,.5,.2,.1,.05]))*(1-sub)+p['renewable_cost']*sub
        # states: capital
        output=np.minimum(K*(1-res_share)/p['ratio'],np.maximum(N,1)*p['iopc_max']); iopc=output/np.maximum(N,1); srv=S/np.maximum(N,1)
        wanted_srv=p['want_a']*np.maximum(iopc,1e-9)**p['want_b']
        to_srv=I(srv/wanted_srv,[0,.5,1,1.5,2],[.3,.2,.1,.05,0])
        want_food=p['want_floor']+p['want_gain']*(1-np.exp(-iopc/p['want_scale']))
        fshare=I(food_pp/want_food,[0,.5,1,1.5,2,2.5],[.4,.2,.1,.025,0,0])
        invested=np.maximum(1-fshare-to_srv-p['consumption'],0)
        K=K+(output*invested-K/p['life_ind']+p['catch_up']*K*np.maximum(np.log(np.maximum(world_iopc,1e-9)/np.maximum(iopc,1e-9)),0))*dt; S=S+(output*to_srv-S/p['life_srv'])*dt
        world_iopc=output.sum()/Nw
        # land
        inputs=output*fshare; smooth=inputs if smooth is None else smooth+(inputs-smooth)*dt/2
        pot_s=ssum(pot); crop_s=ssum(crop)
        to_land=np.where(pot0>0,p['develop_share']*pot_s/np.maximum(pot0,1),0.0)
        cost=p['develop_cost']*(np.maximum(pot0,1)/np.maximum(pot_s,1e4))**p['develop_exp']
        dev_s=np.minimum(smooth*to_land/cost,pot_s/dt)
        per_ha=smooth*(1-to_land)/np.maximum(crop_s,1.0)
        mult=np.minimum(1+p['yield_a']*per_ha**p['yield_b'],p['yield_max'])
        if fert is None:
            f600=600*mult*crop_s*0.63
            fert0=np.clip(600*want_food*N/np.maximum(f600,1.0),150,2500); fert=fert0.copy()
        degrade=float(I(index,[0,10,20,30],[0,.1,.3,.5]))
        fert=fert+((fert0-fert)/20-fert*degrade)*dt
        yld=fert*mult; food=yld*crop_s*0.63
        life_land=p['land_life']*np.maximum(1.2*np.exp(-p['erosion_e']*yld/600),0.04)
        dev_p=dev_s[ps]*pot/np.maximum(pot_s[ps],1e-9)
        crop=crop+(dev_p-crop/life_land[ps])*dt; pot=np.maximum(pot-dev_p*dt,0)
        # trade in food between states
        need=want_food*N; surplus=np.maximum(food-need,0)*p['trade_open']; deficit=np.maximum(need-food,0)
        power=iopc/(iopc+world_iopc); offer=surplus.sum(); imp=np.zeros(n)
        for _ in range(3):
            bid=(deficit-imp)*power; left=offer-imp.sum()
            if left<=0 or bid.sum()<=0: break
            imp=imp+np.minimum(deficit-imp,left*bid/bid.sum())
        exp_=surplus*(imp.sum()/offer) if offer>0 else np.zeros(n)
        food_pp=(food-exp_+imp)/np.maximum(N,1)
        # pollution (world)
        made=Nw*use_pp*p['from_industry']+(per_ha*crop_s).sum()*p['from_farming']
        if stages is None: stages=[made]*3
        sg=p['delay']/3; stages[0]+=(made-stages[0])*dt/sg; stages[1]+=(stages[0]-stages[1])*dt/sg; stages[2]+=(stages[1]-stages[2])*dt/sg
        hl=1.5*(1+0.04*(index-1)); pol=max(pol+(stages[2]-pol/(1.4*hl))*dt,0); index=pol/p['unit_1970']
        # people, by state
        from_food=I(food_pp/p['subsistence'],[0,1,2,3,4,5],[0,1,1.2,1.3,1.35,1.4])
        bought=I(srv,[0,250,500,750,1000,1250,1500,1750,2000],[0,20,50,95,140,175,200,220,230])
        health=bought if health is None else health+(bought-health)*dt/20
        if p['health_spread']>0 and t>=p['spread_from']:
            top=float(np.max(np.where(N>5e6,health,0))); heff=np.maximum(health,p['health_spread']*min((t-p['spread_from'])/p['spread_years'],1.0)*top)
        else: heff=health
        hx=[0,20,40,60,80,100]
        from_health=I(heff,hx,[1,1.4,1.6,1.8,1.95,2.0]) if t>=p['health_change'] else I(heff,hx,[1,1.1,1.4,1.6,1.7,1.8])
        from_pol=float(I(index,[0,10,20,30,40,50,60,70,80,90,100],[1,.99,.97,.95,.9,.85,.75,.65,.55,.4,.2]))
        life=np.maximum(p['life_base']*from_food*from_health*from_pol*p['life_factor'],1.0)
        dr=(1/life)*np.maximum(p['death_a']-p['death_b']*life,0.5)
        life_seen=life_seen+(life-life_seen)*dt/20
        slow=iopc.copy() if slow is None else slow+(iopc-slow)*dt/20; fast=iopc.copy() if fast is None else fast+(iopc-fast)*dt/3
        T=[0,10,20,30,40,50,60,70,80]
        possible=12*I(life,T,[0,.2,.4,.6,.8,.9,1,1.05,1.1]); comp=I(life_seen,T,[3,2.1,1.6,1.4,1.3,1.2,1.1,1.05,1.0])
        norm=I(slow,[0,200,400,600,800],[1.25,1,.9,.8,.75]); expct=I((iopc-fast)/np.maximum(fast,1e-9),[-.2,-.1,0,.1,.2],[.5,.6,.7,.85,1])
        wantk=4*norm*expct*comp; needc=possible/np.maximum(wantk,1e-9)-1
        spent=I(needc,[0,2,4,6,8,10],[0,.005,.015,.025,.03,.035])*srv
        control=spent if control is None else control+(spent-control)*dt/20
        eff=I(control,[0,.5,1,1.5,2,2.5,3],[.75,.85,.9,.95,.98,.99,1])
        fertil=np.minimum(possible,possible*(1-eff)+wantk*eff)
        if abs(t-round(t))<1e-9:
            out.append(dict(year=int(round(t)),N=N.copy(),life=life.copy(),food_pp=food_pp.copy(),iopc=iopc.copy(),crop_s=crop_s.copy(),crop=crop.copy(),pot=pot.copy(),index=index,frac=frac,imp=imp.copy(),exp=exp_.copy(),fert=fert.copy()))
        N=N+(fertil*N*p['birth_k']-N*dr)*dt
        t+=dt
    return dict(ids=ids,out=out,ps=ps,pb=pb,share=share,pa=pa,pf=pf)
if __name__=='__main__':
    import json,os
    r=run(json.load(open('fit.json')) if os.path.exists('fit.json') and len(sys.argv)<2 else None); ids=r['ids']; ix={s:i for i,s in enumerate(ids)}
    rec={}
    for x in csv.DictReader(open(R+'record.csv')): rec[(x['state'],int(x['year']))]=x
    for o in r['out']:
        y=o['year']
        if y in (1900,1950,1975,2000,2020,2050,2100,2150,2200,2299):
            Nw=o['N'].sum(); print(y,'people %.2fB life %.1f food %.0f iopc %.0f crop %.2fBha pol %.1f nr %.2f trade %.0f%%'%(Nw/1e9,(o['life']*o['N']).sum()/Nw,(o['food_pp']*o['N']).sum()/Nw,(o['iopc']*o['N']).sum()/Nw,o['crop_s'].sum()/1e9,o['index'],o['frac'],100*o['imp'].sum()/max((o['food_pp']*o['N']).sum(),1)))
    o=[x for x in r['out'] if x['year']==2020][0]
    print('state      people model/record(M)   life model/record   crop model/record(Mha)')
    for s in 'CHN IND USA IDN BRA NGA RUS JPN DEU GBR EGY ETH BGD COD MEX AUS'.split():
        i=ix[s]; x=rec[(s,2020)]
        print(s,'%8.0f/%-8.0f %5.1f/%-5s %7.1f/%-7.1f'%(o['N'][i]/1e6,float(x['people'])/1e6,o['life'][i],x['life_expectancy'][:4],o['crop_s'][i]/1e6,float(x['cropland_ha'] or 0)/1e6))
    a=[];b=[];la=[];lb=[];w=[]
    for s in ids:
        x=rec.get((s,2020))
        if x and x['people']: a.append(math.log(o['N'][ix[s]]));b.append(math.log(float(x['people'])))
        if x and x['life_expectancy']: la.append(o['life'][ix[s]]);lb.append(float(x['life_expectancy']));w.append(float(x['people']))
    print('2020 across states: log people r %.3f; life r %.3f, mean bias %.1f'%(np.corrcoef(a,b)[0,1],np.corrcoef(la,lb)[0,1],np.average(np.array(la)-np.array(lb),weights=w)))

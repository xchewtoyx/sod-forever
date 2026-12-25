"""Shared low-level smoke. Keep the upstream Rust gear and APL. Change talents, encounter and iteration count."""
from sweep import *
LOW=[('balance-druid-L30',0),('hunter-L20',0),('frost-mage-L20',2),('retribution-paladin-L30',2),('shadow-priest-L30',2),('combat-rogue-L30',1),('elemental-shaman-L30',0),('affliction-warlock-L30',0),('arms-warrior-L30',0)]
DIRECT=dict(Druid=5176,Hunter=3044,Mage=7322,Paladin=20271,Priest=585,Rogue=1752,Shaman=403,Warlock=686,Warrior=78)
def low(e,direct=False):
    for src,i in LOW:
        r=json.load(open('b/fixtures/levels/'+src+'.request.json'))
        p=player(r)
        c=p['class'][5:]
        lv=p['level']
        if e=='A':p.pop('characterSheet',None)
        for node in (r['raid'],r['raid']['parties'][0],p):
            for k in ('buffs','debuffs','consumables','consumes'):node.pop(k,None)
        r['encounter']=request(e,lv,205)['encounter']
        r['simOptions']=dict(iterations=40,randomSeed=42)
        p['inFrontOfTarget']=True
        if direct:
            p['rotation']=request(e,lv,DIRECT[c])['raid']['parties'][0]['players'][0]['rotation']
        trees=json.load(open(ROOT/(c.lower()+'.json')))
        ts=[t for t in trees[i]['talents'] if t['location']['rowIdx']<=1]
        pts=collections.Counter({t['id']:1 for t in ts})
        # Six points on the first row, so removing one leaves the second row legal.
        first=[t for t in ts if not t['location']['rowIdx']]
        for t in first*5:
            if sum(pts[v['id']] for v in first)>=6:break
            if pts[t['id']]<t['maxPoints']:pts[t['id']]+=1
        variants=[(0,'control'),(-1,'repeat')]+[(t['id'],t['name']) for t in ts]
        for id,name in variants:
            test=pts.copy()
            if id>0:test[id]-=1
            p['talentsString']=encode(trees,test,lv)
            rc,a,msg,t=invoke(e,c+str(id),r,False,'direct' if direct else 'levels')
            try:
                assert rc==0 and not a.get('error')
                s=snapshot(a)
                assert any(s[:4])
                if not id:control=s
                status=('changed' if s!=control else 'same') if id else 'control'
            except Exception:
                s=str(a.get('error') or msg or a)[:175].replace('\n',' ')
                status='error'
            print(c,id,name,status,json.dumps(s),sep='\t',flush=True)
            if not id and status=='error':break
if __name__=='__main__':low(sys.argv[1],len(sys.argv)>2)

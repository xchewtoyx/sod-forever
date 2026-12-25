from run import *
def legal(f):
    r=json.load(open(f))
    assert sum(len(x.get('players',[])) for x in r['raid']['parties'])==1
    p=player(r)
    assert p.get('level',60) in (0,60) and 'characterSheet' not in p
    c=p['class'][5:]
    trees=json.load(open(ROOT/(c.lower()+'.json')))
    pts=collections.Counter({t['id']:int(k) for tr,g in zip(trees,p['talentsString'].split('-')) for t,k in zip(tr['talents'],g)})
    assert encode(trees,pts).rstrip('-')==p['talentsString'].rstrip('-')
    variants={}
    for tr in trees:
        for t in tr['talents']:
            id=t['id']
            if not pts[id]:continue
            test=pts.copy()
            test[id]-=1
            try:variants[id]=t['name'],encode(trees,test)
            except AssertionError:continue
    return c,r,variants
if __name__=='__main__' and len(sys.argv)==1:
    for f in Path('b/fixtures').rglob('*.request.json'):
        try:c,r,v=legal(f)
        except:continue
        if len(v)>=5:print(c,len(v),f,','.join(name for name,s in v.values()))

SOURCES = """
class-tuning-20261204/feral-bear-druid
mage/prepared-v2/production-marksmanship-hunter
dev-notes-20261102/arcane-mage
forever-gaps/protection-paladin-quel-serrar
class-tuning-20261204/shadow-priest
forever-gaps/combat-rogue-mask-of-festering-madness
mage/prepared-v2/production-elemental-shaman
forever-gaps/affliction-warlock-sorrows-reflection
forever-gaps/dps-warrior-rumination
""".split()
def snapshot(a):
    u=a['raidMetrics']['parties'][0]['players'][0]
    # Round away reduction-order noise. Ignore wall-clock and random result identifiers.
    def metrics(u):
        return [round(u.get(k,{}).get('avg',0),4) for k in ('dps','tps','dtps','hps')]+[round(u.get('secondsOomAvg',0),4)]
    return metrics(u)+[sorted(metrics(v) for v in u.get('pets',[]))]
def sweep(e,only=False):
    for src in SOURCES:
        c,r,v=legal(Path('b/fixtures')/(src+'.request.json'))
        r['simOptions']=dict(iterations=40,randomSeed=42)
        p=player(r)
        if e=='A':
            for target in r["encounter"]["targets"]:
                source=target["stats"]
                assert {i for i,v in enumerate(source) if v}=={17,30,32}
                target["stats"]=[0]*30
                for old,new in [(17,14),(30,27),(32,29)]:target["stats"][new]=source[old]
        for node in (r["raid"],r["raid"]["parties"][0],p):
            for k in ("buffs","debuffs","consumables","consumes"):node.pop(k,None)
        v={0:('control',p['talentsString']),-1:('repeat',p['talentsString']),**v}
        for id,(name,tal) in v.items():
            if only and id:break
            p['talentsString']=tal
            rc,a,msg,t=invoke(e,c+str(id),r,False,'samples')
            try:
                assert rc==0 and not a.get('error') and a.get('iterationsDone',40)==40
                s=snapshot(a)
                assert any(s[:4])
                if id==0:control=s
                status=('changed' if s!=control else 'same') if id else 'control'
            except Exception:
                s=str(a.get('error') or msg or a)[:175].replace('\n',' ')
                status='error'
            print(c,id,name,status,json.dumps(s),sep='\t',flush=True)
            if not id and status=='error':break
if __name__=='__main__' and len(sys.argv)>1:sweep(sys.argv[1],len(sys.argv)>2)

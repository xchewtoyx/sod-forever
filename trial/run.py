"""Execute from the directory with base, b, and candidate binaries. All requests are generated."""
import sys, json, re, subprocess, collections, csv, time
from pathlib import Path
ROOT=Path('base/ui/core/talents/trees')
ARMOR=list(map(int,re.findall(r'\d+',Path('base/cmd/wowsimcli/cmd/levelling.go').read_text().split('float64{')[1].split('}')[0])))
EXE={'base':'./baseline','release':'./unmodified','A':'./adapted','B':'./b/target/debug/forever-engine'}
def sheet(c,l):
    part=Path('base/sim/core/level_stats.go').read_text().split('proto.Class_Class'+c+': {')[1].split('\n\t},')[0]
    t={k:float(v.split(',')[l-10]) for k,v in re.findall(r'(\w+):\s+\[51\]float64\{(.*?)\}',part)}
    attrs=[int(t[k]) for k in 'strength agility stamina intellect spirit'.split()]
    return dict(level=l,base=attrs,attributes=attrs,health=int(t['health']+min(attrs[2],20)+10*max(0,attrs[2]-20)),
        mana=int(t['mana']+min(attrs[3],20)+15*max(0,attrs[3]-20)),meleeCrit=t['meleeCrit']*attrs[1],spellCrit=[t['spellCrit']*attrs[3]]*6)
def player(r):return r['raid']['parties'][0]['players'][0]
def request(e,lv,spell,tal='',delta=0,n=100,seconds=30):
    c='Warlock' if spell==6222 else 'Mage'
    action=dict(castSpell=dict(spellId=dict(spellId=spell)))
    if spell==6222: action['condition']=dict(cmp=dict(op='OpLt',lhs=dict(currentTime={}),rhs={'const':{'val':'1s'}}))
    p=dict(name='Sample',level=lv,race='RaceHuman',equipment={'items':[]},inFrontOfTarget=True,talentsString=tal,
           rotation=dict(type='TypeAPL',priorityList=[dict(action=action)]))
    p['class']='Class'+c
    p[c.lower()]={'options':{'classOptions':{'curseOptions':'NoCurse'}} if c=='Warlock' and e!='base' else {}}
    if e=="B":p[c.lower()]={"options":{"classOptions":{}}}
    if e=='B' and lv<60:p['characterSheet']=sheet(c,lv)
    target=lv+delta
    return dict(raid={'parties':[{'players':[p]}]},encounter=dict(duration=seconds,targets=[dict(level=target,stats=[0]*(26 if e=='base' else 30 if e=='B' else 27)+[ARMOR[target-10]])]),simOptions=dict(iterations=n,randomSeed=42,debugFirstIteration=True))
def invoke(e,key,r,preset=True,out='results'):
    folder=Path(out)/e
    folder.mkdir(parents=True,exist_ok=True)
    infile=folder/(key+'.json')
    outfile=folder/(key+'.out.json')
    infile.write_text(json.dumps(r))
    cmd=[EXE[e],'sim']+(['--preset','levelling'] if preset and e=='base' else [])+(['--gate','--request'] if e=='B' else ['--infile'])+[str(infile),'--outfile',str(outfile)]
    if outfile.exists():outfile.unlink()
    t=time.monotonic()
    proc=subprocess.run(cmd,stdout=subprocess.PIPE,stderr=subprocess.STDOUT,text=True,timeout=120)
    (folder/(key+'.log')).write_text(' '.join(cmd)+'\n'+proc.stdout)
    try: ans=json.loads(outfile.read_text())
    except (FileNotFoundError,json.JSONDecodeError):ans={}
    return proc.returncode,ans.get("result",ans),proc.stdout,round(time.monotonic()-t,2)
def cases(e,n):
    for lv,spell in [(14,837),(20,7322),(20,8406),(20,3140),(60,7322),(60,10181)]:
        yield f'l{lv}-{spell}',request(e,lv,spell),True
    r=request(e,60,7322)
    r['encounter']=request(e,20,7322)['encounter']
    yield 'fixed20',r,False
    for tal in ['000','005','014','104']:yield 'corr'+tal,request(e,14,6222,tal),True
    for lv,tal in [(12,'--102'),(15,'--02301')]:yield 'refuse'+str(lv),request(e,lv,205 if lv==12 else 837,tal),True
    for tag,tal in [('rank','--004'),('budget','--053'),('tier','--00001')]:
        yield 'invalid-'+tag,request(e,12,205,tal),True
    if e=='B':
        r=request(e,20,7322)
        del player(r)['characterSheet']
        yield 'nosheet',r,True
        r=request(e,20,8406)
        player(r)['knownSpells']=[116,205,837]
        yield 'book',r,True
    if n:
        for spell in [5143,2136,205]:
            for delta in [0,3]:
                for rank in range(4):
                    yield f'prec{spell}-{delta}-{rank}',request(e,12,spell,'--00'+str(rank),delta,n,4),False
def encode(trees,points,lv=60):
    assert sum(points.values())<=lv-9
    digits=[]
    ids=set()
    for tr in trees:
        row=collections.Counter()
        token=''
        for t in tr['talents']:
            ids.add(t['id'])
            k=points[t['id']]
            assert 0<=k<=t['maxPoints'],t['name']
            tier=t['location']['rowIdx']
            if k:
                assert all(points[id_]>=required for id_,required,*extra in t.get('prerequisites',[])),t['name']
                assert sum(row[j] for j in range(tier))>=5*tier,t['name']
            row[tier]+=k
            token+=str(k)
        digits.append(token.rstrip('0'))
    assert not set(points)-ids
    return '-'.join(digits)
if __name__=='__main__':
    e=sys.argv[1]
    for key,r,preset in cases(e,int(sys.argv[2])):
        rc,a,msg,t=invoke(e,key,r,preset)
        print(key,rc,t,str(a.get('error') or a.get('raidMetrics',{}).get('dps',{}).get('avg') or msg)[:165].replace('\n',' '),flush=True)

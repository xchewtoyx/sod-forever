"""Write a compact record of fixture outputs. All raw input, CLI and output files stay in the run directory."""
from probes import *
from low import LOW
def read(folder,e,key):
    stem=Path(folder)/e/key
    if not Path(str(stem)+'.out.json').exists():return {},Path(str(stem)+'.log').read_text().splitlines()[-1]
    x=json.load(open(str(stem)+'.out.json'))
    x=x.get('result',x)
    return x,(x.get('error') or {}).get('message','')
def casts(x):
    u=x['raidMetrics']['parties'][0]['players'][0]
    return ','.join('%s/%d'%(a['id'].get('spellId') or a['id'].get('otherId'),n) for a in u.get('actions',[]) if (n:=sum(t.get('casts',0) for t in a['targets'])))
def report(e):
    print('engine','case','DPS','seconds','action/casts','miss/rolls or first cast and ticks or error',sep='\t')
    for key,r,_ in list(cases(e,0 if e=='release' else 20000))+[(k,r,True) for k,r in other(e)]:
        x,msg=read('results',e,key)
        if msg:
            print(e,key,'-','-','-',re.sub(r'^.*failed to load input file .*?: ','',msg),sep='\t')
            continue
        detail=''
        if key.startswith('prec'):
            spell=int(key.split('-')[0][4:])
            if spell==5143 and e!='base':spell=7268
            u=x['raidMetrics']['parties'][0]['players'][0]
            targets=[t for a in u['actions'] if a['id'].get('spellId')==spell for t in a['targets']]
            m,h,c=[sum(t.get(k,0) for t in targets) for k in ('misses','hits','crits')]
            detail=f'{spell} {m}/{m+h+c} ({100*m/(m+h+c):.3f}%)'
        elif key.startswith('corr'):
            log=x.get('logs','')
            cast=re.search(r'Casting \{SpellID: 6222\}.*?Cast Time = (.*?),',log)
            ticks=re.findall(r'\[([.\d]+)\][^\n]*?6222\} tick .*? for ([.\d]+) damage',log)
            detail=cast.group(1)+' '+','.join(t+'s/'+d for t,d in ticks)
        print(e,key,round(x['raidMetrics']['dps'].get('avg',0),6),x['avgIterationDuration'],casts(x),detail,sep='\t')
    if e in ['A','B']:
        for folder in ['direct','levels']:
            for cls,_ in LOW:
                c=player(json.load(open('b/fixtures/levels/'+cls+'.request.json')))['class'][5:]
                x,msg=read(folder,e,c+'0')
                print(e,folder+'-'+c,round(x['raidMetrics']['dps'].get('avg',0),6) if x else '-',
                    x.get('avgIterationDuration','-'),casts(x) if x else '-',re.sub(r'^.*failed to load input file .*?: ','',msg),sep='\t')
if __name__=='__main__':report(sys.argv[1])

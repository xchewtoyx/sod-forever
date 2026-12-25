from run import *
def other(e):
    # A valid unsupported utility point. The chosen class has no simulation of Health Funnel.
    yield 'funnel',request(e,14,6222,'-1')
    if e=='B':
        for lv,spell,book in [(20,7322,[116,205,837,7322]),(14,837,[116,205,837]),(20,3140,[133,143,145,3140])]:
            r=request(e,lv,spell)
            player(r)['knownSpells']=book
            yield 'trained'+str(spell),r
def prepare(key):
    src='results/B/'+key+'.json'
    path='results/B/'+key+'.prepared.json'
    subprocess.run([EXE['B'],'prepare','--request',src,'--outfile',path],check=True)
    return json.load(open(path))
if __name__=='__main__':
    e=sys.argv[1]
    for key,r in other(e):
        rc,a,msg,t=invoke(e,key,r)
        print(key,rc,a.get('error') or a.get('raidMetrics',{}).get('dps',{}).get('avg') or msg[:170])
    if e=='B':
        for key in ['l20-7322','trained7322']+['prec5143-0-'+str(rank) for rank in range(4)]:
            x=prepare(key)
            p=x['player']
            print(key,'levels',p['level'],x['target']['level'],'armor',x['target']['stats']['Armor'],'seconds',x['encounter']['duration_ns']/1e9,
                'hit',p['pseudo_stats']['school_bonus_hit_chance'],'physical',p['stats']['PhysicalHitPercent'],'floor',p['attack_table']['spell_miss_floor'])

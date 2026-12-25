from run import *
def rows(src):
    return [t for tr in json.load(open(src)) for t in tr['talents']]
def norm(name):return re.sub('[^a-z0-9]','',name.lower())
for f in sorted(ROOT.glob('*.json')):
    c=f.stem
    ref=rows(f)
    a=rows(Path('a/ui/sim/talents/trees')/f.name)
    assert len(a)==len(ref)
    assert all((r['name'],r['maxPoints'],r['location'])==(t['fancyName'],t['maxPoints'],t['location']) for r,t in zip(ref,a))
    src={'warrior':'prepare/talent_ranks.rs','shaman':'prepare/layout.rs','paladin':'prepare/hotfix_113554.rs'}.get(c,'prepare.rs')
    txt=(Path('b/src/classes')/c/src).read_text()
    if c=='warrior':txt=txt[txt.index('const FOREVER_ARMS:'):].replace('iron_will_ranks)', '3)')
    b=[(name,int(mx)) for name,mx in re.findall(r'talent\(\s*"[^"]+",\s*"([^"]+)",\s*(\d+),?\s*\)',txt)]
    if c in ['warlock','priest']:
        fields=json.load(open('b/data/proto-schema.json'))['messages'][f'proto.{c.title()}Talents']['fields']
        b=[(v['name'],None) for v in fields]
    bad=[(r['id'],r['name'],t,mx) for r,(t,mx) in zip(ref,b) if norm(t)!=norm(r['name']) or mx and mx!=r['maxPoints']]
    print(c,len(ref),len(b),len(bad),bad[:6])

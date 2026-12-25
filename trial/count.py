"""Report a response only when the same control twice agrees and a one-point change differs."""
from run import *
e=sys.argv[1]
union={}
for label in ('sweep','direct','low'):
    rows=list(csv.reader(open(label+e+'.tsv'),delimiter='\t'))
    counts=collections.Counter()
    changes=collections.Counter()
    for c,num,name,status,s in rows:
        if num=='0':
            if status=='error':print(label,c,'no usable control')
            continue
        if num=='-1':
            assert status=='same'
            continue
        assert status in ['same','changed']
        counts[c]+=1
        changes[c]+=status=='changed'
        if label!='low':
            union[num]=union.get(num,False) or status=='changed'
    print(label, sum(changes.values()),'of',sum(counts.values()),'changed')
    for c,v in counts.items():print(c,changes[c],v)
print('Distinct changed in matched sets',sum(union.values()),'of',len(union))

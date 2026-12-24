"""Check generated files against a classes.json and the pre-migration Git ref."""
import argparse
import json
import re
import subprocess
from collections import Counter
from pathlib import Path

from forever_talents import CLASSES, ROOT, TREES, generate


def check(source, base):
    classes = json.loads(source.read_bytes())
    for path, expected in generate(classes).items():
        if path.read_text() != expected:
            raise ValueError(f'Stale file: {path}')

    def original(path):
        return subprocess.check_output(['git', 'show', f'{base}:{path.relative_to(ROOT)}'],
                                       cwd=ROOT, text=True)

    counts = Counter()
    for cls in classes:
        name = cls['n']
        proto = ROOT / 'proto' / (name.lower() + '.proto')
        path = TREES / (name.lower() + '.json')
        old = [t for tree in json.loads(original(path)) for t in tree['talents']]
        layout = json.loads(path.read_text())

        def message(text):
            return text.split('message ' + name + 'Talents {')[1].split('}')[0]

        def fields(body):
            return {re.sub('_(.)', lambda m: m[1].upper(), f): int(n)
                    for f, n in re.findall(r'(?:bool|int32)\s+(\w+)\s*=\s*(\d+);', body)}

        previous = fields(message(original(proto)))
        body = message(proto.read_text())
        current = fields(body)
        reserved = {int(n) for line in re.findall(r'reserved (.*);', body) for n in line.split(',')}
        assert reserved == set(previous.values()) - set(current.values()), name
        counts['reserved'] += len(reserved)
        assert len(layout) == len(cls['trees']) == 3
        for tree, src in zip(layout, cls['trees']):
            assert tree['name'] == src['n']
            talents = sorted(src['talents'], key=lambda x: (x['row'], x['col']))
            for t, raw in zip(tree['talents'], talents, strict=True):
                assert (t['name'], t['id']) == (raw['n'], raw['id'])
                assert t['location'] == {'rowIdx': raw['row'], 'colIdx': raw['col']}
                assert t['spellIds'] == raw['ranks'] and t['maxPoints'] == raw['max']
                assert t.get('prerequisites', []) == raw['pre']
                matches = [x for x in old if set(x['spellIds']).intersection(raw['ranks'])]
                if not matches:
                    matches = [x for x in old if x['fieldName'].lower() == re.sub('[^a-z0-9]', '', raw['n'].lower())]
                field = t['fieldName']
                if matches:
                    assert len(matches) == 1 and field == matches[0]['fieldName'], raw['n']
                    assert previous[field] == current[field], field
                    counts['retained'] += 1
                else:
                    assert current[field] > max(previous.values()), field
                    counts['added'] += 1
                counts['talents'] += 1
                counts[t['status']] += 1
                counts['marked new'] += raw['new']
                counts['ranks'] += len(raw['ranks'])
    print(f'{len(CLASSES)} classes, regeneration clean')
    print(dict(counts))


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('source', type=Path)
    parser.add_argument('base', help='pre-migration Git revision')
    args = parser.parse_args()
    check(args.source, args.base)

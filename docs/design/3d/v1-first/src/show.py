import json
d=json.load(open(__import__('sys').argv[1]))
for o in d['out']:print(o)
print([l[:300] for l in d['log'] if 'Security' not in l])

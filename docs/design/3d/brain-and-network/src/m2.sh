cd "$(dirname "$0")"; for j in $@; do bash run.sh m_$j.json; python -c "
import json;d=json.load(open('../cpu/$j/log.json'))
for o in d['out']:
  if len(o)<3: print(o);continue
  s=json.loads(o[1]);print(o[0],'fps',s['fps'],'js',s.get('js_ms'),'gpu_ms',s.get('gpu_ms'),'draws',s.get('draws'),'core%',o[2]['percentOfOneCore'])"; done

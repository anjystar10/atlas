cd "$(dirname "$0")"; for r in 1 2 3; do for j in empty v2 net brain2; do echo "nv $(nvidia-smi --query-gpu=utilization.gpu,memory.used --format=csv,noheader) cpu $(powershell.exe -NoProfile -Command '(Get-CimInstance Win32_Processor).LoadPercentage')"; bash run.sh m_$j.json; python -c "
import json;d=json.load(open('../cpu/$j/log.json'))
for o in d['out']:
  s=json.loads(o[1]);print(o[0],'fps',s['fps'],'js',s.get('js_ms'),'gpu_ms',s.get('gpu_ms'),'draws',s.get('draws'),'core%',o[2]['percentOfOneCore'])"; done; done; bash run.sh m_hidden.json; cat ../cpu/hidden/log.json | head -22

import sys, onnx
m = onnx.load(sys.argv[1]); by = {x: n for n in m.graph.node for x in n.input}
users = {}
for n in m.graph.node:
    for x in n.input: users.setdefault(x, []).append(n)
seen, todo = set(), ['/encoder/predictor/duration_proj/linear_layer/Add_output_0']
c = 0
while todo and c < 45:
    x = todo.pop(0)
    for n in users.get(x, []):
        if id(n) in seen: continue
        seen.add(id(n)); c += 1; print(n.op_type, n.name, list(n.input), '->', list(n.output)); todo += list(n.output)

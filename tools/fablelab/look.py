"""Prints where the pitch curve (F0) goes into Kokoro's decoder, in both models: node names, types and inputs."""
import sys, onnx
for p in sys.argv[1:]:
    m = onnx.load(p); print('==', p, [i.name for i in m.graph.input], [o.name for o in m.graph.output], [(o.domain, o.version) for o in m.opset_import])
    for n in m.graph.node:
        s = (n.name + ' ' + ' '.join(n.output)).lower()
        if 'f0' in s or 'energy' in s or 'n_proj' in s or 'duration' in s:
            print(n.op_type, n.name, list(n.input), '->', list(n.output))

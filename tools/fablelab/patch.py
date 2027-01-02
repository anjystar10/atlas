"""Gives Kokoro's ONNX file a pitch dial, for the R37 samples. The network works out a pitch curve (F0, in Hz) and hands it to the
part that makes the sound. Four small sums go in between: every voiced point is moved away from the voice's own middle pitch
(new = middle * (old / middle) ^ range * shift). range 1 and shift 1 leave the sound as it was. Nothing in the network's
weights changes, so the voice stays the same one. The curve also comes out, so it can be measured.
  python patch.py in.onnx out.onnx"""
import sys
import onnx
from onnx import TensorProto as T, helper as h

F0 = '/encoder/F0_proj/Conv_output_0'
m = onnx.load(sys.argv[1]); g = m.graph
at = next(i for i, n in enumerate(g.node) if F0 in n.output)
users = [n for n in g.node if F0 in n.input]
assert users, 'nothing reads the pitch curve'
for n in users:
    for i, x in enumerate(n.input):
        if x == F0: n.input[i] = 'f0_out'
const = lambda name, v: g.initializer.append(h.make_tensor(name, T.FLOAT, [1], [v]))
const('f0_voiced', 50.0); const('f0_least', 60.0); const('f0_most', 400.0)
new = [
    h.make_node('Max', [F0, 'f0_voiced'], ['f0_safe']), h.make_node('Div', ['f0_safe', 'f0_middle'], ['f0_ratio']),
    h.make_node('Pow', ['f0_ratio', 'f0_range'], ['f0_wide']), h.make_node('Mul', ['f0_middle', 'f0_shift'], ['f0_base']),
    h.make_node('Mul', ['f0_wide', 'f0_base'], ['f0_hz']), h.make_node('Clip', ['f0_hz', 'f0_lo', 'f0_hi'], ['f0_kept']),
    h.make_node('Greater', [F0, 'f0_voiced'], ['f0_is']), h.make_node('Where', ['f0_is', 'f0_kept', F0], ['f0_out'])]
for name, v in (('f0_lo', 60.0), ('f0_hi', 400.0)): g.initializer.append(h.make_tensor(name, T.FLOAT, [], [v]))
nodes = list(g.node); nodes[at + 1:at + 1] = new
del g.node[:]; g.node.extend(nodes)
for name in ('f0_middle', 'f0_range', 'f0_shift'): g.input.append(h.make_tensor_value_info(name, T.FLOAT, [1]))
for name in (F0, 'f0_out'): g.output.append(h.make_tensor_value_info(name, T.FLOAT, None))
onnx.save(m, sys.argv[2]); print('patched', sys.argv[2], [list(u.output) for u in users])

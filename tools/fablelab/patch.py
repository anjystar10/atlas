"""Gives Kokoro's ONNX file a pitch dial, for the R37 samples. The network works out a pitch curve (F0, in Hz) and hands it to the
part that makes the sound. Four small sums go in between: every voiced point is moved away from the voice's own middle pitch
(new = middle * (old / middle) ^ range * shift). range 1 and shift 1 leave the sound as it was. Nothing in the network's
weights changes, so the voice stays the same one. The curve also comes out, so it can be measured.
Three more inputs, one number for each sound: f0_keep says how much of the model's own tune stays there (1 all, 0 level), f0_tone raises or lowers the pitch there (in semitones, smoothed so it glides), and
pace makes that sound last longer or shorter. Zeros and ones leave everything as it was.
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
SUM, WHEN = '/encoder/predictor/ReduceSum_output_0', '/encoder/Cast_4_output_0'   # how long each sound lasts; which sound is heard in which moment
at2 = next(i for i, n in enumerate(g.node) if SUM in n.output)
for n in g.node:
    for i, x in enumerate(n.input):
        if x == SUM: n.input[i] = 'paced'
assert any(WHEN in n.output for n in g.node)
const = lambda name, v: g.initializer.append(h.make_tensor(name, T.FLOAT, [1], [v]))
const('f0_voiced', 50.0); const('f0_least', 60.0); const('f0_most', 400.0)
def frames(each, to):
    """One number for each sound -> one for each pitch point (two to a moment), smoothed so the pitch glides."""
    n = lambda k: f'{to}_{k}'
    return [h.make_node('MatMul', [each, WHEN], [n(1)]), h.make_node('Unsqueeze', [n(1), 't_last'], [n(2)]), h.make_node('Tile', [n(2), 't_twice'], [n(3)]), h.make_node('Reshape', [n(3), 't_shape'], [n(4)]),
            h.make_node('AveragePool', [n(4)], [n(5)], kernel_shape=[9], pads=[4, 4], count_include_pad=0), h.make_node('AveragePool', [n(5)], [to], kernel_shape=[9], pads=[4, 4], count_include_pad=0)]


new = [
    h.make_node('Max', [F0, 'f0_voiced'], ['f0_safe']), h.make_node('Div', ['f0_safe', 'f0_middle'], ['f0_ratio']),
    *frames('f0_keep', 'k_soft'), h.make_node('Mul', ['f0_range', 'k_soft'], ['f0_much']), h.make_node('Pow', ['f0_ratio', 'f0_much'], ['f0_wide']), h.make_node('Mul', ['f0_middle', 'f0_shift'], ['f0_base']),
    h.make_node('Mul', ['f0_wide', 'f0_base'], ['f0_flat']), *frames('f0_tone', 't_soft'),
    h.make_node('Div', ['t_soft', 't_octave'], ['t_oct']), h.make_node('Pow', ['t_base', 't_oct'], ['t_times']), h.make_node('Mul', ['f0_flat', 't_times'], ['f0_hz']),
    h.make_node('Clip', ['f0_hz', 'f0_lo', 'f0_hi'], ['f0_kept']),
    h.make_node('Greater', [F0, 'f0_voiced'], ['f0_is']), h.make_node('Where', ['f0_is', 'f0_kept', F0], ['f0_out'])]
for name, v in (('f0_lo', 60.0), ('f0_hi', 400.0)): g.initializer.append(h.make_tensor(name, T.FLOAT, [], [v]))
const('t_octave', 12.0); const('t_base', 2.0)
for name, v in (('t_last', [2]), ('t_twice', [1, 1, 2]), ('t_shape', [1, 1, -1])): g.initializer.append(h.make_tensor(name, T.INT64, [len(v)], v))
nodes = list(g.node); nodes[at + 1:at + 1] = new; nodes.insert(at2 + 1, h.make_node('Mul', [SUM, 'pace'], ['paced']))
assert at2 < at
del g.node[:]; g.node.extend(nodes)
for name in ('f0_middle', 'f0_range', 'f0_shift'): g.input.append(h.make_tensor_value_info(name, T.FLOAT, [1]))
for name in ('f0_tone', 'f0_keep', 'pace'): g.input.append(h.make_tensor_value_info(name, T.FLOAT, [1, 'sounds']))
for name in (F0, 'f0_out'): g.output.append(h.make_tensor_value_info(name, T.FLOAT, None))
onnx.save(m, sys.argv[2]); print('patched', sys.argv[2], [list(u.output) for u in users])

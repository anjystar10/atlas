"""python -m pytest tools/hearbench -q"""
import hearbench as h


def rows(n, bad_every, low, sp=10):
    return [{"clip": f"ngf_{i % sp:05d}_{i}", "bad": int(i % bad_every == 0), "n": 5, "heard": "x", "low": low(i)} for i in range(n)]


def test_wrong_words_are_counted():
    for said, heard, n in [("turn left", "turn left", 0), ("turn left", "turn", 1), ("turn left", "", 2), ("turn left", "turn the left", 1), ("call ndidi", "call and did he", 3), ("", "hm", 1)]:
        assert h.wrong(said, heard) == n


def test_every_speaker_gets_his_turn_and_the_choice_is_always_the_same():
    lines = {f"ngf_{s:05d}_{i}": "turn left" if i % 2 else "a sentence that is a little longer" for s in range(12) for i in range(30)}
    a = h.choose(lines, 24, 36); assert a == h.choose(dict(reversed(lines.items())), 24, 36) and len(set(a)) == 60
    for part, each in ((a[:24], 2), (a[24:], 3)):
        assert all(sum(h.speaker(c) == s for c in part) == each for s in {h.speaker(c) for c in lines})
    assert all(len(lines[c].split()) <= h.SHORT for c in a[:24])


def test_the_range_holds_the_value_and_is_wider_when_speakers_differ():
    same = rows(200, 4, lambda i: 0); differ = [{**r, "bad": int(r["clip"][4:9] in ("00000", "00001", "00002"))} for r in same]
    v, a, b = h.spread(same, h.wer); w, c, d = h.spread(differ, h.wer)
    assert a <= v <= b and c <= w <= d and d - c > b - a


def test_sure_and_wrong_is_judged_on_speakers_who_did_not_set_the_bar():
    # the score tells right from wrong: nearly all it is sure of is right
    bad, n, of = h.sure(rows(400, 4, lambda i: -3.0 if i % 4 == 0 else -0.1)); assert bad == 0 and n == 300 and of == 400
    # the score says nothing: with a quarter wrong, no honest bar exists, so it may be sure of next to nothing
    bad, n, _ = h.sure(rows(400, 4, lambda i: -((i * 7919) % 997) / 997)); assert n < 120
    # no score at all, and one that says it itself
    assert h.sure([{"clip": "ngf_1_1", "bad": 0, "heard": "x"}]) is None
    assert h.sure([{"clip": "ngf_1_1", "bad": 1, "heard": "x", "sure": True}, {"clip": "ngf_1_2", "bad": 1, "heard": "y", "sure": False}]) == (1, 1, 2)


def test_a_silent_answer_is_never_sure():
    r = rows(200, 50, lambda i: -0.1); r[5]["heard"] = ""; r[5]["low"] = None
    assert h.sure(r)[1] < 200


def test_only_a_real_yes_word_counts():
    assert h.YES.search("okay then") and not h.YES.search("yesterday in Okpara")


def test_the_index_is_read_with_its_odd_quotes():
    assert h.index('ngm_1_2\tsuch as \\"the\\" one\n\n') == {"ngm_1_2": 'such as "the" one'}

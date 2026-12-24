import sys, pathlib
root = pathlib.Path("crates/atlas-win/src")
def sub(f, a, b):
    p = root / f; t = p.read_text(encoding="utf-8")
    assert t.count(a) == 1, (f, a, t.count(a)); p.write_text(t.replace(a, b), encoding="utf-8", newline="\n")
m = sys.argv[1]
if m == "nohook":
    sub("presses.rs", "matches!(msg.message, WM_LBUTTONDOWN | WM_LBUTTONUP)", "matches!(msg.message, WM_LBUTTONDOWN | WM_LBUTTONUP) && msg.message == 1")
elif m == "rebuild":
    sub("app.rs", "self.cards.borrow_mut().set(cards, same, CardRow::show);",
        "self.cards.borrow_mut().set(cards, same, CardRow::show);\n        let rows: Vec<HudCard> = self.cards.borrow().model().iter().collect();\n        ui.set_cards(ModelRc::new(VecModel::from(rows)));")
elif m == "nosteady":
    sub("steady.rs", "began_here && self.seen.get(key)", "let _ = began_here;\n        true || self.seen.get(key)")

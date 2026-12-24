# The new Windows app, joined and repaired (branch `rewrite-win`)

Made from `rewrite-p7-int` `728ca18` (which holds `rewrite-p7`), with `rewrite-ui-a` `1a99d17`, `rewrite-ui-b` `7c972b1`
and `v125` `ddd9cf0` merged in. Findings: `REVIEW.md` on `rewrite-review`, sections R10, P7, R8 and UIA.

**Hard rule: this app handles no real approvals until a reviewer has closed R10-R15. Everything is on stand-in data.**

## Proof

See "The click test" below; filled in as CI runs.

## The click test (R10-R15)

`tests/gate_app.rs`, `Driver::count`: the real app, real mouse events, 300 clicks at ALLOW and 300 at DENY with no second
tries, then the same with each press held for 150 ms. Before each click the pointer rests on the *other* button.

## Not done / Next

1. The baseline run (the new test against the old code) must fail; note its numbers here.
2. R10-R15: winit's message hook in `renderer.rs`; P7-R8: the HUD's cards updated in place.
3. P7-R9 and R8-R7: one yes button in the shell's kit; `approve(job, request, allow)`.
4. P7-R10, P7-R11, R8-R8, R8-R9, UIA-R2, UIA-R3.
5. P7-R2: the CPU renderer by default, and a tool that measures 60 s in three cases.
6. If there's time: Indigo, Onest, Home, the Mind's data in Rust.

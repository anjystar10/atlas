# REVIEW: roadmap M1 first patch (0.12.1), branch `m1-secrets`

Independent review by the debugger agent of the builder's work on `m1-secrets` against
`docs/process/M1-SECRETS.md`, `docs/process/REWRITE.md` and `docs/ROADMAP.md` §2.
Only the debugger edits this file.

Severity: **high** = loses a key/data, leaks a secret, crashes, breaks sync, or violates a ROADMAP §2 rule;
**medium** = wrong in a realistic case; **low** = style/clarity.

Status values: `open` / `fixed in <sha>` / `rebuttal accepted` / `rebuttal rejected: why`.

## Commits reviewed

- `e2af54f` M0 NDK pin (`app/build.gradle.kts`). No findings. Checked: AGP 8.13.2's NDK locator ignores
  `ANDROID_NDK_HOME`, so `android.ndkDirectory` is `$ANDROID_HOME/ndk/29.0.13113456`. cargo-ndk 4.1.2 (the version CI
  installs) takes the first of `ANDROID_NDK_HOME`, `ANDROID_NDK_ROOT`, `ANDROID_NDK_PATH`, `NDK_HOME`
  (`src/cli/mod.rs` `derive_ndk_path`), and the task now sets the first two explicitly. `highest_version_ndk_in_path`
  finds no semver-named children inside an NDK root, so it keeps the given path. `stripRustLibs` uses the same
  provider. The `Atlas NDK:` line only prints when `cargoNdk` actually runs (not when it is UP-TO-DATE). That's fine on
  CI's fresh checkout. The Compile check never runs `cargoNdk`, so only a dispatched build proves it.

## Findings

(none yet)

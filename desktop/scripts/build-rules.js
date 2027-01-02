// Builds the shared Rust rules (rust/crates/atlas-node) for the Windows app, after `npm ci`: rulecore/build/atlas_rules.node, which
// rules.js loads. Needs Rust (every GitHub Windows machine has rustup; rust/rust-toolchain.toml says which version). Nothing of it is
// needed on the PC Atlas is installed on: the C runtime is inside the file.
// Without it Atlas's JavaScript copy of every rule answers, as before; in CI a failure stops the build, and test/packaging.test.mjs checks it's there.
'use strict';
const { execFileSync } = require('child_process');
const fs = require('fs'), path = require('path');
if (process.platform !== 'win32' && !process.env.ATLAS_BUILD_RULES) process.exit(0);
const rust = path.join(__dirname, '..', '..', 'rust'), out = path.join(__dirname, '..', 'rulecore', 'build'), win = process.platform === 'win32';
try {
  const target = path.join(rust, 'target', 'pc-rules');   // its own folder: other flags than the workspace's other builds
  // the phone's profile (small); Control Flow Guard as for any program that ships
  const env = { ...process.env, CARGO_TARGET_DIR: target, ...(win ? { RUSTFLAGS: '-C target-feature=+crt-static -C control-flow-guard' } : {}) };
  execFileSync('cargo', ['build', '--locked', '--profile', 'phone', '-p', 'atlas-node'], { cwd: rust, env, stdio: 'inherit', windowsHide: true });
  fs.rmSync(out, { recursive: true, force: true }); fs.mkdirSync(out, { recursive: true });
  fs.copyFileSync(path.join(target, 'phone', win ? 'atlas_rules_node.dll' : 'libatlas_rules_node.so'), path.join(out, 'atlas_rules.node'));
} catch (e) {
  console.error('The Rust rules were not built (' + e.message.split('\n')[0] + "): this copy of Atlas uses its JavaScript rules.");
  process.exit(process.env.CI ? 1 : 0);
}

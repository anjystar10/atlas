// Builds hand/hand.c (which press came from real hardware) after `npm ci`, with the node-gyp that npm brings. Windows only.
// Without it Atlas takes no yes on this PC, so in CI a failure stops the build; test/packaging.test.mjs checks it's there.
'use strict';
const { spawnSync } = require('child_process');
const path = require('path');
if (process.platform !== 'win32') process.exit(0);
const gyp = process.env.npm_config_node_gyp;
const r = gyp ? spawnSync(process.execPath, [gyp, 'rebuild', '--directory', path.join(__dirname, '..', 'hand')], { stdio: 'inherit' }) : { status: 1 };
if (r.status !== 0) { console.error('hand/hand.c was not built (it needs the Visual Studio C++ tools): this copy of Atlas takes no yes on this PC.'); process.exit(process.env.CI ? 1 : 0); }

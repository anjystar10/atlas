// Builds hand/hand.c (did a press come from real hardware?) after `npm ci`, with Microsoft's compiler, straight: node-gyp
// has to learn every new Visual Studio by name, and stops the build until it has. Windows only; the finished file has no
// dependency of its own. The Node-API headers come from Node's own package (node-api-headers, pinned; build time only).
// Without it Atlas takes no yes on this PC, so in CI a failure stops the build; test/packaging.test.mjs checks it's there.
'use strict';
const { execFileSync } = require('child_process');
const fs = require('fs'), path = require('path');
if (process.platform !== 'win32') process.exit(0);
const hand = path.join(__dirname, '..', 'hand'), out = path.join(hand, 'build');
try {
  const vswhere = path.join(process.env['ProgramFiles(x86)'] || 'C:\\Program Files (x86)', 'Microsoft Visual Studio', 'Installer', 'vswhere.exe');
  const vs = execFileSync(vswhere, ['-latest', '-products', '*', '-requires', 'Microsoft.VisualStudio.Component.VC.Tools.x86.x64', '-property', 'installationPath'], { encoding: 'utf8' }).trim();
  if (!vs) throw new Error('no Visual Studio C++ tools');
  const api = path.dirname(require.resolve('node-api-headers/package.json'));
  fs.rmSync(out, { recursive: true, force: true }); fs.mkdirSync(out);
  const cmd = path.join(out, 'build.cmd');
  fs.writeFileSync(cmd, ['@echo off', `call "${path.join(vs, 'VC', 'Auxiliary', 'Build', 'vcvars64.bat')}" >nul || exit /b 1`,
    `lib /nologo /machine:x64 "/def:${path.join(api, 'def', 'node_api.def')}" /out:node_api.lib || exit /b 1`,
    // /MT: nothing to install beside it. Control Flow Guard and the rest as for any program that ships
    `cl /nologo /O2 /W4 /wd4201 /WX /MT /LD /guard:cf /DNAPI_VERSION=8 /DUNICODE /D_UNICODE /DWINVER=0x0A00 /D_WIN32_WINNT=0x0A00 "/I${path.join(api, 'include')}" ..\\hand.c /Fe:atlas_hand.node /link /guard:cf /DYNAMICBASE /NXCOMPAT /DELAYLOAD:node.exe node_api.lib delayimp.lib user32.lib || exit /b 1`].join('\r\n'));
  execFileSync(process.env.ComSpec || 'cmd.exe', ['/d', '/s', '/c', 'build.cmd'], { cwd: out, stdio: 'inherit' });
  for (const f of fs.readdirSync(out)) if (f !== 'atlas_hand.node') fs.rmSync(path.join(out, f));
} catch (e) {
  console.error('hand/hand.c was not built (' + e.message.split('\n')[0] + '): this copy of Atlas takes no yes on this PC.');
  process.exit(process.env.CI ? 1 : 0);
}

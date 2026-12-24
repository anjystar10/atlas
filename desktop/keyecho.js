// The main process's copy of renderer/keyecho.js (taking a key out of a service's words): the very same file, so the two
// can't drift. That one is a page module, which this Node can't require, and importing it would only give it later; an
// error can come at any moment, so it's read and run here at once.
'use strict';
const fs = require('fs');
const path = require('path');

const NAMES = ['MASK', 'mask', 'maskExact', 'OWN_FROM', 'secretsIn', 'programSecrets', 'cleanRecord', 'cleanSaved'];
const source = fs.readFileSync(path.join(__dirname, 'renderer', 'keyecho.js'), 'utf8').replace(/^export (?=const |function )/gm, '');
module.exports = new Function(`${source}\nreturn { ${NAMES.join(', ')} };`)();

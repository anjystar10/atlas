// The voices' process's copy of renderer/pauses.js (where a long sentence may be cut): the very same file, read here
// because that one is a page module, as ../keyecho.js does with its own.
'use strict';
const source = require('fs').readFileSync(require('path').join(__dirname, '..', 'renderer', 'pauses.js'), 'utf8').replace(/^export (?=const |function )/gm, '');
module.exports = new Function(`${source}\nreturn { strongPauses };`)();

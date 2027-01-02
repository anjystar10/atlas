// The first line of a test that Electron or Node starts by itself: nothing it does reaches the internet (../netguard.js). `npm test` loads offline.mjs instead.
'use strict';
process.env.ATLAS_GUARD = process.env.ATLAS_GUARD || 'on';
const e = process.versions.electron && !process.env.ELECTRON_RUN_AS_NODE ? require('electron') : null;
require('../netguard').install((e && e.app) || null);

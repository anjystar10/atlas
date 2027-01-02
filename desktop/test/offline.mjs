// Loaded before every test file (--import ./test/offline.mjs): none of them reaches the internet, whatever it forgets to replace (../netguard.js). Threads load it too.
import { createRequire } from 'node:module';
createRequire(import.meta.url)('./offline.js');

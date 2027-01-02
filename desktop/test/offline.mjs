// Loaded before every test file (npm test: --import): none of them reaches the internet, whatever it forgets to replace (../netguard.js).
import { createRequire } from 'node:module';
process.env.ATLAS_GUARD ||= 'on';
createRequire(import.meta.url)('../netguard.js').install();

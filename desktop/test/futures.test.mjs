// Futures (LIVE-R7): which contracts are surely worth dollars, which one a short name means, and prices in 32nds. The cases are the phone's and Rust's too.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import { createRequire } from 'node:module';
const TR = createRequire(import.meta.url)('../traderules.js'), brokers = createRequire(import.meta.url)('../brokers.js'), F = JSON.parse(fs.readFileSync(new URL('../../tools/futures-fixtures.json', import.meta.url), 'utf8'));

test('only contracts whose id, name, month, step and worth of a step all fit', () => { assert.ok(F.contracts.length > 200); for (const c of F.contracts) assert.deepEqual(TR.contractOf(c.id, c.contract, c.tickSize ?? NaN, c.tickValue ?? NaN), c.out, c.name); });
test('a short name means that very contract, or none and the words for him', () => { for (const c of F.pick) assert.deepEqual(TR.pickContract(c.asked, c.list), c.out, c.name); });
test('Treasuries are reckoned in 32nds, and a price that is none of theirs is refused', () => {
  const acct = { id: 'a', name: 'Prop', mode: 'paper' }, state = { minuteOfDay: 600, isoDay: 1, now: 1 };
  for (const c of F.treasuries) { const v = TR.check(c.order, c.inst, c.market, acct, state, null); assert.equal(v.ok, c.out.ok, `${c.name}: ${JSON.stringify(v)}`);
    if (v.ok) { assert.equal(v.estUsd, c.out.estUsd, c.name); assert.equal(v.worstCaseUsd, c.out.worstCaseUsd, c.name); assert.ok(v.summary.endsWith(c.out.thirtySeconds), `${c.name}: ${v.summary}`); } else assert.deepEqual(v.reasons, [{ code: c.out.code, text: c.out.text }], c.name); }
});
test('through the prop firm: SI is silver and never micro silver, "gold" takes nothing, and a Treasury says so', async () => {
  const all = [['CON.F.US.SIL.Z26', 'SILZ6', 0.005, 5], ['CON.F.US.SIE.Z26', 'SIZ6', 0.005, 25], ['CON.F.US.TYA.Z26', 'ZNZ6', 0.015625, 15.625], ['CON.F.US.CLE.Z26', 'CLZ6', 0.01, 10], ['CON.F.US.CLX.Z26', 'CLZ6X', 0.01, 10]].map(([id, name, tickSize, tickValue]) => ({ id, name, tickSize, tickValue, description: name, activeContract: true }));
  const px = () => brokers.projectx({ userName: 'u', apiKey: 'k', accountId: 1, base: 'https://px.test', fetch: async (u) => new Response(JSON.stringify(u.endsWith('/loginKey') ? { success: true, token: 't' } : { success: true, contracts: all })) });
  const si = await px().inst('si'); assert.equal(si.name, 'SIZ6'); assert.equal(si.pointValue, 5000); assert.equal(si.quote, 'USD'); const zn = await px().inst('ZN'); assert.equal(zn.thirtySeconds, true); assert.equal(zn.tickSize, '0.015625'); assert.equal((await px().inst('CL')).quote, 'USD');
  await assert.rejects(px().inst('gold'), /GOLD isn't the name of one contract, so nothing was done\. These were found: SILZ6 \(SILZ6\); SIZ6/);
});

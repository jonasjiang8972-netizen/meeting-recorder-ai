// node --test crates/server/web/tests/selfcheck.test.cjs
const test = require('node:test'), assert = require('node:assert');
const fs = require('node:fs'), path = require('node:path');
// selfcheck.js is a plain browser script.
const SC = new Function(fs.readFileSync(path.join(__dirname, '../selfcheck.js'), 'utf8') + '\nreturn SelfCheck;')();
const cases = require('../../../../resources/selfcheck_cases.json');

test('classify', () => {
  for (const c of cases.classify) {
    const levels = c.levels.flatMap(([db, n]) => Array(n).fill(db));
    assert.equal(SC.classify(c.track, { levels, nonzero: c.nonzero, prompted: c.prompted }), c.want, c.name);
  }
});

test('silence watch', () => {
  for (const c of cases.watch) {
    const w = new SC.SilenceWatch(), heard = [null, null], got = [];
    for (let s = 0; s <= c.until; s++) {
      ['mic', 'system'].forEach((t, i) => { if (c.loud[t].some(([a, b]) => s >= a && s <= b)) heard[i] = s * 1000; });
      got.push(...w.check(s * 1000, heard).map(([t, on]) => [s, t, on]));
    }
    assert.deepEqual(got, c.want, c.name);
  }
});

test('every text exists in three languages', () => {
  for (const [k, v] of Object.entries(SC.STR)) assert.ok(v.length === 3 && v.every(Boolean), k);
});

// steptrace.mjs without a browser: node --test bench/web/selenium/steptrace.test.mjs
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { stepTracer } from './steptrace.mjs';

const clock = (...ticks) => () => ticks.shift();

test('untraced: a step is its function, nothing written, nothing read from the clock', async () => {
  const lines = [];
  const t = stepTracer({}, { now: () => assert.fail('the clock was read'), write: (l) => lines.push(l) });
  assert.equal(t.enabled, false);
  assert.equal(await t.step('Tap', async () => 7), 7);
  const f = async (driver, by) => by;
  assert.equal(t.wrap('tap', f), f);
  assert.deepEqual(t.wrapAll({ f }), { f });
  assert.deepEqual(lines, []);
});

test('traced: each step prints its label and wall time in ms, nested steps indented', async () => {
  const lines = [];
  const t = stepTracer({ SELENIUM_STEP_TIMES: '1' }, { now: clock(0, 10, 50, 100), write: (l) => lines.push(l) });
  assert.equal(t.enabled, true);
  const inner = t.wrap('visible', async (driver, by) => by);
  const outer = t.wrap('tap', async (driver, by) => inner(driver, by));
  assert.equal(await outer({}, 'By(css, #a)'), 'By(css, #a)');
  assert.deepEqual(lines, [
    'selenium-step:   visible By(css, #a)... COMPLETED 40 ms',
    'selenium-step: tap By(css, #a)... COMPLETED 100 ms',
  ]);
});

test('an empty value counts as traced, as presto reads PRESTO_TIMINGS', () => {
  assert.equal(stepTracer({ SELENIUM_STEP_TIMES: '' }).enabled, true);
});

test('a failing step prints FAILED and rethrows, and the depth is restored', async () => {
  const lines = [];
  const t = stepTracer({ SELENIUM_STEP_TIMES: '1' }, { now: clock(0, 5, 6, 8), write: (l) => lines.push(l) });
  await assert.rejects(t.step('Navigate', async () => { throw new Error('boom'); }), /boom/);
  await t.step('After', async () => {});
  assert.deepEqual(lines, ['selenium-step: Navigate... FAILED 5 ms', 'selenium-step: After... COMPLETED 2 ms']);
});

test('arguments after the driver are part of the label', async () => {
  const lines = [];
  const t = stepTracer({ SELENIUM_STEP_TIMES: '1' }, { now: clock(0, 1, 1, 3, 3, 4), write: (l) => lines.push(l) });
  const f = t.wrap('x', async () => {});
  await f({}, { a: 1 }, /re/, 'text', undefined);
  await t.wrap('y', async () => {})({});
  await t.wrap('z', async () => {})({}, { toString: () => 'By(css)' });
  assert.equal(lines[0], 'selenium-step: x {"a":1} /re/ text... COMPLETED 1 ms');
  assert.equal(lines[1], 'selenium-step: y... COMPLETED 2 ms');
  assert.equal(lines[2], 'selenium-step: z By(css)... COMPLETED 1 ms');
});

test('wrapAll names each step by its key', async () => {
  const lines = [];
  const t = stepTracer({ SELENIUM_STEP_TIMES: '1' }, { now: clock(0, 3), write: (l) => lines.push(l) });
  const { tap } = t.wrapAll({ tap: async () => 'ok' });
  assert.equal(await tap({}), 'ok');
  assert.deepEqual(lines, ['selenium-step: tap... COMPLETED 3 ms']);
});

test('note writes a time measured elsewhere', () => {
  const lines = [];
  stepTracer({ SELENIUM_STEP_TIMES: '1' }, { write: (l) => lines.push(l) }).note('Session start', 3839.4);
  assert.deepEqual(lines, ['selenium-step: Session start... COMPLETED 3839 ms']);
});

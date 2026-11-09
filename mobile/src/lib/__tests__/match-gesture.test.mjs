import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {stripTypeScriptTypes} from 'node:module';
const source = readFileSync(new URL('../matchGesture.ts', import.meta.url), 'utf8');
const {matchDragDecision} = await import(`data:text/javascript;base64,${Buffer.from(stripTypeScriptTypes(source)).toString('base64')}`);

test('short drags and taps never send interest or pass', () => {
  for (const width of [280, 358, 820]) {
    for (const dx of [-60, -12, 0, 12, 60]) assert.equal(matchDragDecision(dx, 0, width), null);
  }
});
test('vertical and diagonal scrolling never decide', () => {
  assert.equal(matchDragDecision(90, 220, 358), null);
  assert.equal(matchDragDecision(-130, -150, 358), null);
});
test('deliberate horizontal drags decide in the correct direction on phone and desktop', () => {
  for (const width of [280, 358, 820]) {
    assert.equal(matchDragDecision(-140, 10, width), 'pass');
    assert.equal(matchDragDecision(140, -10, width), 'interest');
  }
});

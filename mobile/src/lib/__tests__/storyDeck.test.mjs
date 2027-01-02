import test from 'node:test';
import assert from 'node:assert/strict';
import {Buffer} from 'node:buffer';
import {readFileSync} from 'node:fs';
import {stripTypeScriptTypes} from 'node:module';

const source = readFileSync(new URL('../storyDeck.ts', import.meta.url), 'utf8');
const storyDeck = await import(`data:text/javascript;base64,${Buffer.from(stripTypeScriptTypes(source)).toString('base64')}`);

function revision(system, facts, derived = []) {
  return {
    system,
    revision: 3,
    facts: facts.map(([key, value, status = 'computed']) => ({key, value, status})),
    derived: derived.map(([key, value, status = 'computed']) => ({key, value, status, rule_id: `${key}.v1`})),
    review: {status: 'confirmed'},
  };
}

test('the deck exposes chapters only from available chart revisions', () => {
  const deck = storyDeck.buildStoryDeck([
    revision('western.natal', [
      ['western.sun.sign', 'taurus'],
      ['western.moon.sign', 'libra'],
    ]),
    revision('bazi.four-pillars', [
      ['bazi.day_pillar', {stem: '甲', branch: '子'}],
      ['bazi.hour_pillar', null, 'unknown'],
    ]),
  ]);
  assert.deepEqual(deck.map(card => card.kind), ['opening', 'natal', 'bazi', 'resonance', 'summary']);
  assert.equal(deck.find(card => card.kind === 'bazi').facts.length, 1);
  assert.equal(deck.find(card => card.kind === 'resonance').facts.length, 3);
});

test('Matrix chapters use their own revision facts and never fabricate missing lines', () => {
  const deck = storyDeck.buildStoryDeck([
    revision('matrix.destiny', [], [
      ['matrix.arcana.A', 7],
      ['matrix.karmic.K1', 10],
      ['matrix.money.M1', 21],
      ['matrix.love.L1', 21],
    ]),
  ]);
  assert.deepEqual(deck.map(card => card.kind), ['opening', 'arcana', 'karmic', 'money', 'love', 'summary']);
  assert.equal(deck.find(card => card.kind === 'karmic').facts[0].value, '10');
});

test('share facts omit identifiers and birth/location data even when present in a revision', () => {
  const data = revision('western.natal', [
    ['western.sun.sign', 'taurus'],
    ['birth_record.birth_date', '1999-11-25'],
    ['birth_record.birth_place.latitude', 13.7],
    ['subject_ref', 'private-owner'],
  ]);
  const facts = storyDeck.getShareableFacts([data]);
  assert.deepEqual(facts.map(fact => fact.key), ['western.sun.sign']);
  assert.doesNotMatch(JSON.stringify(facts), /1999-11-25|13\.7|private-owner/);
});

test('revision signature tracks revisions without including chart contents', () => {
  assert.equal(
    storyDeck.getRevisionSignature([
      revision('bazi.four-pillars', []),
      revision('western.natal', []),
    ]),
    'bazi.four-pillars:3|western.natal:3',
  );
});

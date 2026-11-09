import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {stripTypeScriptTypes} from 'node:module';
const source = readFileSync(new URL('../interestHistory.ts', import.meta.url), 'utf8');
const {interestStatusLabel, outgoingInterests} = await import(`data:text/javascript;base64,${Buffer.from(stripTypeScriptTypes(source)).toString('base64')}`);

test('pending interests distinguish waiting for them from waiting for you', () => {
  assert.equal(interestStatusLabel('pending', true, 'en'), 'Noticed · Awaiting reply');
  assert.equal(interestStatusLabel('pending', false, 'en'), 'Noticed you · Your reply needed');
  assert.equal(interestStatusLabel('pending', true, 'th'), 'ส่งความสนใจแล้ว · รอตอบรับ');
});
test('accepted and declined statuses never claim to be awaiting reply', () => {
  assert.equal(interestStatusLabel('accepted', true, 'en'), 'Accepted · Connected');
  assert.equal(interestStatusLabel('rejected', true, 'en'), 'Declined');
  assert.equal(interestStatusLabel('unexpected', true, 'en'), 'Status unavailable');
});
test('sent history excludes incoming interests and sorts newest first without inventing legacy dates', () => {
  const input = [
    {id: 'old', sender_id: 'me', created_at: '2026-11-01T00:00:00Z'},
    {id: 'incoming', sender_id: 'other', recipient_id: 'me', created_at: '2026-11-08T00:00:00Z'},
    {id: 'legacy', sender_id: 'me'},
    {id: 'new', sender_id: 'me', created_at: '2026-11-07T00:00:00Z'},
  ];
  assert.deepEqual(outgoingInterests(input, 'me').map(i => i.id), ['new', 'old', 'legacy']);
  assert.equal(input[0].id, 'old');
  assert.equal(input[2].created_at, undefined);
});

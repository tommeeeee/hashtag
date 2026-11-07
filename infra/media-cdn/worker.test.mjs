import test from 'node:test';
import assert from 'node:assert/strict';
import worker from './worker.mjs';

test('originals and arbitrary paths never reach the private bucket', async () => {
  const env = {MEDIA: {get() {throw new Error('Private object must not be read');}}};
  for (const path of ['/uploads/u/a/original', '/public/other', '/public/profiles/../../uploads/a', '/']) {
    assert.equal((await worker.fetch(new Request(`https://photos.test${path}`), env)).status, 404);
  }
  assert.equal((await worker.fetch(new Request('https://photos.test/a', {method: 'PUT'}), env)).status, 405);
});

test('rendered photo is cached, supports HEAD and never varies by query string', async () => {
  const entries = new Map();
  globalThis.caches = {default: {
    async match(key) {return entries.get(key.url)?.clone();},
    async put(key, response) {entries.set(key.url, response);},
  }};
  let reads = 0;
  const env = {MEDIA: {async get() {
    reads++;
    return {body: new Uint8Array([255, 216, 255]), httpEtag: '"photo"', writeHttpMetadata(headers) {headers.set('Content-Type', 'image/jpeg');}};
  }}};
  const tasks = [];
  const ctx = {waitUntil(promise) {tasks.push(promise);}};
  const url = 'https://photos.test/public/profiles/aaaaaaaa-aaaa-aaaa-aaaa-aaaaaaaaaaaa/bbbbbbbb-bbbb-bbbb-bbbb-bbbbbbbbbbbb/card.jpeg';
  const response = await worker.fetch(new Request(url), env, ctx);
  assert.equal(response.status, 200);
  assert.equal(response.headers.get('Content-Type'), 'image/jpeg');
  assert.deepEqual([...new Uint8Array(await response.arrayBuffer())], [255,216,255]);
  await Promise.all(tasks);
  const head = await worker.fetch(new Request(`${url}?ignored=yes`, {method: 'HEAD'}), env, ctx);
  assert.equal(await head.text(), '');
  assert.equal(reads, 1);
});

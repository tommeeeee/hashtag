import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {stripTypeScriptTypes} from 'node:module';

async function loadTypeScript(relativePath) {
  const source = readFileSync(new URL(relativePath, import.meta.url), 'utf8');
  return import(`data:text/javascript;base64,${Buffer.from(stripTypeScriptTypes(source)).toString('base64')}`);
}

const {prepareSelfStory, MAX_SELF_STORY_LENGTH} = await loadTypeScript('../personaStory.ts');
const {colors} = await loadTypeScript('../../design/colors.ts');
const identity = {name: 'Mali', age: '29', location: 'Bangkok', occupation: 'Designer'};
const emptyIdentity = {name: '', age: '', location: '', occupation: ''};

test('story budget includes personal details and accepts exactly the API limit', () => {
  const prefixLength = prepareSelfStory(identity, '').length + 1;
  const story = 'a'.repeat(MAX_SELF_STORY_LENGTH - prefixLength);
  const prepared = prepareSelfStory(identity, story);
  assert.equal(prepared.length, 6000);
  assert.equal(prepared.overLimit, false);
  assert.equal(prepareSelfStory(identity, story + 'a').overLimit, true);
});

test('adding identity to a full story reports overflow without discarding text', () => {
  const story = 'a'.repeat(6000);
  assert.equal(prepareSelfStory(emptyIdentity, story).overLimit, false);
  const prepared = prepareSelfStory(identity, story);
  assert.equal(prepared.overLimit, true);
  assert.ok(prepared.prompt.endsWith(story));
});

test('reopening an existing prefixed story does not count personal details twice', () => {
  const prepared = prepareSelfStory(identity, 'I enjoy coffee.');
  assert.deepEqual(prepareSelfStory(identity, prepared.prompt), prepared);
});

test('story budget counts Unicode characters consistently with the API', () => {
  assert.equal(prepareSelfStory(emptyIdentity, '🐱'.repeat(6000)).overLimit, false);
  assert.equal(prepareSelfStory(emptyIdentity, '🐱'.repeat(6001)).overLimit, true);
  assert.equal(prepareSelfStory(emptyIdentity, '  แมว🐱  ').length, 4);
});

function luminance(hex) {
  const [r, g, b] = hex.slice(1).match(/../g).map(channel => {
    const value = parseInt(channel, 16) / 255;
    return value <= 0.04045 ? value / 12.92 : ((value + 0.055) / 1.055) ** 2.4;
  });
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
}

test('coral text meets 4.5:1 contrast on the light theme surfaces', () => {
  for (const token of ['surface', 'background', 'surfaceSubtle', 'surfaceWarm', 'coralSoft', 'coralTint', 'goldBg']) {
    const contrast = (luminance(colors[token]) + 0.05) / (luminance(colors.coralText) + 0.05);
    assert.ok(contrast >= 4.5, `${token}: ${contrast.toFixed(2)}:1`);
  }
});

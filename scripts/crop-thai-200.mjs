#!/usr/bin/env node
/**
 * scripts/crop-thai-200.mjs
 *
 * Crops the 3x3 portrait grids in data/thai200/grids into individual
 * 325x325 JPEG profile photos in data/thai200/photos, using the cell
 * assignments recorded in data/thai200/users.json. Uses macOS sips.
 *
 * Usage: node scripts/crop-thai-200.mjs [gridId ...]   (no args = all grids)
 */

import { readFile } from 'node:fs/promises';
import { execFileSync } from 'node:child_process';
import { resolve } from 'node:path';

const ROOT = process.cwd();
const DATA_DIR = process.env.DATA_DIR || 'data/thai200';
const users = JSON.parse(await readFile(resolve(ROOT, DATA_DIR, 'users.json'), 'utf8'));
const only = process.argv.slice(2);

const CELL = 1024 / 3;
const INSET = 8;
const SIZE = 325;

let done = 0;
for (const u of users) {
  if (only.length && !only.includes(u.photo.grid)) continue;
  const row = Math.floor(u.photo.cell / 3);
  const col = u.photo.cell % 3;
  const x = Math.round(col * CELL) + INSET;
  const y = Math.round(row * CELL) + INSET;
  const src = resolve(ROOT, DATA_DIR, 'grids', `${u.photo.grid}.png`);
  const out = resolve(ROOT, u.photo.file);
  execFileSync('sips', [
    '-s', 'format', 'jpeg', '-s', 'formatOptions', '90',
    '-c', String(SIZE), String(SIZE),
    '--cropOffset', String(y), String(x),
    src, '--out', out,
  ], { stdio: 'pipe' });
  done += 1;
}
console.log(`Cropped ${done} profile photos into ${DATA_DIR}/photos/`);
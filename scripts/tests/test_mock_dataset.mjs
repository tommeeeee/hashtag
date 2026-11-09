/**
 * scripts/tests/test_mock_dataset.mjs
 *
 * End-to-End Test Suite for the Canonical 200 Mock User Profiles Dataset (`data/mock_users_200.json`)
 * and Standalone Verification Runner (`scripts/verify-mock-users.mjs`).
 *
 * Execution:
 *   node --test scripts/tests/test_mock_dataset.mjs
 */

import { describe, it } from 'node:test';
import assert from 'node:assert/strict';
import { readFile, stat } from 'node:fs/promises';
import { resolve } from 'node:path';

import { verifyMockUsersDataset } from '../verify-mock-users.mjs';
import { validateCompleteDataset } from '../lib/schema-builder.mjs';

const DATASET_PATH = resolve(process.cwd(), 'data/mock_users_200.json');

describe('E2E Dataset & Standalone Verification Suite (data/mock_users_200.json)', () => {
  it('should confirm data/mock_users_200.json exists on disk and contains 200 valid records', async () => {
    const fileStat = await stat(DATASET_PATH);
    assert.ok(fileStat.isFile(), 'data/mock_users_200.json must be a file');
    assert.ok(fileStat.size > 100_000, 'data/mock_users_200.json size should exceed 100 KB');

    const raw = await readFile(DATASET_PATH, 'utf8');
    const records = JSON.parse(raw);

    const check = validateCompleteDataset(records);
    assert.equal(check.valid, true, `Dataset validation failed: ${check.errors.join('; ')}`);
    assert.equal(check.recordCount, 200);
    assert.equal(check.maleCount, 100);
    assert.equal(check.femaleCount, 100);
    assert.equal(check.zeroNullsVerified, true);
  });

  it('should execute verifyMockUsersDataset and confirm HTTP 200 reachability for all 200 photos', async () => {
    const result = await verifyMockUsersDataset(DATASET_PATH);
    assert.equal(result.ok, true, `Verification failed: ${result.errors.join('; ')}`);
    assert.equal(result.recordCount, 200);
    assert.equal(result.uniqueImages, 200);
  });
});

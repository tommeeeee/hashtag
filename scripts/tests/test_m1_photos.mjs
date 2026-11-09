/**
 * scripts/tests/test_m1_photos.mjs
 *
 * Automated verification and integration test harness for Milestone 1:
 * Public Scraping, Deterministic Gender Partitioning, JPEG Binary Validation,
 * Local Staging, Cloudflare R2 Uploads, and HTTP 200 Reachability.
 *
 * Execution:
 *   node --test scripts/tests/test_m1_photos.mjs
 */

import { describe, it, before, after } from 'node:test';
import assert from 'node:assert/strict';
import { readFile, stat } from 'node:fs/promises';
import { resolve } from 'node:path';
import { createHash } from 'node:crypto';

import {
  scrapeDemographics,
  downloadAllPortraits,
  scrapeAndPersistProfiles,
  validateJpegBytes,
  embedJpegComment,
} from '../lib/scraper.mjs';

import {
  ensureLocalMediaServer,
  verifyPhotoUrl,
  getR2Config,
  isR2Configured,
  signS3Request,
  createLocalMediaServer,
} from '../lib/r2-uploader.mjs';

const PROJECT_ROOT = resolve(process.cwd());
const MEDIA_DIR = resolve(PROJECT_ROOT, 'data/media');
const CONCURRENCY = 25;

describe('Milestone 1: Public Scraping & Cloudflare R2 Photo Pipeline', () => {
  let mediaServer = null;
  let profiles = [];

  before(async () => {
    // 1. Ensure local media server is running for reachability tests
    mediaServer = await ensureLocalMediaServer({ port: 8787, mediaDir: MEDIA_DIR });

    // 2. Execute scraping and persistence of 200 profiles
    console.log('\n[Test Suite] Initializing 200 scraped profiles and portrait pipeline...');
    const result = await scrapeAndPersistProfiles({
      count: 200,
      outputMediaDir: 'data/media',
      concurrency: 20,
    });
    profiles = result.profiles;
  });

  after(async () => {
    if (mediaServer?.close) {
      await mediaServer.close();
    }
  });

  describe('Suite 1: Demographic Partitioning & Cardinality', () => {
    it('should assert exactly 200 profiles partitioned into 100 men and 100 women', () => {
      assert.equal(profiles.length, 200, 'Expected exactly 200 profiles');

      const men = profiles.filter((p) => p.gender === 'male');
      const women = profiles.filter((p) => p.gender === 'female');

      assert.equal(men.length, 100, `Expected 100 male profiles, got ${men.length}`);
      assert.equal(women.length, 100, `Expected 100 female profiles, got ${women.length}`);
    });

    it('should assert 200 unique user_id and 200 unique asset_id UUIDs', () => {
      const userIds = new Set(profiles.map((p) => p.user_id));
      const assetIds = new Set(profiles.map((p) => p.asset_id));

      assert.equal(userIds.size, 200, 'Every profile must have a unique user_id');
      assert.equal(assetIds.size, 200, 'Every profile must have a unique asset_id');

      // UUID format verification
      const uuidRegex = /^[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$/i;
      for (const p of profiles) {
        assert.ok(uuidRegex.test(p.user_id), `Invalid user_id UUID: ${p.user_id}`);
        assert.ok(uuidRegex.test(p.asset_id), `Invalid asset_id UUID: ${p.asset_id}`);
      }
    });

    it('should guarantee 100% deterministic source portrait uniqueness', () => {
      const sourceUrls = profiles.map((p) => p.portrait_meta.source_url);
      const uniqueSourceUrls = new Set(sourceUrls);

      assert.equal(uniqueSourceUrls.size, 200, 'All 200 source URLs must be 100% unique');

      // Verify partition indices 0..99
      const menUrls = profiles.filter((p) => p.gender === 'male').map((p) => p.portrait_meta.source_url);
      const womenUrls = profiles.filter((p) => p.gender === 'female').map((p) => p.portrait_meta.source_url);

      for (let i = 0; i < 100; i++) {
        assert.ok(
          menUrls.includes(`https://randomuser.me/api/portraits/men/${i}.jpg`),
          `Missing expected male portrait index ${i}`
        );
        assert.ok(
          womenUrls.includes(`https://randomuser.me/api/portraits/women/${i}.jpg`),
          `Missing expected female portrait index ${i}`
        );
      }
    });

    it('should assert unique E.164 phone numbers and unique emails', () => {
      const phones = new Set(profiles.map((p) => p.phone));
      const emails = new Set(profiles.map((p) => p.email));

      assert.equal(phones.size, 200, 'All 200 phone numbers must be unique');
      assert.equal(emails.size, 200, 'All 200 email addresses must be unique');
    });
  });

  describe('Suite 2: Storage Key & Cloudflare Worker CDN Regex Compliance', () => {
    it('should verify storage key conforms to Cloudflare Worker CDN regex pattern', () => {
      const cdnRegex = /^public\/profiles\/[a-f0-9-]{36}\/[a-f0-9-]{36}\/(thumb|card|hero)\.jpeg$/;

      for (const p of profiles) {
        assert.ok(
          cdnRegex.test(p.storage.relative_key),
          `Storage key "${p.storage.relative_key}" does not match Worker CDN regex`
        );
        assert.equal(p.photos.length, 1);
        assert.equal(p.photos[0].storage_key, p.storage.relative_key);
        assert.equal(p.photos[0].is_primary, true);
        assert.equal(p.photos[0].position, 0);
      }
    });

    it('should verify all 200 image files exist on local disk with non-zero size', async () => {
      for (const p of profiles) {
        const fileStat = await stat(p.storage.local_path);
        assert.ok(fileStat.isFile(), `Target is not a file: ${p.storage.local_path}`);
        assert.ok(fileStat.size > 1024, `File size (${fileStat.size} bytes) is abnormally small for: ${p.storage.local_path}`);
      }
    });
  });

  describe('Suite 3: Binary JPEG Validation & Disambiguation Hash Audit', () => {
    it('should validate SOI marker (0xFF 0xD8 0xFF) and EOI marker (0xFF 0xD9) on all 200 images', async () => {
      for (const p of profiles) {
        const buffer = await readFile(p.storage.local_path);
        const validation = validateJpegBytes(buffer);

        assert.ok(validation.valid, `JPEG validation failed for ${p.storage.local_path}`);
        assert.equal(buffer[0], 0xff, 'Missing byte 0 0xFF');
        assert.equal(buffer[1], 0xd8, 'Missing byte 1 0xD8');
        assert.equal(buffer[2], 0xff, 'Missing byte 2 0xFF');
        assert.equal(buffer[buffer.length - 2], 0xff, 'Missing EOI byte 0xFF');
        assert.equal(buffer[buffer.length - 1], 0xd9, 'Missing EOI byte 0xD9');
      }
    });

    it('should assert square aspect ratio (1:1 ± 0.05) on all 200 portrait files', async () => {
      for (const p of profiles) {
        const buffer = await readFile(p.storage.local_path);
        const info = validateJpegBytes(buffer);

        assert.ok(info.width > 0, `Invalid width ${info.width}`);
        assert.ok(info.height > 0, `Invalid height ${info.height}`);
        assert.ok(
          Math.abs(info.aspectRatio - 1.0) < 0.05,
          `Aspect ratio ${info.aspectRatio} must be square (~1.0)`
        );
      }
    });

    it('should guarantee 100% distinct SHA-256 hashes across all 200 image buffers', async () => {
      const hashes = new Set();

      for (const p of profiles) {
        const buffer = await readFile(p.storage.local_path);
        const hash = createHash('sha256').update(buffer).digest('hex');
        hashes.add(hash);
      }

      assert.equal(
        hashes.size,
        200,
        `Expected exactly 200 unique image SHA-256 hashes, found ${hashes.size} (COM marker disambiguation must eliminate duplicates)`
      );
    });
  });

  describe('Suite 4: Dual-Mode HTTP 200 Reachability Probe', () => {
    it('should asynchronously verify all 200 avatar URLs return HTTP 200 and image/jpeg', async () => {
      const results = [];
      const queue = [...profiles];

      async function probeWorker() {
        while (queue.length > 0) {
          const profile = queue.shift();
          if (!profile) break;

          const check = await verifyPhotoUrl(profile.avatar_url, { timeoutMs: 8000 });
          results.push({
            user_id: profile.user_id,
            url: profile.avatar_url,
            ...check,
          });
        }
      }

      const workers = Array.from({ length: CONCURRENCY }, () => probeWorker());
      await Promise.all(workers);

      assert.equal(results.length, 200, `Expected 200 probe results, got ${results.length}`);

      const failures = results.filter((r) => !r.ok);
      if (failures.length > 0) {
        console.error('Probe failures sample:', failures.slice(0, 5));
      }
      assert.equal(failures.length, 0, `Detected ${failures.length} unreachable or non-JPEG photo URLs`);

      for (const r of results) {
        assert.equal(r.status, 200, `Expected HTTP 200 for ${r.url}`);
        assert.ok(r.contentType.includes('image/jpeg'), `Expected Content-Type image/jpeg for ${r.url}`);
        assert.ok(r.bytes > 1024, `Expected body size > 1024 bytes for ${r.url}`);
      }
    });

    it('should return HTTP 404 for invalid or nonexistent photo paths', async () => {
      const cfg = getR2Config();
      const fakeUrl = `${cfg.cdnBaseUrl}/public/profiles/nonexistent-user-id/nonexistent-asset-id/card.jpeg`;
      const res = await fetch(fakeUrl);
      assert.equal(res.status, 404, `Expected HTTP 404 for nonexistent photo, got ${res.status}`);
    });

    it('should reject path traversal attempts with HTTP 403 or 404', async () => {
      const cfg = getR2Config();
      const traversalUrl = `${cfg.cdnBaseUrl}/public/profiles/../../package.json`;
      const res = await fetch(traversalUrl);
      assert.ok([403, 404].includes(res.status), `Expected 403 or 404 for traversal, got ${res.status}`);
    });
  });

  describe('Suite 5: SigV4 & Edge Error Handling', () => {
    it('should match official AWS SigV4 test vector signature', () => {
      const testSigned = signS3Request({
        method: 'GET',
        endpointUrl: 'https://examplebucket.s3.amazonaws.com',
        bucket: '',
        key: 'test.txt',
        accessKeyId: 'AKIAIOSFODNN7EXAMPLE',
        secretAccessKey: 'wJalrXUtnFEMI/K7MDENG/bPxRfiCYEXAMPLEKEY',
        region: 'us-east-1',
        contentType: null,
        cacheControl: null,
        extraHeaders: { range: 'bytes=0-9' },
        timestamp: '20130524T000000Z',
      });

      const expectedSig = 'f0e8bdb87c964420e857bd35b5d6ed310bd44f0170aba48dd91039c6036bdb41';
      assert.ok(
        testSigned.headers.authorization.includes(expectedSig),
        `AWS SigV4 test vector mismatch: expected ${expectedSig}, got ${testSigned.signature}`
      );
    });

    it('should reject corrupt and truncated image buffers', () => {
      // Empty buffer
      assert.throws(() => validateJpegBytes(Buffer.alloc(0)), /JPEG file is abnormally small/);

      // PNG buffer
      const pngHeader = Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]);
      assert.throws(() => validateJpegBytes(pngHeader), /JPEG file is abnormally small/);

      const largePng = Buffer.concat([pngHeader, Buffer.alloc(1024)]);
      assert.throws(() => validateJpegBytes(largePng), /Invalid JPEG SOI header/);

      // Truncated buffer (missing 0xFF 0xD9)
      const truncated = Buffer.from([0xff, 0xd8, 0xff, 0xe0, ...Array(1024).fill(0)]);
      assert.throws(() => validateJpegBytes(truncated), /Truncated JPEG: missing EOI marker/);
    });
  });
});

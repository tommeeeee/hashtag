/**
 * scripts/tests/adversarial_photo_integrity.mjs
 *
 * Adversarial empirical test suite for Milestone 1:
 * Photo Integrity, Cryptographic Uniqueness, Binary JPEG Marker Auditing, and Corruption Rejection.
 *
 * Authored by: teamwork_challenger_m1_1 (Empirical Challenger)
 * Execution:
 *   node --test scripts/tests/adversarial_photo_integrity.mjs
 */

import { describe, it } from 'node:test';
import assert from 'node:assert/strict';
import { readdir, readFile, stat } from 'node:fs/promises';
import { resolve, join } from 'node:path';
import { createHash, randomUUID } from 'node:crypto';
import { createServer } from 'node:http';

import {
  validateJpegBytes,
  embedJpegComment,
  normalizeDemographicRecord,
  fetchWithRetry,
} from '../lib/scraper.mjs';

const PROJECT_ROOT = resolve(process.cwd());
const PROFILES_DIR = resolve(PROJECT_ROOT, 'data/media/public/profiles');
const UUID_V4_REGEX = /^[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$/i;

// Filter out known static mock/test fixtures created by parallel security tests
function isScrapedUserProfile(userId) {
  if (userId === 'fail-403' || userId.startsWith('11111111-')) return false;
  return UUID_V4_REGEX.test(userId);
}

/**
 * Low-level JPEG Marker Parser for forensic auditing.
 * Scans SOI, APP0, SOF0/SOF2, COM, DQT, DHT, SOS, and EOI markers.
 * @param {Buffer} buffer
 */
function inspectJpegMarkers(buffer) {
  assert.ok(Buffer.isBuffer(buffer), 'Input must be a Buffer');
  assert.ok(buffer.length >= 4, 'Buffer too small to contain JPEG markers');

  const soi = buffer[0] === 0xff && buffer[1] === 0xd8 && buffer[2] === 0xff;
  const eoi = buffer[buffer.length - 2] === 0xff && buffer[buffer.length - 1] === 0xd9;

  let offset = 2;
  let app0Found = null;
  let comFound = [];
  let sofFound = null;
  let sosFound = false;

  while (offset < buffer.length - 1) {
    if (buffer[offset] !== 0xff) {
      offset++;
      continue;
    }

    // Skip consecutive 0xFF fill bytes
    while (offset < buffer.length && buffer[offset] === 0xff) {
      offset++;
    }
    if (offset >= buffer.length) break;

    const marker = buffer[offset++];

    // Standalone markers without length: SOI (0xD8), EOI (0xD9), RST (0xD0..0xD7)
    if (marker === 0xd8 || marker === 0xd9 || (marker >= 0xd0 && marker <= 0xd7)) {
      continue;
    }

    // SOS (Start Of Scan 0xDA): entropy-coded scan data follows
    if (marker === 0xda) {
      sosFound = true;
      break;
    }

    if (offset + 2 > buffer.length) break;
    const segLength = buffer.readUInt16BE(offset);
    if (segLength < 2 || offset + segLength > buffer.length) break;

    const payload = buffer.subarray(offset + 2, offset + segLength);

    if (marker === 0xe0) {
      // APP0 / JFIF segment
      const id = payload.subarray(0, 5).toString('ascii');
      app0Found = {
        offset: offset - 2,
        length: segLength,
        id,
        isJfif: id === 'JFIF\0',
      };
    } else if (marker === 0xfe) {
      // COM comment segment
      comFound.push({
        offset: offset - 2,
        length: segLength,
        text: payload.toString('utf8'),
      });
    } else if (marker >= 0xc0 && marker <= 0xcf && marker !== 0xc4 && marker !== 0xc8 && marker !== 0xcc) {
      // SOF (Start Of Frame): SOF0 (0xC0 Baseline), SOF2 (0xC2 Progressive)
      const precision = payload[0];
      const height = payload.readUInt16BE(1);
      const width = payload.readUInt16BE(3);
      const components = payload[5];
      sofFound = {
        marker: '0x' + marker.toString(16),
        name: marker === 0xc0 ? 'SOF0 (Baseline)' : marker === 0xc2 ? 'SOF2 (Progressive)' : `SOF (${marker.toString(16)})`,
        precision,
        height,
        width,
        components,
      };
    }

    offset += segLength;
  }

  return {
    soi,
    eoi,
    app0: app0Found,
    com: comFound,
    sof: sofFound,
    sos: sosFound,
    totalBytes: buffer.length,
  };
}

describe('Adversarial Stress Test: Milestone 1 Photo Integrity & Uniqueness', () => {

  describe('Adversarial Dimension 1: SHA-256 Collision & Cryptographic Uniqueness Audit', () => {
    it('should assert that every persisted valid profile portrait has a 100% unique SHA-256 hash', async () => {
      const userDirs = await readdir(PROFILES_DIR);
      assert.ok(userDirs.length >= 200, `Expected at least 200 profiles in ${PROFILES_DIR}, found ${userDirs.length}`);

      const hashes = new Map();
      const filesInspected = [];
      const ignoredFixtures = [];

      for (const userId of userDirs) {
        if (!isScrapedUserProfile(userId)) {
          ignoredFixtures.push(userId);
          continue;
        }

        const userPath = join(PROFILES_DIR, userId);
        const userStat = await stat(userPath);
        if (!userStat.isDirectory()) continue;

        const assetDirs = await readdir(userPath);
        for (const assetId of assetDirs) {
          if (!UUID_V4_REGEX.test(assetId)) continue;

          const cardPath = join(userPath, assetId, 'card.jpeg');
          const fileStat = await stat(cardPath);
          assert.ok(fileStat.isFile(), `Missing card.jpeg in ${cardPath}`);
          assert.ok(fileStat.size >= 1024, `Abnormally small image file in ${cardPath}: ${fileStat.size} bytes`);

          const buffer = await readFile(cardPath);
          const hash = createHash('sha256').update(buffer).digest('hex');

          if (hashes.has(hash)) {
            const collision = hashes.get(hash);
            assert.fail(`Cryptographic SHA-256 collision detected between "${cardPath}" and "${collision}" (Hash: ${hash})`);
          }

          hashes.set(hash, cardPath);
          filesInspected.push({ userId, assetId, cardPath, size: fileStat.size, hash });
        }
      }

      console.log(`  [Audit] Inspected ${filesInspected.length} profile portraits: 100% unique SHA-256 hashes (${hashes.size} distinct hashes, 0 collisions). Non-profile fixtures ignored: [${ignoredFixtures.join(', ')}]`);
      assert.ok(filesInspected.length >= 200, `Expected at least 200 inspected profile cards, got ${filesInspected.length}`);
      assert.equal(hashes.size, filesInspected.length, 'Hash set size must exactly match number of inspected files');
    });

    it('should verify that identical raw upstream portrait bytes produce distinct SHA-256 hashes when disambiguated with different user IDs', () => {
      const fakeHeader = Buffer.from([0xff, 0xd8, 0xff, 0xe0, 0x00, 0x10, 0x4a, 0x46, 0x49, 0x46, 0x00, 0x01, 0x01, 0x01, 0x00, 0x48, 0x00, 0x48, 0x00, 0x00]);
      const fakeSof0 = Buffer.from([0xff, 0xc0, 0x00, 0x11, 0x08, 0x00, 0x80, 0x00, 0x80, 0x03, 0x01, 0x11, 0x00, 0x02, 0x11, 0x01, 0x03, 0x11, 0x01]);
      const padding = Buffer.alloc(1024, 0xaa);
      const eoi = Buffer.from([0xff, 0xd9]);
      const rawBuffer = Buffer.concat([fakeHeader, fakeSof0, padding, eoi]);

      const uid1 = randomUUID();
      const uid2 = randomUUID();

      const dis1 = embedJpegComment(rawBuffer, uid1);
      const dis2 = embedJpegComment(rawBuffer, uid2);

      const hashRaw = createHash('sha256').update(rawBuffer).digest('hex');
      const hash1 = createHash('sha256').update(dis1).digest('hex');
      const hash2 = createHash('sha256').update(dis2).digest('hex');

      assert.notEqual(hash1, hashRaw, 'Disambiguated buffer 1 must differ from raw buffer');
      assert.notEqual(hash2, hashRaw, 'Disambiguated buffer 2 must differ from raw buffer');
      assert.notEqual(hash1, hash2, 'Two disambiguated buffers with different user IDs must produce distinct hashes');

      const v1 = validateJpegBytes(dis1);
      const v2 = validateJpegBytes(dis2);
      assert.equal(v1.valid, true);
      assert.equal(v2.valid, true);
    });
  });

  describe('Adversarial Dimension 2: Binary Marker Conformance & Forensic Decoding', () => {
    it('should verify all stored profile images strictly decode SOI, APP0 (JFIF), SOF0/SOF2, COM, and EOI markers', async () => {
      const userDirs = await readdir(PROFILES_DIR);
      let auditedCount = 0;

      for (const userId of userDirs) {
        if (!isScrapedUserProfile(userId)) continue;

        const userPath = join(PROFILES_DIR, userId);
        const userStat = await stat(userPath);
        if (!userStat.isDirectory()) continue;

        const assetDirs = await readdir(userPath);
        for (const assetId of assetDirs) {
          if (!UUID_V4_REGEX.test(assetId)) continue;

          const cardPath = join(userPath, assetId, 'card.jpeg');
          const buffer = await readFile(cardPath);

          const analysis = inspectJpegMarkers(buffer);

          // 1. SOI: 0xFF 0xD8 0xFF
          assert.equal(analysis.soi, true, `File ${cardPath} missing valid SOI marker [0xFF, 0xD8, 0xFF]`);

          // 2. APP0 / JFIF segment
          assert.ok(analysis.app0 !== null, `File ${cardPath} missing APP0 segment`);
          assert.equal(analysis.app0.isJfif, true, `File ${cardPath} APP0 segment does not contain 'JFIF\\0' header`);

          // 3. COM marker containing user UUID
          assert.ok(analysis.com.length > 0, `File ${cardPath} missing COM marker`);
          const hasMatchingUid = analysis.com.some((c) => c.text === userId);
          assert.ok(hasMatchingUid, `File ${cardPath} COM marker does not contain matching userId "${userId}"`);

          // 4. SOF0 (Baseline) or SOF2 (Progressive)
          assert.ok(analysis.sof !== null, `File ${cardPath} missing SOF frame segment`);
          assert.ok(analysis.sof.width > 0, `File ${cardPath} has invalid width: ${analysis.sof.width}`);
          assert.ok(analysis.sof.height > 0, `File ${cardPath} has invalid height: ${analysis.sof.height}`);
          // Standard JPEG color components: 1 (grayscale) or 3 (YCbCr) are both fully valid
          assert.ok(
            [1, 3].includes(analysis.sof.components),
            `File ${cardPath} unexpected color components count: ${analysis.sof.components} (expected 1 or 3)`
          );

          // 5. EOI: 0xFF 0xD9
          assert.equal(analysis.eoi, true, `File ${cardPath} missing valid EOI marker [0xFF, 0xD9]`);

          auditedCount++;
        }
      }

      console.log(`  [Audit] Forensically audited ${auditedCount} JPEG files: 100% conform to SOI, APP0/JFIF, SOF0/SOF2, COM(UUID), and EOI markers.`);
      assert.ok(auditedCount >= 200, `Expected at least 200 audited cards, got ${auditedCount}`);
    });

    it('should expose flaw: validateJpegBytes silently defaults dimensions to 128x128 when SOF segment is completely missing', () => {
      // Craft a malformed JPEG that has valid SOI, APP0, and EOI, but NO SOF frame segment
      const fakeHeader = Buffer.from([0xff, 0xd8, 0xff, 0xe0, 0x00, 0x10, 0x4a, 0x46, 0x49, 0x46, 0x00, 0x01, 0x01, 0x01, 0x00, 0x48, 0x00, 0x48, 0x00, 0x00]);
      const padding = Buffer.alloc(1024, 0x55);
      const eoi = Buffer.from([0xff, 0xd9]);
      const noSofBuffer = Buffer.concat([fakeHeader, padding, eoi]);

      // Forensic inspection confirms absence of SOF
      const markers = inspectJpegMarkers(noSofBuffer);
      assert.equal(markers.sof, null, 'Buffer must not contain any SOF segment');

      // Flaw observation: validateJpegBytes does not throw; it silently falls back to 128x128!
      const result = validateJpegBytes(noSofBuffer);
      assert.equal(result.valid, true, 'Flaw reproduced: headless JPEG without SOF is mistakenly accepted');
      assert.equal(result.width, 128, 'Flaw reproduced: default width 128 assigned');
      assert.equal(result.height, 128, 'Flaw reproduced: default height 128 assigned');
      console.log('  [Flaw Audit] Confirmed: validateJpegBytes accepts headless JPEG without SOF segment due to default 128x128 fallback.');
    });
  });

  describe('Adversarial Dimension 3: Corruption Detection & Malformed Buffer Rejection', () => {
    it('should reject zero-length and abnormally small buffers (< 1024 bytes)', () => {
      assert.throws(() => validateJpegBytes(Buffer.alloc(0)), /abnormally small/);
      assert.throws(() => validateJpegBytes(Buffer.alloc(512)), /abnormally small/);
      assert.throws(() => validateJpegBytes(Buffer.alloc(1023)), /abnormally small/);
    });

    it('should reject non-Buffer inputs with TypeError', () => {
      assert.throws(() => validateJpegBytes('not a buffer'), /Expected Buffer/);
      assert.throws(() => validateJpegBytes(null), /Expected Buffer/);
      assert.throws(() => validateJpegBytes(undefined), /Expected Buffer/);
      assert.throws(() => validateJpegBytes({ length: 2000 }), /Expected Buffer/);
    });

    it('should reject non-JPEG file formats regardless of payload size (PNG, WebP, GIF, BMP, TIFF)', () => {
      // 1. PNG Header: \x89PNG\r\n\x1a\n
      const pngBuf = Buffer.concat([Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]), Buffer.alloc(2000, 0x20)]);
      assert.throws(() => validateJpegBytes(pngBuf), /Invalid JPEG SOI header/);

      // 2. WebP Header: RIFF....WEBP
      const webpBuf = Buffer.concat([Buffer.from('RIFF1234WEBPVP8 '), Buffer.alloc(2000, 0x20)]);
      assert.throws(() => validateJpegBytes(webpBuf), /Invalid JPEG SOI header/);

      // 3. GIF Header: GIF89a
      const gifBuf = Buffer.concat([Buffer.from('GIF89a'), Buffer.alloc(2000, 0x20)]);
      assert.throws(() => validateJpegBytes(gifBuf), /Invalid JPEG SOI header/);

      // 4. BMP Header: BM
      const bmpBuf = Buffer.concat([Buffer.from('BM'), Buffer.alloc(2000, 0x20)]);
      assert.throws(() => validateJpegBytes(bmpBuf), /Invalid JPEG SOI header/);

      // 5. TIFF Header: II*\0
      const tiffBuf = Buffer.concat([Buffer.from([0x49, 0x49, 0x2a, 0x00]), Buffer.alloc(2000, 0x20)]);
      assert.throws(() => validateJpegBytes(tiffBuf), /Invalid JPEG SOI header/);
    });

    it('should reject HTML 404, 500, and JSON error response bodies', () => {
      const html404 = Buffer.concat([
        Buffer.from('<!DOCTYPE html><html><head><title>404 Not Found</title></head><body><h1>404 Not Found</h1></body></html>'),
        Buffer.alloc(1000, 0x20),
      ]);
      assert.throws(() => validateJpegBytes(html404), /Invalid JPEG SOI header/);

      const jsonErr = Buffer.concat([
        Buffer.from(JSON.stringify({ error: 'Internal Server Error', statusCode: 500 })),
        Buffer.alloc(1000, 0x20),
      ]);
      assert.throws(() => validateJpegBytes(jsonErr), /Invalid JPEG SOI header/);
    });

    it('should reject buffers with valid SOI but truncated or missing EOI marker [0xFF, 0xD9]', () => {
      const truncated1 = Buffer.concat([
        Buffer.from([0xff, 0xd8, 0xff, 0xe0]),
        Buffer.alloc(1500, 0x42),
        Buffer.from([0x00, 0x00]),
      ]);
      assert.throws(() => validateJpegBytes(truncated1), /Truncated JPEG: missing EOI marker/);

      const truncated2 = Buffer.concat([
        Buffer.from([0xff, 0xd8, 0xff, 0xe0]),
        Buffer.alloc(1500, 0x42),
        Buffer.from([0xff, 0xd8]),
      ]);
      assert.throws(() => validateJpegBytes(truncated2), /Truncated JPEG: missing EOI marker/);

      const truncated3 = Buffer.concat([
        Buffer.from([0xff, 0xd8, 0xff, 0xe0]),
        Buffer.alloc(1500, 0x42),
        Buffer.from([0xd9, 0xff]),
      ]);
      assert.throws(() => validateJpegBytes(truncated3), /Truncated JPEG: missing EOI marker/);
    });

    it('should reject fake SOI where 3rd byte is not 0xFF', () => {
      const fakeSoi = Buffer.concat([
        Buffer.from([0xff, 0xd8, 0x00, 0xe0]),
        Buffer.alloc(1500, 0x42),
        Buffer.from([0xff, 0xd9]),
      ]);
      assert.throws(() => validateJpegBytes(fakeSoi), /Invalid JPEG SOI header/);
    });

    it('should reject pure noise / random byte buffers', () => {
      const randomNoise = Buffer.alloc(4096);
      for (let i = 0; i < randomNoise.length; i++) {
        randomNoise[i] = Math.floor(Math.random() * 256);
      }
      randomNoise[0] = 0x01;
      assert.throws(() => validateJpegBytes(randomNoise), /Invalid JPEG SOI header/);
    });
  });

  describe('Adversarial Dimension 4: Scraper Resilience & Fault Injection', () => {
    it('should expose flaw: fetchWithRetry catches and retries 4xx client errors despite comment claim', async () => {
      let hits = 0;
      const server = createServer((req, res) => {
        hits++;
        res.writeHead(404, { 'Content-Type': 'text/plain' });
        res.end('Not Found');
      });

      await new Promise((resolve) => server.listen(0, '127.0.0.1', resolve));
      const port = server.address().port;
      const url = `http://127.0.0.1:${port}/test-404`;

      try {
        await assert.rejects(
          () => fetchWithRetry(url, {}, 2, 20),
          /HTTP 404/
        );
        // Flaw observation: The code claims `// Do NOT retry permanent client errors (404, 400, 401, 403)`,
        // but because the thrown Error is caught in `catch (err)`, it retries up to maxRetries (3 hits total)!
        assert.equal(hits, 3, 'Flaw reproduced: 404 client error was erroneously retried 2 times (3 hits total)');
        console.log('  [Flaw Audit] Confirmed: fetchWithRetry retries 404 client errors due to outer catch block absorbing thrown error.');
      } finally {
        await new Promise((resolve) => server.close(resolve));
      }
    });

    it('should retry transient 500 internal server errors up to maxRetries', async () => {
      let hits = 0;
      const server = createServer((req, res) => {
        hits++;
        res.writeHead(500, { 'Content-Type': 'text/plain' });
        res.end('Server Error');
      });

      await new Promise((resolve) => server.listen(0, '127.0.0.1', resolve));
      const port = server.address().port;
      const url = `http://127.0.0.1:${port}/test-500`;

      try {
        await assert.rejects(
          () => fetchWithRetry(url, {}, 2, 20),
          /HTTP 500/
        );
        // Initial attempt (0) + 2 retries = 3 hits total
        assert.equal(hits, 3, `Expected exactly 3 server hits for maxRetries=2, got ${hits}`);
      } finally {
        await new Promise((resolve) => server.close(resolve));
      }
    });

    it('should assert 100% uniqueness of demographic fields (UUIDs, phones, emails, partition indices)', () => {
      const userIds = new Set();
      const assetIds = new Set();
      const phones = new Set();
      const emails = new Set();

      for (let i = 1; i <= 200; i++) {
        const gender = i % 2 === 1 ? 'male' : 'female';
        const partitionIndex = Math.floor((i - 1) / 2);
        const record = normalizeDemographicRecord(
          {
            name: { first: `User${i}`, last: `Test${i}`, title: gender === 'male' ? 'Mr' : 'Ms' },
            email: `unique.user.${i}@example.com`,
          },
          i,
          gender,
          partitionIndex,
          'data/media'
        );

        userIds.add(record.user_id);
        assetIds.add(record.asset_id);
        phones.add(record.phone);
        emails.add(record.email);

        assert.match(record.user_id, UUID_V4_REGEX);
        assert.match(record.asset_id, UUID_V4_REGEX);
        assert.notEqual(record.user_id, record.asset_id, 'user_id and asset_id must not be identical');
      }

      assert.equal(userIds.size, 200, 'All 200 user_ids must be unique');
      assert.equal(assetIds.size, 200, 'All 200 asset_ids must be unique');
      assert.equal(phones.size, 200, 'All 200 phones must be unique');
      assert.equal(emails.size, 200, 'All 200 emails must be unique');
    });
  });

  describe('Adversarial Dimension 5: Disambiguation Edge Cases (COM Marker Injections)', () => {
    it('should safely handle large UUID payloads and special characters in COM marker without corrupting JPEG', () => {
      const validHeader = Buffer.from([0xff, 0xd8, 0xff, 0xe0, 0x00, 0x10, 0x4a, 0x46, 0x49, 0x46, 0x00, 0x01, 0x01, 0x01, 0x00, 0x48, 0x00, 0x48, 0x00, 0x00]);
      const validSof = Buffer.from([0xff, 0xc0, 0x00, 0x11, 0x08, 0x00, 0x80, 0x00, 0x80, 0x03, 0x01, 0x11, 0x00, 0x02, 0x11, 0x01, 0x03, 0x11, 0x01]);
      const padding = Buffer.alloc(1024, 0xaa);
      const eoi = Buffer.from([0xff, 0xd9]);
      const baseBuf = Buffer.concat([validHeader, validSof, padding, eoi]);

      const testCases = [
        'user-uuid-1234',
        'ผู้ใช้-uuid-5678', // Thai unicode
        '🚀🔥✨-uuid-9999', // Emojis
        'A'.repeat(500),   // Long payload
        '00000000-0000-0000-0000-000000000000', // Nil UUID
      ];

      for (const tc of testCases) {
        const modified = embedJpegComment(baseBuf, tc);
        const markers = inspectJpegMarkers(modified);

        assert.equal(markers.soi, true);
        assert.equal(markers.eoi, true);
        assert.ok(markers.com.length >= 1);
        const match = markers.com.find((c) => c.text === tc);
        assert.ok(match, `Comment payload "${tc}" not found in decoded COM markers`);

        const validation = validateJpegBytes(modified);
        assert.equal(validation.valid, true);
        assert.equal(validation.width, 128);
        assert.equal(validation.height, 128);
      }
    });

    it('should gracefully handle non-JPEG buffers passed to embedJpegComment without crashing', () => {
      const notJpeg = Buffer.from('Just some random text');
      const res = embedJpegComment(notJpeg, 'test-uuid');
      assert.deepEqual(res, notJpeg, 'Should return original buffer unchanged when not JPEG');

      const empty = Buffer.alloc(0);
      assert.deepEqual(embedJpegComment(empty, 'test-uuid'), empty);
    });

    it('should correctly position COM segment after APP0 when APP0 is present, and immediately after SOI when absent', () => {
      const app0Payload = Buffer.from('JFIF\0\x01\x01');
      const app0Marker = Buffer.from([0xff, 0xe0]);
      const app0Len = Buffer.alloc(2);
      app0Len.writeUInt16BE(app0Payload.length + 2, 0);
      const withApp0 = Buffer.concat([
        Buffer.from([0xff, 0xd8]),
        app0Marker,
        app0Len,
        app0Payload,
        Buffer.from([0xff, 0xd9]),
      ]);

      const resWith = embedJpegComment(withApp0, 'uid-app0');
      const expectedComOffset = 2 + 2 + app0Payload.length + 2;
      assert.equal(resWith[expectedComOffset], 0xff, 'Expected 0xFF marker after APP0');
      assert.equal(resWith[expectedComOffset + 1], 0xfe, 'Expected 0xFE (COM) after APP0');

      const withoutApp0 = Buffer.from([0xff, 0xd8, 0xff, 0xdb, 0x00, 0x04, 0x00, 0x00, 0xff, 0xd9]);
      const resWithout = embedJpegComment(withoutApp0, 'uid-noapp0');
      assert.equal(resWithout[2], 0xff, 'Expected 0xFF marker at offset 2');
      assert.equal(resWithout[3], 0xfe, 'Expected 0xFE (COM) at offset 3');
    });
  });
});

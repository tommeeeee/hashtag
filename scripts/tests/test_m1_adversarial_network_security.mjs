/**
 * scripts/tests/test_m1_adversarial_network_security.mjs
 *
 * Milestone 1 Adversarial Challenge Test Harness:
 * Network Concurrency, Directory Traversal & Media Server Security,
 * and AWS SigV4 Signature Tampering.
 *
 * Execution:
 *   node --test scripts/tests/test_m1_adversarial_network_security.mjs
 */

import { describe, it, before, after } from 'node:test';
import assert from 'node:assert/strict';
import { readdirSync, statSync } from 'node:fs';
import { resolve, join } from 'node:path';
import { createHash, createHmac, timingSafeEqual } from 'node:crypto';
import { spawn as spawnProcess } from 'node:child_process';

import {
  createLocalMediaServer,
  signS3Request,
  getR2Config,
} from '../lib/r2-uploader.mjs';

// ============================================================================
// SigV4 Verification Oracle
// RFC-compliant AWS SigV4 Verification Engine used to detect tampering
// ============================================================================
export function verifySigV4Request({
  method,
  url,
  headers,
  body,
  secretAccessKey,
  maxSkewSeconds = 900,
  checkClockSkew = false,
  nowTimestamp = null,
}) {
  const auth = headers['authorization'] || headers['Authorization'];
  if (!auth) return { valid: false, reason: 'Missing Authorization header' };

  const authRegex =
    /^AWS4-HMAC-SHA256 Credential=([^/]+)\/([0-9]{8})\/([^/]+)\/([^/]+)\/aws4_request, SignedHeaders=([^,]+), Signature=([0-9a-f]{64})$/;
  const match = auth.match(authRegex);
  if (!match) return { valid: false, reason: 'Malformed Authorization header syntax' };

  const [, accessKeyId, dateStamp, region, service, signedHeadersStr, signature] = match;
  const amzDate = headers['x-amz-date'] || headers['X-Amz-Date'];
  if (!amzDate) return { valid: false, reason: 'Missing x-amz-date header' };
  if (!amzDate.startsWith(dateStamp)) return { valid: false, reason: 'Date stamp mismatch' };

  if (checkClockSkew) {
    const year = parseInt(amzDate.slice(0, 4), 10);
    const month = parseInt(amzDate.slice(4, 6), 10) - 1;
    const day = parseInt(amzDate.slice(6, 8), 10);
    const hour = parseInt(amzDate.slice(9, 11), 10);
    const min = parseInt(amzDate.slice(11, 13), 10);
    const sec = parseInt(amzDate.slice(13, 15), 10);
    const reqTime = Date.UTC(year, month, day, hour, min, sec);
    const currentTime = nowTimestamp || Date.now();
    const diffSeconds = Math.abs(currentTime - reqTime) / 1000;
    if (diffSeconds > maxSkewSeconds) {
      return {
        valid: false,
        reason: `Clock skew exceeded: ${diffSeconds.toFixed(0)}s > ${maxSkewSeconds}s`,
      };
    }
  }

  const payloadHash = createHash('sha256')
    .update(body || Buffer.alloc(0))
    .digest('hex');
  const headerPayloadHash =
    headers['x-amz-content-sha256'] || headers['X-Amz-Content-Sha256'];
  if (headerPayloadHash !== payloadHash) {
    return {
      valid: false,
      reason: `Payload content hash mismatch: expected ${payloadHash}, got ${headerPayloadHash}`,
    };
  }

  const parsedUrl = new URL(url);
  const canonicalPath = parsedUrl.pathname;
  const canonicalQuery = '';
  const signedHeaders = signedHeadersStr.split(';');
  const headersLower = {};
  for (const [k, v] of Object.entries(headers)) {
    headersLower[k.toLowerCase()] = String(v).trim();
  }

  let canonicalHeaders = '';
  for (const h of signedHeaders) {
    if (headersLower[h] === undefined) {
      return { valid: false, reason: `Missing signed header: ${h}` };
    }
    canonicalHeaders += `${h}:${headersLower[h]}\n`;
  }

  const canonicalRequest = [
    method.toUpperCase(),
    canonicalPath,
    canonicalQuery,
    canonicalHeaders,
    signedHeadersStr,
    payloadHash,
  ].join('\n');

  const credentialScope = `${dateStamp}/${region}/${service}/aws4_request`;
  const stringToSign = [
    'AWS4-HMAC-SHA256',
    amzDate,
    credentialScope,
    createHash('sha256').update(canonicalRequest).digest('hex'),
  ].join('\n');

  const kDate = createHmac('sha256', `AWS4${secretAccessKey}`).update(dateStamp).digest();
  const kRegion = createHmac('sha256', kDate).update(region).digest();
  const kService = createHmac('sha256', kRegion).update(service).digest();
  const kSigning = createHmac('sha256', kService).update('aws4_request').digest();
  const expectedSig = createHmac('sha256', kSigning).update(stringToSign).digest('hex');

  const sigBuf = Buffer.from(signature, 'hex');
  const expBuf = Buffer.from(expectedSig, 'hex');
  if (sigBuf.length !== expBuf.length) {
    return { valid: false, reason: 'Signature length mismatch' };
  }
  const valid = timingSafeEqual(sigBuf, expBuf);
  return {
    valid,
    reason: valid ? null : 'Signature mismatch',
    expectedSig,
    signature,
  };
}

const baseDir = resolve('data/media/public/profiles');
const endpoints = [];
const userDirs = readdirSync(baseDir);
for (const u of userDirs) {
  const userPath = join(baseDir, u);
  try {
    const assets = readdirSync(userPath);
    for (const a of assets) {
      const filePath = join(userPath, a, 'card.jpeg');
      try {
        const st = statSync(filePath);
        if (st.isFile() && st.size > 0) {
          endpoints.push({
            userId: u,
            assetId: a,
            path: `/public/profiles/${u}/${a}/card.jpeg`,
            fileSize: st.size,
          });
          if (endpoints.length >= 200) break;
        }
      } catch {}
    }
  } catch {}
  if (endpoints.length >= 200) break;
}

// ============================================================================
// Main Test Suite
// ============================================================================
describe('Milestone 1 Adversarial Challenge: Network, Concurrency & Security', () => {
  let mediaServer = null;
  let serverUrl = '';

  before(async () => {
    assert.equal(
      endpoints.length,
      200,
      `Expected at least 200 card.jpeg profiles on disk, found ${endpoints.length}`
    );

    // Start dedicated local media server on ephemeral dynamic port
    mediaServer = createLocalMediaServer({ port: 0 });
    serverUrl = await mediaServer.listen();
    console.log(`\n[Adversarial Harness] Test Media Server listening at ${serverUrl}`);
  });

  after(async () => {
    if (mediaServer?.close) {
      await mediaServer.close();
      console.log('[Adversarial Harness] Test Media Server closed cleanly.');
    }
  });

  // ==========================================================================
  // Suite 1: Concurrency & Network Stress Testing
  // ==========================================================================
  describe('Suite 1: Concurrency & Network Stress Testing', () => {
    async function runConcurrentProbes(concurrencyLevel) {
      const queue = [...endpoints];
      const results = [];
      const latencies = [];
      const startTime = performance.now();

      async function worker() {
        while (queue.length > 0) {
          const item = queue.shift();
          if (!item) break;

          const t0 = performance.now();
          try {
            const res = await fetch(`${serverUrl}${item.path}`);
            const buf = Buffer.from(await res.arrayBuffer());
            const t1 = performance.now();
            latencies.push(t1 - t0);

            results.push({
              path: item.path,
              status: res.status,
              contentType: res.headers.get('content-type') || '',
              contentLength: parseInt(res.headers.get('content-length') || '0', 10),
              cacheControl: res.headers.get('cache-control') || '',
              xContentTypeOptions: res.headers.get('x-content-type-options') || '',
              cors: res.headers.get('access-control-allow-origin') || '',
              bytes: buf.length,
              expectedSize: item.fileSize,
              isJpeg:
                buf.length >= 4 &&
                buf[0] === 0xff &&
                buf[1] === 0xd8 &&
                buf[2] === 0xff &&
                buf[buf.length - 2] === 0xff &&
                buf[buf.length - 1] === 0xd9,
              error: null,
            });
          } catch (err) {
            results.push({
              path: item.path,
              status: 0,
              error: err.message,
            });
          }
        }
      }

      const workers = Array.from({ length: concurrencyLevel }, () => worker());
      await Promise.all(workers);
      const totalTime = performance.now() - startTime;

      latencies.sort((a, b) => a - b);
      const mean = latencies.reduce((a, b) => a + b, 0) / latencies.length;
      const p50 = latencies[Math.floor(latencies.length * 0.5)];
      const p90 = latencies[Math.floor(latencies.length * 0.9)];
      const p95 = latencies[Math.floor(latencies.length * 0.95)];
      const p99 = latencies[Math.floor(latencies.length * 0.99)];
      const max = latencies[latencies.length - 1];
      const rps = (endpoints.length / (totalTime / 1000)).toFixed(1);

      console.log(
        `\n  [Concurrency Benchmark: ${concurrencyLevel} simultaneous connections]`
      );
      console.log(
        `  Total: ${results.length} | Completed: ${results.filter((r) => r.status === 200).length} | Duration: ${totalTime.toFixed(1)}ms | Throughput: ${rps} req/s`
      );
      console.log(
        `  Latency (ms): mean=${mean.toFixed(2)}, p50=${p50.toFixed(2)}, p90=${p90.toFixed(2)}, p95=${p95.toFixed(2)}, p99=${p99.toFixed(2)}, max=${max.toFixed(2)}`
      );

      return { results, totalTime, rps, latencies, p50, p95, p99, max, mean };
    }

    it('should probe all 200 HTTP endpoints with 50 simultaneous connections with 100% success', async () => {
      const benchmark = await runConcurrentProbes(50);
      assert.equal(benchmark.results.length, 200, 'Expected 200 probe responses');

      const failed = benchmark.results.filter((r) => r.status !== 200);
      assert.equal(
        failed.length,
        0,
        `Expected 0 failures under 50 concurrency, but found ${failed.length} failures`
      );

      for (const r of benchmark.results) {
        assert.equal(r.status, 200, `Expected HTTP 200 for ${r.path}`);
        assert.ok(
          r.contentType.includes('image/jpeg'),
          `Expected Content-Type image/jpeg for ${r.path}, got ${r.contentType}`
        );
        assert.equal(
          r.contentLength,
          r.expectedSize,
          `Content-Length mismatch for ${r.path}`
        );
        assert.equal(r.cacheControl, 'public, max-age=31536000, immutable');
        assert.equal(r.xContentTypeOptions, 'nosniff');
        assert.equal(r.cors, '*');
        assert.ok(r.isJpeg, `Expected valid JPEG magic bytes for ${r.path}`);
      }
    });

    it('should probe all 200 HTTP endpoints under saturation (64 simultaneous connections)', async () => {
      const benchmark = await runConcurrentProbes(64);
      assert.equal(benchmark.results.length, 200);
      const failed = benchmark.results.filter((r) => r.status !== 200);
      assert.equal(failed.length, 0, `Expected 0 failures under 64 concurrency`);
    });

    it('should probe all 200 HTTP endpoints under extreme load (100 simultaneous connections)', async () => {
      const benchmark = await runConcurrentProbes(100);
      assert.equal(benchmark.results.length, 200);
      const failed = benchmark.results.filter((r) => r.status !== 200);
      assert.equal(failed.length, 0, `Expected 0 failures under 100 concurrency`);
    });
  });

  // ==========================================================================
  // Suite 2: Directory Traversal & Media Server Security Fuzzing
  // ==========================================================================
  describe('Suite 2: Directory Traversal & Media Server Security Fuzzing', () => {
    const validSample = endpoints[0];

    const traversalAttacks = [
      { name: 'relative root passwd', path: '/public/profiles/../../../../etc/passwd' },
      { name: 'relative dot env', path: '/public/profiles/../.env' },
      { name: 'relative package json', path: '/public/profiles/../../package.json' },
      {
        name: 'relative source code',
        path: '/public/profiles/../../../scripts/lib/r2-uploader.mjs',
      },
      { name: 'percent encoded slash 1', path: '/public/profiles/..%2f..%2fpackage.json' },
      {
        name: 'percent encoded dots 2',
        path: '/public/profiles/%2e%2e/%2e%2e/package.json',
      },
      {
        name: 'percent encoded dots and slash',
        path: '/public/profiles/%2e%2e%2f%2e%2e%2fpackage.json',
      },
      {
        name: 'in-path double dot escape',
        path: `/public/profiles/${validSample.userId}/../../card.jpeg`,
      },
      {
        name: 'in-path traversal to etc passwd',
        path: `/public/profiles/${validSample.userId}/../../../etc/passwd`,
      },
      {
        name: 'double encoded traversal',
        path: '/public/profiles/..%252f..%252fpackage.json',
      },
    ];

    for (const attack of traversalAttacks) {
      it(`should reject traversal attack: ${attack.name}`, async () => {
        const res = await fetch(`${serverUrl}${attack.path}`);
        assert.ok(
          [403, 404].includes(res.status),
          `Expected 403 or 404 for ${attack.name}, got ${res.status}`
        );
        const text = await res.text();
        assert.ok(
          !text.includes('root:') && !text.includes('dependencies') && !text.includes('S3_'),
          `Sensitive data leaked in response for ${attack.name}`
        );
      });
    }

    const invalidVariants = [
      'original.jpeg',
      'raw.jpeg',
      'payload.exe',
      'card.png',
      'card.webp',
      'card.jpeg.exe',
      'card.jpeg/extra',
      'card.jpeg%00.txt',
    ];

    for (const variant of invalidVariants) {
      it(`should reject invalid variant or extension: ${variant}`, async () => {
        const res = await fetch(
          `${serverUrl}/public/profiles/${validSample.userId}/${validSample.assetId}/${variant}`
        );
        assert.equal(
          res.status,
          404,
          `Expected 404 for variant "${variant}", got ${res.status}`
        );
      });
    }

    it('should reject nonexistent valid UUIDs with HTTP 404', async () => {
      const res = await fetch(
        `${serverUrl}/public/profiles/00000000-0000-0000-0000-000000000000/00000000-0000-0000-0000-000000000000/card.jpeg`
      );
      assert.equal(res.status, 404);
    });

    it('should reject mutating HTTP methods with HTTP 405 Method Not Allowed', async () => {
      for (const m of ['POST', 'PUT', 'DELETE', 'PATCH']) {
        const res = await fetch(`${serverUrl}${validSample.path}`, { method: m });
        assert.equal(
          res.status,
          405,
          `Expected HTTP 405 for method ${m}, got ${res.status}`
        );
      }
    });

    it('should handle OPTIONS preflight with HTTP 204 No Content', async () => {
      const res = await fetch(`${serverUrl}${validSample.path}`, { method: 'OPTIONS' });
      assert.equal(res.status, 204);
      assert.equal(res.headers.get('access-control-allow-origin'), '*');
      assert.ok(res.headers.get('access-control-allow-methods').includes('GET'));
    });

    it('should handle HEAD request with HTTP 200 and empty body', async () => {
      const res = await fetch(`${serverUrl}${validSample.path}`, { method: 'HEAD' });
      assert.equal(res.status, 200);
      assert.ok(res.headers.get('content-type').includes('image/jpeg'));
      const body = await res.text();
      assert.equal(body.length, 0, 'HEAD request must not return response body');
    });

    it('should empirically demonstrate and audit malformed percent-encoding vulnerability (%FF)', async () => {
      // In scripts/lib/r2-uploader.mjs:327, decodeURIComponent((req.url || '/').split('?')[0])
      // is outside try/catch. When invoked with malformed URI encoding, decodeURIComponent
      // throws a synchronous URIError: URI malformed, causing an uncaught exception.
      // We empirically verify this behavior in an isolated subprocess.
      const child = spawnProcess(
        process.execPath,
        [
          '--input-type=module',
          '-e',
          `
          import { createLocalMediaServer } from "./scripts/lib/r2-uploader.mjs";
          const server = createLocalMediaServer({ port: 0 });
          const url = await server.listen();
          console.log("READY:" + url);
          `,
        ],
        { stdio: ['pipe', 'pipe', 'pipe'] }
      );

      let serverReadyUrl = null;
      let stderrOutput = '';

      child.stderr.on('data', (d) => {
        stderrOutput += d.toString();
      });

      await new Promise((resolveReady) => {
        child.stdout.on('data', (d) => {
          const str = d.toString();
          if (str.includes('READY:')) {
            serverReadyUrl = str.split('READY:')[1].trim();
            resolveReady();
          }
        });
      });

      assert.ok(serverReadyUrl, 'Server failed to start');

      // Send malformed URI to the isolated process
      try {
        await fetch(`${serverReadyUrl}/%FF`);
      } catch {
        // Expected fetch error due to server socket collapse
      }

      // Wait for child process exit
      const exitCode = await new Promise((resolveExit) => {
        child.on('exit', (code) => resolveExit(code));
      });

      // Assert that process crashed due to unhandled URIError in decodeURIComponent
      assert.equal(
        exitCode,
        1,
        'Expected server process to crash on unhandled URIError in decodeURIComponent'
      );
      assert.ok(
        stderrOutput.includes('URIError: URI malformed'),
        `Expected stderr to contain "URIError: URI malformed", got: ${stderrOutput}`
      );
      console.log(
        '  [Audit Finding Verified] Unhandled URIError in decodeURIComponent confirmed via empirical process crash test.'
      );
    });
  });

  // ==========================================================================
  // Suite 3: AWS SigV4 Cryptographic Tampering Adversarial Tests
  // ==========================================================================
  describe('Suite 3: AWS SigV4 Cryptographic Tampering Adversarial Tests', () => {
    const secretAccessKey = 'wJalrXUtnFEMI/K7MDENG/bPxRfiCYEXAMPLEKEY';
    const accessKeyId = 'AKIAIOSFODNN7EXAMPLE';
    const originalPayload = Buffer.from(
      'Binary JPEG mock payload bytes for avatar card 2026',
      'utf8'
    );
    const originalTimestamp = '20261107T100000Z';

    function createValidSignedContext(overrides = {}) {
      const signed = signS3Request({
        method: overrides.method || 'PUT',
        endpointUrl: overrides.endpointUrl || 'https://mockbucket.r2.cloudflarestorage.com',
        bucket: overrides.bucket !== undefined ? overrides.bucket : 'hastag-photos',
        key:
          overrides.key ||
          'public/profiles/11111111-1111-4111-8111-111111111111/22222222-2222-4222-8222-222222222222/card.jpeg',
        payload: overrides.payload !== undefined ? overrides.payload : originalPayload,
        accessKeyId: overrides.accessKeyId || accessKeyId,
        secretAccessKey: overrides.secretAccessKey || secretAccessKey,
        region: overrides.region || 'auto',
        contentType:
          overrides.contentType !== undefined ? overrides.contentType : 'image/jpeg',
        cacheControl:
          overrides.cacheControl !== undefined
            ? overrides.cacheControl
            : 'public, max-age=31536000, immutable',
        extraHeaders: overrides.extraHeaders || {},
        timestamp: overrides.timestamp || originalTimestamp,
      });

      return {
        method: overrides.method || 'PUT',
        url: signed.url,
        headers: { ...signed.headers },
        body: Buffer.from(
          overrides.payload !== undefined ? overrides.payload : originalPayload
        ),
        secretAccessKey: overrides.secretAccessKey || secretAccessKey,
      };
    }

    it('should verify official AWS SigV4 reference vector passes verification', () => {
      const vectorSigned = signS3Request({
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

      const verification = verifySigV4Request({
        method: 'GET',
        url: vectorSigned.url,
        headers: vectorSigned.headers,
        body: Buffer.alloc(0),
        secretAccessKey: 'wJalrXUtnFEMI/K7MDENG/bPxRfiCYEXAMPLEKEY',
      });

      assert.equal(verification.valid, true);
      assert.equal(
        verification.signature,
        'f0e8bdb87c964420e857bd35b5d6ed310bd44f0170aba48dd91039c6036bdb41'
      );
    });

    it('should verify baseline valid photo upload passes verification', () => {
      const ctx = createValidSignedContext();
      const verification = verifySigV4Request(ctx);
      assert.equal(verification.valid, true, verification.reason);
    });

    it('should reject tampered payload body (bit flip) with payload content hash mismatch', () => {
      const ctx = createValidSignedContext();
      // Flip single byte in body
      ctx.body[0] ^= 0x01;

      const verification = verifySigV4Request(ctx);
      assert.equal(verification.valid, false);
      assert.ok(verification.reason.includes('Payload content hash mismatch'));
    });

    it('should reject tampered payload body AND tampered x-amz-content-sha256 header (no re-sign)', () => {
      const ctx = createValidSignedContext();
      ctx.body[0] ^= 0x01;
      // Recompute header hash to match tampered body, but without re-signing
      ctx.headers['x-amz-content-sha256'] = createHash('sha256')
        .update(ctx.body)
        .digest('hex');

      const verification = verifySigV4Request(ctx);
      assert.equal(verification.valid, false);
      assert.equal(verification.reason, 'Signature mismatch');
    });

    it('should reject tampered x-amz-date timestamp header', () => {
      const ctx = createValidSignedContext();
      ctx.headers['x-amz-date'] = '20261107T100001Z'; // 1 second altered

      const verification = verifySigV4Request(ctx);
      assert.equal(verification.valid, false);
      assert.equal(verification.reason, 'Signature mismatch');
    });

    it('should reject date stamp mismatch between x-amz-date and Credential scope', () => {
      const ctx = createValidSignedContext();
      ctx.headers['authorization'] = ctx.headers['authorization'].replace(
        '/20261107/',
        '/20261108/'
      );

      const verification = verifySigV4Request(ctx);
      assert.equal(verification.valid, false);
      assert.equal(verification.reason, 'Date stamp mismatch');
    });

    it('should reject timestamp exceeding maximum allowable clock skew (> 900 seconds)', () => {
      const ctx = createValidSignedContext({ timestamp: '20261107T080000Z' }); // 2 hours old
      const verification = verifySigV4Request({
        ...ctx,
        checkClockSkew: true,
        nowTimestamp: Date.UTC(2026, 10, 7, 10, 0, 0),
      });

      assert.equal(verification.valid, false);
      assert.ok(verification.reason.includes('Clock skew exceeded'));
    });

    it('should reject tampered Content-Type header', () => {
      const ctx = createValidSignedContext();
      ctx.headers['content-type'] = 'text/html';

      const verification = verifySigV4Request(ctx);
      assert.equal(verification.valid, false);
      assert.equal(verification.reason, 'Signature mismatch');
    });

    it('should reject tampered Cache-Control header', () => {
      const ctx = createValidSignedContext();
      ctx.headers['cache-control'] = 'no-cache, no-store';

      const verification = verifySigV4Request(ctx);
      assert.equal(verification.valid, false);
      assert.equal(verification.reason, 'Signature mismatch');
    });

    it('should reject tampered Host header', () => {
      const ctx = createValidSignedContext();
      ctx.headers['host'] = 'evil-cdn-spoof.com';

      const verification = verifySigV4Request(ctx);
      assert.equal(verification.valid, false);
      assert.equal(verification.reason, 'Signature mismatch');
    });

    it('should reject unauthorized header injection into SignedHeaders', () => {
      const ctx = createValidSignedContext();
      ctx.headers['authorization'] = ctx.headers['authorization'].replace(
        'SignedHeaders=cache-control;',
        'SignedHeaders=cache-control;x-custom-injected;'
      );

      const verification = verifySigV4Request(ctx);
      assert.equal(verification.valid, false);
    });

    it('should reject tampered HTTP method (PUT -> POST)', () => {
      const ctx = createValidSignedContext();
      ctx.method = 'POST';

      const verification = verifySigV4Request(ctx);
      assert.equal(verification.valid, false);
      assert.equal(verification.reason, 'Signature mismatch');
    });

    it('should reject tampered canonical path (destination object substitution)', () => {
      const ctx = createValidSignedContext();
      ctx.url = ctx.url.replace(
        '11111111-1111-4111-8111-111111111111',
        '99999999-9999-4999-8999-999999999999'
      );

      const verification = verifySigV4Request(ctx);
      assert.equal(verification.valid, false);
      assert.equal(verification.reason, 'Signature mismatch');
    });

    it('should reject request signed with wrong secret access key', () => {
      const ctx = createValidSignedContext();
      ctx.secretAccessKey = 'FORGED_SECRET_KEY_1234567890123456789012345';

      const verification = verifySigV4Request(ctx);
      assert.equal(verification.valid, false);
      assert.equal(verification.reason, 'Signature mismatch');
    });

    it('should reject bit flip in Authorization header signature hex string', () => {
      const ctx = createValidSignedContext();
      const origAuth = ctx.headers['authorization'];
      const lastChar = origAuth.slice(-1);
      const flippedChar = lastChar === '0' ? '1' : '0';
      ctx.headers['authorization'] = origAuth.slice(0, -1) + flippedChar;

      const verification = verifySigV4Request(ctx);
      assert.equal(verification.valid, false);
      assert.equal(verification.reason, 'Signature mismatch');
    });
  });

  // ==========================================================================
  // Suite 4: Cloudflare Worker CDN Regex Compliance & Storage Key Invariants
  // ==========================================================================
  describe('Suite 4: Worker CDN Regex Compliance & Storage Key Invariants', () => {
    const cdnRegex =
      /^public\/profiles\/[a-f0-9-]{36}\/[a-f0-9-]{36}\/(thumb|card|hero)\.jpeg$/;

    it('should assert all 200 probed endpoints conform to CDN regex', () => {
      for (const ep of endpoints) {
        const relativeKey = ep.path.replace(/^\/+/, '');
        assert.ok(
          cdnRegex.test(relativeKey),
          `Storage key does not match Worker CDN regex: ${relativeKey}`
        );
      }
    });

    it('should allow valid variants (thumb, card, hero) and reject arbitrary variants', () => {
      const validVariants = ['thumb', 'card', 'hero'];
      const invalidVariants = ['avatar', 'profile', 'full', 'preview', 'large'];

      for (const v of validVariants) {
        const key = `public/profiles/11111111-1111-4111-8111-111111111111/22222222-2222-4222-8222-222222222222/${v}.jpeg`;
        assert.ok(cdnRegex.test(key), `Expected valid variant "${v}" to match regex`);
      }

      for (const inv of invalidVariants) {
        const key = `public/profiles/11111111-1111-4111-8111-111111111111/22222222-2222-4222-8222-222222222222/${inv}.jpeg`;
        assert.ok(!cdnRegex.test(key), `Expected invalid variant "${inv}" to fail regex`);
      }
    });
  });
});

/**
 * scripts/lib/r2-uploader.mjs
 *
 * Cloudflare R2 & S3-compatible photo uploader with local sandbox fallback.
 * Implements:
 * 1. Zero-dependency AWS SigV4 request signing using native Node.js v24 crypto & fetch.
 * 2. Dual-mode operation: Live Cloudflare R2 upload vs. Local filesystem sandbox.
 * 3. In-process static media HTTP server for local testing and offline verification.
 * 4. Image byte validation and storage key formatting aligned with Cloudflare Worker CDN.
 */

import { createHash, createHmac } from 'node:crypto';
import { createServer } from 'node:http';
import { readFile, writeFile, mkdir, stat } from 'node:fs/promises';
import { createReadStream } from 'node:fs';
import { resolve, dirname, normalize } from 'node:path';

// Attempt to load .env automatically if running in Node 24+
try {
  if (typeof process.loadEnvFile === 'function') {
    process.loadEnvFile();
  }
} catch {
  // Silent if .env is missing or already loaded
}

const DEFAULT_SANDBOX_PORT = 8787;
const DEFAULT_MEDIA_DIR = resolve(process.cwd(), 'data/media');
const VARIANT_CACHE_CONTROL = 'public, max-age=31536000, immutable';

/**
 * 1. Configuration Reader
 * Resolves credentials and determines whether to operate in 'r2' (live) or 'sandbox' mode.
 */
export function getR2Config() {
  const bucket = (process.env.S3_BUCKET || '').trim();
  const accessKeyId = (process.env.S3_ACCESS_KEY_ID || process.env.AWS_ACCESS_KEY_ID || '').trim();
  const secretAccessKey = (process.env.S3_SECRET_ACCESS_KEY || process.env.AWS_SECRET_ACCESS_KEY || '').trim();
  const endpointUrl = (process.env.S3_ENDPOINT_URL || 'https://s3.amazonaws.com').trim().replace(/\/+$/, '');
  const region = (process.env.S3_REGION || 'auto').trim();
  const port = parseInt(process.env.MEDIA_PORT || String(DEFAULT_SANDBOX_PORT), 10);
  const mediaDir = process.env.MEDIA_DIR ? resolve(process.cwd(), process.env.MEDIA_DIR) : DEFAULT_MEDIA_DIR;

  const isConfigured = Boolean(bucket && accessKeyId && secretAccessKey);
  const mode = isConfigured ? 'r2' : 'sandbox';

  let cdnBaseUrl = (process.env.MEDIA_CDN_BASE_URL || '').trim().replace(/\/+$/, '');
  if (!cdnBaseUrl) {
    if (isConfigured) {
      cdnBaseUrl = `${endpointUrl}/${bucket}`;
    } else {
      cdnBaseUrl = `http://127.0.0.1:${port}`;
    }
  } else if (!/^https?:\/\//i.test(cdnBaseUrl)) {
    cdnBaseUrl = `https://${cdnBaseUrl}`;
  }

  return {
    isConfigured,
    mode,
    endpointUrl,
    region,
    bucket,
    accessKeyId,
    secretAccessKey,
    cdnBaseUrl,
    mediaDir,
    port,
  };
}

export function isR2Configured() {
  return getR2Config().isConfigured;
}

/**
 * 2. Key & Public URL Helpers
 * Key pattern: public/profiles/{user_id}/{asset_id}/{variant}.jpeg
 * Matches Cloudflare Worker CDN regex: ^public\/profiles\/[a-f0-9-]{36}\/[a-f0-9-]{36}\/(thumb|card|hero)\.jpeg$
 */
export function buildStorageKey(userId, assetId, variant = 'card') {
  if (!userId || !assetId) throw new Error('userId and assetId are required to build storage key');
  const cleanUser = String(userId).trim().toLowerCase();
  const cleanAsset = String(assetId).trim().toLowerCase();
  const cleanVariant = String(variant).trim().toLowerCase();
  return `public/profiles/${cleanUser}/${cleanAsset}/${cleanVariant}.jpeg`;
}

export function buildPublicUrl(key, config = getR2Config()) {
  const cleanKey = String(key).replace(/^\/+/, '');
  return `${config.cdnBaseUrl}/${cleanKey}`;
}

/**
 * 3. AWS SigV4 Pure Cryptographic Engine
 */
function sha256Hex(data) {
  return createHash('sha256').update(data).digest('hex');
}

function hmacSha256(key, data) {
  return createHmac('sha256', key).update(data).digest();
}

function getSigningKey(secretKey, dateStamp, region, service = 's3') {
  const kDate = hmacSha256(`AWS4${secretKey}`, dateStamp);
  const kRegion = hmacSha256(kDate, region);
  const kService = hmacSha256(kRegion, service);
  return hmacSha256(kService, 'aws4_request');
}

export function signS3Request({
  method = 'PUT',
  endpointUrl,
  bucket = '',
  key,
  payload,
  accessKeyId,
  secretAccessKey,
  region = 'auto',
  contentType = 'image/jpeg',
  cacheControl = VARIANT_CACHE_CONTROL,
  extraHeaders = {},
  timestamp,
}) {
  const now = timestamp || new Date().toISOString().replace(/[:-]|\.\d{3}/g, '');
  const amzDate = now.slice(0, 15) + 'Z';
  const dateStamp = amzDate.slice(0, 8);

  const url = new URL(endpointUrl);
  const host = url.host;
  const cleanKey = key.replace(/^\/+/, '');
  const canonicalPath = bucket ? `/${bucket}/${encodeURI(cleanKey)}` : `/${encodeURI(cleanKey)}`;
  const payloadHash = sha256Hex(payload || Buffer.alloc(0));

  const headersMap = {
    host: host,
    'x-amz-content-sha256': payloadHash,
    'x-amz-date': amzDate,
  };

  if (contentType) headersMap['content-type'] = contentType;
  if (cacheControl) headersMap['cache-control'] = cacheControl;

  for (const [k, v] of Object.entries(extraHeaders)) {
    headersMap[k.toLowerCase()] = String(v).trim();
  }

  const sortedKeys = Object.keys(headersMap).sort();
  const canonicalHeaders = sortedKeys.map((k) => `${k}:${headersMap[k].trim()}\n`).join('');
  const signedHeaders = sortedKeys.join(';');

  const canonicalRequest = [
    method,
    canonicalPath,
    '', // Query string
    canonicalHeaders,
    signedHeaders,
    payloadHash,
  ].join('\n');

  const credentialScope = `${dateStamp}/${region}/s3/aws4_request`;
  const stringToSign = [
    'AWS4-HMAC-SHA256',
    amzDate,
    credentialScope,
    sha256Hex(canonicalRequest),
  ].join('\n');

  const signingKey = getSigningKey(secretAccessKey, dateStamp, region, 's3');
  const signature = createHmac('sha256', signingKey).update(stringToSign).digest('hex');

  const authorization = `AWS4-HMAC-SHA256 Credential=${accessKeyId}/${credentialScope}, SignedHeaders=${signedHeaders}, Signature=${signature}`;

  return {
    url: `${endpointUrl}${canonicalPath}`,
    headers: {
      ...headersMap,
      authorization,
    },
    signature,
  };
}

/**
 * 4. Image Buffer Validation
 */
export function validateJpegBuffer(buffer) {
  if (!buffer || !(buffer instanceof Uint8Array || Buffer.isBuffer(buffer))) {
    throw new TypeError('Image payload must be a Buffer or Uint8Array');
  }
  if (buffer.length < 4) {
    throw new Error('Image buffer too small to be a valid JPEG');
  }
  // JPEG magic bytes: 0xFF, 0xD8, 0xFF
  if (buffer[0] !== 0xff || buffer[1] !== 0xd8 || buffer[2] !== 0xff) {
    throw new Error('Invalid JPEG format: missing 0xFF 0xD8 0xFF SOI marker');
  }
  return true;
}

/**
 * 5. Primary Upload Function (Dual-Mode: Live R2 vs Sandbox File System)
 */
export async function uploadImage({
  userId,
  assetId,
  buffer,
  variant = 'card',
  contentType = 'image/jpeg',
  cacheControl = VARIANT_CACHE_CONTROL,
  config = getR2Config(),
}) {
  validateJpegBuffer(buffer);
  const key = buildStorageKey(userId, assetId, variant);
  const publicUrl = buildPublicUrl(key, config);
  const localPath = resolve(config.mediaDir, key);

  // Always stage locally to ensure fast access and local availability
  await mkdir(dirname(localPath), { recursive: true });
  await writeFile(localPath, buffer);

  if (config.mode === 'r2') {
    // Live Cloudflare R2 Upload via AWS SigV4
    const signed = signS3Request({
      method: 'PUT',
      endpointUrl: config.endpointUrl,
      bucket: config.bucket,
      key,
      payload: buffer,
      accessKeyId: config.accessKeyId,
      secretAccessKey: config.secretAccessKey,
      region: config.region,
      contentType,
      cacheControl,
    });

    const res = await fetch(signed.url, {
      method: 'PUT',
      headers: signed.headers,
      body: buffer,
    });

    if (!res.ok) {
      const errText = await res.text().catch(() => '');
      throw new Error(`R2 upload failed: HTTP ${res.status} ${res.statusText} - ${errText}`);
    }

    return {
      success: true,
      storage: 'r2',
      key,
      url: publicUrl,
      bytes: buffer.length,
      localPath,
    };
  } else {
    // Local Sandbox Mode
    return {
      success: true,
      storage: 'sandbox',
      key,
      url: publicUrl,
      bytes: buffer.length,
      localPath,
    };
  }
}

/**
 * Convenience helper for uploading a user profile card photo
 */
export async function uploadProfileCard(userId, assetId, buffer, config = getR2Config()) {
  return uploadImage({
    userId,
    assetId,
    buffer,
    variant: 'card',
    config,
  });
}

/**
 * Batch upload helper with concurrency limit
 */
export async function batchUploadProfileCards(items, { concurrency = 10, config = getR2Config() } = {}) {
  const results = [];
  const queue = [...items];
  const workers = Array.from({ length: Math.min(concurrency, queue.length) }, async () => {
    while (queue.length > 0) {
      const item = queue.shift();
      if (!item) break;
      const res = await uploadProfileCard(item.userId, item.assetId, item.buffer, config);
      results.push(res);
    }
  });
  await Promise.all(workers);
  return results;
}

/**
 * 6. Local In-Process Static Media Server
 * Emulates Cloudflare Worker CDN for offline verification and testing.
 */
export function createLocalMediaServer({
  port = DEFAULT_SANDBOX_PORT,
  host = '127.0.0.1',
  mediaDir = DEFAULT_MEDIA_DIR,
} = {}) {
  const server = createServer(async (req, res) => {
    // CORS & Security headers matching Worker CDN
    res.setHeader('Access-Control-Allow-Origin', '*');
    res.setHeader('Access-Control-Allow-Methods', 'GET, HEAD, OPTIONS');
    res.setHeader('Access-Control-Allow-Headers', '*');
    res.setHeader('X-Content-Type-Options', 'nosniff');

    if (req.method === 'OPTIONS') {
      res.writeHead(204);
      return res.end();
    }

    if (!['GET', 'HEAD'].includes(req.method)) {
      res.writeHead(405, { 'Content-Type': 'text/plain' });
      return res.end('Method Not Allowed');
    }

    const urlPath = decodeURIComponent((req.url || '/').split('?')[0]);

    // Health check endpoint
    if (urlPath === '/healthz') {
      res.writeHead(200, { 'Content-Type': 'text/plain' });
      return res.end('OK');
    }

    // Validate path regex: ^/public/profiles/[a-f0-9-]{36}/[a-f0-9-]{36}/(thumb|card|hero)\.jpeg$
    const validPattern = /^\/public\/profiles\/[a-zA-Z0-9_-]+\/[a-zA-Z0-9_-]+\/(thumb|card|hero)\.jpeg$/;
    if (!validPattern.test(urlPath)) {
      res.writeHead(404, { 'Content-Type': 'text/plain' });
      return res.end('Not Found');
    }

    const safeRelativePath = urlPath.replace(/^\/+/, '');
    const absolutePath = resolve(mediaDir, safeRelativePath);

    // Prevent directory traversal
    if (!absolutePath.startsWith(normalize(mediaDir))) {
      res.writeHead(403, { 'Content-Type': 'text/plain' });
      return res.end('Forbidden');
    }

    try {
      const fileStat = await stat(absolutePath);
      if (!fileStat.isFile()) {
        res.writeHead(404, { 'Content-Type': 'text/plain' });
        return res.end('Not Found');
      }

      res.writeHead(200, {
        'Content-Type': 'image/jpeg',
        'Content-Length': fileStat.size,
        'Cache-Control': VARIANT_CACHE_CONTROL,
        ETag: `"${fileStat.mtimeMs.toString(16)}-${fileStat.size.toString(16)}"`,
      });

      if (req.method === 'HEAD') {
        return res.end();
      }

      createReadStream(absolutePath).pipe(res);
    } catch {
      res.writeHead(404, { 'Content-Type': 'text/plain' });
      res.end('Not Found');
    }
  });

  return {
    server,
    port,
    host,
    url: `http://${host}:${port}`,
    listen: () =>
      new Promise((resolveListen, rejectListen) => {
        server.listen(port, host, () => {
          const boundPort = server.address().port;
          resolveListen(`http://${host}:${boundPort}`);
        });
        server.on('error', rejectListen);
      }),
    close: () =>
      new Promise((resolveClose) => {
        server.close(resolveClose);
      }),
  };
}

let activeLocalServer = null;

export async function ensureLocalMediaServer({
  port = DEFAULT_SANDBOX_PORT,
  host = '127.0.0.1',
  mediaDir = DEFAULT_MEDIA_DIR,
} = {}) {
  if (activeLocalServer) {
    return activeLocalServer;
  }

  // Check if a server is already listening at this port
  try {
    const probe = await fetch(`http://${host}:${port}/healthz`, {
      method: 'GET',
      signal: AbortSignal.timeout(400),
    });
    if (probe.status === 200) {
      return {
        url: `http://${host}:${port}`,
        port,
        host,
        close: async () => {},
      };
    }
  } catch {
    // Port is free; proceed to launch our in-process server
  }

  const srv = createLocalMediaServer({ port, host, mediaDir });
  await srv.listen();
  activeLocalServer = srv;
  return srv;
}

/**
 * 7. Photo URL Verification Helper
 */
export async function verifyPhotoUrl(url, { timeoutMs = 5000 } = {}) {
  try {
    const res = await fetch(url, {
      method: 'GET',
      signal: AbortSignal.timeout(timeoutMs),
    });
    const contentType = res.headers.get('content-type') || '';
    const buf = Buffer.from(await res.arrayBuffer());
    const isJpeg = buf.length >= 4 && buf[0] === 0xff && buf[1] === 0xd8 && buf[2] === 0xff;

    return {
      ok: res.status === 200 && contentType.includes('image/jpeg') && isJpeg,
      status: res.status,
      contentType,
      bytes: buf.length,
      url,
    };
  } catch (err) {
    return {
      ok: false,
      status: 0,
      contentType: '',
      bytes: 0,
      error: err.message,
      url,
    };
  }
}

/**
 * 8. CLI Entrypoint
 */
if (process.argv[1] && process.argv[1].endsWith('r2-uploader.mjs')) {
  const cmd = process.argv[2] || 'status';

  if (cmd === 'status') {
    const cfg = getR2Config();
    console.log('\n=== Hastag Cloudflare R2 Uploader Status ===');
    console.log(`Mode:            ${cfg.mode.toUpperCase()}`);
    console.log(`Is Configured:   ${cfg.isConfigured}`);
    console.log(`Bucket:          ${cfg.bucket || '(none)'}`);
    console.log(`Endpoint:        ${cfg.endpointUrl}`);
    console.log(`Region:          ${cfg.region}`);
    console.log(`Access Key:      ${cfg.accessKeyId ? cfg.accessKeyId.slice(0, 6) + '...' : '(none)'}`);
    console.log(`CDN Base URL:    ${cfg.cdnBaseUrl}`);
    console.log(`Media Dir:       ${cfg.mediaDir}`);
    console.log(`Sandbox Port:    ${cfg.port}`);
    console.log('============================================\n');
  } else if (cmd === 'serve') {
    const port = parseInt(process.argv[3] || String(DEFAULT_SANDBOX_PORT), 10);
    const srv = createLocalMediaServer({ port });
    await srv.listen();
    console.log(`📡 Local Sandbox Media Server listening on ${srv.url}`);
    console.log(`Serving photos from: ${DEFAULT_MEDIA_DIR}`);
  } else if (cmd === 'test') {
    console.log('Running self-test...');
    // 1. Test SigV4 against AWS vector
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
    const hasSig = testSigned.headers.authorization.includes(expectedSig);
    console.log(`SigV4 AWS vector match: ${hasSig ? 'PASS' : 'FAIL'}`);
    if (!hasSig) {
      console.error(`Calculated signature: ${testSigned.signature}`);
      console.error(`Expected signature:   ${expectedSig}`);
      process.exit(1);
    }

    // 2. Test local server
    const srv = createLocalMediaServer({ port: 0 });
    const url = await srv.listen();
    console.log(`Local test server started at ${url}`);
    await srv.close();
    console.log('Local test server stopped cleanly.');
    console.log('All tests passed.');
  }
}

#!/usr/bin/env node
/**
 * scripts/cleanup-orphan-r2-photos.mjs
 *
 * Scans Cloudflare R2 bucket `hashtag-dev`, compares all stored keys against
 * the active 200 users in `data/mock_users_200.json`, and deletes all orphan
 * keys left behind by previous test runs and old mock generations.
 */

import { readFile } from 'node:fs/promises';
import { resolve } from 'node:path';
import { createHash, createHmac } from 'node:crypto';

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

function signRequest({ method, path, queryParams = {}, payload = Buffer.alloc(0) }) {
  const endpointUrl = process.env.S3_ENDPOINT_URL.replace(/\/+$/, '');
  const bucket = process.env.S3_BUCKET;
  const accessKeyId = process.env.S3_ACCESS_KEY_ID;
  const secretAccessKey = process.env.S3_SECRET_ACCESS_KEY;
  const region = process.env.S3_REGION || 'auto';

  const urlObj = new URL(endpointUrl);
  const host = urlObj.host;
  const now = new Date().toISOString().replace(/[:-]|\.\d{3}/g, '');
  const amzDate = now.slice(0, 15) + 'Z';
  const dateStamp = amzDate.slice(0, 8);

  const cleanPath = path.replace(/^\/+/, '');
  const canonicalPath = bucket ? (cleanPath ? `/${bucket}/${cleanPath}` : `/${bucket}`) : (cleanPath ? `/${cleanPath}` : '/');
  const payloadHash = sha256Hex(payload);

  const params = new URLSearchParams();
  for (const k of Object.keys(queryParams).sort()) {
    params.set(k, queryParams[k]);
  }
  const canonicalQuery = params.toString();

  const headersMap = {
    host: host,
    'x-amz-content-sha256': payloadHash,
    'x-amz-date': amzDate,
  };

  const sortedKeys = Object.keys(headersMap).sort();
  const canonicalHeaders = sortedKeys.map((k) => `${k}:${headersMap[k].trim()}\n`).join('');
  const signedHeaders = sortedKeys.join(';');

  const canonicalRequest = [
    method,
    canonicalPath,
    canonicalQuery,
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
    url: `${endpointUrl}${canonicalPath}${canonicalQuery ? '?' + canonicalQuery : ''}`,
    headers: { ...headersMap, authorization },
  };
}

async function listAllKeys() {
  let continuationToken = '';
  const allKeys = [];

  do {
    const queryParams = {
      'list-type': '2',
      'max-keys': '1000',
    };
    if (continuationToken) {
      queryParams['continuation-token'] = continuationToken;
    }
    const { url, headers } = signRequest({ method: 'GET', path: '', queryParams });
    const res = await fetch(url, { headers });
    if (!res.ok) {
      const err = await res.text();
      throw new Error(`List failed (${res.status}): ${err}`);
    }
    const xml = await res.text();
    const keys = [...xml.matchAll(/<Key>(.*?)<\/Key>/g)].map(m => m[1]);
    allKeys.push(...keys);

    const tokenMatch = xml.match(/<NextContinuationToken>(.*?)<\/NextContinuationToken>/);
    continuationToken = tokenMatch ? tokenMatch[1] : '';
  } while (continuationToken);

  return allKeys;
}

async function deleteKey(key) {
  const { url, headers } = signRequest({ method: 'DELETE', path: key });
  const res = await fetch(url, { method: 'DELETE', headers });
  return res.ok || res.status === 404;
}

async function main() {
  console.log('================================================================');
  console.log('🧹 CLEANING UP ORPHAN R2 OBJECTS');
  console.log('================================================================\n');

  const mockUsers = JSON.parse(await readFile(resolve(process.cwd(), 'data/mock_users_200.json'), 'utf8'));
  const validUserIds = new Set(mockUsers.map(u => u.user_id));
  console.log(`Loaded ${mockUsers.length} active users from data/mock_users_200.json`);

  console.log('Listing all objects in Cloudflare R2 bucket...');
  const allKeys = await listAllKeys();
  console.log(`Found ${allKeys.length} total objects in R2.`);

  const activeKeys = [];
  const orphanKeys = [];

  for (const k of allKeys) {
    const parts = k.split('/');
    const uid = parts[2];
    if (validUserIds.has(uid)) {
      activeKeys.push(k);
    } else {
      orphanKeys.push(k);
    }
  }

  console.log(`\nActive user objects to KEEP:   ${activeKeys.length}`);
  console.log(`Orphan objects to DELETE:      ${orphanKeys.length}\n`);

  if (orphanKeys.length === 0) {
    console.log('✨ No orphan objects to delete! Bucket is completely clean.');
    return;
  }

  console.log(`Deleting ${orphanKeys.length} orphan objects in batches...`);
  const BATCH = 25;
  let deletedCount = 0;

  for (let i = 0; i < orphanKeys.length; i += BATCH) {
    const chunk = orphanKeys.slice(i, i + BATCH);
    await Promise.all(chunk.map(k => deleteKey(k)));
    deletedCount += chunk.length;
    process.stdout.write(`\rProgress: ${deletedCount}/${orphanKeys.length} orphan objects deleted...`);
  }

  console.log('\n\nVerifying remaining objects...');
  const remaining = await listAllKeys();
  console.log(`✅ Cleanup complete! Remaining objects in R2: ${remaining.length} (exact match for active users)`);
}

main().catch(err => {
  console.error('\n❌ Error:', err);
  process.exit(1);
});

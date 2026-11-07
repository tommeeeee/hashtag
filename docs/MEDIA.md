# Profile photos (R2 direct upload)

Implemented flow: authenticated upload intent reserves a slot → client PUTs directly to
R2 using a 5-minute presigned URL → authenticated finalize checks object size and magic
bytes → database-backed worker leases and processes the image → three JPEG derivatives
(400/1080/1600px maximum edge) become visible. Original metadata is removed by re-encoding;
originals are deleted. At most five pending/processing/ready slots per user are accepted.

## Configuration to fill in

Create a **private** R2 bucket, disable r2.dev and bucket custom-domain public access.
Create bucket-scoped Object Read & Write API credentials. Backend variables:

```dotenv
APP_ENV=production
S3_ENDPOINT_URL=https://YOUR_ACCOUNT_ID.r2.cloudflarestorage.com
S3_REGION=auto
S3_BUCKET=hastag-media
S3_ACCESS_KEY_ID=YOUR_ACCESS_KEY
S3_SECRET_ACCESS_KEY=YOUR_SECRET
MEDIA_CDN_BASE_URL=https://YOUR_MEDIA_WORKER_DOMAIN
```

Do not put credentials in Expo/client environment variables. Production boot fails if
storage is missing/unreachable. The API also requires its existing DB/provider settings.

Deploy `infra/media-cdn/worker.mjs` using `wrangler.jsonc` after setting your bucket name;
set a Worker custom domain. The workers.dev address can be used for a preview, but the
Cache API only provides edge caching on a custom domain. This Worker only serves the
exact `public/profiles/{user UUID}/{asset UUID}/{thumb|card|hero}.jpeg` paths. It returns
404 for upload originals. Point MEDIA_CDN_BASE_URL at that Worker origin, without a path.
Publishing the bucket itself would expose originals; do not enable bucket-wide access.

Add browser CORS rules to R2 using `infra/media-cdn/cors.json`; add the deployed frontend
origin and any LAN dev origin to AllowedOrigins. Presigned PUT uses the R2 S3 endpoint,
while viewing uses the Worker URL. Keep API CORS_ORIGINS configured separately.

Set an R2 lifecycle rule to expire **uploads/** objects after one day as a cleanup safety
net for uploads abandoned or re-created before a presigned PUT link expires. Do not apply
this rule to public/. Deletion frees a slot immediately; published URLs already cached by
browsers/CDNs may remain accessible until cache expiration. Content moderation is not yet
implemented; re-encoding validates image content but does not moderate it.

References: [R2 presigned URLs](https://developers.cloudflare.com/r2/api/s3/presigned-urls/),
[R2 CORS](https://developers.cloudflare.com/r2/buckets/cors/).

## Local development and verification

Without S3_BUCKET, local development uses an authenticated in-process sandbox. No R2
configuration is needed. Files are transient (DB metadata survives); use real R2 or MinIO
for persistent local media. Sandbox images use the API origin set in EXPO_PUBLIC_API_URL,
including Android emulator and physical-device LAN addresses.

For persistent local S3 testing, run `docker compose -f infra/compose.media.yaml up -d`.
Use endpoint http://127.0.0.1:9000, region us-east-1, bucket hastag-media, access key
hastag_dev, secret hastag_dev_pass, CDN base http://127.0.0.1:9000/hastag-media.
The initialization job grants anonymous download only to public/; uploads/ stays private.
Physical devices need your LAN IP for both S3_ENDPOINT_URL and MEDIA_CDN_BASE_URL.

```sh
cargo test --manifest-path backend/Cargo.toml
npm run typecheck
npm --prefix mobile run export:web
```

Worker jobs persist in media_assets with processing status. A two-minute lease recovers
interrupted/transient failures and a three-attempt budget releases failed slots. The database
is the authoritative queue, so no Kafka consumer or broker is required for photos. Existing
Kafka integrations remain independent. The worker runs inside the API process and polls every
2 seconds, one job at a time per process. Configure scaling/concurrency if upload volume grows.

API routes: GET/POST /v1/profile/photos (POST body files: [{content_type, bytes}]),
POST /v1/profile/photos/{id}/finalize, DELETE /v1/profile/photos/{id},
PUT /v1/profile/photos/order (body ids: [...]), GET /v1/profiles/{id}/photos.
All metadata routes require a bearer token; viewing is denied for blocked pairs.
Image uploads support JPEG/PNG/WebP up to 12 MiB and 50 million decoded pixels; HEIC
requires conversion. Verify native iOS/Android picker behavior and a real signed R2 PUT
with your credentials before release; deterministic local tests cannot verify that setup.

## Validation from this implementation

- TypeScript typecheck and Expo web export pass.
- All photo domain/use-case/storage/image/SigV4 unit tests pass, including concurrent slot
  reservation, lease recovery, metadata removal/orientation, and the published AWS signing vector.
- `cargo test --test media_flow` passes: complete authenticated upload, background processing,
  public derivatives, original denial, ownership checks, quota, deletion and slot reuse.
- `cargo test --test two_prompt_flow` passes (4 tests).
- `node --test infra/media-cdn/worker.test.mjs` passes (2 tests).
- `node scripts/verify-media-browser.mjs` passes against an isolated demo API and web export:
  actual picker uploads five files, renders them, reorders, deletes, restores a slot; screenshots
  are in `artifacts/media/`. Set MEDIA_TEST_API and MEDIA_TEST_WEB to your test servers.

The full inherited suite is not green: the challenger stress tests reference removed persona
fields/types, one existing library persona normalization test fails (146 pass, 1 fail), and
four legacy api_flow OTP tests expect OTP records in the repository although the current
composition uses the OTP port. Those unrelated behaviors were not rewritten for this feature.
Real R2 credentials, iOS/Android devices and persistent MinIO were not validated. A local
MinIO image pull stalled and was stopped; its Compose configuration passes validation.

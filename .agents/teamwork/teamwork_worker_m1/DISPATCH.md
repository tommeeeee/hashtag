# DISPATCH: Milestone 1 Implementation Worker

## Objective
Implement the complete Public Scraping & Cloudflare R2 Photo Pipeline for Milestone 1:
1. `scripts/lib/scraper.mjs`:
   - Scrape 200 distinct user profiles from RandomUser.me partitioned into 100 men (`men/0..99.jpg`) and 100 women (`women/0..99.jpg`) to guarantee 100% photo uniqueness.
   - Concurrently download all 200 distinct portrait images with retry/backoff.
   - Save local files to `data/media/public/profiles/{user_id}/{asset_id}/card.jpeg` matching Cloudflare Worker CDN regex `^public\/profiles\/[a-f0-9-]{36}\/[a-f0-9-]{36}\/(thumb|card|hero)\.jpeg$`.
   - Validate JPEG magic bytes (`0xFF 0xD8 0xFF`), APP0/JFIF, and EOI terminal marker (`0xFF 0xD9`).
   - Disambiguate the 17 upstream identical image pairs if needed by embedding user UUID in a non-destructive JPEG COM marker (`0xFF 0xFE`) so that all 200 image buffers have 100% distinct SHA-256 hashes.
2. `scripts/lib/r2-uploader.mjs`:
   - Zero-dependency AWS SigV4 S3/R2 uploader using native Node.js v24 `node:crypto` and `fetch`.
   - Dual-mode operation:
     - Live Mode (when `S3_BUCKET`, `S3_ACCESS_KEY_ID`, `S3_SECRET_ACCESS_KEY` are set): uploads to Cloudflare R2 with key `public/profiles/{user_id}/{asset_id}/card.jpeg` and attaches `https://${MEDIA_CDN_BASE_URL}/public/profiles/{user_id}/{asset_id}/card.jpeg`.
     - Sandbox Mode (when credentials unset): stores in `data/media/public/profiles/{user_id}/{asset_id}/card.jpeg`, returns local media URL, and exports `ensureLocalMediaServer()` / `createLocalMediaServer()` running an ephemeral HTTP server that returns HTTP 200 and `image/jpeg` for local testing and verification.
3. `scripts/tests/test_m1_photos.mjs`:
   - Native Node.js `node:test` and `node:assert/strict` test suite.
   - Tests:
     - 200 distinct user demographic profiles (100 men, 100 women).
     - 200 distinct image files saved to `data/media/public/profiles/{user_id}/{asset_id}/card.jpeg`.
     - Binary JPEG validation: SOI `0xFF 0xD8 0xFF`, EOI `0xFF 0xD9`, size > 1 KB, square aspect ratio.
     - Dual-mode HTTP reachability: all 200 photo URLs return HTTP status 200 OK with `Content-Type: image/jpeg`.
4. Run tests:
   - Execute `node --test scripts/tests/test_m1_photos.mjs` and verify all tests pass with exit code 0.

## Exclusive Write Boundaries
- `scripts/lib/scraper.mjs`
- `scripts/lib/r2-uploader.mjs`
- `scripts/tests/test_m1_photos.mjs`
- `data/media/`
- `package.json` (optional script entry)

## Mandatory Inputs & Reports to Read First
- `/Users/nammon/Documents/ChatGPT/New project/hastag/.agents/teamwork/ORIGINAL_REQUEST.md`
- `/Users/nammon/Documents/ChatGPT/New project/hastag/.agents/teamwork/PROJECT.md`
- `/Users/nammon/Documents/ChatGPT/New project/hastag/.agents/teamwork/teamwork_explorer_m1_1/m1_scraper_analysis.md`
- `/Users/nammon/Documents/ChatGPT/New project/hastag/.agents/teamwork/teamwork_explorer_m1_1/handoff.md`
- `/Users/nammon/Documents/ChatGPT/New project/hastag/.agents/teamwork/teamwork_explorer_m1_2/m1_r2_analysis.md`
- `/Users/nammon/Documents/ChatGPT/New project/hastag/.agents/teamwork/teamwork_explorer_m1_2/handoff.md`
- `/Users/nammon/Documents/ChatGPT/New project/hastag/.agents/teamwork/teamwork_explorer_m1_3/m1_verification_analysis.md`
- `/Users/nammon/Documents/ChatGPT/New project/hastag/.agents/teamwork/teamwork_explorer_m1_3/handoff.md`

## Mandatory Integrity Warning
DO NOT CHEAT. All implementations must be genuine. DO NOT hardcode test results, create dummy/facade implementations, or circumvent the intended task. A teamwork_auditor will independently verify your work. Integrity violations WILL be detected and your work WILL be rejected.

## Working Directory
`/Users/nammon/Documents/ChatGPT/New project/hastag/.agents/teamwork/teamwork_worker_m1`

## Deliverables
Implement files, run the test suite to verify 100% passing tests, and write `handoff.md` documenting build/test commands, outputs, and verification.


## 2026-11-07T10:04:31Z
You are assigned as the Milestone 1 Implementation Worker.

Your working directory is:
/Users/nammon/Documents/ChatGPT/New project/hastag/.agents/teamwork/teamwork_worker_m1

MANDATORY FIRST STEP:
Read the authoritative request file at:
/Users/nammon/Documents/ChatGPT/New project/hastag/.agents/teamwork/ORIGINAL_REQUEST.md
Also read your assignment instructions in:
/Users/nammon/Documents/ChatGPT/New project/hastag/.agents/teamwork/teamwork_worker_m1/DISPATCH.md
And the global project scope in:
/Users/nammon/Documents/ChatGPT/New project/hastag/.agents/teamwork/PROJECT.md

MANDATORY INTEGRITY WARNING:
DO NOT CHEAT. All implementations must be genuine. DO NOT hardcode test results, create dummy/facade implementations, or circumvent the intended task. A teamwork_auditor will independently verify your work. Integrity violations WILL be detected and your work WILL be rejected.

Your Task:
Implement the complete Public Scraping & Cloudflare R2 Photo Pipeline for Milestone 1:
1. `scripts/lib/scraper.mjs`:
   - Scrape 200 distinct user profiles from RandomUser.me partitioned into 100 men (`men/0..99.jpg`) and 100 women (`women/0..99.jpg`) to guarantee 100% photo uniqueness.
   - Concurrently download all 200 distinct portrait images with retry/backoff.
   - Save local files to `data/media/public/profiles/{user_id}/{asset_id}/card.jpeg` matching Cloudflare Worker CDN regex `^public\/profiles\/[a-f0-9-]{36}\/[a-f0-9-]{36}\/(thumb|card|hero)\.jpeg$`.
   - Validate JPEG magic bytes (`0xFF 0xD8 0xFF`), APP0/JFIF, and EOI terminal marker (`0xFF 0xD9`).
   - Disambiguate the 17 upstream identical image pairs if needed by embedding user UUID in a non-destructive JPEG COM marker (`0xFF 0xFE`) so that all 200 image buffers have 100% distinct SHA-256 hashes.
2. `scripts/lib/r2-uploader.mjs`:
   - Zero-dependency AWS SigV4 S3/R2 uploader using native Node.js v24 `node:crypto` and `fetch`.
   - Dual-mode operation:
     - Live Mode (when `S3_BUCKET`, `S3_ACCESS_KEY_ID`, `S3_SECRET_ACCESS_KEY` are set): uploads to Cloudflare R2 with key `public/profiles/{user_id}/{asset_id}/card.jpeg` and attaches `https://${MEDIA_CDN_BASE_URL}/public/profiles/{user_id}/{asset_id}/card.jpeg`.
     - Sandbox Mode (when credentials unset): stores in `data/media/public/profiles/{user_id}/{asset_id}/card.jpeg`, returns local media URL, and exports `ensureLocalMediaServer()` / `createLocalMediaServer()` running an ephemeral HTTP server that returns HTTP 200 and `image/jpeg` for local testing and verification.
3. `scripts/tests/test_m1_photos.mjs`:
   - Native Node.js `node:test` and `node:assert/strict` test suite.
   - Tests:
     - 200 distinct user demographic profiles (100 men, 100 women).
     - 200 distinct image files saved to `data/media/public/profiles/{user_id}/{asset_id}/card.jpeg`.
     - Binary JPEG validation: SOI `0xFF 0xD8 0xFF`, EOI `0xFF 0xD9`, size > 1 KB, square aspect ratio.
     - Dual-mode HTTP reachability: all 200 photo URLs return HTTP status 200 OK with `Content-Type: image/jpeg`.
4. Run tests:
   - Execute `node --test scripts/tests/test_m1_photos.mjs` and verify all tests pass with exit code 0.

Deliverables:
Implement the files, run tests, verify passing, and write `handoff.md` in your working directory.
When complete, send a message to the orchestrator notifying completion with the path to your handoff report.

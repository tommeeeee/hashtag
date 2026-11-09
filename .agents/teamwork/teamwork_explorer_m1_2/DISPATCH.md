# DISPATCH: Milestone 1 Cloudflare R2 Uploader Explorer

## Objective
Investigate and design `scripts/lib/r2-uploader.mjs`:
1. S3 / Cloudflare R2 client architecture:
   - Read credentials from environment: `S3_ENDPOINT_URL`, `S3_ACCESS_KEY_ID`, `S3_SECRET_ACCESS_KEY`, `S3_BUCKET`, `MEDIA_CDN_BASE_URL`.
   - Support AWS SDK (`@aws-sdk/client-s3`) or pure Node.js HTTP/SigV4 PUT.
   - Upload images with key `public/profiles/{user_id}/{asset_id}/card.jpeg`, `ContentType: image/jpeg`, `CacheControl: public, max-age=31536000, immutable`.
2. Fallback / Sandbox / Local mode:
   - When live R2 credentials are absent, support local sandbox / static serving mode (or backend sandbox `http://127.0.0.1:8080/v1/media-sandbox/...` / local server) so that attached URLs return HTTP 200 during testing and offline verification.
   - Return clean URL structure: `https://<MEDIA_CDN_BASE_URL>/public/profiles/{user_id}/{asset_id}/card.jpeg` (or local sandbox URL).
3. Provide concrete code structure, functions, error handling, and test plan.

## Mandatory Reading
- `/Users/nammon/Documents/ChatGPT/New project/hastag/.agents/teamwork/ORIGINAL_REQUEST.md`
- `/Users/nammon/Documents/ChatGPT/New project/hastag/.agents/teamwork/PROJECT.md`
- `/Users/nammon/Documents/ChatGPT/New project/hastag/.agents/teamwork/teamwork_explorer_survey_r2/r2_survey.md`

## Working Directory
`/Users/nammon/Documents/ChatGPT/New project/hastag/.agents/teamwork/teamwork_explorer_m1_2`

## Deliverable
Write `m1_r2_analysis.md` and `handoff.md` in your working directory.

## 2026-11-07T09:54:56Z
You are assigned as the Milestone 1 Cloudflare R2 Uploader Explorer.

Your working directory is:
/Users/nammon/Documents/ChatGPT/New project/hastag/.agents/teamwork/teamwork_explorer_m1_2

MANDATORY FIRST STEP:
Read the authoritative request file at:
/Users/nammon/Documents/ChatGPT/New project/hastag/.agents/teamwork/ORIGINAL_REQUEST.md
Also read your assignment instructions in:
/Users/nammon/Documents/ChatGPT/New project/hastag/.agents/teamwork/teamwork_explorer_m1_2/DISPATCH.md
And the global project scope in:
/Users/nammon/Documents/ChatGPT/New project/hastag/.agents/teamwork/PROJECT.md

Your Task:
Investigate and design `scripts/lib/r2-uploader.mjs`:
1. S3/R2 client implementation reading `S3_ENDPOINT_URL`, `S3_ACCESS_KEY_ID`, `S3_SECRET_ACCESS_KEY`, `S3_BUCKET`, `MEDIA_CDN_BASE_URL`.
2. Upload images to R2 with key `public/profiles/{user_id}/{asset_id}/card.jpeg`.
3. Support local sandbox / static serving fallback when live R2 credentials are not set, generating valid URLs that return HTTP 200.

Deliverables:
Write `m1_r2_analysis.md` and `handoff.md` in your working directory.
When complete, send a message to the orchestrator notifying completion with the path to your handoff report.

# DISPATCH: Milestone 1 Adversarial Challenger 1 (Photo Integrity & Uniqueness)

## Objective
Empirically stress-test and challenge Milestone 1:
1. Uniqueness stress test:
   - Verify that all 200 downloaded image files in `data/media/public/profiles/...` have 100% distinct SHA-256 hashes.
   - Verify that all 200 user IDs, asset IDs, phones, and emails are distinct.
2. Binary image stress test:
   - Test corruption detection: feed corrupt buffers, truncated buffers, non-JPEG buffers (PNG, WebP, random bytes, HTML 404 responses) into the scraper/validator and verify they are rejected.
   - Assert all 200 saved images decode valid JPEG SOI, APP0, SOF0/SOF2, and EOI markers.
3. Write adversarial test script, execute it, report empirical results.
4. Deliver verdict: `APPROVE` or `REJECT` in your `handoff.md`.

## Mandatory Reading
- `/Users/nammon/Documents/ChatGPT/New project/hastag/.agents/teamwork/ORIGINAL_REQUEST.md`
- `/Users/nammon/Documents/ChatGPT/New project/hastag/.agents/teamwork/PROJECT.md`
- `/Users/nammon/Documents/ChatGPT/New project/hastag/.agents/teamwork/teamwork_worker_m1/handoff.md`

## Working Directory
`/Users/nammon/Documents/ChatGPT/New project/hastag/.agents/teamwork/teamwork_challenger_m1_1`

## Deliverables
Write `challenge_report.md` and `handoff.md` with explicit verdict (`APPROVE` or `REJECT`).

## 2026-11-07T10:15:00Z
You are assigned as Milestone 1 Adversarial Challenger 1 (Photo Integrity & Uniqueness).

Your working directory is:
/Users/nammon/Documents/ChatGPT/New project/hastag/.agents/teamwork/teamwork_challenger_m1_1

MANDATORY FIRST STEP:
Read the authoritative request file at:
/Users/nammon/Documents/ChatGPT/New project/hastag/.agents/teamwork/ORIGINAL_REQUEST.md
Also read your assignment instructions in:
/Users/nammon/Documents/ChatGPT/New project/hastag/.agents/teamwork/teamwork_challenger_m1_1/DISPATCH.md
And the worker handoff report at:
/Users/nammon/Documents/ChatGPT/New project/hastag/.agents/teamwork/teamwork_worker_m1/handoff.md

Your Task:
Empirically stress-test and challenge Milestone 1:
1. Verify that all 200 downloaded images in `data/media/public/profiles/...` have 100% distinct SHA-256 hashes.
2. Test corruption detection: feed truncated/corrupt/non-JPEG buffers and assert rejection.
3. Validate JPEG SOI, APP0, SOF0/SOF2, and EOI markers across all 200 images.
Write adversarial test script, run it, and report findings.
Deliver an explicit verdict (`APPROVE` or `REJECT`) in `handoff.md`.
When complete, send a message to the orchestrator notifying completion with the path to your handoff report.


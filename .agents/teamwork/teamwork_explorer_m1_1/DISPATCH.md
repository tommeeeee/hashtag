# DISPATCH: Milestone 1 Scraper Implementation Explorer

## Objective
Investigate and design the implementation of `scripts/lib/scraper.mjs`:
1. Implement scraping from RandomUser.me API:
   - Deterministic partition: 100 men (`men/0..99.jpg`) and 100 women (`women/0..99.jpg`) to guarantee 100% photo uniqueness across all 200 users without collisions.
   - Extract raw demographic fields from RandomUser.me (name, gender, age, birth date, email, phone, location/coordinates, nat).
2. Image download and local persistence:
   - Download the 200 distinct JPEG portraits concurrently with error handling and retry.
   - Save local files under `data/media/public/profiles/{user_id}/{asset_id}/card.jpeg`.
   - Validate image headers (JFIF / JPEG magic bytes).
3. Provide concrete code structure, function signatures, dependencies, and test commands.

## Mandatory Reading
- `/Users/nammon/Documents/ChatGPT/New project/hastag/.agents/teamwork/ORIGINAL_REQUEST.md`
- `/Users/nammon/Documents/ChatGPT/New project/hastag/.agents/teamwork/PROJECT.md`
- `/Users/nammon/Documents/ChatGPT/New project/hastag/.agents/teamwork/teamwork_explorer_survey_sources/sources_survey.md`

## Working Directory
`/Users/nammon/Documents/ChatGPT/New project/hastag/.agents/teamwork/teamwork_explorer_m1_1`

## Deliverable
Write `m1_scraper_analysis.md` and `handoff.md` in your working directory.


## 2026-11-07T09:54:49Z
Sender: 6166a00a-b235-4134-ac5c-28403910fcc8
Priority: MESSAGE_PRIORITY_HIGH
Content:
You are assigned as the Milestone 1 Scraper Implementation Explorer.

Your working directory is:
/Users/nammon/Documents/ChatGPT/New project/hastag/.agents/teamwork/teamwork_explorer_m1_1

MANDATORY FIRST STEP:
Read the authoritative request file at:
/Users/nammon/Documents/ChatGPT/New project/hastag/.agents/teamwork/ORIGINAL_REQUEST.md
Also read your assignment instructions in:
/Users/nammon/Documents/ChatGPT/New project/hastag/.agents/teamwork/teamwork_explorer_m1_1/DISPATCH.md
And the global project scope in:
/Users/nammon/Documents/ChatGPT/New project/hastag/.agents/teamwork/PROJECT.md

Your Task:
Investigate and design `scripts/lib/scraper.mjs`:
1. Scrape 200 distinct profiles from RandomUser.me API partitioned deterministically: 100 men (`men/0..99.jpg`) and 100 women (`women/0..99.jpg`) to guarantee 100% photo uniqueness.
2. Download portraits, persist locally under `data/media/public/profiles/{user_id}/{asset_id}/card.jpeg`, and validate JPEG bytes.
3. Provide implementation architecture, function specs, and error handling.

Deliverables:
Write `m1_scraper_analysis.md` and `handoff.md` in your working directory.
When complete, send a message to the orchestrator notifying completion with the path to your handoff report.

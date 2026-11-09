# DISPATCH: Milestone 2 Application Schema & Auth Linkage Explorer

## 2026-11-07T10:35:02Z
You are assigned as Milestone 2 Application Schema & Auth Linkage Explorer.

Your working directory is:
/Users/nammon/Documents/ChatGPT/New project/hastag/.agents/teamwork/teamwork_explorer_m2_3

MANDATORY FIRST STEP:
Read the authoritative request file at:
/Users/nammon/Documents/ChatGPT/New project/hastag/.agents/teamwork/ORIGINAL_REQUEST.md
Also read your assignment instructions in:
/Users/nammon/Documents/ChatGPT/New project/hastag/.agents/teamwork/teamwork_explorer_m2_3/DISPATCH.md
And the global project scope in:
/Users/nammon/Documents/ChatGPT/New project/hastag/.agents/teamwork/PROJECT.md

Your Task:
Investigate and design the complete application schema population in `scripts/lib/schema-builder.mjs`:
1. Auth & Login Swap Support:
   - Generate realistic, valid credentials: `user_id` (UUID v4), `phone` (E.164), `email` (unique), `password`, `password_hash` (Argon2id).
2. Full Profile Schema Population:
   - `display_name`, `status`, `education`, `birth_date` (YYYY-MM-DD, age 18-120), `gender`, `occupation`, `hobbies` (1-30 non-empty items), `preferences`, `country` (`"Thailand"`).
   - Attach Cloudflare R2 photos (`photos` array and `avatar_url`).
3. Notification & WebSocket Chat Readiness:
   - `notifications`: push token, notification settings.
   - `chat_profile`: online status, conversation enabled, last seen timestamp.
4. Schema Completeness:
   - Ensure ZERO nulls or undefined values on any required schema field across all 200 user records.

Deliverables:
Write `m2_auth_schema_analysis.md` and `handoff.md` in your working directory.
When complete, send a message to the orchestrator notifying completion with the path to your handoff report.

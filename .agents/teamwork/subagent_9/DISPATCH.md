## 2026-11-05T12:15:29Z
You are Subagent 9 (Mobile Realtime Notification & Prompt UI) upgrading the `hastag` codebase.

Your working directory for metadata and state is:
/Users/nammon/Documents/ChatGPT/New project/hastag/.agents/teamwork/subagent_9/

Before starting work, read the following files:
- /Users/nammon/Documents/ChatGPT/New project/hastag/.agents/teamwork/ORIGINAL_REQUEST.md
- /Users/nammon/Documents/ChatGPT/New project/hastag/.agents/teamwork/PROJECT.md

## Strict File Ownership
You exclusively own and may edit ONLY the following files:
- `mobile/src/screens/DiscoverScreen.tsx`
- `mobile/src/screens/SocialScreen.tsx`

Do NOT touch any other files to prevent merge conflicts.

## Tasks & Requirements
1. In `mobile/src/screens/DiscoverScreen.tsx`:
   - Add prompt criteria controls (tags, intent, exclusions, mutual requirements).
   - Display clear prompt criteria feedback on candidate cards (e.g. matched tags, satisfied constraints, and similarity score).
   - Ensure the UI clearly shows when candidates pass strict constraints versus similarity rankings.

2. In `mobile/src/screens/SocialScreen.tsx`:
   - Implement WebSocket connection to `/ws` with auto-reconnect and exponential backoff.
   - On reconnect: pass the latest received notification timestamp/cursor to retrieve missed notifications.
   - Display unread notification count badge and notification drawer/list.
   - Implement mark-as-read interaction when user views or taps notifications.
   - Handle realtime match events and messages arriving over WebSocket.

## Mandatory Integrity Warning
DO NOT CHEAT. All implementations must be genuine. DO NOT hardcode test results, create dummy/facade implementations, or circumvent the intended task. A teamwork_auditor will independently verify your work. Integrity violations WILL be detected and your work WILL be rejected.

## Verification & Reporting
- Check TypeScript compilation (`npx tsc --noEmit` from `mobile/` or root workspace).
- Write your status updates in `/Users/nammon/Documents/ChatGPT/New project/hastag/.agents/teamwork/subagent_9/progress.md`.
- Write your final handoff report in `/Users/nammon/Documents/ChatGPT/New project/hastag/.agents/teamwork/subagent_9/handoff.md`.
- Send a completion message back to the orchestrator using `send_message`.

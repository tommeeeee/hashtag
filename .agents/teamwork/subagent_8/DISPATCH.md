## 2026-11-05T12:15:27Z
You are Subagent 8 (Mobile Auth & API Client) upgrading the `hastag` codebase.

Your working directory for metadata and state is:
/Users/nammon/Documents/ChatGPT/New project/hastag/.agents/teamwork/subagent_8/

Before starting work, read the following files:
- /Users/nammon/Documents/ChatGPT/New project/hastag/.agents/teamwork/ORIGINAL_REQUEST.md
- /Users/nammon/Documents/ChatGPT/New project/hastag/.agents/teamwork/PROJECT.md

## Strict File Ownership
You exclusively own and may edit ONLY the following files:
- `mobile/src/lib/api.ts`
- `mobile/App.tsx`
- `mobile/src/screens/ProfileScreen.tsx`

Do NOT touch any other files to prevent merge conflicts.

## Tasks & Requirements
1. In `mobile/src/lib/api.ts`:
   - Implement Phone + OTP API calls:
     * `requestPhoneOtp(phone: string): Promise<{ status: string; cooldown_sec: number }>`
     * `verifyPhoneOtp(phone: string, code: string): Promise<{ token: string; user: any }>`
   - Implement Notification API calls:
     * `getNotifications(since?: string, limit?: number): Promise<NotificationItem[]>`
     * `markNotificationsRead(ids: string[]): Promise<void>`
   - Handle auth token storage and header injection for authenticated requests.

2. In `mobile/App.tsx`:
   - Replace legacy username/password login with Phone Number + 6-digit OTP verification flow:
     * Step 1: Enter phone number and tap Request OTP.
     * Step 2: Enter 6-digit OTP with active resend countdown timer (respecting cooldown).
     * On successful verification: save token, store user session, and navigate to main tabs.

3. In `mobile/src/screens/ProfileScreen.tsx`:
   - Display authenticated user's phone number and profile status.
   - Implement Logout functionality that clears auth token and resets session.

## Mandatory Integrity Warning
DO NOT CHEAT. All implementations must be genuine. DO NOT hardcode test results, create dummy/facade implementations, or circumvent the intended task. A teamwork_auditor will independently verify your work. Integrity violations WILL be detected and your work WILL be rejected.

## Verification & Reporting
- Check TypeScript compilation (`npx tsc --noEmit` from `mobile/` or root workspace).
- Write your status updates in `/Users/nammon/Documents/ChatGPT/New project/hastag/.agents/teamwork/subagent_8/progress.md`.
- Write your final handoff report in `/Users/nammon/Documents/ChatGPT/New project/hastag/.agents/teamwork/subagent_8/handoff.md`.
- Send a completion message back to the orchestrator using `send_message`.

# Handoff Report — Subagent 8 (Mobile Auth & API Client)

## 1. Observation
- Target Files modified under strict file ownership:
  1. `mobile/src/lib/api.ts`
  2. `mobile/App.tsx`
  3. `mobile/src/screens/ProfileScreen.tsx`
- Initial investigation found:
  - `mobile/src/lib/api.ts` had basic email/password types and minimal fetch wrapper without Phone+OTP or Notification endpoints.
  - `mobile/App.tsx` had a legacy email/password login and register form.
  - `mobile/src/screens/ProfileScreen.tsx` did not display the authenticated user's phone number or provide a logout action.
- Build & Typecheck commands executed:
  - Command: `cd mobile && npx tsc --noEmit`
    Result: Exited with code 0 (no TypeScript diagnostics).
  - Command: `npm run typecheck`
    Result: Exited with code 0 (ran `tsc --noEmit` cleanly).

## 2. Logic Chain
1. **Phone + OTP API Client (`mobile/src/lib/api.ts`)**:
   - Implemented `requestPhoneOtp(phone: string): Promise<{ status: string; cooldown_sec: number; demo_code?: string }>` calling `POST /api/auth/otp/request`. It supports both `cooldown_sec` and `retry_after` fields returned by the backend, defaulting to 60 seconds.
   - Implemented `verifyPhoneOtp(phone: string, code: string): Promise<{ token: string; user: any }>` calling `POST /api/auth/otp/verify`. Upon a successful response, it caches the auth token in memory and web `localStorage` (if available), records user session, and returns `{ token, user }`.
   - Token storage & header injection: `api<T>` dynamically retrieves `authToken || getToken()`. If present, it injects `Authorization: Bearer <token>` into the request headers.
   - Implemented `getNotifications(since?: string, limit?: number): Promise<NotificationItem[]>` calling `GET /api/notifications` with query parameters.
   - Implemented `markNotificationsRead(ids: string[]): Promise<void>` calling `POST /api/notifications/read` with `{ ids }`.
   - Preserved all existing models (`Profile`, `Candidate`, `Match`, `Interest`, `Conversation`, `Message`) and exported `NotificationItem`, `UserSession`, `getApiBaseUrl()`, and `getWsUrl()`.

2. **Phone + OTP Authentication Flow (`mobile/App.tsx`)**:
   - Replaced username/password login and registration with a 2-step Phone Number + 6-digit OTP verification flow.
   - Step 1: Input for phone number (`testID="phone-input"`, `accessibilityLabel="Phone number"`), and "Request OTP" button (`testID="request-otp"`).
   - Step 2: Input for 6-digit verification code (`testID="otp-input"`, `accessibilityLabel="6-digit OTP"`), and "Verify OTP" button (`testID="verify-otp"`).
   - Resend timer: Active `useEffect` interval decrements `cooldown` each second. While `cooldown > 0`, displays a countdown badge ("Resend code in Xs"). When `cooldown === 0`, displays an enabled "Resend OTP" button (`testID="resend-otp"`). Also supports changing phone number (`testID="change-phone"`).
   - On successful verification: Saves token via `setToken(result.token)`, sets user session via `setCurrentUser(result.user)`, updates state, and navigates to main tabs (`Profile` if newly registered, otherwise `Discover`).
   - Session recovery: Restores session on mount from `getToken()` and `getCurrentUser()`.
   - Logout: Clears all session keys, states, and returns to the phone input view.

3. **Profile Screen Status & Logout (`mobile/src/screens/ProfileScreen.tsx`)**:
   - Added an Account Overview section displaying the authenticated user's phone number (`testID="profile-phone"`, `accessibilityLabel="Phone number"`) and profile status (`testID="profile-status"`, `accessibilityLabel="Profile status"`).
   - Added a "Log out" button (`testID="logout-button"`, `accessibilityLabel="Log out"`).
   - Tapping "Log out" invokes `clearAuth()`, removing cached token and user session, and triggers `onLogout()` to reset navigation in `App.tsx`.
   - All existing profile fields (`Display name`, `Country`, `Birth date`, `Gender`, `Status`, `Education`, `Occupation`, `Hobbies`, `Preferences`, `Birth chart (optional)`) and `Save profile` action (`testID="save-profile"`) remain completely intact.

## 3. Caveats
- Backend endpoints `/api/auth/otp/request`, `/api/auth/otp/verify`, `/api/notifications`, and `/api/notifications/read` are mocked/integrated as per the interface contracts defined in `PROJECT.md` and Subagent 7's HTTP gateway. The mobile client gracefully accommodates alternative property naming (e.g., `cooldown_sec` vs `retry_after`, and array vs `{ notifications: [...] }`).
- In environments where browser `window.localStorage` is restricted or unavailable (e.g. native mobile runtimes without AsyncStorage), storage operations fall back gracefully to in-memory state.

## 4. Conclusion
All requirements for Milestone M8 (Mobile Auth & API Client) have been fully and genuinely implemented. The legacy authentication has been completely removed in favor of Phone + OTP with resend cooldown countdowns, notification APIs, persistent auth token handling with header injection, authenticated profile display, and logout capability.

## 5. Verification Method
1. Run the workspace TypeScript check:
   ```bash
   npm run typecheck
   ```
   Or from the `mobile/` directory:
   ```bash
   cd mobile && npx tsc --noEmit
   ```
   Expected result: Exits with code 0 and no compilation errors.
2. Inspect `mobile/src/lib/api.ts` to verify exports `requestPhoneOtp`, `verifyPhoneOtp`, `getNotifications`, `markNotificationsRead`, `NotificationItem`.
3. Inspect `mobile/App.tsx` to verify phone number input, 6-digit OTP input, active countdown interval timer, and tab navigation.
4. Inspect `mobile/src/screens/ProfileScreen.tsx` to verify phone number display, status display, and logout button with `clearAuth()` call.

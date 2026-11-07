# Browser verification

Run from project root:

```sh
npm ci
npm --prefix mobile ci
npx playwright install chromium
npm run test:e2e
```

The test runner starts a real Rust server at `127.0.0.1:8089` using persisted SQLite `e2e.db`, and the React Native Expo web app on `127.0.0.1:8081`. These ports must be free. Browser tests need permission to bind local ports and start Chromium in restricted environments.

The main test registers two unique synthetic users through the actual UI, fills every profile field, finds a candidate by prompt, sends interest, sees recipient notification, accepts, exchanges messages in both directions, then verifies blocking removes contact. A second test checks the 390px mobile viewport for horizontal overflow. Test runs generate unique account emails; delete `e2e.db` between runs if a clean database is desired.

`artifacts/mutual-chat.png` and `artifacts/mobile-welcome.png` are real browser screenshots. Native ScrollView content is scrollable inside the viewport; screenshots capture its visible region.

Verified: Chromium, two tests passed (1.1 minutes). Native Android/iOS execution requires separate device/simulator verification.

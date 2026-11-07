# Synthetic test users

`users.json` contains twelve invented adults, including Mali and Arun in Thailand. All emails use the reserved `example.test` domain. These publicly documented passwords are for local testing only.

```sh
# Start the local Rust API in DEMO_MODE first, then:
node scripts/seed.mjs
BASE_URL=http://127.0.0.1:8080 SEED_COUNT=100 node scripts/seed.mjs
# Generate deterministic JSON without accessing the API:
SEED_COUNT=1000 node scripts/seed.mjs --generate-only > /tmp/hastag-users.json
```

The script registers each account and saves every required profile field using the API. An existing-email HTTP 409 falls back to login with the fixture password, making repeated runs safe. Other errors stop the run. It does not create interests or accepted chats, so tests can exercise consent themselves. It prints account IDs but never prints session tokens. Counts from 1–1000 are supported; extra users derive stable names and email suffixes from the twelve base personas.

Playwright can import `buildUsers` or `seedUsers` from `scripts/seed.mjs`. The JSON records include an optional `birth_chart`; the field is private input and must not appear in public matching cards. Repeated seeding resets profiles but does not erase existing interests, blocks or messages; use a fresh database for isolated E2E runs.

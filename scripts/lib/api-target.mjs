/**
 * Shared API target resolution for maintenance scripts.
 *
 * Defaults to the local backend so running a script without env vars can never
 * mutate production data. Production targets require an explicit opt-in:
 *   API_URL=https://hastag-api-production.up.railway.app ALLOW_PRODUCTION=true node scripts/...
 */

const PRODUCTION_HOST_PATTERN = /hastag-(api|chat)-production\.up\.railway\.app/;

export function resolveApiBase() {
  const base = process.env.API_URL || 'http://127.0.0.1:8080';
  if (PRODUCTION_HOST_PATTERN.test(base) && process.env.ALLOW_PRODUCTION !== 'true') {
    console.error(
      `Refusing to target production (${base}) without explicit opt-in.\n` +
        'Set ALLOW_PRODUCTION=true to proceed.'
    );
    process.exit(1);
  }
  return base;
}

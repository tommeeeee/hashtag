import http from 'k6/http';
import { check, sleep } from 'k6';

const BASE_URL = (__ENV.BASE_URL || 'http://127.0.0.1:8080').replace(/\/$/, '');
const TOKEN = __ENV.TOKEN || '';
const PROMPT = __ENV.PROMPT || 'Looking for thoughtful professionals who enjoy hiking or cooking';

export const options = {
  vus: Number(__ENV.VUS || 1),
  duration: __ENV.DURATION || '10s',
  thresholds: {
    http_req_failed: ['rate<0.01'],
    'http_req_duration{endpoint:health}': ['p(95)<250'],
    checks: ['rate>0.99'],
    ...(TOKEN ? {'http_req_duration{endpoint:matches}': [`p(95)<${Number(__ENV.MATCH_P95_MS || 15000)}`]} : {}),
  },
};

export default function () {
  const healthRes = http.get(`${BASE_URL}/health`, {
    tags: { endpoint: 'health' },
  });

  check(healthRes, {
    'health returns 200': (r) => r.status === 200,
  });

  if (TOKEN) {
    const matchRes = http.post(
      `${BASE_URL}/v1/matches`,
      JSON.stringify({ prompt: PROMPT }),
      {
        headers: {
          'Content-Type': 'application/json',
          Authorization: `Bearer ${TOKEN}`,
        },
        tags: { endpoint: 'matches' },
      }
    );

    check(matchRes, {
      'matches returns 200': (r) => r.status === 200,
      'matches returns array': (r) => {
        try {
          const body = r.json();
          return body !== null && Array.isArray(body.matches);
        } catch (_) {
          return false;
        }
      },
    });
  }

  sleep(Number(__ENV.SLEEP_SECONDS || 0.5));
}

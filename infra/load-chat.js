import http from 'k6/http';
import ws from 'k6/ws';
import {check, sleep} from 'k6';
import {SharedArray} from 'k6/data';
import {Rate, Trend} from 'k6/metrics';

const pairs = new SharedArray('chat pairs', () => JSON.parse(open(__ENV.PAIRS_FILE || './chat-load-pairs.json')));
const connections = Number(__ENV.VUS || 10000);
const duration = __ENV.DURATION || '5m';
const api = __ENV.API_URL || 'http://127.0.0.1:8080';
const socketBase = api.replace(/^http/, 'ws');
const matchingRate = Number(__ENV.MATCH_RPS || 0);

export const wsDeliveryP95 = new Trend('ws_delivery_ms', true);
export const wsErrors = new Rate('ws_errors');
export const historyDuration = new Trend('history_duration_ms', true);
export const matchingDuration = new Trend('matching_duration_ms', true);
export const matchingErrors = new Rate('matching_errors');

const scenarios = {
  chat: {
      executor: 'ramping-vus',
      startVUs: 0,
      stages: [
        {duration: __ENV.RAMP || '2m', target: connections},
        {duration, target: connections},
        {duration: '30s', target: 0},
      ],
      gracefulRampDown: '15s',
  },
};
if (matchingRate > 0) {
  scenarios.matching = {
    executor: 'constant-arrival-rate',
    exec: 'matching',
    rate: matchingRate,
    timeUnit: '1s',
    duration: __ENV.MATCH_DURATION || duration,
    preAllocatedVUs: Math.max(10, matchingRate * 2),
    maxVUs: Math.max(50, matchingRate * 10),
    startTime: __ENV.MATCH_START || __ENV.RAMP || '2m',
  };
}

export const options = {
  scenarios,
  thresholds: {
    ws_delivery_ms: ['p(95)<500'],
    history_duration_ms: ['p(95)<200'],
    ws_errors: ['rate<0.01'],
    matching_duration_ms: ['p(95)<1000'],
    matching_errors: ['rate<0.01'],
  },
};

function requestId() {
  const hex = `${Date.now().toString(16)}${__VU.toString(16)}${Math.floor(Math.random() * 2 ** 32).toString(16)}`
    .padEnd(32, '0').slice(0, 32).split('');
  hex[12] = '4';
  hex[16] = ['8', '9', 'a', 'b'][Math.floor(Math.random() * 4)];
  const value = hex.join('');
  return `${value.slice(0,8)}-${value.slice(8,12)}-${value.slice(12,16)}-${value.slice(16,20)}-${value.slice(20)}`;
}

export default function () {
  const pair = pairs[Math.floor((__VU - 1) / 2) % pairs.length];
  const sender = (__VU - 1) % 2 === 0;
  const token = sender ? pair.sender.token : pair.recipient.token;
  const historyStart = Date.now();
  const history = http.get(`${api}/v1/conversations/${encodeURIComponent(pair.conversation_id)}/messages?limit=50`, {
    headers: {Authorization: `Bearer ${token}`}, tags: {endpoint: 'history'},
  });
  historyDuration.add(Date.now() - historyStart);
  check(history, {'history 200': response => response.status === 200});

  const sessionStart = Date.now();
  const response = ws.connect(`${socketBase}/ws`, {}, socket => {
    let authenticated = false;
    socket.on('open', () => socket.send(JSON.stringify({type: 'auth', token})));
    socket.on('message', raw => {
      let frame;
      try { frame = JSON.parse(raw); } catch (_) { wsErrors.add(1); return; }
      if (frame.type === 'authenticated' && !authenticated) {
        authenticated = true;
        if (sender) {
          socket.setInterval(() => {
            const id = requestId();
            socket.send(JSON.stringify({
              type: 'message.send', request_id: id,
              conversation_id: pair.conversation_id, body: `load-${__VU}-${Date.now()}`,
            }));
          }, 2000);
        }
      }
      if (!sender && (frame.type === 'message' || frame.event_type === 'message.sent')) {
        const message = frame.message || frame.payload || frame;
        const match = (message.body || '').match(/load-\d+-(\d+)/);
        if (match) {
          const sentAt = Number(match[1]);
          if (sentAt >= sessionStart) {
            const latency = Date.now() - sentAt;
            if (latency >= 0 && latency < 60000) {
              wsDeliveryP95.add(latency);
            }
          }
        }
      }
      if (frame.type === 'command.error') wsErrors.add(1);
    });
    socket.on('error', () => wsErrors.add(1));
    socket.setTimeout(() => socket.close(), 10 * 60 * 1000);
  });
  wsErrors.add(response && response.status === 101 ? 0 : 1);
  sleep(1);
}

export function matching() {
  const pair = pairs[(__VU - 1) % pairs.length];
  const started = Date.now();
  const response = http.post(`${api}/v1/matches`, JSON.stringify({prompt: 'coffee chat kind person'}), {
    headers: {
      Authorization: `Bearer ${pair.sender.token}`,
      'Content-Type': 'application/json',
    },
    tags: {endpoint: 'matching'},
  });
  matchingDuration.add(Date.now() - started);
  matchingErrors.add(response.status === 200 ? 0 : 1);
  check(response, {'matching 200': value => value.status === 200});
}

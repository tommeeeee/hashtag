import {writeFile} from 'node:fs/promises';

const api = process.env.API_URL || 'http://127.0.0.1:8080';
const pairCount = Number(process.env.PAIRS || 100);
const output = process.env.OUTPUT || 'infra/chat-load-pairs.json';
const password = 'Chat-load-2026!';

async function request(path, method = 'GET', token = '', body) {
  const response = await fetch(`${api}${path}`, {
    method,
    headers: {'content-type': 'application/json', ...(token ? {authorization: `Bearer ${token}`} : {})},
    body: body === undefined ? undefined : JSON.stringify(body),
  });
  const value = await response.json().catch(() => ({}));
  if (!response.ok) throw new Error(`${method} ${path}: ${response.status} ${JSON.stringify(value)}`);
  return value;
}

async function member(index, role) {
  const email = `chat-load-${index}-${role}@example.test`;
  let auth;
  try { auth = await request('/v1/auth/register', 'POST', '', {email, password}); }
  catch (_) { auth = await request('/v1/auth/login', 'POST', '', {email, password}); }
  const token = auth.token;
  const id = auth.user_id || auth.user?.id;
  await request('/v1/profile', 'PUT', token, {
    display_name: `Load ${index} ${role}`, status: 'Available', education: 'University',
    birth_date: '1995-06-15', gender: role === 'a' ? 'female' : 'male',
    occupation: 'Load tester', hobbies: ['chat'], preferences: 'Load test peer',
    country: 'Thailand', birth_chart: '',
  });
  return {id, token};
}

async function createPair(index) {
  const sender = await member(index, 'a');
  const recipient = await member(index, 'b');
  const interest = await request('/v1/interests', 'POST', sender.token, {recipient_id: recipient.id});
  try {
    await request(`/v1/interests/${encodeURIComponent(interest.id)}/respond`, 'POST', recipient.token, {accept: true});
  } catch (err) {
    if (!err.message.includes('already been answered')) {
      throw err;
    }
  }
  return {conversation_id: interest.id, sender, recipient};
}

const pairs = new Array(pairCount);
let next = 0;
const workers = Array.from({length: Math.min(25, pairCount)}, async () => {
  while (next < pairCount) {
    const index = next++;
    pairs[index] = await createPair(index);
    if ((index + 1) % 50 === 0) console.log(`seeded ${index + 1}/${pairCount}`);
  }
});
await Promise.all(workers);
await writeFile(output, `${JSON.stringify(pairs)}\n`, {mode: 0o600});
console.log(`wrote ${pairCount} pairs to ${output}`);

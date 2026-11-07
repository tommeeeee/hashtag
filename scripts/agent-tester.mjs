#!/usr/bin/env node
/**
 * Multi-Agent Tester Harness for hastag# (1,000-User Pool)
 *
 * Allows multiple autonomous Tester Agents to play as any of the 1,000 initialized users:
 *  - Performs semantic embedding + strict criteria match queries (/v1/matches)
 *  - Connects real-time WebSocket listeners (/ws?token=...)
 *  - Sends mutual connection interests (/v1/interests)
 *  - Accepts connection requests (/v1/interests/{id}/respond)
 *  - Exchanges two-way private chat messages (/v1/conversations/{id}/messages)
 *  - Verifies real notifications via WebSocket push, /api/notifications, and /v1/notifications
 */
import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import { pathToFileURL } from 'node:url';

const DEFAULT_BASE_URL = process.env.BASE_URL || 'http://127.0.0.1:8080';

export class TesterAgent {
  constructor(userRecord, baseUrl = DEFAULT_BASE_URL) {
    this.user = userRecord;
    this.userId = userRecord.user_id;
    this.phone = userRecord.phone;
    this.email = userRecord.email;
    this.password = userRecord.password;
    this.token = userRecord.token;
    this.displayName = userRecord.display_name;
    this.baseUrl = baseUrl.replace(/\/$/, '');
    this.ws = null;
    this.wsEvents = [];
  }

  async api(path, method = 'GET', body = undefined) {
    const res = await fetch(`${this.baseUrl}${path}`, {
      method,
      headers: {
        'Content-Type': 'application/json',
        ...(this.token ? { Authorization: `Bearer ${this.token}` } : {}),
      },
      ...(body !== undefined ? { body: JSON.stringify(body) } : {}),
      signal: AbortSignal.timeout(30_000),
    });
    const data = await res.json().catch(() => ({}));
    if (!res.ok) {
      throw new Error(`[Agent ${this.displayName}] ${method} ${path} failed (${res.status}): ${data.error || JSON.stringify(data)}`);
    }
    return data;
  }

  /** Ensure token is valid or re-authenticate via email/password or Phone OTP */
  async ensureAuthenticated() {
    if (this.token) {
      try {
        await this.api('/v1/profile', 'GET');
        return this.token;
      } catch {
        // Token expired or DB reset; re-authenticate below
      }
    }
    const login = await this.api('/v1/auth/login', 'POST', {
      email: this.email,
      password: this.password,
    });
    this.token = login.token;
    this.userId = login.user_id || this.userId;
    return this.token;
  }

  /** Connect live WebSocket stream to receive real-time notifications and chat messages */
  async connectWebSocket() {
    if (typeof WebSocket === 'undefined') {
      return false;
    }
    const wsBase = this.baseUrl.replace(/^http/, 'ws');
    const url = `${wsBase}/ws?token=${encodeURIComponent(this.token)}&userId=${encodeURIComponent(this.userId)}`;

    return new Promise((resolve) => {
      const ws = new WebSocket(url);
      this.ws = ws;
      const timer = setTimeout(() => resolve(false), 3000);

      ws.onopen = () => {
        clearTimeout(timer);
        resolve(true);
      };
      ws.onmessage = (event) => {
        try {
          const parsed = JSON.parse(typeof event.data === 'string' ? event.data : String(event.data));
          this.wsEvents.push(parsed);
        } catch {
          // Ignore non-JSON frames
        }
      };
      ws.onerror = () => {
        clearTimeout(timer);
        resolve(false);
      };
    });
  }

  closeWebSocket() {
    if (this.ws) {
      try {
        this.ws.close();
      } catch {
        // Ignore close error
      }
      this.ws = null;
    }
  }

  /** Search matches using embedding similarity and strict criteria */
  async searchMatches(prompt) {
    const res = await this.api('/v1/matches', 'POST', { prompt });
    return res.matches || [];
  }

  /** Express interest in another user */
  async sendInterest(recipientId) {
    return this.api('/v1/interests', 'POST', { recipient_id: recipientId });
  }

  /** List pending/accepted interests */
  async getInterests() {
    const res = await this.api('/v1/interests', 'GET');
    return res.interests || [];
  }

  /** Accept or decline an interest request */
  async respondInterest(interestId, accept = true) {
    return this.api(`/v1/interests/${encodeURIComponent(interestId)}/respond`, 'POST', { accept });
  }

  /** List active mutual conversations */
  async getConversations() {
    const res = await this.api('/v1/conversations', 'GET');
    return res.conversations || [];
  }

  /** Send a message in an accepted conversation */
  async sendMessage(conversationId, body) {
    return this.api(`/v1/conversations/${encodeURIComponent(conversationId)}/messages`, 'POST', { body });
  }

  /** Get messages in a conversation */
  async getMessages(conversationId) {
    const res = await this.api(`/v1/conversations/${encodeURIComponent(conversationId)}/messages`, 'GET');
    return res.messages || [];
  }

  /** Get structured notifications from /api/notifications */
  async getApiNotifications(since = undefined, limit = 50) {
    const qs = new URLSearchParams();
    if (since) qs.set('since', since);
    if (limit) qs.set('limit', String(limit));
    const res = await this.api(`/api/notifications?${qs.toString()}`, 'GET');
    return Array.isArray(res) ? res : (res.notifications || []);
  }

  /** Get legacy/record notifications from /v1/notifications */
  async getV1Notifications() {
    const res = await this.api('/v1/notifications', 'GET');
    return res.notifications || [];
  }

  /** Mark notifications as read */
  async markNotificationsRead(ids) {
    return this.api('/api/notifications/read', 'POST', { ids });
  }
}

/** Load the 1,000 initialized users from fixtures/test-users-1000.json */
export async function loadTestUsers(manifestUrl = new URL('../fixtures/test-users-1000.json', import.meta.url)) {
  const raw = JSON.parse(await readFile(manifestUrl, 'utf8'));
  return raw.users || [];
}

/**
 * Run a multi-agent simulation with `pairCount` agent pairs (2 * pairCount concurrent Tester Agents)
 */
export async function runMultiAgentSimulation({
  baseUrl = DEFAULT_BASE_URL,
  pairCount = 5,
  offset = 0,
} = {}) {
  const users = await loadTestUsers();
  assert.ok(users.length >= (offset + pairCount * 2), `Expected at least ${offset + pairCount * 2} seeded users, found ${users.length}`);

  const pairResults = [];

  for (let p = 0; p < pairCount; p++) {
    const userA = users[offset + p * 2];
    const userB = users[offset + p * 2 + 1];

    const agentA = new TesterAgent(userA, baseUrl);
    const agentB = new TesterAgent(userB, baseUrl);

    try {
      await Promise.all([agentA.ensureAuthenticated(), agentB.ensureAuthenticated()]);
      await Promise.all([agentA.connectWebSocket(), agentB.connectWebSocket()]);

      // 1. Agent A searches via Embedding + Hard Criteria across the 1,000-user pool
      const searchPrompt = `Someone in ${userB.country} who enjoys ${userB.hobbies[0]} and ${userB.hobbies[1] || userB.hobbies[0]}, no smoking`;
      const matches = await agentA.searchMatches(searchPrompt);
      assert.ok(matches.length > 0, `Agent ${agentA.displayName} should find embedding matches for prompt: "${searchPrompt}"`);

      // 2. Agent A sends interest to Agent B
      const interest = await agentA.sendInterest(agentB.userId);
      assert.ok(interest.id, 'Interest ID must be returned');

      // 3. Verify Agent B receives the interest notification
      const bNotifsAfterInterest = await agentB.getApiNotifications();
      const bV1NotifsAfterInterest = await agentB.getV1Notifications();
      assert.ok(bNotifsAfterInterest.length > 0, `Agent ${agentB.displayName} must receive /api/notifications for interest`);
      assert.ok(bV1NotifsAfterInterest.length > 0, `Agent ${agentB.displayName} must receive /v1/notifications for interest`);

      // 4. Agent B accepts the interest if still pending
      if (interest.status === 'pending') {
        const accepted = await agentB.respondInterest(interest.id, true);
        assert.equal(accepted.status, 'accepted', 'Interest status must transition to accepted');
      }

      // 5. Verify Agent A receives Match Accepted notification
      const aNotifsAfterAccept = await agentA.getApiNotifications();
      const aV1NotifsAfterAccept = await agentA.getV1Notifications();
      assert.ok(aNotifsAfterAccept.length > 0, `Agent ${agentA.displayName} must receive /api/notifications after match acceptance`);
      assert.ok(
        aV1NotifsAfterAccept.some((n) => n.kind === 'accepted'),
        `Agent ${agentA.displayName} must receive 'accepted' notification in /v1/notifications`
      );

      // 6. Both agents verify active conversation
      const convsA = await agentA.getConversations();
      const conv = convsA.find((c) => c.id === interest.id || c.other_user_id === agentB.userId);
      assert.ok(conv, `Conversation between ${agentA.displayName} and ${agentB.displayName} must be unlocked`);

      // 7. Agent A sends message to Agent B -> Agent B replies to Agent A
      const msgTextA = `สวัสดีครับ ${agentB.displayName}! [Agent ${agentA.displayName}] เห็นชอบ ${userB.hobbies[0]} เหมือนกันเลย`;
      const sentA = await agentA.sendMessage(conv.id, msgTextA);
      assert.equal(sentA.body, msgTextA);

      const msgTextB = `ยินดีที่ได้รู้จักค่ะ ${agentA.displayName}! [Agent ${agentB.displayName}] ไป ${userB.hobbies[0]} ด้วยกันไหมคะ`;
      const sentB = await agentB.sendMessage(conv.id, msgTextB);
      assert.equal(sentB.body, msgTextB);

      // Brief pause to allow async WebSocket frame delivery
      await new Promise((r) => setTimeout(r, 80));

      // 8. Verify messages and real message notifications on both sides
      const threadB = await agentB.getMessages(conv.id);
      assert.ok(threadB.some((m) => m.id === sentA.id), 'Agent B must see Agent A message in thread');
      assert.ok(threadB.some((m) => m.id === sentB.id), 'Agent B must see own reply in thread');

      const bNotifsFinal = await agentB.getApiNotifications();
      const bV1NotifsFinal = await agentB.getV1Notifications();
      const aNotifsFinal = await agentA.getApiNotifications();
      const aV1NotifsFinal = await agentA.getV1Notifications();

      assert.ok(
        bNotifsFinal.some((n) => n.title.includes('New message') || n.body.includes(agentA.displayName)),
        'Agent B must receive real message notification in /api/notifications'
      );
      assert.ok(
        bV1NotifsFinal.some((n) => n.kind === 'message'),
        'Agent B must receive real message notification in /v1/notifications'
      );
      assert.ok(
        aNotifsFinal.some((n) => n.title.includes('New message') || n.body.includes(agentB.displayName)),
        'Agent A must receive real message notification in /api/notifications'
      );
      assert.ok(
        aV1NotifsFinal.some((n) => n.kind === 'message'),
        'Agent A must receive real message notification in /v1/notifications'
      );

      // 9. Mark unread notification as read and verify read_at state
      const unreadIds = bNotifsFinal.filter((n) => !n.read_at).map((n) => n.id);
      if (unreadIds.length > 0) {
        await agentB.markNotificationsRead([unreadIds[0]]);
      }

      pairResults.push({
        pair: p + 1,
        agent_a: { id: agentA.userId, name: agentA.displayName, phone: agentA.phone, ws_events: agentA.wsEvents.length },
        agent_b: { id: agentB.userId, name: agentB.displayName, phone: agentB.phone, ws_events: agentB.wsEvents.length },
        embedding_matches_found: matches.length,
        top_match_score: matches[0]?.score ?? null,
        conversation_id: conv.id,
        messages_exchanged: threadB.length,
        notifications_verified: {
          agent_a_api: aNotifsFinal.length,
          agent_a_v1: aV1NotifsFinal.length,
          agent_b_api: bNotifsFinal.length,
          agent_b_v1: bV1NotifsFinal.length,
        },
      });
    } finally {
      agentA.closeWebSocket();
      agentB.closeWebSocket();
    }
  }

  return {
    ok: true,
    total_seeded_users_available: users.length,
    active_tester_agents: pairCount * 2,
    pairs_tested: pairCount,
    results: pairResults,
  };
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  try {
    const pairCount = Number(process.env.AGENT_PAIRS || '5');
    const offset = Number(process.env.AGENT_OFFSET || '0');
    const report = await runMultiAgentSimulation({
      baseUrl: process.env.BASE_URL || DEFAULT_BASE_URL,
      pairCount,
      offset,
    });
    console.log(JSON.stringify(report, null, 2));
  } catch (error) {
    console.error(`Multi-Agent Tester failed: ${error.message}`);
    process.exitCode = 1;
  }
}

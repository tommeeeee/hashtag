import {Conversation, Interest, Message} from './api';

export interface AppNotification {
  id: string;
  kind?: string;
  type?: string;
  title?: string;
  body?: string;
  actor_id?: string;
  actor_name?: string;
  message_id?: string;
  interest_id?: string;
  conversation_id?: string;
  read_at?: string | null;
  read?: boolean;
  created_at: string;
  metadata?: Record<string, unknown>;
}

export function initials(name: string) {
  const parts = name.trim().split(/\s+/).filter(Boolean);
  if (!parts.length) return '✦';
  return (parts[0][0] + (parts[1]?.[0] || '')).toUpperCase();
}

export function timeLabel(value?: string | null) {
  if (!value) return '';
  const date = new Date(value);
  if (Number.isNaN(date.getTime())) return '';
  const now = new Date();
  const sameDay = date.toDateString() === now.toDateString();
  if (sameDay) {
    return date.toLocaleTimeString([], {hour: '2-digit', minute: '2-digit'});
  }
  const yesterday = new Date(now);
  yesterday.setDate(now.getDate() - 1);
  if (date.toDateString() === yesterday.toDateString()) return 'Yesterday';
  return date.toLocaleDateString([], {month: 'short', day: 'numeric'});
}

export function dayLabel(value: string) {
  const date = new Date(value);
  if (Number.isNaN(date.getTime())) return '';
  const now = new Date();
  if (date.toDateString() === now.toDateString()) return 'Today';
  const yesterday = new Date(now);
  yesterday.setDate(now.getDate() - 1);
  if (date.toDateString() === yesterday.toDateString()) return 'Yesterday';
  return date.toLocaleDateString([], {weekday: 'short', month: 'short', day: 'numeric'});
}

export function sameDay(a: string, b: string) {
  return new Date(a).toDateString() === new Date(b).toDateString();
}

export function isAtOrBefore(value: string, cutoff?: string | null) {
  if (!cutoff) return false;
  const a = new Date(value).getTime();
  const b = new Date(cutoff).getTime();
  return Number.isFinite(a) && Number.isFinite(b) && a <= b;
}

export function sameConversation(a: Conversation, b: Conversation) {
  return a.other_user_id === b.other_user_id &&
    a.other_name === b.other_name &&
    a.last_message === b.last_message &&
    a.last_message_at === b.last_message_at &&
    a.last_sender_id === b.last_sender_id &&
    a.unread_count === b.unread_count &&
    a.other_last_read_at === b.other_last_read_at;
}

export function mergeConversations(prev: Conversation[], next: Conversation[]) {
  const oldById = new Map(prev.map(c => [c.id, c]));
  let changed = prev.length !== next.length;
  const merged = next.map(c => {
    const old = oldById.get(c.id);
    if (!old) {
      changed = true;
      return c;
    }
    if (sameConversation(old, c)) return old;
    changed = true;
    return c;
  });
  return changed ? merged : prev;
}

export function sameMessage(a: Message, b: Message) {
  return a.conversation_id === b.conversation_id &&
    a.sender_id === b.sender_id &&
    a.body === b.body &&
    a.created_at === b.created_at;
}

export function mergeMessages(prev: Message[], next: Message[]) {
  const oldById = new Map(prev.map(m => [m.id, m]));
  let changed = prev.length !== next.length;
  const merged = next.map(m => {
    const old = oldById.get(m.id);
    if (old && sameMessage(old, m)) return old;
    changed = true;
    return m;
  });
  return changed ? merged : prev;
}

export function mergeNotification(existing: AppNotification, incoming: AppNotification) {
  const next = {...existing, ...incoming};
  if (existing.read || existing.read_at) {
    next.read = true;
    next.read_at = existing.read_at || incoming.read_at || new Date().toISOString();
  }
  return next;
}

export function sameNotification(a: AppNotification, b: AppNotification) {
  return a.kind === b.kind && a.title === b.title && a.body === b.body &&
    a.actor_id === b.actor_id && a.interest_id === b.interest_id &&
    a.conversation_id === b.conversation_id && a.read === b.read &&
    a.read_at === b.read_at && a.created_at === b.created_at &&
    a.actor_name === b.actor_name;
}

export function notificationKind(notification: AppNotification) {
  const raw = `${notification.kind || ''} ${notification.type || ''} ${notification.title || ''} ${notification.body || ''}`.toLowerCase();
  if (notification.kind === 'message' || raw.includes('message')) return 'message';
  if (notification.kind === 'accepted' || raw.includes('accepted') || raw.includes('match')) return 'accepted';
  if (notification.kind === 'rejected' || raw.includes('declined')) return 'rejected';
  if (notification.kind === 'interest' || raw.includes('interest') || raw.includes('noticed')) return 'interest';
  return notification.kind || 'activity';
}

function lookupName(
  notification: AppNotification,
  conversations: Conversation[],
  interests: Interest[],
) {
  if (notification.actor_name) return notification.actor_name;
  const metaName = notification.metadata?.actor_name;
  if (typeof metaName === 'string' && metaName.trim()) return metaName;
  const conv = conversations.find(c =>
    c.id === notification.conversation_id ||
    c.id === notification.interest_id ||
    c.other_user_id === notification.actor_id
  );
  if (conv?.other_name) return conv.other_name;
  const interest = interests.find(i =>
    i.id === notification.interest_id ||
    i.sender_id === notification.actor_id ||
    i.recipient_id === notification.actor_id
  );
  if (interest && interest.recipient_id === notification.actor_id) return interest.recipient_profile?.display_name || '';
  if (interest && interest.sender_id === notification.actor_id) return interest.sender_profile?.display_name || '';
  return '';
}

export function notificationCopy(
  notification: AppNotification,
  conversations: Conversation[] = [],
  interests: Interest[] = [],
) {
  const kind = notificationKind(notification);
  const name = lookupName(notification, conversations, interests);
  const serverBody = (notification.body || '').trim();
  const serverTitle = (notification.title || '').trim();
  const generic = /^(someone|your interest|an interest|connection update|new message)/i;

  if (kind === 'message') {
    const preview = serverBody && !generic.test(serverBody) ? serverBody : '';
    if (name && preview) return `${name} sent you a message: ${preview}`;
    if (name) return `${name} sent you a message.`;
    if (serverTitle && !generic.test(serverTitle)) return serverTitle;
    return preview || 'You received a new message.';
  }
  if (kind === 'interest') {
    if (name) return `${name} noticed you.`;
    if (serverBody && !generic.test(serverBody)) return serverBody;
    return 'Someone noticed you.';
  }
  if (kind === 'accepted') {
    if (name) return `You and ${name} are connected. You can chat now.`;
    if (serverBody && !generic.test(serverBody)) return serverBody;
    return 'Your notice was accepted. You can chat now.';
  }
  if (kind === 'rejected') {
    if (name) return `${name} declined your notice.`;
    return serverBody || 'An interest was declined.';
  }
  return serverBody || serverTitle || 'Connection update.';
}

export function notificationKindLabel(kind: string) {
  if (kind === 'interest') return '✦ NOTICE';
  if (kind === 'accepted') return '✓ MATCH';
  if (kind === 'message') return '💬 MESSAGE';
  if (kind === 'rejected') return 'DECLINED';
  return 'NOTIF';
}

import React, {memo, useCallback, useEffect, useMemo, useRef, useState} from 'react';
import {
  ActivityIndicator,
  AppState,
  Platform,
  Pressable,
  ScrollView,
  StyleSheet,
  Text,
  TextInput,
  View,
} from 'react-native';
import {api, getToken, Conversation, Interest, markConversationRead, Message} from '../lib/api';
import {colors, ui} from '../lib/theme';

function initials(name: string) {
  const parts = name.trim().split(/\s+/).filter(Boolean);
  if (!parts.length) return '✦';
  return (parts[0][0] + (parts[1]?.[0] || '')).toUpperCase();
}

function timeLabel(value?: string | null) {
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

function dayLabel(value: string) {
  const date = new Date(value);
  if (Number.isNaN(date.getTime())) return '';
  const now = new Date();
  if (date.toDateString() === now.toDateString()) return 'Today';
  const yesterday = new Date(now);
  yesterday.setDate(now.getDate() - 1);
  if (date.toDateString() === yesterday.toDateString()) return 'Yesterday';
  return date.toLocaleDateString([], {weekday: 'short', month: 'short', day: 'numeric'});
}

function sameDay(a: string, b: string) {
  return new Date(a).toDateString() === new Date(b).toDateString();
}

function isAtOrBefore(value: string, cutoff?: string | null) {
  if (!cutoff) return false;
  const a = new Date(value).getTime();
  const b = new Date(cutoff).getTime();
  return Number.isFinite(a) && Number.isFinite(b) && a <= b;
}

export interface AppNotification {
  id: string;
  kind?: string;
  type?: string;
  title?: string;
  body?: string;
  actor_id?: string;
  interest_id?: string;
  conversation_id?: string;
  read_at?: string | null;
  read?: boolean;
  created_at: string;
  metadata?: Record<string, unknown>;
}

function sameConversation(a: Conversation, b: Conversation) {
  return a.other_user_id === b.other_user_id &&
    a.other_name === b.other_name &&
    a.last_message === b.last_message &&
    a.last_message_at === b.last_message_at &&
    a.last_sender_id === b.last_sender_id &&
    a.unread_count === b.unread_count &&
    a.other_last_read_at === b.other_last_read_at;
}

function mergeConversations(prev: Conversation[], next: Conversation[]) {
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

function sameMessage(a: Message, b: Message) {
  return a.conversation_id === b.conversation_id &&
    a.sender_id === b.sender_id &&
    a.body === b.body &&
    a.created_at === b.created_at;
}

function mergeMessages(prev: Message[], next: Message[]) {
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

function mergeNotification(existing: AppNotification, incoming: AppNotification) {
  const next = {...existing, ...incoming};
  if (existing.read || existing.read_at) {
    next.read = true;
    next.read_at = existing.read_at || incoming.read_at || new Date().toISOString();
  }
  return next;
}

function sameNotification(a: AppNotification, b: AppNotification) {
  return a.kind === b.kind && a.title === b.title && a.body === b.body &&
    a.actor_id === b.actor_id && a.interest_id === b.interest_id &&
    a.conversation_id === b.conversation_id && a.read === b.read &&
    a.read_at === b.read_at && a.created_at === b.created_at;
}

function NotificationRow({notification, isUnread, onMark}: {notification: AppNotification; isUnread: boolean; onMark: (id: string) => void}) {
  const label = notification.kind === 'interest'
    ? 'Someone is interested in connecting.'
    : notification.kind === 'accepted'
    ? 'Your interest was accepted. You can chat now.'
    : notification.kind === 'rejected'
    ? 'An interest was declined.'
    : notification.body || `Connection update: ${notification.kind || 'activity'}`;
  const time = new Date(notification.created_at).toLocaleString();

  return (
    <Pressable
      accessibilityRole="button"
      accessibilityLabel={`View notification: ${notification.kind}. Tap to mark read.`}
      onPress={() => onMark(notification.id)}
      style={[s.notice, isUnread && s.noticeUnread]}
    >
      <View style={s.noticeHeaderRow}>
        <Text style={[ui.text, isUnread && s.unreadTextBold, {flex: 1}]}>{label}</Text>
        {isUnread && <View style={s.unreadSmallDot} />}
      </View>
      <View style={s.noticeFooterRow}>
        <Text style={s.timestamp}>{time}</Text>
        {isUnread && <Text style={s.tapToMarkHint}>Tap to mark read</Text>}
      </View>
    </Pressable>
  );
}

const MemoNotificationRow = memo(NotificationRow);

function DrawerNotificationRow({notification, isUnread, onMark}: {notification: AppNotification; isUnread: boolean; onMark: (id: string) => void}) {
  const kind = notification.kind === 'interest'
    ? '✦ INTEREST'
    : notification.kind === 'accepted'
    ? '✓ MATCH'
    : notification.kind === 'message'
    ? '💬 MESSAGE'
    : 'NOTIF';
  const label = notification.kind === 'interest'
    ? 'Someone is interested in connecting.'
    : notification.kind === 'accepted'
    ? 'Your interest was accepted. You can chat now.'
    : notification.kind === 'rejected'
    ? 'An interest was declined.'
    : notification.body || `Connection update: ${notification.kind || 'activity'}`;
  const time = new Date(notification.created_at).toLocaleString();

  return (
    <Pressable
      accessibilityRole="button"
      accessibilityLabel={`Notification: ${notification.body || notification.kind}. Tap to mark as read.`}
      onPress={() => onMark(notification.id)}
      style={[s.drawerNotice, isUnread && s.drawerNoticeUnread]}
    >
      <View style={s.noticeTopRow}>
        <View style={s.noticeKindBadge}><Text style={s.noticeKindText}>{kind}</Text></View>
        {isUnread ? <View style={s.unreadDot}><Text style={s.unreadDotText}>● Unread</Text></View> : <Text style={s.readText}>✓ Read</Text>}
      </View>
      <Text style={[ui.text, isUnread && s.unreadTextBold]}>{label}</Text>
      <View style={s.noticeBottomRow}>
        <Text style={s.timestamp}>{time}</Text>
        {isUnread && <Text style={s.tapToMarkHint}>Tap to mark read</Text>}
      </View>
    </Pressable>
  );
}

const MemoDrawerNotificationRow = memo(DrawerNotificationRow);

function ConversationRow({conversation, userId, selected, onOpen}: {conversation: Conversation; userId: string; selected: boolean; onOpen: (id: string) => void}) {
  const unread = conversation.unread_count || 0;
  const preview = conversation.last_message || 'Say hello and start the conversation.';
  const sentByMe = conversation.last_sender_id === userId;
  return (
    <Pressable
      accessibilityRole="button"
      accessibilityLabel={`Chat with ${conversation.other_name}`}
      onPress={() => onOpen(conversation.id)}
      style={[s.conversationCard, selected && s.conversationCardActive]}
    >
      <View style={[s.avatar, selected && s.avatarActive]}>
        <Text style={s.avatarText}>{initials(conversation.other_name || 'Connection')}</Text>
      </View>
      <View style={s.conversationBody}>
        <View style={s.conversationTopRow}>
          <Text style={s.conversationName} numberOfLines={1}>{conversation.other_name || 'Connection'}</Text>
          <Text style={s.conversationTime}>{timeLabel(conversation.last_message_at)}</Text>
        </View>
        <View style={s.conversationBottomRow}>
          <Text numberOfLines={1} style={[s.conversationPreview, unread > 0 && s.conversationPreviewUnread]}>
            {sentByMe ? `You: ${preview}` : preview}
          </Text>
          {unread > 0 ? <View style={s.unreadPill}><Text style={s.unreadPillText}>{unread > 99 ? '99+' : unread}</Text></View> : <Text style={s.conversationArrow}>↗</Text>}
        </View>
      </View>
    </Pressable>
  );
}

const MemoConversationRow = memo(ConversationRow);

function MessageBubble({message, mine, showDay, showSender, seen, otherName}: {message: Message; mine: boolean; showDay: boolean; showSender: boolean; seen: boolean; otherName: string}) {
  const day = showDay ? dayLabel(message.created_at) : '';
  const time = new Date(message.created_at).toLocaleTimeString([], {hour: '2-digit', minute: '2-digit'});
  return (
    <View>
      {showDay && <View style={s.dayRow}><View style={s.dayLine}/><Text style={s.dayText}>{day}</Text><View style={s.dayLine}/></View>}
      <View style={[s.messageRow, mine ? s.messageRowMine : s.messageRowTheirs]}>
        <View style={[s.message, mine ? s.sent : s.received]}>
          {showSender && <Text style={s.sender}>{otherName}</Text>}
          <Text style={ui.text}>{message.body}</Text>
          <View style={s.messageMetaRow}>
            <Text style={s.messageTime}>{time}</Text>
            {mine && <Text style={[s.messageState, seen && s.messageSeen]}>{seen ? 'Seen' : 'Sent'}</Text>}
          </View>
        </View>
      </View>
    </View>
  );
}

const MemoMessageBubble = memo(MessageBubble);

function InterestRow({interest, updating, disabled, onRespond}: {interest: Interest; updating: boolean; disabled: boolean; onRespond: (id: string, accept: boolean) => void}) {
  const profile = interest.sender_profile;
  return (
    <View style={s.notice}>
      <Text style={ui.text}>{profile?.display_name || 'A new person'} would like to connect.</Text>
      {profile && (
        <Text style={[ui.text, s.interestDetails]}>
          {profile.occupation} · {profile.country}{'\n'}{profile.hobbies.join(' · ')}
        </Text>
      )}
      <Text style={s.hint}>Accept to open a private conversation.</Text>
      <View style={ui.row}>
        <Pressable accessibilityRole="button" accessibilityLabel={`Accept interest ${interest.id}`} testID={`accept-${interest.id}`} disabled={disabled} style={[ui.button, s.compact, disabled && s.disabled]} onPress={() => onRespond(interest.id, true)}>
          <Text style={ui.buttonText}>{updating ? 'Updating…' : 'Accept'}</Text>
        </Pressable>
        <Pressable accessibilityRole="button" accessibilityLabel={`Decline interest ${interest.id}`} disabled={disabled} style={[s.outline, s.compact]} onPress={() => onRespond(interest.id, false)}>
          <Text style={s.link}>Decline</Text>
        </Pressable>
      </View>
    </View>
  );
}

const MemoInterestRow = memo(InterestRow);

const EPOCH_ISO = new Date(0).toISOString();

export default function SocialScreen({ userId }: { userId: string }) {
  const [interests, setInterests] = useState<Interest[]>([]);
  const [conversations, setConversations] = useState<Conversation[]>([]);
  const [notifications, setNotifications] = useState<AppNotification[]>([]);
  const [drawerOpen, setDrawerOpen] = useState(false);
  const [drawerFilter, setDrawerFilter] = useState<'all' | 'unread'>('all');
  const [wsStatus, setWsStatus] = useState<'connecting' | 'connected' | 'reconnecting' | 'disconnected'>('disconnected');

  const [selectedId, setSelectedId] = useState('');
  const selectedIdRef = useRef('');
  const [messages, setMessages] = useState<Message[]>([]);
  const [draft, setDraft] = useState('');
  const [conversationSearch, setConversationSearch] = useState('');
  const [error, setError] = useState('');
  const [loading, setLoading] = useState(true);
  const [action, setAction] = useState('');

  const alive = useRef(true);
  const refreshing = useRef(false);
  const messagesRef = useRef<ScrollView | null>(null);
  const sendingRef = useRef(false);
  const wsRef = useRef<WebSocket | null>(null);
  const wsReadyRef = useRef(false);
  const reconnectTimeoutRef = useRef<ReturnType<typeof setTimeout> | null>(null);
  const backoffDelayRef = useRef<number>(1000);
  const latestTimestampRef = useRef<string>(EPOCH_ISO);

  const mergeNotifications = useCallback((incoming: AppNotification[]) => {
    if (!incoming.length) return;
    setNotifications(prev => {
      const map = new Map(prev.map(item => [item.id, item]));
      let changed = false;
      for (const item of incoming) {
        const existing = map.get(item.id);
        if (item.created_at && item.created_at > latestTimestampRef.current) {
          latestTimestampRef.current = item.created_at;
        }
        if (!existing) {
          map.set(item.id, item);
          changed = true;
          continue;
        }
        const next = mergeNotification(existing, item);
        if (!sameNotification(existing, next)) {
          map.set(item.id, next);
          changed = true;
        }
      }
      if (!changed) return prev;
      return Array.from(map.values()).sort((a, b) =>
        new Date(a.created_at).getTime() - new Date(b.created_at).getTime()
      );
    });
  }, []);

  const patchConversation = useCallback((id: string, patch: Partial<Conversation>) => {
    setConversations(prev => prev.map(c => (c.id === id ? {...c, ...patch} : c)));
  }, []);

  const selectConversation = useCallback((id: string) => {
    selectedIdRef.current = id;
    setSelectedId(id);
  }, []);

  const clearConversation = useCallback(() => {
    selectedIdRef.current = '';
    setSelectedId('');
  }, []);

  const markRead = useCallback((id: string) => {
    patchConversation(id, {unread_count: 0});
    void markConversationRead(id).catch(() => {});
  }, [patchConversation]);

  // Fetch missed notifications on reconnect
  const syncMissedNotifications = useCallback(async (since: string) => {
    try {
      let missed: AppNotification[] = [];
      try {
        const res = await api<{notifications?: AppNotification[]}|AppNotification[]>(
          `/api/notifications?since=${encodeURIComponent(since)}&limit=50`
        );
        missed = Array.isArray(res) ? res : (res.notifications || []);
      } catch {
        const res = await api<{notifications?: AppNotification[]}|AppNotification[]>(
          `/v1/notifications?since=${encodeURIComponent(since)}`
        );
        missed = Array.isArray(res) ? res : (res.notifications || []);
      }
      if (alive.current && missed.length > 0) {
        mergeNotifications(missed);
      }
    } catch {
      // Ignored
    }
  }, [mergeNotifications]);

  // Handle incoming realtime WebSocket events
  const handleRealtimeEvent = useCallback((eventData: unknown) => {
    if (!eventData || typeof eventData !== 'object') return;
    const data = eventData as Record<string, unknown>;
    const eventType = (data.event_type || data.type || data.kind || '') as string;

    if (eventType === 'interest.created' || eventType === 'interest' || data.kind === 'interest') {
      const id = String(data.id || data.aggregate_id || `interest-${Date.now()}`);
      const newNotif: AppNotification = {
        id,
        kind: 'interest',
        title: 'New Connection Interest',
        body: 'Someone is interested in connecting.',
        actor_id: String(data.actor_id || data.sender_id || ''),
        interest_id: String(data.interest_id || data.id || ''),
        created_at: String(data.created_at || new Date().toISOString()),
      };
      mergeNotifications([newNotif]);
      void api<{interests: Interest[]}>('/v1/interests')
        .then(res => { if (alive.current) setInterests(res.interests); })
        .catch(() => {});
    } else if (eventType === 'match.accepted' || eventType === 'accepted' || data.kind === 'accepted') {
      const id = String(data.id || data.aggregate_id || `accepted-${Date.now()}`);
      const newNotif: AppNotification = {
        id,
        kind: 'accepted',
        title: 'Interest Accepted',
        body: 'Your interest was accepted. You can chat now.',
        actor_id: String(data.actor_id || ''),
        interest_id: String(data.interest_id || ''),
        created_at: String(data.created_at || new Date().toISOString()),
      };
      mergeNotifications([newNotif]);
      void api<{conversations: Conversation[]}>('/v1/conversations')
        .then(res => { if (alive.current) setConversations(res.conversations); })
        .catch(() => {});
    } else if (eventType === 'message.sent' || eventType === 'message' || data.kind === 'message' || data.message) {
      const rawMsg = (data.message || data.payload || data) as Record<string, unknown>;
      const msg: Message = {
        id: String(rawMsg.id || `msg-${Date.now()}`),
        conversation_id: String(rawMsg.conversation_id || ''),
        sender_id: String(rawMsg.sender_id || ''),
        body: String(rawMsg.body || ''),
        created_at: String(rawMsg.created_at || new Date().toISOString()),
      };

      const isOpen = selectedIdRef.current === msg.conversation_id;
      if (isOpen) {
        setMessages(curr => curr.some(existing => existing.id === msg.id) ? curr : [...curr, msg]);
        if (msg.sender_id !== userId) markRead(msg.conversation_id);
      }

      setConversations(prev => prev.map(c => {
        if (c.id !== msg.conversation_id) return c;
        const unread = msg.sender_id === userId || isOpen ? 0 : (c.unread_count || 0) + 1;
        return {
          ...c,
          last_message: msg.body,
          last_message_at: msg.created_at,
          last_sender_id: msg.sender_id,
          unread_count: unread,
        };
      }));

      if (msg.sender_id !== userId) {
        const notif: AppNotification = {
          id: `msg-notif-${msg.id}`,
          kind: 'message',
          title: 'New Message',
          body: msg.body,
          conversation_id: msg.conversation_id,
          created_at: msg.created_at,
        };
        mergeNotifications([notif]);
      }
    } else if (eventType === 'conversation.read' || data.event === 'conversation.read') {
      const conversationId = String(data.conversation_id || '');
      const readerId = String(data.reader_id || '');
      if (conversationId && readerId !== userId) {
        patchConversation(conversationId, {
          other_last_read_at: String(data.read_at || new Date().toISOString()),
        });
      }
    } else if (data.notifications && Array.isArray(data.notifications)) {
      mergeNotifications(data.notifications as AppNotification[]);
    } else if (data.notification && typeof data.notification === 'object') {
      mergeNotifications([data.notification as AppNotification]);
    }
  }, [markRead, mergeNotifications, patchConversation, userId]);

  // Connect WebSocket with exponential backoff & reconnect catch-up
  const connectWebSocket = useCallback(() => {
    if (!alive.current) return;
    if (wsRef.current && (wsRef.current.readyState === WebSocket.OPEN || wsRef.current.readyState === WebSocket.CONNECTING)) {
      return;
    }

    setWsStatus('connecting');

    const apiBase = process.env.EXPO_PUBLIC_API_URL ||
      (Platform.OS === 'android' ? 'http://10.0.2.2:8080' : 'http://localhost:8080');
    const wsBase = process.env.EXPO_PUBLIC_WS_URL || apiBase.replace(/^http/, 'ws');
    const cursor = latestTimestampRef.current;
    const wsUrl = `${wsBase}/ws?userId=${encodeURIComponent(userId)}&since=${encodeURIComponent(cursor)}&last_seen=${encodeURIComponent(cursor)}`;

    try {
      const ws = new WebSocket(wsUrl);
      wsRef.current = ws;

      ws.onopen = () => {
        if (!alive.current) {
          ws.close();
          return;
        }
        backoffDelayRef.current = 1000;
        wsReadyRef.current = false;

        try {
          ws.send(JSON.stringify({type: 'auth', token: getToken()}));
          ws.send(JSON.stringify({
            type: 'sync',
            userId,
            since: latestTimestampRef.current,
            last_seen: latestTimestampRef.current,
          }));
        } catch {
          // Socket write error ignored
        }

        if (latestTimestampRef.current && latestTimestampRef.current !== EPOCH_ISO) {
          void syncMissedNotifications(latestTimestampRef.current);
        }
      };

      ws.onmessage = event => {
        if (!alive.current) return;
        try {
          const parsed = JSON.parse(event.data);
          if (parsed.type === 'authenticated') {
            wsReadyRef.current = true;
            setWsStatus('connected');
          }
          handleRealtimeEvent(parsed);
        } catch {
          // Malformed message ignored
        }
      };

      ws.onerror = () => {
        // Handled in onclose
      };

      ws.onclose = () => {
        if (!alive.current) return;
        setWsStatus('reconnecting');
        wsReadyRef.current = false;
        wsRef.current = null;

        const currentDelay = backoffDelayRef.current;
        const jitter = Math.floor(Math.random() * 500);
        const nextDelay = Math.min(30000, currentDelay * 2);
        backoffDelayRef.current = nextDelay;

        if (reconnectTimeoutRef.current) {
          clearTimeout(reconnectTimeoutRef.current);
        }
        reconnectTimeoutRef.current = setTimeout(() => {
          if (alive.current) {
            connectWebSocket();
          }
        }, currentDelay + jitter);
      };
    } catch {
      setWsStatus('disconnected');
    }
  }, [handleRealtimeEvent, syncMissedNotifications, userId]);

  // Regular periodic poll to guarantee state sync
  const refresh = useCallback(async () => {
    if (refreshing.current) return;
    refreshing.current = true;
    try {
      const [i, c, n] = await Promise.all([
        api<{interests: Interest[]}>('/v1/interests'),
        api<{conversations: Conversation[]}>('/v1/conversations'),
        api<{notifications: AppNotification[]}>('/v1/notifications'),
      ]);
      if (!alive.current) return;
      setInterests(i.interests);
      setConversations(prev => mergeConversations(prev, c.conversations));
      mergeNotifications(n.notifications);

      const openId = selectedIdRef.current;
      if (openId) {
        const updated = c.conversations.find(value => value.id === openId);
        if (!updated) {
          clearConversation();
          setMessages([]);
        } else {
          if ((updated.unread_count || 0) > 0) markRead(openId);
          const m = await api<{messages: Message[]}>(`/v1/conversations/${encodeURIComponent(openId)}/messages`);
          if (alive.current && selectedIdRef.current === openId) {
            setMessages(prev => mergeMessages(prev, m.messages));
          }
        }
      }
      if (alive.current) setError('');
    } catch (e) {
      if (alive.current) setError((e as Error).message);
    } finally {
      refreshing.current = false;
      if (alive.current) setLoading(false);
    }
  }, [clearConversation, markRead, mergeNotifications]);

  useEffect(() => {
    alive.current = true;
    void refresh();
    connectWebSocket();

    const foregroundSubscription = AppState.addEventListener('change', state => {
      if (state === 'active') void refresh();
    });
    const fallbackTimer = setInterval(() => {
      if (AppState.currentState !== 'active') return;
      // An open but unauthenticated socket delivers nothing, so keep polling.
      if (wsRef.current?.readyState === WebSocket.OPEN && wsReadyRef.current) return;
      void refresh();
    }, 30000);

    return () => {
      alive.current = false;
      clearInterval(fallbackTimer);
      foregroundSubscription.remove();
      if (reconnectTimeoutRef.current) {
        clearTimeout(reconnectTimeoutRef.current);
      }
      if (wsRef.current) {
        wsRef.current.close();
        wsRef.current = null;
      }
    };
  }, [connectWebSocket, refresh]);

  const markAsRead = useCallback(async (ids: string[]) => {
    const idsToMark = new Set(ids);
    if (!idsToMark.size) return;
    const timestamp = new Date().toISOString();

    setNotifications(prev => {
      let changed = false;
      const next = prev.map(n => {
        if (!idsToMark.has(n.id) || n.read || n.read_at) return n;
        changed = true;
        return {...n, read: true, read_at: n.read_at || timestamp};
      });
      return changed ? next : prev;
    });

    try {
      await api('/api/notifications/read', 'POST', {ids});
    } catch {
      try {
        await api('/v1/notifications/read', 'POST', {ids});
      } catch {
        // Fallback gracefully if endpoint differs
      }
    }
  }, []);

  const handleMarkOne = useCallback((id: string) => void markAsRead([id]), [markAsRead]);
  const unreadIds = useMemo(() => {
    const ids = new Set<string>();
    for (const notification of notifications) {
      if (!notification.read && !notification.read_at) ids.add(notification.id);
    }
    return ids;
  }, [notifications]);
  const unreadCount = unreadIds.size;
  const recentNotifications = useMemo(() => [...notifications].reverse(), [notifications]);
  const filteredDrawerNotifications = useMemo(() => (
    drawerFilter === 'unread'
      ? recentNotifications.filter(n => unreadIds.has(n.id))
      : recentNotifications
  ), [drawerFilter, recentNotifications, unreadIds]);

  const selected = useMemo(
    () => conversations.find(c => c.id === selectedId) || null,
    [conversations, selectedId]
  );
  const incoming = useMemo(
    () => interests.filter(i => i.recipient_id === userId && i.status === 'pending'),
    [interests, userId]
  );
  const outgoing = useMemo(
    () => interests.filter(i => i.sender_id === userId && i.status === 'pending'),
    [interests, userId]
  );
  const totalUnread = useMemo(
    () => conversations.reduce((sum, c) => sum + (c.unread_count || 0), 0),
    [conversations]
  );
  const filteredConversations = useMemo(() => {
    const query = conversationSearch.trim().toLowerCase();
    if (!query) return conversations;
    return conversations.filter(c =>
      c.other_name?.toLowerCase().includes(query) ||
      c.last_message?.toLowerCase().includes(query)
    );
  }, [conversationSearch, conversations]);

  const respond = useCallback(async (id: string, accept: boolean) => {
    setAction(id);
    setError('');
    try {
      await api(`/v1/interests/${encodeURIComponent(id)}/respond`, 'POST', {accept});
      await refresh();
    } catch (e) {
      setError((e as Error).message);
    } finally {
      setAction('');
    }
  }, [refresh]);

  const handleRespond = useCallback((id: string, accept: boolean) => void respond(id, accept), [respond]);

  const openChat = useCallback(async (id: string) => {
    selectConversation(id);
    setMessages([]);
    setDraft('');
    setError('');
    setAction('open');
    markRead(id);
    try {
      const result = await api<{messages: Message[]}>(`/v1/conversations/${encodeURIComponent(id)}/messages`);
      if (selectedIdRef.current === id) {
        setMessages(prev => mergeMessages(prev, result.messages));
      }
    } catch (e) {
      setError((e as Error).message);
    } finally {
      setAction('');
    }
  }, [markRead, selectConversation]);

  const handleOpenChat = useCallback((id: string) => void openChat(id), [openChat]);

  const send = useCallback(async () => {
    const openId = selectedIdRef.current;
    const body = draft.trim();
    if (!openId || !body || sendingRef.current) return;
    sendingRef.current = true;
    setAction('send');
    setError('');
    setDraft('');

    const optimisticId = `pending-${Date.now()}`;
    const optimistic: Message = {
      id: optimisticId,
      conversation_id: openId,
      sender_id: userId,
      body,
      created_at: new Date().toISOString(),
    };
    setMessages(current => [...current, optimistic]);
    patchConversation(openId, {
      last_message: body,
      last_message_at: optimistic.created_at,
      last_sender_id: userId,
      unread_count: 0,
    });

    try {
      const message = await api<Message>(`/v1/conversations/${encodeURIComponent(openId)}/messages`, 'POST', {body});
      setMessages(current => {
        const withoutOptimistic = current.filter(m => m.id !== optimisticId);
        return withoutOptimistic.some(m => m.id === message.id) ? withoutOptimistic : [...withoutOptimistic, message];
      });
      patchConversation(openId, {
        last_message: message.body,
        last_message_at: message.created_at,
        last_sender_id: message.sender_id,
        unread_count: 0,
      });
    } catch (e) {
      setMessages(current => current.filter(m => m.id !== optimisticId));
      setDraft(body);
      setError((e as Error).message);
    } finally {
      sendingRef.current = false;
      setAction('');
    }
  }, [draft, patchConversation, userId]);

  function onComposerKeyPress(event: any) {
    if (Platform.OS !== 'web') return;
    if (event?.nativeEvent?.key === 'Enter' && !event?.nativeEvent?.shiftKey) {
      event.preventDefault?.();
      void send();
    }
  }

  const block = useCallback(async () => {
    const openId = selectedIdRef.current;
    const conversation = conversations.find(c => c.id === openId);
    if (!conversation) return;
    setAction('block');
    setError('');
    try {
      await api('/v1/blocks', 'POST', {user_id: conversation.other_user_id});
      clearConversation();
      setMessages([]);
      await refresh();
    } catch (e) {
      setError((e as Error).message);
    } finally {
      setAction('');
    }
  }, [clearConversation, conversations, refresh]);

  return (
    <View>
      {/* Clean Full-Width Header & Toolbar */}
      <View style={s.headerBlock}>
        <Text style={ui.title}>A connection starts with two yeses.</Text>
        <Text style={[ui.subtitle, {marginBottom: 14}]}>
          Respond to interest, then take the conversation at your own pace.
        </Text>

        <View style={s.toolbarRow}>
          <View style={s.wsBadge}>
            <View style={[s.statusDot, wsStatus === 'connected' ? s.dotConnected : s.dotReconnecting]} />
            <Text style={s.wsStatusText}>
              {wsStatus === 'connected'
                ? 'Realtime WebSocket active'
                : wsStatus === 'reconnecting'
                ? 'Reconnecting stream…'
                : 'Connecting stream…'}
            </Text>
          </View>

          <View style={s.headerActions}>
            <Pressable
              accessibilityRole="button"
              accessibilityLabel={`Notifications drawer with ${unreadCount} unread`}
              onPress={() => setDrawerOpen(prev => !prev)}
              style={[s.outline, s.notificationToggle, unreadCount > 0 && s.notificationToggleActive]}
            >
              <Text style={[s.link, unreadCount > 0 && s.linkActive]}>
                Notifications {unreadCount > 0 ? `(${unreadCount})` : ''}
              </Text>
            </Pressable>
            <Pressable
              accessibilityRole="button"
              accessibilityLabel="Refresh"
              style={s.outline}
              onPress={() => void refresh()}
            >
              <Text style={s.link}>Refresh</Text>
            </Pressable>
          </View>
        </View>
      </View>

      {/* Notification Drawer / List Panel */}
      {drawerOpen && (
        <View style={[ui.card, s.drawerCard]}>
          <View style={s.drawerHeader}>
            <View style={{flexDirection: 'row', alignItems: 'center', gap: 8}}>
              <Text style={s.section}>Notification Drawer</Text>
              {unreadCount > 0 && (
                <View style={s.unreadBadge}>
                  <Text style={s.unreadBadgeText}>{unreadCount} unread</Text>
                </View>
              )}
            </View>
            <View style={s.drawerActions}>
              {unreadCount > 0 && (
                <Pressable
                  accessibilityRole="button"
                  accessibilityLabel="Mark all notifications as read"
                  onPress={() => void markAsRead(Array.from(unreadIds))}
                  style={s.markAllButton}
                >
                  <Text style={s.markAllText}>✓ Mark all read</Text>
                </Pressable>
              )}
              <Pressable
                accessibilityRole="button"
                accessibilityLabel="Close notification drawer"
                onPress={() => setDrawerOpen(false)}
                style={s.closeDrawerButton}
              >
                <Text style={s.closeDrawerText}>✕</Text>
              </Pressable>
            </View>
          </View>

          {/* Drawer Filter Tabs */}
          <View style={s.drawerTabs}>
            <Pressable
              accessibilityRole="button"
              accessibilityLabel="Show all notifications"
              onPress={() => setDrawerFilter('all')}
              style={[s.drawerTab, drawerFilter === 'all' && s.drawerTabActive]}
            >
              <Text style={[s.drawerTabText, drawerFilter === 'all' && s.drawerTabTextActive]}>
                All ({notifications.length})
              </Text>
            </Pressable>
            <Pressable
              accessibilityRole="button"
              accessibilityLabel="Show unread notifications only"
              onPress={() => setDrawerFilter('unread')}
              style={[s.drawerTab, drawerFilter === 'unread' && s.drawerTabActive]}
            >
              <Text style={[s.drawerTabText, drawerFilter === 'unread' && s.drawerTabTextActive]}>
                Unread ({unreadCount})
              </Text>
            </Pressable>
          </View>

          {/* Notification List in Drawer */}
          {filteredDrawerNotifications.length === 0 ? (
            <Text style={ui.text}>
              {drawerFilter === 'unread' ? 'No unread notifications.' : 'No notifications yet.'}
            </Text>
          ) : (
            filteredDrawerNotifications.map(n => (
              <MemoDrawerNotificationRow
                key={`drawer-${n.id}`}
                notification={n}
                isUnread={unreadIds.has(n.id)}
                onMark={handleMarkOne}
              />
            ))
          )}
        </View>
      )}

      {!!error && <Text accessibilityRole="alert" style={ui.error}>{error}</Text>}
      {loading && <ActivityIndicator accessibilityLabel="Loading connections" color={colors.primary}/>}

      {/* 1. Selected Conversation View (Shown first when chatting) */}
      {selected && (
        <View style={[ui.card, s.chatCard]} testID="conversation">
          <View style={s.chatHeader}>
            <View style={s.chatIdentity}>
              <View style={[s.avatar, s.chatAvatar]}>
                <Text style={[s.avatarText, s.avatarTextOnDark]}>{initials(selected.other_name || 'Connection')}</Text>
              </View>
              <View style={s.chatNameCol}>
                <Text style={s.chatName} numberOfLines={1}>{selected.other_name}</Text>
                <Text style={s.chatMeta}>Mutual interest · Messages sync in real time</Text>
              </View>
            </View>
            <Pressable
              accessibilityRole="button"
              accessibilityLabel={`Block ${selected.other_name}`}
              disabled={!!action}
              onPress={() => void block()}
              style={s.blockButton}
            >
              <Text style={s.block}>Block</Text>
            </Pressable>
          </View>

          <View style={s.chatNotice}>
            <Text style={s.hint}>Blocking ends contact and hides this connection from both people.</Text>
          </View>

          <ScrollView
            ref={messagesRef}
            style={s.messageList}
            contentContainerStyle={s.messageListContent}
            keyboardShouldPersistTaps="handled"
            showsVerticalScrollIndicator={false}
            onContentSizeChange={() => messagesRef.current?.scrollToEnd({animated: false})}
          >
            {action === 'open' && !messages.length && (
              <ActivityIndicator accessibilityLabel="Loading messages" color={colors.primary}/>
            )}
            {!messages.length && action !== 'open' && (
              <View style={s.emptyThread}>
                <Text style={s.emptyThreadTitle}>Say hello</Text>
                <Text style={[ui.subtitle, s.emptyThreadText]}>A thoughtful first message can go a long way.</Text>
              </View>
            )}
            {messages.map((m, index) => {
              const mine = m.sender_id === userId;
              const previous = messages[index - 1];
              const showDay = !previous || !sameDay(previous.created_at, m.created_at);
              const showSender = !mine && (!previous || previous.sender_id !== m.sender_id || showDay);
              const seen = mine && index === messages.length - 1 && isAtOrBefore(m.created_at, selected.other_last_read_at);
              return (
                <MemoMessageBubble
                  key={m.id}
                  message={m}
                  mine={mine}
                  showDay={showDay}
                  showSender={showSender}
                  seen={seen}
                  otherName={selected.other_name}
                />
              );
            })}
          </ScrollView>

          <View style={s.composer}>
            <TextInput
              accessibilityLabel="Message"
              style={[ui.input, s.composerInput]}
              value={draft}
              onChangeText={setDraft}
              onKeyPress={onComposerKeyPress}
              multiline
              maxLength={2000}
              placeholder="Write a message…"
              placeholderTextColor={colors.muted}
            />
            <View style={s.composerFooter}>
              <Text style={s.counter}>{draft.length} / 2,000</Text>
              <Pressable
                accessibilityRole="button"
                accessibilityLabel="Send message"
                disabled={!!action || !draft.trim()}
                style={[ui.button, s.sendButton, (!!action || !draft.trim()) && s.disabled]}
                onPress={() => void send()}
              >
                {action === 'send'
                  ? <ActivityIndicator color={colors.white}/>
                  : <Text style={ui.buttonText}>Send</Text>}
              </Pressable>
            </View>
          </View>
        </View>
      )}

      {/* 2. Interested in you (Incoming connection requests) */}
      <View style={ui.card}>
        <View>
          <View style={s.cardHeaderRow}>
            <Text style={s.section}>Interested in you</Text>
            <View style={s.countPill}>
              <Text style={s.countPillText}>{incoming.length}</Text>
            </View>
          </View>
          {!incoming.length && !loading && (
            <Text style={[ui.text, s.emptyText]}>No pending interest yet.</Text>
          )}
          {incoming.map(i => (
            <MemoInterestRow
              key={i.id}
              interest={i}
              updating={action === i.id}
              disabled={!!action}
              onRespond={handleRespond}
            />
          ))}
          {outgoing.length > 0 && (
            <Text style={s.hint}>
              {outgoing.length} interest{outgoing.length === 1 ? '' : 's'} sent · waiting for their response.
            </Text>
          )}
        </View>
      </View>

      {/* 3. Your conversations */}
      <View style={ui.card}>
        <View>
          <View style={s.cardHeaderRow}>
            <View style={{flexDirection: 'row', alignItems: 'center', gap: 8}}>
              <Text style={s.section}>Your conversations</Text>
              {totalUnread > 0 && (
                <View style={s.unreadBadge}>
                  <Text style={s.unreadBadgeText}>{totalUnread} new</Text>
                </View>
              )}
            </View>
            <View style={s.countPill}>
              <Text style={s.countPillText}>{conversations.length}</Text>
            </View>
          </View>
          {!conversations.length && !loading && (
            <Text style={[ui.text, s.emptyText]}>When interest is mutual, your chat appears here.</Text>
          )}
          {conversations.length > 0 && (
            <TextInput
              accessibilityLabel="Search conversations"
              style={[ui.input, s.searchInput]}
              value={conversationSearch}
              onChangeText={setConversationSearch}
              placeholder="Search conversations"
              placeholderTextColor={colors.muted}
            />
          )}
          {conversations.length > 0 && !filteredConversations.length && (
            <Text style={[ui.text, s.emptyText]}>No conversations match “{conversationSearch.trim()}”.</Text>
          )}
          <View style={s.conversationList}>
            {filteredConversations.map(c => (
              <MemoConversationRow
                key={c.id}
                conversation={c}
                userId={userId}
                selected={selected?.id === c.id}
                onOpen={handleOpenChat}
              />
            ))}
          </View>
        </View>
      </View>

      {/* 4. Activity & Notifications */}
      <View style={ui.card}>
        <View>
          <View style={s.cardHeaderRow}>
            <View style={{flexDirection: 'row', alignItems: 'center', gap: 8}}>
              <Text style={s.section}>Notifications</Text>
              {unreadCount > 0 && (
                <View style={s.unreadBadge}>
                  <Text style={s.unreadBadgeText}>{unreadCount} unread</Text>
                </View>
              )}
            </View>
            {unreadCount > 0 && (
              <Pressable
                accessibilityRole="button"
                accessibilityLabel="Mark notifications as read"
                onPress={() => void markAsRead(Array.from(unreadIds))}
                style={s.markAllLink}
              >
                <Text style={s.linkSmall}>Mark all read</Text>
              </Pressable>
            )}
          </View>
          {!notifications.length && !loading && (
            <Text style={[ui.text, s.emptyText]}>You’re all caught up. New interest will appear here.</Text>
          )}
          {recentNotifications.map(n => (
            <MemoNotificationRow
              key={n.id}
              notification={n}
              isUnread={unreadIds.has(n.id)}
              onMark={handleMarkOne}
            />
          ))}
        </View>
      </View>
    </View>
  );
}

const s = StyleSheet.create({
  headerBlock: {
    marginBottom: 18,
  },
  toolbarRow: {
    flexDirection: 'row',
    justifyContent: 'space-between',
    alignItems: 'center',
    flexWrap: 'wrap',
    gap: 10,
  },
  wsBadge: {
    flexDirection: 'row',
    alignItems: 'center',
    backgroundColor: colors.surfaceSubtle,
    borderWidth: 1,
    borderColor: colors.line,
    borderRadius: 999,
    paddingVertical: 5,
    paddingHorizontal: 11,
  },
  heading: {
    alignItems: 'flex-start',
    justifyContent: 'space-between',
  },
  headerActions: {
    flexDirection: 'row',
    gap: 8,
    alignItems: 'center',
  },
  cardHeaderRow: {
    flexDirection: 'row',
    justifyContent: 'space-between',
    alignItems: 'center',
    marginBottom: 8,
  },
  countPill: {
    backgroundColor: colors.surfaceSubtle,
    borderWidth: 1,
    borderColor: colors.line,
    borderRadius: 999,
    paddingVertical: 2,
    paddingHorizontal: 9,
  },
  countPillText: {
    fontSize: 11,
    fontWeight: '600',
    color: colors.inkSecondary,
  },
  emptyText: {
    color: colors.inkSecondary,
    fontSize: 14,
  },
  section: {
    fontSize: 17,
    fontWeight: '600',
    color: colors.ink,
    marginBottom: 0,
  },
  hint: {
    fontSize: 12,
    lineHeight: 19,
    fontWeight: '400',
    color: colors.muted,
    marginBottom: 10,
    marginTop: 4,
  },
  outline: {
    borderColor: colors.line,
    borderWidth: 1,
    paddingVertical: 9,
    paddingHorizontal: 15,
    borderRadius: 999,
    backgroundColor: colors.surface,
  },
  link: {
    fontSize: 13,
    color: colors.ink,
    fontWeight: '500',
  },
  linkSmall: {
    fontSize: 12,
    color: colors.inkSecondary,
    fontWeight: '500',
  },
  linkActive: {
    color: colors.ink,
    fontWeight: '600',
  },
  notificationToggle: {
    flexDirection: 'row',
    alignItems: 'center',
  },
  notificationToggleActive: {
    backgroundColor: colors.surfaceSubtle,
    borderColor: colors.lineStrong,
  },
  markAllLink: {
    paddingVertical: 4,
    paddingHorizontal: 8,
  },

  // WebSocket status indicator
  statusDot: {
    width: 7,
    height: 7,
    borderRadius: 4,
    marginRight: 6,
  },
  dotConnected: {
    backgroundColor: colors.turf,
  },
  dotReconnecting: {
    backgroundColor: colors.gold,
  },
  wsStatusText: {
    fontSize: 11,
    fontWeight: '400',
    color: colors.muted,
  },

  // Unread badge
  unreadBadge: {
    backgroundColor: colors.ink,
    paddingHorizontal: 8,
    paddingVertical: 2,
    borderRadius: 999,
  },
  unreadBadgeText: {
    color: colors.white,
    fontSize: 11,
    fontWeight: '500',
  },
  unreadDot: {
    backgroundColor: colors.surfaceSubtle,
    borderWidth: 1,
    borderColor: colors.line,
    paddingHorizontal: 6,
    paddingVertical: 2,
    borderRadius: 6,
  },
  unreadDotText: {
    color: colors.ink,
    fontSize: 10,
    fontWeight: '500',
  },
  unreadSmallDot: {
    width: 7,
    height: 7,
    borderRadius: 4,
    backgroundColor: colors.gold,
    marginLeft: 8,
  },
  readText: {
    fontSize: 11,
    color: colors.muted,
  },
  unreadTextBold: {
    fontWeight: '600',
    color: colors.ink,
  },
  tapToMarkHint: {
    fontSize: 10,
    color: colors.gold,
    fontWeight: '500',
  },

  // Drawer styles
  drawerCard: {
    borderWidth: 1,
    borderColor: colors.line,
    backgroundColor: colors.surface,
    marginBottom: 18,
  },
  drawerHeader: {
    flexDirection: 'row',
    flexWrap: 'wrap',
    justifyContent: 'space-between',
    alignItems: 'center',
    gap: 8,
    marginBottom: 12,
  },
  drawerActions: {
    flexDirection: 'row',
    flexWrap: 'wrap',
    gap: 8,
    alignItems: 'center',
  },
  markAllButton: {
    paddingVertical: 5,
    paddingHorizontal: 10,
    borderRadius: 999,
    backgroundColor: colors.surfaceSubtle,
    borderWidth: 1,
    borderColor: colors.line,
  },
  markAllText: {
    fontSize: 12,
    color: colors.ink,
    fontWeight: '500',
  },
  closeDrawerButton: {
    paddingVertical: 4,
    paddingHorizontal: 8,
  },
  closeDrawerText: {
    fontSize: 15,
    color: colors.inkSecondary,
    fontWeight: '500',
  },
  drawerTabs: {
    flexDirection: 'row',
    gap: 8,
    marginBottom: 14,
    borderBottomWidth: 1,
    borderBottomColor: colors.line,
    paddingBottom: 8,
  },
  drawerTab: {
    paddingVertical: 6,
    paddingHorizontal: 12,
    borderRadius: 999,
  },
  drawerTabActive: {
    backgroundColor: colors.surfaceSubtle,
    borderWidth: 1,
    borderColor: colors.line,
  },
  drawerTabText: {
    fontSize: 12,
    fontWeight: '400',
    color: colors.inkSecondary,
  },
  drawerTabTextActive: {
    color: colors.ink,
    fontWeight: '600',
  },
  drawerNotice: {
    paddingVertical: 12,
    borderTopWidth: 1,
    borderTopColor: colors.line,
  },
  drawerNoticeUnread: {
    backgroundColor: colors.surfaceSubtle,
    paddingHorizontal: 10,
    borderRadius: 8,
    borderTopWidth: 0,
    marginBottom: 6,
  },
  noticeTopRow: {
    flexDirection: 'row',
    justifyContent: 'space-between',
    alignItems: 'center',
    gap: 8,
    marginBottom: 6,
  },
  noticeHeaderRow: {
    flexDirection: 'row',
    justifyContent: 'space-between',
    alignItems: 'center',
    gap: 8,
    marginBottom: 4,
  },
  noticeKindBadge: {
    backgroundColor: colors.ink,
    paddingVertical: 2,
    paddingHorizontal: 7,
    borderRadius: 4,
  },
  noticeKindText: {
    fontSize: 9,
    fontWeight: '600',
    color: colors.white,
    letterSpacing: 0.5,
  },
  noticeBottomRow: {
    flexDirection: 'row',
    flexWrap: 'wrap',
    justifyContent: 'space-between',
    alignItems: 'center',
    gap: 8,
    marginTop: 6,
  },
  noticeFooterRow: {
    flexDirection: 'row',
    flexWrap: 'wrap',
    justifyContent: 'space-between',
    alignItems: 'center',
    gap: 8,
  },

  notice: {
    borderTopWidth: 1,
    borderColor: colors.line,
    paddingVertical: 14,
  },
  noticeUnread: {
    backgroundColor: colors.surfaceSubtle,
    paddingHorizontal: 10,
    borderRadius: 8,
  },
  timestamp: {
    fontSize: 10,
    fontWeight: '400',
    color: colors.muted,
    marginTop: 4,
  },
  interestDetails: {
    color: colors.inkSecondary,
    fontSize: 13,
    marginTop: 2,
    lineHeight: 21,
  },
  compact: {
    marginTop: 5,
    justifyContent: 'center',
  },
  disabled: {
    opacity: 0.45,
  },
  conversation: {
    padding: 16,
    borderWidth: 1,
    borderColor: colors.line,
    borderRadius: 12,
    minWidth: 170,
    backgroundColor: colors.surfaceSubtle,
  },
  active: {
    backgroundColor: colors.surface,
    borderColor: colors.ink,
  },
  message: {
    padding: 14,
    borderRadius: 14,
    borderWidth: 1,
    borderColor: colors.line,
    marginVertical: 5,
    maxWidth: '90%',
  },
  sent: {
    backgroundColor: colors.surfaceSubtle,
    alignSelf: 'flex-end',
  },
  received: {
    backgroundColor: colors.surface,
    alignSelf: 'flex-start',
  },
  sender: {
    fontSize: 11,
    fontWeight: '600',
    color: colors.gold,
    marginBottom: 4,
  },
  block: {
    fontSize: 12,
    fontWeight: '500',
    color: colors.error,
    paddingVertical: 5,
  },

  // Chat panel
  chatCard: {
    padding: 0,
    overflow: 'hidden',
  },
  chatHeader: {
    flexDirection: 'row',
    justifyContent: 'space-between',
    alignItems: 'center',
    gap: 12,
    paddingHorizontal: 20,
    paddingVertical: 16,
    borderBottomWidth: 1,
    borderBottomColor: colors.line,
    backgroundColor: colors.surfaceWarm,
  },
  chatIdentity: {
    flexDirection: 'row',
    alignItems: 'center',
    gap: 12,
    flex: 1,
    minWidth: 0,
  },
  chatNameCol: {
    flex: 1,
    minWidth: 0,
  },
  avatar: {
    width: 38,
    height: 38,
    borderRadius: 19,
    backgroundColor: colors.surfaceSubtle,
    borderWidth: 1,
    borderColor: colors.line,
    alignItems: 'center',
    justifyContent: 'center',
  },
  avatarActive: {
    borderColor: colors.ink,
  },
  chatAvatar: {
    width: 42,
    height: 42,
    borderRadius: 21,
    backgroundColor: colors.ink,
    borderColor: colors.ink,
  },
  avatarText: {
    fontSize: 13,
    fontWeight: '600',
    letterSpacing: 0.3,
    color: colors.inkSecondary,
  },
  avatarTextOnDark: {
    color: colors.white,
  },
  chatName: {
    fontSize: 16,
    fontWeight: '600',
    color: colors.ink,
  },
  chatMeta: {
    fontSize: 11,
    color: colors.muted,
    marginTop: 2,
  },
  blockButton: {
    paddingVertical: 6,
    paddingHorizontal: 10,
    borderRadius: 999,
    borderWidth: 1,
    borderColor: colors.line,
  },
  chatNotice: {
    paddingHorizontal: 20,
  },
  messageList: {
    maxHeight: 420,
  },
  messageListContent: {
    paddingHorizontal: 20,
    paddingVertical: 14,
    gap: 2,
  },
  emptyThread: {
    paddingVertical: 28,
    alignItems: 'center',
  },
  emptyThreadTitle: {
    fontSize: 15,
    fontWeight: '600',
    color: colors.ink,
    marginBottom: 4,
  },
  emptyThreadText: {
    textAlign: 'center',
    marginBottom: 0,
  },
  dayRow: {
    flexDirection: 'row',
    alignItems: 'center',
    gap: 10,
    marginVertical: 12,
  },
  dayLine: {
    flex: 1,
    height: 1,
    backgroundColor: colors.line,
  },
  dayText: {
    fontSize: 10,
    fontWeight: '500',
    letterSpacing: 0.6,
    textTransform: 'uppercase',
    color: colors.muted,
  },
  messageRow: {
    flexDirection: 'row',
    marginVertical: 2,
  },
  messageRowMine: {
    justifyContent: 'flex-end',
  },
  messageRowTheirs: {
    justifyContent: 'flex-start',
  },
  messageMetaRow: {
    flexDirection: 'row',
    justifyContent: 'flex-end',
    alignItems: 'center',
    gap: 6,
    marginTop: 4,
  },
  messageTime: {
    fontSize: 10,
    color: colors.muted,
  },
  messageState: {
    fontSize: 10,
    fontWeight: '500',
    color: colors.muted,
  },
  messageSeen: {
    color: colors.gold,
  },
  composer: {
    borderTopWidth: 1,
    borderTopColor: colors.line,
    paddingHorizontal: 20,
    paddingVertical: 14,
    backgroundColor: colors.surface,
  },
  composerInput: {
    minHeight: 46,
    maxHeight: 140,
    textAlignVertical: 'top',
  },
  composerFooter: {
    flexDirection: 'row',
    alignItems: 'center',
    justifyContent: 'space-between',
    marginTop: 10,
  },
  counter: {
    fontSize: 11,
    color: colors.muted,
  },
  sendButton: {
    marginTop: 0,
    paddingVertical: 10,
    paddingHorizontal: 20,
    minWidth: 84,
  },

  // Conversation list
  searchInput: {
    marginTop: 4,
    marginBottom: 10,
    paddingVertical: 10,
  },
  conversationList: {
    gap: 8,
    marginTop: 4,
  },
  conversationCard: {
    flexDirection: 'row',
    alignItems: 'center',
    gap: 12,
    paddingVertical: 12,
    paddingHorizontal: 14,
    borderWidth: 1,
    borderColor: colors.lineSoft,
    borderRadius: 12,
    backgroundColor: colors.surface,
  },
  conversationCardActive: {
    borderColor: colors.ink,
    backgroundColor: colors.surfaceWarm,
  },
  conversationBody: {
    flex: 1,
    minWidth: 0,
  },
  conversationTopRow: {
    flexDirection: 'row',
    justifyContent: 'space-between',
    alignItems: 'center',
    gap: 10,
  },
  conversationName: {
    flex: 1,
    fontSize: 14,
    fontWeight: '600',
    color: colors.ink,
  },
  conversationTime: {
    fontSize: 11,
    color: colors.muted,
  },
  conversationBottomRow: {
    flexDirection: 'row',
    alignItems: 'center',
    gap: 8,
    marginTop: 3,
  },
  conversationPreview: {
    flex: 1,
    fontSize: 12,
    color: colors.inkSecondary,
  },
  conversationPreviewUnread: {
    color: colors.ink,
    fontWeight: '500',
  },
  unreadPill: {
    minWidth: 18,
    paddingHorizontal: 6,
    paddingVertical: 1,
    borderRadius: 999,
    backgroundColor: colors.ink,
    alignItems: 'center',
  },
  unreadPillText: {
    fontSize: 10,
    fontWeight: '600',
    color: colors.white,
  },
  conversationArrow: {
    fontSize: 12,
    color: colors.muted,
  },
});

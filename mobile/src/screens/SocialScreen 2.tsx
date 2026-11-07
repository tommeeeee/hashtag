import React, {useCallback, useEffect, useMemo, useRef, useState} from 'react';
import {
  ActivityIndicator,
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

export default function SocialScreen({userId}: {userId: string}) {
  const [interests, setInterests] = useState<Interest[]>([]);
  const [conversations, setConversations] = useState<Conversation[]>([]);
  const [notifications, setNotifications] = useState<AppNotification[]>([]);
  const [readIds, setReadIds] = useState<Set<string>>(new Set());
  const [drawerOpen, setDrawerOpen] = useState(false);
  const [drawerFilter, setDrawerFilter] = useState<'all' | 'unread'>('all');
  const [wsStatus, setWsStatus] = useState<'connecting' | 'connected' | 'reconnecting' | 'disconnected'>('disconnected');

  const [selected, setSelected] = useState<Conversation | null>(null);
  const selectedRef = useRef<Conversation | null>(null);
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
  const reconnectTimeoutRef = useRef<ReturnType<typeof setTimeout> | null>(null);
  const backoffDelayRef = useRef<number>(1000);
  const latestTimestampRef = useRef<string>(new Date(0).toISOString());

  // Merge new notifications into list and update latestTimestampRef
  const mergeNotifications = useCallback((incoming: AppNotification[]) => {
    if (!incoming || incoming.length === 0) return;
    setNotifications(prev => {
      const map = new Map<string, AppNotification>();
      for (const item of prev) {
        map.set(item.id, item);
      }
      for (const item of incoming) {
        const existing = map.get(item.id);
        if (existing) {
          map.set(item.id, {...existing, ...item});
        } else {
          map.set(item.id, item);
        }
        if (item.created_at && item.created_at > latestTimestampRef.current) {
          latestTimestampRef.current = item.created_at;
        }
      }
      return Array.from(map.values()).sort((a, b) =>
        new Date(a.created_at).getTime() - new Date(b.created_at).getTime()
      );
    });
  }, []);

  const patchConversation = useCallback((id: string, patch: Partial<Conversation>) => {
    setConversations(prev => prev.map(c => (c.id === id ? {...c, ...patch} : c)));
    if (selectedRef.current?.id === id) {
      const next = {...selectedRef.current, ...patch};
      selectedRef.current = next;
      setSelected(next);
    }
  }, []);

  const markRead = useCallback((id: string) => {
    patchConversation(id, {unread_count: 0});
    void markConversationRead(id).catch(() => {});
  }, [patchConversation]);

  useEffect(() => {
    const timer = setTimeout(() => messagesRef.current?.scrollToEnd({animated: true}), 40);
    return () => clearTimeout(timer);
  }, [messages.length, selected?.id]);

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

      const isOpen = selectedRef.current?.id === msg.conversation_id;
      if (isOpen) {
        setMessages(curr => curr.some(m => m.id === msg.id) ? curr : [...curr, msg]);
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

      if (isOpen && selectedRef.current) {
        const next = {
          ...selectedRef.current,
          last_message: msg.body,
          last_message_at: msg.created_at,
          last_sender_id: msg.sender_id,
          unread_count: 0,
        };
        selectedRef.current = next;
        setSelected(next);
      }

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

        if (latestTimestampRef.current && latestTimestampRef.current !== new Date(0).toISOString()) {
          void syncMissedNotifications(latestTimestampRef.current);
        }
      };

      ws.onmessage = event => {
        if (!alive.current) return;
        try {
          const parsed = JSON.parse(event.data);
          if (parsed.type === 'authenticated') setWsStatus('connected');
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
      setConversations(c.conversations);
      mergeNotifications(n.notifications);

      const open = selectedRef.current;
      if (open) {
        const updated = c.conversations.find(value => value.id === open.id);
        if (!updated) {
          selectedRef.current = null;
          setSelected(null);
          setMessages([]);
        } else {
          const next = {...open, ...updated};
          selectedRef.current = next;
          setSelected(next);
          if ((updated.unread_count || 0) > 0) markRead(open.id);
          const m = await api<{messages: Message[]}>(`/v1/conversations/${encodeURIComponent(open.id)}/messages`);
          if (alive.current && selectedRef.current?.id === open.id) {
            setMessages(m.messages);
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
  }, [markRead, mergeNotifications]);

  useEffect(() => {
    alive.current = true;
    void refresh();
    connectWebSocket();

    const timer = setInterval(() => {
      void refresh();
    }, 10000);

    return () => {
      alive.current = false;
      clearInterval(timer);
      if (reconnectTimeoutRef.current) {
        clearTimeout(reconnectTimeoutRef.current);
      }
      if (wsRef.current) {
        wsRef.current.close();
        wsRef.current = null;
      }
    };
  }, [connectWebSocket, refresh]);

  // Mark-as-read interaction
  const markAsRead = useCallback(async (ids: string[]) => {
    if (!ids || ids.length === 0) return;
    setReadIds(prev => {
      const updated = new Set(prev);
      for (const id of ids) updated.add(id);
      return updated;
    });

    setNotifications(prev =>
      prev.map(n => ids.includes(n.id) ? {...n, read: true, read_at: n.read_at || new Date().toISOString()} : n)
    );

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

  // Compute unread count
  const unreadCount = useMemo(() => {
    return notifications.filter(n => !n.read_at && !n.read && !readIds.has(n.id)).length;
  }, [notifications, readIds]);

  const filteredDrawerNotifications = useMemo(() => {
    const list = notifications.slice().reverse();
    if (drawerFilter === 'unread') {
      return list.filter(n => !n.read_at && !n.read && !readIds.has(n.id));
    }
    return list;
  }, [drawerFilter, notifications, readIds]);

  async function respond(interest: Interest, accept: boolean) {
    setAction(interest.id);
    setError('');
    try {
      await api(`/v1/interests/${encodeURIComponent(interest.id)}/respond`, 'POST', {accept});
      await refresh();
    } catch (e) {
      setError((e as Error).message);
    } finally {
      setAction('');
    }
  }

  async function openChat(conversation: Conversation) {
    const next = {...conversation, unread_count: 0};
    selectedRef.current = next;
    setSelected(next);
    setMessages([]);
    setDraft('');
    setError('');
    setAction('open');
    markRead(conversation.id);
    try {
      const result = await api<{messages: Message[]}>(`/v1/conversations/${encodeURIComponent(conversation.id)}/messages`);
      if (selectedRef.current?.id === conversation.id) {
        setMessages(result.messages);
      }
    } catch (e) {
      setError((e as Error).message);
    } finally {
      setAction('');
    }
  }

  async function send() {
    const open = selectedRef.current;
    const body = draft.trim();
    if (!open || !body || sendingRef.current) return;
    sendingRef.current = true;
    setAction('send');
    setError('');
    setDraft('');

    const optimisticId = `pending-${Date.now()}`;
    const optimistic: Message = {
      id: optimisticId,
      conversation_id: open.id,
      sender_id: userId,
      body,
      created_at: new Date().toISOString(),
    };
    setMessages(current => [...current, optimistic]);
    patchConversation(open.id, {
      last_message: body,
      last_message_at: optimistic.created_at,
      last_sender_id: userId,
      unread_count: 0,
    });

    try {
      const message = await api<Message>(`/v1/conversations/${encodeURIComponent(open.id)}/messages`, 'POST', {body});
      setMessages(current => {
        const withoutOptimistic = current.filter(m => m.id !== optimisticId);
        return withoutOptimistic.some(m => m.id === message.id) ? withoutOptimistic : [...withoutOptimistic, message];
      });
      patchConversation(open.id, {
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
  }

  function onComposerKeyPress(event: any) {
    if (Platform.OS !== 'web') return;
    if (event?.nativeEvent?.key === 'Enter' && !event?.nativeEvent?.shiftKey) {
      event.preventDefault?.();
      void send();
    }
  }

  async function block() {
    const open = selectedRef.current;
    if (!open) return;
    setAction('block');
    setError('');
    try {
      await api('/v1/blocks', 'POST', {user_id: open.other_user_id});
      selectedRef.current = null;
      setSelected(null);
      setMessages([]);
      await refresh();
    } catch (e) {
      setError((e as Error).message);
    } finally {
      setAction('');
    }
  }

  const incoming = interests.filter(i => i.recipient_id === userId && i.status === 'pending');
  const outgoing = interests.filter(i => i.sender_id === userId && i.status === 'pending');
  const totalUnread = conversations.reduce((sum, c) => sum + (c.unread_count || 0), 0);
  const filteredConversations = useMemo(() => {
    const query = conversationSearch.trim().toLowerCase();
    if (!query) return conversations;
    return conversations.filter(c =>
      c.other_name?.toLowerCase().includes(query) ||
      c.last_message?.toLowerCase().includes(query)
    );
  }, [conversationSearch, conversations]);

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
            <View style={{flexDirection: 'row', gap: 8}}>
              {unreadCount > 0 && (
                <Pressable
                  accessibilityRole="button"
                  accessibilityLabel="Mark all notifications as read"
                  onPress={() => {
                    const unread = notifications
                      .filter(n => !n.read_at && !n.read && !readIds.has(n.id))
                      .map(n => n.id);
                    void markAsRead(unread);
                  }}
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
            filteredDrawerNotifications.map(n => {
              const isUnread = !n.read_at && !n.read && !readIds.has(n.id);
              return (
                <Pressable
                  key={`drawer-${n.id}`}
                  accessibilityRole="button"
                  accessibilityLabel={`Notification: ${n.body || n.kind}. Tap to mark as read.`}
                  onPress={() => void markAsRead([n.id])}
                  style={[s.drawerNotice, isUnread && s.drawerNoticeUnread]}
                >
                  <View style={s.noticeTopRow}>
                    <View style={s.noticeKindBadge}>
                      <Text style={s.noticeKindText}>
                        {n.kind === 'interest' ? '✦ INTEREST' : n.kind === 'accepted' ? '✓ MATCH' : n.kind === 'message' ? '💬 MESSAGE' : 'NOTIF'}
                      </Text>
                    </View>
                    {isUnread ? (
                      <View style={s.unreadDot}>
                        <Text style={s.unreadDotText}>● Unread</Text>
                      </View>
                    ) : (
                      <Text style={s.readText}>✓ Read</Text>
                    )}
                  </View>
                  <Text style={[ui.text, isUnread && s.unreadTextBold]}>
                    {n.kind === 'interest'
                      ? 'Someone is interested in connecting.'
                      : n.kind === 'accepted'
                      ? 'Your interest was accepted. You can chat now.'
                      : n.kind === 'rejected'
                      ? 'An interest was declined.'
                      : n.body || `Connection update: ${n.kind || 'activity'}`}
                  </Text>
                  <View style={s.noticeBottomRow}>
                    <Text style={s.timestamp}>{new Date(n.created_at).toLocaleString()}</Text>
                    {isUnread && (
                      <Text style={s.tapToMarkHint}>Tap to mark read</Text>
                    )}
                  </View>
                </Pressable>
              );
            })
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
              <View style={{flex: 1}}>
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
              const isLastMine = mine && index === messages.length - 1;
              const seen = isAtOrBefore(m.created_at, selected.other_last_read_at);
              return (
                <React.Fragment key={m.id}>
                  {showDay && (
                    <View style={s.dayRow}>
                      <View style={s.dayLine}/>
                      <Text style={s.dayText}>{dayLabel(m.created_at)}</Text>
                      <View style={s.dayLine}/>
                    </View>
                  )}
                  <View style={[s.messageRow, mine ? s.messageRowMine : s.messageRowTheirs]}>
                    <View style={[s.message, mine ? s.sent : s.received]}>
                      {showSender && <Text style={s.sender}>{selected.other_name}</Text>}
                      <Text style={ui.text}>{m.body}</Text>
                      <View style={s.messageMetaRow}>
                        <Text style={s.messageTime}>
                          {new Date(m.created_at).toLocaleTimeString([], {hour: '2-digit', minute: '2-digit'})}
                        </Text>
                        {mine && (
                          <Text style={[s.messageState, isLastMine && seen && s.messageSeen]}>
                            {isLastMine && seen ? 'Seen' : 'Sent'}
                          </Text>
                        )}
                      </View>
                    </View>
                  </View>
                </React.Fragment>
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
            <View key={i.id} style={s.notice}>
              <Text style={ui.text}>{i.sender_profile?.display_name || 'A new person'} would like to connect.</Text>
              {i.sender_profile && (
                <Text style={[ui.text, {color: colors.inkSecondary, fontSize: 13, marginTop: 2}]}>
                  {i.sender_profile.occupation} · {i.sender_profile.country}{'\n'}
                  {i.sender_profile.hobbies.join(' · ')}
                </Text>
              )}
              <Text style={s.hint}>Accept to open a private conversation.</Text>
              <View style={ui.row}>
                <Pressable
                  accessibilityRole="button"
                  accessibilityLabel={`Accept interest ${i.id}`}
                  testID={`accept-${i.id}`}
                  disabled={!!action}
                  style={[ui.button, s.compact, !!action && s.disabled]}
                  onPress={() => void respond(i, true)}
                >
                  <Text style={ui.buttonText}>{action === i.id ? 'Updating…' : 'Accept'}</Text>
                </Pressable>
                <Pressable
                  accessibilityRole="button"
                  accessibilityLabel={`Decline interest ${i.id}`}
                  disabled={!!action}
                  style={[s.outline, s.compact]}
                  onPress={() => void respond(i, false)}
                >
                  <Text style={s.link}>Decline</Text>
                </Pressable>
              </View>
            </View>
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
            {filteredConversations.map(c => {
              const unread = c.unread_count || 0;
              const preview = c.last_message || 'Say hello and start the conversation.';
              const sentByMe = c.last_sender_id === userId;
              return (
                <Pressable
                  key={c.id}
                  accessibilityRole="button"
                  accessibilityLabel={`Chat with ${c.other_name}`}
                  onPress={() => void openChat(c)}
                  style={[s.conversationCard, selected?.id === c.id && s.conversationCardActive]}
                >
                  <View style={[s.avatar, selected?.id === c.id && s.avatarActive]}>
                    <Text style={s.avatarText}>{initials(c.other_name || 'Connection')}</Text>
                  </View>
                  <View style={s.conversationBody}>
                    <View style={s.conversationTopRow}>
                      <Text style={s.conversationName} numberOfLines={1}>{c.other_name || 'Connection'}</Text>
                      <Text style={s.conversationTime}>{timeLabel(c.last_message_at)}</Text>
                    </View>
                    <View style={s.conversationBottomRow}>
                      <Text
                        numberOfLines={1}
                        style={[s.conversationPreview, unread > 0 && s.conversationPreviewUnread]}
                      >
                        {sentByMe ? `You: ${preview}` : preview}
                      </Text>
                      {unread > 0 ? (
                        <View style={s.unreadPill}>
                          <Text style={s.unreadPillText}>{unread > 99 ? '99+' : unread}</Text>
                        </View>
                      ) : (
                        <Text style={s.conversationArrow}>↗</Text>
                      )}
                    </View>
                  </View>
                </Pressable>
              );
            })}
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
                onPress={() => {
                  const unread = notifications
                    .filter(n => !n.read_at && !n.read && !readIds.has(n.id))
                    .map(n => n.id);
                  void markAsRead(unread);
                }}
                style={s.markAllLink}
              >
                <Text style={s.linkSmall}>Mark all read</Text>
              </Pressable>
            )}
          </View>
          {!notifications.length && !loading && (
            <Text style={[ui.text, s.emptyText]}>You’re all caught up. New interest will appear here.</Text>
          )}
          {notifications.slice().reverse().map(n => {
            const isUnread = !n.read_at && !n.read && !readIds.has(n.id);
            return (
              <Pressable
                key={n.id}
                accessibilityRole="button"
                accessibilityLabel={`View notification: ${n.kind}. Tap to mark read.`}
                onPress={() => void markAsRead([n.id])}
                style={[s.notice, isUnread && s.noticeUnread]}
              >
                <View style={{flexDirection: 'row', justifyContent: 'space-between', alignItems: 'center', marginBottom: 4}}>
                  <Text style={[ui.text, isUnread && s.unreadTextBold, {flex: 1}]}>
                    {n.kind === 'interest'
                      ? 'Someone is interested in connecting.'
                      : n.kind === 'accepted'
                      ? 'Your interest was accepted. You can chat now.'
                      : n.kind === 'rejected'
                      ? 'An interest was declined.'
                      : n.body || `Connection update: ${n.kind || 'activity'}`}
                  </Text>
                  {isUnread && <View style={s.unreadSmallDot} />}
                </View>
                <View style={{flexDirection: 'row', justifyContent: 'space-between', alignItems: 'center'}}>
                  <Text style={s.timestamp}>{new Date(n.created_at).toLocaleString()}</Text>
                  {isUnread && <Text style={s.tapToMarkHint}>Tap to mark read</Text>}
                </View>
              </Pressable>
            );
          })}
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
    justifyContent: 'space-between',
    alignItems: 'center',
    marginBottom: 12,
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
    marginBottom: 6,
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
    justifyContent: 'space-between',
    alignItems: 'center',
    marginTop: 6,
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

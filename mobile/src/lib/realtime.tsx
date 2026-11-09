import {useMemo, useSyncExternalStore} from 'react';
import {AppState} from 'react-native';
import {api, Conversation, getToken, getWsUrl, Interest, Message, MessagesPage} from './api';
import {AppNotification, mergeNotification, notificationKind} from './socialUi';

export type RealtimeDestination = 'chat' | 'connections';
export type WsStatus = 'connecting' | 'connected' | 'reconnecting' | 'disconnected';
export type RealtimeSnapshot = {
  userId: string; wsStatus: WsStatus; interests: Interest[]; conversations: Conversation[];
  notifications: AppNotification[]; messages: Message[]; selectedId: string; draft: string;
  loading: boolean; error: string; action: string; hasMoreMessages: boolean; loadingOlder: boolean;
};
const emptySnapshot: RealtimeSnapshot = {
  userId: '', wsStatus: 'disconnected', interests: [], conversations: [], notifications: [],
  messages: [], selectedId: '', draft: '', loading: false, error: '', action: '',
  hasMoreMessages: false, loadingOlder: false,
};
let snapshot = emptySnapshot;
const listeners = new Set<() => void>();
let ws: WebSocket | null = null;
let wsReady = false;
let session = 0;
let reconnectTimer: ReturnType<typeof setTimeout> | null = null;
let heartbeatTimer: ReturnType<typeof setInterval> | null = null;
let backoffMs = 1000;
let latestTimestamp = new Date(0).toISOString();
let refreshing: Promise<void> | null = null;
let sending = false;
let chatVisible = false;
let connectionId = '';
let commandSequence = 0;
let appActive = AppState.currentState !== 'background';
let appStateSub: {remove: () => void} | null = null;
let navigateTo: ((destination: RealtimeDestination) => void) | null = null;
const seenMessages = new Set<string>();
const reading = new Set<string>();
const readAgain = new Set<string>();
// Keyset cursors for the selected conversation: `before` walks up to older history,
// `after` resumes a forward delta after reconnect. Reset whenever the selection changes.
let chatBefore: string | null = null;
let chatAfter: string | null = null;
let chatHasMore = false;
let loadingOlder = false;
type SocketReply = {type: string; request_id?: string; message?: Message; data?: {conversation_id: string; read_at: string}; error?: string};
const commands = new Map<string, {resolve: (reply: SocketReply) => void; reject: (error: Error) => void; timer: ReturnType<typeof setTimeout>}>();

function emit(patch: Partial<RealtimeSnapshot>) {
  snapshot = {...snapshot, ...patch};
  listeners.forEach(listener => listener());
}
function subscribe(listener: () => void) {
  listeners.add(listener);
  if (listeners.size === 1 && snapshot.userId) startSession();
  return () => {listeners.delete(listener); if (!listeners.size) stopSession();};
}
function getSnapshot() {return snapshot;}
export function setRealtimeNavigator(handler: typeof navigateTo) {navigateTo = handler;}
export function bindRealtimeUser(userId: string) {
  if (snapshot.userId === userId) return;
  session += 1;
  stopSession();
  refreshing = null;
  sending = false;
  seenMessages.clear(); reading.clear();
  chatBefore = null; chatAfter = null; chatHasMore = false; loadingOlder = false;
  latestTimestamp = new Date(0).toISOString();
  snapshot = {...emptySnapshot, userId, loading: !!userId};
  listeners.forEach(listener => listener());
  if (userId && listeners.size) startSession();
}
function stopSession() {
  wsReady = false;
  if (reconnectTimer) clearTimeout(reconnectTimer);
  if (heartbeatTimer) clearInterval(heartbeatTimer);
  reconnectTimer = null; heartbeatTimer = null;
  appStateSub?.remove(); appStateSub = null;
  const old = ws; ws = null; old?.close();
  rejectCommands('Connection closed. Reconnect to confirm delivery or retry.');
  backoffMs = 1000;
}
function startSession() {
  void refreshInbox();
  connectSocket();
  if (!appStateSub) appStateSub = AppState.addEventListener('change', state => {
    appActive = state === 'active';
    if (!appActive || !snapshot.userId) return;
    connectSocket();
    if (chatVisible && snapshot.selectedId && wsReady) markRead(snapshot.selectedId);
  });
}
function rejectCommands(message: string) {
  for (const pending of commands.values()) {clearTimeout(pending.timer); pending.reject(new Error(message));}
  commands.clear(); reading.clear(); readAgain.clear();
}
function resolveCommand(reply: SocketReply) {
  const pending = reply.request_id && commands.get(reply.request_id);
  if (!pending || !reply.request_id) return;
  clearTimeout(pending.timer); commands.delete(reply.request_id);
  if (reply.type === 'command.error') pending.reject(new Error(reply.error || 'Command failed'));
  else pending.resolve(reply);
}
function requestId() {
  if (typeof globalThis.crypto?.randomUUID === 'function') return globalThis.crypto.randomUUID();
  const bytes = new Uint8Array(16);
  if (typeof globalThis.crypto?.getRandomValues !== 'function') {
    if (!connectionId || commandSequence >= 0xffffffffffff) throw new Error('Reconnect before sending.');
    commandSequence += 1;
    return `${connectionId.slice(0,24)}${commandSequence.toString(16).padStart(12,'0')}`;
  }
  globalThis.crypto.getRandomValues(bytes); bytes[6] = (bytes[6] & 15) | 64; bytes[8] = (bytes[8] & 63) | 128;
  const hex = Array.from(bytes, byte => byte.toString(16).padStart(2, '0')).join('');
  return `${hex.slice(0,8)}-${hex.slice(8,12)}-${hex.slice(12,16)}-${hex.slice(16,20)}-${hex.slice(20)}`;
}
function socketCommand(type: string, payload: Record<string, unknown>, id = requestId()) {
  if (!wsReady || !ws || ws.readyState !== WebSocket.OPEN) return Promise.reject(new Error('Reconnecting. Your message has not been sent; try again when connected.'));
  return new Promise<SocketReply>((resolve, reject) => {
    const timer = setTimeout(() => {commands.delete(id); reject(new Error('Delivery not confirmed. Retry uses the same message ID.'));}, 12000);
    commands.set(id, {resolve, reject, timer});
    try {ws!.send(JSON.stringify({type, request_id: id, ...payload}));}
    catch (error) {clearTimeout(timer); commands.delete(id); reject(error);}
  });
}
function connectSocket() {
  if (!snapshot.userId || !listeners.size || ws && (ws.readyState === WebSocket.OPEN || ws.readyState === WebSocket.CONNECTING)) return;
  const currentSession = session;
  const reconnecting = snapshot.wsStatus !== 'disconnected';
  emit({wsStatus: reconnecting ? 'reconnecting' : 'connecting'});
  // Credentials travel in the authentication frame, never in browser URLs/logs.
  const next = new WebSocket(getWsUrl(undefined, latestTimestamp));
  ws = next;
  let authenticated = false;
  let lastPong = Date.now();
  next.onopen = () => {if (ws === next) next.send(JSON.stringify({type: 'auth', token: getToken()}));};
  next.onmessage = event => {
    if (ws !== next || session !== currentSession) return;
    let data: Record<string, any>;
    try {data = JSON.parse(event.data);} catch {return;}
    if (data.type === 'pong') {lastPong = Date.now(); return;}
    if (data.type === 'authenticated') {
      if (authenticated) return;
      connectionId = String(data.connection_id || ''); commandSequence = 0;
      authenticated = true; wsReady = true; backoffMs = 1000;
      emit({wsStatus: 'connected'});
      if (heartbeatTimer) clearInterval(heartbeatTimer);
      heartbeatTimer = setInterval(() => {
        if (ws !== next) return;
        if (Date.now() - lastPong > 60000) {next.close(); return;}
        if (next.readyState === WebSocket.OPEN) next.send('ping');
      }, 25000);
      // One recovery snapshot after a reconnect, never a periodic inbox poll.
      if (reconnecting) void refreshInbox(true);
      if (snapshot.selectedId) void loadMessages(snapshot.selectedId, reconnecting ? 'delta' : 'initial');
      return;
    }
    if (data.type === 'message.ack' || data.type === 'conversation.read.ack' || data.type === 'command.error') {
      if (data.type === 'message.ack' && data.message) applyMessage(data.message);
      resolveCommand(data as SocketReply); return;
    }
    handleRealtimeEvent(data);
  };
  next.onclose = () => {
    if (ws !== next || session !== currentSession) return;
    ws = null; wsReady = false;
    if (heartbeatTimer) clearInterval(heartbeatTimer); heartbeatTimer = null;
    rejectCommands('Connection interrupted. Delivery is unconfirmed; retry after reconnecting.');
    if (!snapshot.userId || !listeners.size) return;
    emit({wsStatus: 'reconnecting'});
    const delay = backoffMs; backoffMs = Math.min(30000, backoffMs * 2);
    reconnectTimer = setTimeout(connectSocket, delay + Math.floor(Math.random() * 500));
  };
  next.onerror = () => {if (ws === next) next.close();};
}
function notificationKey(item: AppNotification) {
  if (item.message_id) return `message:${item.message_id}`;
  if (item.interest_id && notificationKind(item) !== 'message') return `${notificationKind(item)}:${item.interest_id}`;
  return item.id;
}
function mergeNotifications(incoming: AppNotification[]) {
  const map = new Map(snapshot.notifications.map(item => [notificationKey(item), item]));
  for (const item of incoming) {
    if (!item.id || !item.created_at) continue;
    if (Date.parse(item.created_at) > Date.parse(latestTimestamp)) latestTimestamp = item.created_at;
    const key = notificationKey(item), old = map.get(key);
    map.set(key, old ? mergeNotification(old, item) : item);
  }
  emit({notifications: [...map.values()].sort((a,b) => Date.parse(a.created_at) - Date.parse(b.created_at))});
}
function addMessage(messages: Message[], message: Message) {
  return [...messages.filter(old => old.id !== message.id && !(message.client_message_id && old.client_message_id === message.client_message_id && old.sender_id === message.sender_id)), {...message, delivery: 'sent' as const}]
    .sort((a,b) => a.created_at.localeCompare(b.created_at) || a.id.localeCompare(b.id));
}
function applyMessage(message: Message) {
  if (!message.id || !message.conversation_id || !message.sender_id) return false;
  if (message.client_message_id && message.sender_id === snapshot.userId) resolveCommand({type:'message.ack', request_id:message.client_message_id, message});
  const duplicate = seenMessages.has(message.id);
  seenMessages.add(message.id);
  if (seenMessages.size > 2000) seenMessages.delete(seenMessages.values().next().value!);
  const isOpen = chatVisible && appActive && snapshot.selectedId === message.conversation_id;
  if (snapshot.selectedId === message.conversation_id) emit({messages: addMessage(snapshot.messages, message)});
  if (duplicate) return false;
  const existing = snapshot.conversations.find(c => c.id === message.conversation_id);
  if (existing) {
    const newer = !existing.last_message_at || Date.parse(message.created_at) >= Date.parse(existing.last_message_at);
    emit({conversations: snapshot.conversations.map(c => c.id !== message.conversation_id ? c : {
      ...c, ...(newer ? {last_message: message.body, last_message_at:message.created_at, last_sender_id:message.sender_id} : {}),
      unread_count: isOpen ? 0 : message.sender_id === snapshot.userId ? (c.unread_count || 0) : (c.unread_count || 0) + 1,
    })});
  } else void refreshInbox();
  if (isOpen && message.sender_id !== snapshot.userId) markRead(message.conversation_id);
  return true;
}
function handleRealtimeEvent(data: Record<string, any>) {
  const kind = String(data.event_type || data.event || data.type || data.kind || '');
  if (kind === 'sync.required') {void refreshInbox(); if (snapshot.selectedId) void loadMessages(snapshot.selectedId); return;}
  if (kind === 'message.sent' || kind === 'message' || data.kind === 'message') {
    const raw = data.message || data.payload || data;
    const message: Message = {...raw, id:String(raw.id || raw.message_id || data.id || ''), conversation_id:String(raw.conversation_id || ''), sender_id:String(raw.sender_id || ''), body:String(raw.body || ''), created_at:String(raw.created_at || '')};
    const fresh = applyMessage(message);
    if (fresh && message.sender_id !== snapshot.userId) mergeNotifications([{
      ...(data.notification || {}), id:String(data.notification?.id || raw.notification_id || `message-${message.id}`),
      kind:'message', message_id:message.id, actor_id:message.sender_id, actor_name:data.actor_name || raw.actor_name,
      conversation_id:message.conversation_id, body:message.body, created_at:message.created_at,
    }]);
    return;
  }
  if (kind === 'conversation.read') {
    const own = data.reader_id === snapshot.userId;
    emit({conversations:snapshot.conversations.map(c => c.id !== data.conversation_id ? c : {...c, ...(own ? {unread_count:0} : {other_last_read_at:data.read_at})})});
    return;
  }
  if (/^(interest.created|interest|match.accepted|accepted|rejected)$/.test(kind) || ['interest','accepted','rejected'].includes(data.kind)) {
    const notification = {
      ...(data.notification || {}), id:String(data.id || data.notification?.id || ''),
      kind:kind.includes('accepted') ? 'accepted' : kind === 'rejected' ? 'rejected' : 'interest',
      actor_id:data.actor_id || data.sender_id, actor_name:data.actor_name,
      interest_id:data.interest_id, created_at:data.created_at || data.notification?.created_at,
      body:data.body || data.notification?.body, title:data.title || data.notification?.title,
    };
    mergeNotifications([notification]);
    void refreshInbox();
    return;
  }
  if (Array.isArray(data.notifications)) mergeNotifications(data.notifications);
  else if (data.notification) mergeNotifications([data.notification]);
}
export function recordInterest(interest: Interest) {
  emit({interests:[...snapshot.interests.filter(item => item.id !== interest.id), interest]});
}
export function refreshInbox(notificationDelta = false): Promise<void> {
  if (!snapshot.userId) return Promise.resolve();
  if (refreshing) return refreshing;
  const epoch = session;
  const task = (async () => {
    try {
      const notificationPath = notificationDelta
        ? `/v1/notifications?${new URLSearchParams({since: latestTimestamp, limit: '100'}).toString()}`
        : '/v1/notifications';
      const [i,c,n] = await Promise.all([
        api<{interests:Interest[]}>('/v1/interests'), api<{conversations:Conversation[]}>('/v1/conversations'), api<{notifications:AppNotification[]}>(notificationPath),
      ]);
      if (session !== epoch) return;
      const conversations = c.conversations.map(value => {
        const local = snapshot.conversations.find(old => old.id === value.id);
        return local?.last_message_at && (!value.last_message_at || Date.parse(local.last_message_at) > Date.parse(value.last_message_at)) ? {...value, ...local} : value;
      });
      const removed = snapshot.selectedId && !conversations.some(value => value.id === snapshot.selectedId);
      emit({interests:i.interests, conversations, error:'', loading:false, ...(removed ? {selectedId:'', messages:[], draft:''} : {})});
      mergeNotifications(n.notifications);
    } catch (error) {if (session === epoch) emit({error:(error as Error).message, loading:false});}
  })();
  refreshing = task;
  void task.finally(() => {if (refreshing === task) refreshing = null;});
  return task;
}
async function loadMessages(id: string, mode: 'initial' | 'delta' = 'initial') {
  const epoch = session;
  const path = `/v1/conversations/${encodeURIComponent(id)}/messages`;
  try {
    // Reconnect resumes from the newest known cursor and pages forward until caught up,
    // instead of refetching the whole conversation.
    if (mode === 'delta' && chatAfter) {
      let after = chatAfter;
      let messages = snapshot.messages;
      for (let page = 0; page < 20; page++) {
        const params = new URLSearchParams({limit: '100', after});
        const result = await api<MessagesPage>(`${path}?${params.toString()}`);
        if (session !== epoch || snapshot.selectedId !== id) return;
        for (const message of result.messages) {seenMessages.add(message.id); messages = addMessage(messages, message);}
        if (result.next_after) after = result.next_after;
        if (!result.has_more || !result.next_after) break;
      }
      chatAfter = after;
      emit({messages});
      if (chatVisible && appActive) markRead(id);
      return;
    }
    const result = await api<MessagesPage>(`${path}?limit=50`);
    if (session !== epoch || snapshot.selectedId !== id) return;
    let messages: Message[] = [];
    for (const message of result.messages) {seenMessages.add(message.id); messages = addMessage(messages, message);}
    chatBefore = result.next_before ?? null;
    chatHasMore = !!result.has_more;
    chatAfter = result.next_after ?? null;
    emit({messages, hasMoreMessages: chatHasMore});
    if (chatVisible && appActive) markRead(id);
  } catch (error) {if (session === epoch && snapshot.selectedId === id) emit({error:(error as Error).message});}
}
export async function loadOlderMessages() {
  const id = snapshot.selectedId;
  if (!id || !chatBefore || !chatHasMore || loadingOlder) return;
  loadingOlder = true; emit({loadingOlder: true});
  const epoch = session;
  try {
    const params = new URLSearchParams({limit: '50', before: chatBefore});
    const result = await api<MessagesPage>(`/v1/conversations/${encodeURIComponent(id)}/messages?${params.toString()}`);
    if (session !== epoch || snapshot.selectedId !== id) return;
    let messages = snapshot.messages;
    for (const message of result.messages) {seenMessages.add(message.id); messages = addMessage(messages, message);}
    chatBefore = result.next_before ?? null;
    chatHasMore = !!result.has_more;
    emit({messages, hasMoreMessages: chatHasMore});
  } catch (error) {if (session === epoch && snapshot.selectedId === id) emit({error:(error as Error).message});}
  finally {if (session === epoch) {loadingOlder = false; emit({loadingOlder: false});}}
}
export function setChatVisible(visible: boolean) {
  chatVisible = visible;
  if (visible && snapshot.selectedId && appActive) markRead(snapshot.selectedId);
}
function markRead(id: string) {
  if (!wsReady || !chatVisible || !appActive || snapshot.selectedId !== id) return;
  if (reading.has(id)) {readAgain.add(id); return;}
  const epoch = session;
  reading.add(id);
  void socketCommand('conversation.read', {conversation_id:id}).then(() => {
    if (epoch === session) emit({conversations:snapshot.conversations.map(c => c.id === id ? {...c, unread_count:0} : c)});
  }).catch(() => {}).finally(() => {
    if (epoch !== session) return;
    reading.delete(id);
    if (readAgain.delete(id)) markRead(id);
  });
}
export async function openChat(id: string) {
  const changed = snapshot.selectedId !== id;
  if (changed) {chatBefore = null; chatAfter = null; chatHasMore = false; loadingOlder = false;}
  emit({selectedId:id, draft:changed ? '' : snapshot.draft, error:'', action:'open', messages:changed ? [] : snapshot.messages, hasMoreMessages:changed ? false : snapshot.hasMoreMessages});
  navigateTo?.('chat');
  const epoch = session;
  try {await loadMessages(id);} finally {if (epoch === session && snapshot.selectedId === id) emit({action:''});}
}
export function closeChat() {
  chatBefore = null; chatAfter = null; chatHasMore = false; loadingOlder = false;
  emit({selectedId:'', messages:[], draft:'', hasMoreMessages:false, loadingOlder:false});
}
export function setChatDraft(draft: string) {emit({draft});}
async function deliver(message: Message) {
  const epoch = session;
  sending = true; emit({action:'send', error:''});
  try {
    const reply = await socketCommand('message.send', {conversation_id:message.conversation_id, body:message.body}, message.client_message_id || undefined);
    if (epoch === session && reply.message) applyMessage(reply.message);
  } catch (error) {
    if (epoch !== session) return;
    // A message event may have confirmed delivery while its acknowledgement was lost.
    if (!snapshot.messages.some(item => item.id === message.id)) return;
    emit({error:(error as Error).message, messages:snapshot.messages.map(item => item.id === message.id ? {...item, delivery:'failed'} : item)});
  } finally {if (epoch === session) {sending = false; emit({action:''});}}
}
export async function sendChat() {
  const body = snapshot.draft.trim(), id = snapshot.selectedId;
  if (!id || !body || sending) return;
  if (!wsReady) {emit({error:'Reconnecting. Your draft is kept; send when connected.'}); return;}
  const clientId = requestId();
  const message: Message = {id:`pending-${clientId}`, client_message_id:clientId, conversation_id:id, sender_id:snapshot.userId, body, created_at:new Date().toISOString(), delivery:'sending'};
  emit({draft:'', messages:[...snapshot.messages, message]});
  await deliver(message);
}
export async function retryChatMessage(id: string) {
  if (sending) return;
  const message = snapshot.messages.find(item => item.id === id && item.delivery === 'failed');
  if (!message) return;
  emit({messages:snapshot.messages.map(item => item.id === id ? {...item, delivery:'sending'} : item)});
  await deliver(message);
}
export async function blockOpenChat() {
  const conversation = snapshot.conversations.find(c => c.id === snapshot.selectedId);
  if (!conversation) return;
  emit({action:'block', error:''});
  try {await api('/v1/blocks','POST',{user_id:conversation.other_user_id}); closeChat(); await refreshInbox();}
  catch (error) {emit({error:(error as Error).message});} finally {emit({action:''});}
}
export async function respondToInterest(id: string, accept: boolean) {
  emit({action:id, error:''});
  try {recordInterest(await api<Interest>(`/v1/interests/${encodeURIComponent(id)}/respond`,'POST',{accept})); await refreshInbox();}
  catch (error) {emit({error:(error as Error).message});} finally {emit({action:''});}
}
export async function markNotificationsRead(ids: string[]) {
  if (!ids.length) return;
  const epoch = session, before = snapshot.notifications;
  emit({notifications:before.map(n => ids.includes(n.id) ? {...n, read:true, read_at:n.read_at || new Date().toISOString()} : n)});
  try {for (let offset=0; offset<ids.length; offset+=200) await api('/v1/notifications/read','POST',{ids:ids.slice(offset,offset+200)});}
  catch (error) {if (epoch === session) emit({notifications:snapshot.notifications.map(current => {const previous=before.find(old => old.id===current.id); return ids.includes(current.id) && previous ? {...current,read:previous.read,read_at:previous.read_at} : current;}), error:(error as Error).message});}
}
export function openNotification(notification: AppNotification) {
  void markNotificationsRead([notification.id]);
  const kind = notificationKind(notification), id = notification.conversation_id || notification.interest_id;
  if (kind === 'message' || kind === 'accepted') {if (id) void openChat(id); else navigateTo?.('chat');}
  else navigateTo?.('connections');
}
export function wsStatusLabel(status: WsStatus) {return status === 'connected' ? 'Connected' : status === 'disconnected' ? 'Offline' : 'Reconnecting…';}
export function useRealtime() {
  const state = useSyncExternalStore(subscribe, getSnapshot, getSnapshot);
  return useMemo(() => {
    const unreadNotificationIds = new Set(state.notifications.filter(n => !n.read && !n.read_at).map(n => n.id));
    return {...state, unreadNotificationIds, unreadNotificationCount:unreadNotificationIds.size,
      unreadMessageCount:state.conversations.reduce((sum,c) => sum+(c.unread_count || 0),0),
      pendingIncoming:state.interests.filter(i => i.recipient_id === state.userId && i.status === 'pending').length,
      outgoingPending:state.interests.filter(i => i.sender_id === state.userId && i.status === 'pending').length,
      selected:state.conversations.find(c => c.id === state.selectedId) || null};
  }, [state]);
}

import React, {memo, useEffect, useMemo, useRef, useState} from 'react';
import {
  ActivityIndicator,
  Image,
  KeyboardAvoidingView,
  Platform,
  Pressable,
  ScrollView,
  StyleSheet,
  Text,
  TextInput,
  View,
} from 'react-native';
import {Conversation, Message} from '../lib/api';
import {listPublicPhotos, photoCardUrl} from '../lib/media';
import {
  blockOpenChat,
  closeChat,
  loadOlderMessages,
  openChat,
  sendChat,
  setChatVisible,
  retryChatMessage,
  setChatDraft,
  useRealtime,
} from '../lib/realtime';
import {
  dayLabel,
  initials,
  isAtOrBefore,
  sameDay,
  timeLabel,
} from '../lib/socialUi';
import {colors, fontFamilies, ui, useBreakpoint} from '../lib/theme';

function ConversationRow({
  conversation,
  userId,
  selected,
  onOpen,
}: {
  conversation: Conversation;
  userId: string;
  selected: boolean;
  onOpen: (id: string) => void;
}) {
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
          <Text style={s.conversationName} numberOfLines={1}>
            {conversation.other_name || 'Connection'}
          </Text>
          <Text style={s.conversationTime}>{timeLabel(conversation.last_message_at)}</Text>
        </View>
        <View style={s.conversationBottomRow}>
          <Text numberOfLines={1} style={[s.conversationPreview, unread > 0 && s.conversationPreviewUnread]}>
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
}

const MemoConversationRow = memo(ConversationRow);

function MessageBubble({
  message,
  mine,
  showDay,
  showSender,
  seen,
  otherName,
}: {
  message: Message;
  mine: boolean;
  showDay: boolean;
  showSender: boolean;
  seen: boolean;
  otherName: string;
}) {
  const day = showDay ? dayLabel(message.created_at) : '';
  const time = new Date(message.created_at).toLocaleTimeString([], {hour: '2-digit', minute: '2-digit'});
  return (
    <View>
      {showDay && (
        <View style={s.dayRow}>
          <View style={s.dayLine} />
          <Text style={s.dayText}>{day}</Text>
          <View style={s.dayLine} />
        </View>
      )}
      <View style={[s.messageRow, mine ? s.messageRowMine : s.messageRowTheirs]}>
        <View style={[s.message, mine ? s.sent : s.received]}>
          {showSender && <Text style={s.sender}>{otherName}</Text>}
          <Text style={mine ? s.sentBody : ui.text}>{message.body}</Text>
          <View style={s.messageMetaRow}>
            <Text style={[s.messageTime, mine && s.messageTimeMine]}>{time}</Text>
            {mine && (
              <Text style={[s.messageState, s.messageStateMine, seen && s.messageSeen]}>
                {message.delivery === 'sending' ? 'Sending…' : message.delivery === 'failed' ? 'Not confirmed' : seen ? 'Seen' : 'Sent'}
              </Text>
            )}
          </View>
          {mine && message.delivery === 'failed' && <Pressable accessibilityRole="button" accessibilityLabel="Retry message" onPress={() => void retryChatMessage(message.id)}>
            <Text style={s.messageStateMine}>Retry ↻</Text>
          </Pressable>}
        </View>
      </View>
    </View>
  );
}

const MemoMessageBubble = memo(MessageBubble);

export default function ChatScreen({onBack}: {onBack?: () => void} = {}) {
  useEffect(() => {setChatVisible(true); return () => setChatVisible(false);}, []);
  const {isMobile} = useBreakpoint();
  const {
    userId,
    conversations,
    selected,
    selectedId,
    messages,
    draft,
    action,
    error,
    loading,
    unreadMessageCount,
    wsStatus,
    hasMoreMessages,
    loadingOlder,
  } = useRealtime();
  const [search, setSearch] = useState('');
  const otherUserId = selected?.other_user_id || '';
  const [otherPhotoUrl, setOtherPhotoUrl] = useState<string | undefined>(undefined);
  useEffect(() => {
    let alive = true;
    if (!otherUserId) {
      setOtherPhotoUrl(undefined);
      return;
    }
    listPublicPhotos(otherUserId)
      .then(res => {
        if (alive) setOtherPhotoUrl(photoCardUrl(res.assets?.[0]));
      })
      .catch(() => {
        if (alive) setOtherPhotoUrl(undefined);
      });
    return () => {
      alive = false;
    };
  }, [otherUserId]);
  const messagesRef = useRef<any>(null);
  const scrollOffsetRef = useRef(0);
  const contentHeightRef = useRef(0);
  const preserveScrollRef = useRef(false);
  const tailIdRef = useRef<string | undefined>(undefined);

  function onMessagesScroll(event: any) {
    scrollOffsetRef.current = event?.nativeEvent?.contentOffset?.y ?? 0;
  }
  function onMessagesContentSizeChange(_width: number, height: number) {
    const tail = messages.length ? messages[messages.length - 1].id : undefined;
    if (preserveScrollRef.current) {
      // Older history was prepended: keep the currently visible messages in place.
      const grew = height - contentHeightRef.current;
      messagesRef.current?.scrollTo({y: Math.max(0, scrollOffsetRef.current + grew), animated: false});
      preserveScrollRef.current = false;
    } else if (tail !== tailIdRef.current) {
      messagesRef.current?.scrollToEnd({animated: false});
    }
    contentHeightRef.current = height;
    tailIdRef.current = tail;
  }
  function onLoadOlder() {
    preserveScrollRef.current = true;
    void loadOlderMessages();
  }
  const filtered = useMemo(() => {
    const query = search.trim().toLowerCase();
    const sorted = [...conversations].sort((a,b) => (Date.parse(b.last_message_at || '') || 0) - (Date.parse(a.last_message_at || '') || 0));
    if (!query) return sorted;
    return sorted.filter(c =>
      c.other_name?.toLowerCase().includes(query) ||
      c.last_message?.toLowerCase().includes(query)
    );
  }, [conversations, search]);

  const showList = !isMobile || !selected;
  const showThread = !isMobile || !!selected;

  function onComposerKeyPress(event: any) {
    if (Platform.OS !== 'web') return;
    if (event?.nativeEvent?.key === 'Enter' && !event?.nativeEvent?.shiftKey) {
      event.preventDefault?.();
      void sendChat();
    }
  }

  return (
    <View style={s.workspace} testID="chat-workspace">
      {showList && (
        <View style={[s.sidebar, isMobile && s.sidebarMobile]}>
          <View style={s.sidebarHeader}>
            {isMobile && !!onBack && (
              <Pressable
                accessibilityRole="button"
                accessibilityLabel="ย้อนกลับ"
                testID="chat-list-back"
                onPress={onBack}
                style={s.listBackBtn}
                hitSlop={8}
              >
                <Text style={s.listBackText}>‹</Text>
              </Pressable>
            )}
            <View style={s.sidebarTitleCol}>
              <Text style={s.section}>Your conversations</Text>
            </View>
            {unreadMessageCount > 0 && (
              <View style={s.unreadBadge}>
                <Text style={s.unreadBadgeText}>{unreadMessageCount} new</Text>
              </View>
            )}
          </View>
          <Text style={s.sidebarHint}>
            Your conversations, all in one place.
          </Text>
          {conversations.length > 0 && (
            <TextInput
              accessibilityLabel="Search conversations"
              style={[ui.input, s.searchInput]}
              value={search}
              onChangeText={setSearch}
              placeholder="Search conversations"
              placeholderTextColor={colors.muted}
            />
          )}
          {loading && <ActivityIndicator color={colors.primary} accessibilityLabel="Loading conversations" />}
          {!conversations.length && !loading && (
            <Text style={[ui.text, s.emptyText]}>When interest is mutual, your chat appears here.</Text>
          )}
          {conversations.length > 0 && !filtered.length && (
            <Text style={[ui.text, s.emptyText]}>No conversations match “{search.trim()}”.</Text>
          )}
          <ScrollView style={s.sidebarList} keyboardShouldPersistTaps="handled">
            {filtered.map(c => (
              <MemoConversationRow
                key={c.id}
                conversation={c}
                userId={userId}
                selected={selectedId === c.id}
                onOpen={id => void openChat(id)}
              />
            ))}
          </ScrollView>
        </View>
      )}

      {showThread && (
        <KeyboardAvoidingView
          behavior={Platform.OS === 'ios' ? 'padding' : undefined}
          keyboardVerticalOffset={Platform.OS === 'ios' ? 88 : 0}
          style={[s.thread, isMobile && s.threadMobile]}
          testID={selected ? 'conversation' : undefined}
        >
          {!selected ? (
            <View style={s.emptyThread}>
              <View style={s.mutualHeartCircle}>
                <Text style={s.mutualHeartIcon}>♥</Text>
              </View>
              <Text style={s.mutualTitle}>Pick a conversation</Text>
              <Text style={s.mutualSubtitle}>
                Mutual matches live here. Choose someone to continue your conversation.
              </Text>
            </View>
          ) : (
            <>
              <View style={s.chatHeader}>
                <View style={s.chatIdentity}>
                  {isMobile && (
                    <Pressable
                      accessibilityRole="button"
                      accessibilityLabel="Back to conversations"
                      onPress={closeChat}
                      style={s.backBtn}
                    >
                      <Text style={s.backText}>←</Text>
                    </Pressable>
                  )}
                  {otherPhotoUrl ? (
                    <Image
                      source={{uri: otherPhotoUrl}}
                      style={[s.avatar, s.chatAvatar, s.chatAvatarImg]}
                      accessibilityLabel={selected.other_name}
                    />
                  ) : (
                    <View style={[s.avatar, s.chatAvatar]}>
                      <Text style={[s.avatarText, s.avatarTextOnDark]}>
                        {initials(selected.other_name || 'Connection')}
                      </Text>
                    </View>
                  )}
                  <View style={s.chatNameCol}>
                    <Text style={s.chatName} numberOfLines={1}>{selected.other_name}</Text>
                    <Text style={s.chatMeta}>You both said yes</Text>
                  </View>
                </View>
                <Pressable
                  accessibilityRole="button"
                  accessibilityLabel={`Block ${selected.other_name}`}
                  disabled={!!action}
                  onPress={() => void blockOpenChat()}
                  style={s.blockButton}
                >
                  <Text style={s.block}>Block</Text>
                </Pressable>
              </View>

              {!!error && <Text accessibilityRole="alert" style={ui.error}>{error}</Text>}

              <ScrollView
                ref={messagesRef}
                style={s.messageList}
                contentContainerStyle={s.messageListContent}
                keyboardShouldPersistTaps="handled"
                scrollEventThrottle={16}
                onScroll={onMessagesScroll}
                onContentSizeChange={onMessagesContentSizeChange}
              >
                <View style={s.mutualIntro}>
                  <Text style={s.mutualTitle}>It’s mutual.</Text>
                  <Text style={s.mutualSubtitle}>
                    You both said yes. Start with something small and honest.
                  </Text>
                </View>
                {hasMoreMessages && (
                  <Pressable
                    accessibilityRole="button"
                    accessibilityLabel="Load earlier messages"
                    disabled={loadingOlder}
                    onPress={onLoadOlder}
                    style={s.loadOlderBtn}
                  >
                    {loadingOlder
                      ? <ActivityIndicator color={colors.primary} />
                      : <Text style={s.loadOlderText}>Load earlier messages</Text>}
                  </Pressable>
                )}
                {action === 'open' && !messages.length && (
                  <ActivityIndicator accessibilityLabel="Loading messages" color={colors.primary} />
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

              {wsStatus !== 'connected' && <Text accessibilityLiveRegion="polite" style={s.sidebarHint}>Reconnecting… Your draft is safe. You can send once connected.</Text>}
              <View style={s.composer}>
                <TextInput
                  accessibilityLabel="Message"
                  style={[ui.input, s.composerInput]}
                  value={draft}
                  onChangeText={setChatDraft}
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
                    disabled={!!action || !draft.trim() || wsStatus !== 'connected'}
                    style={[ui.button, s.sendButton, (!!action || !draft.trim() || wsStatus !== 'connected') && s.disabled]}
                    onPress={() => void sendChat()}
                  >
                    {action === 'send'
                      ? <ActivityIndicator color={colors.white} />
                      : <Text style={ui.buttonText}>Send</Text>}
                  </Pressable>
                </View>
              </View>
            </>
          )}
        </KeyboardAvoidingView>
      )}
    </View>
  );
}

const s = StyleSheet.create({
  workspace: {
    flex: 1,
    minHeight: 0,
    flexDirection: 'row',
    borderWidth: 1,
    borderColor: colors.line,
    borderRadius: 20,
    overflow: 'hidden',
    backgroundColor: colors.surface,
  },
  sidebar: {
    width: 320,
    borderRightWidth: 1,
    borderRightColor: colors.line,
    padding: 16,
    backgroundColor: colors.surfaceWarm,
  },
  sidebarMobile: {
    width: '100%',
    borderRightWidth: 0,
  },
  sidebarHeader: {
    flexDirection: 'row',
    alignItems: 'center',
    justifyContent: 'space-between',
    marginBottom: 6,
  },
  listBackBtn: {
    paddingRight: 6,
    paddingVertical: 2,
  },
  listBackText: {
    fontSize: 26,
    lineHeight: 28,
    color: colors.ink,
  },
  sidebarTitleCol: {
    flex: 1,
  },
  section: {
    fontSize: 17,
    fontWeight: '600',
    color: colors.ink,
  },
  sidebarHint: {
    fontSize: 12,
    color: colors.muted,
    marginBottom: 10,
    lineHeight: 18,
  },
  searchInput: {
    marginBottom: 10,
    paddingVertical: 10,
  },
  sidebarList: {
    flex: 1,
  },
  emptyText: {
    color: colors.inkSecondary,
    fontSize: 14,
  },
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
  conversationCard: {
    flexDirection: 'row',
    alignItems: 'center',
    gap: 12,
    paddingVertical: 12,
    paddingHorizontal: 12,
    borderWidth: 1,
    borderColor: colors.lineSoft,
    borderRadius: 12,
    backgroundColor: colors.surface,
    marginBottom: 8,
  },
  conversationCardActive: {
    borderColor: colors.ink,
    backgroundColor: colors.surface,
  },
  conversationBody: {flex: 1, minWidth: 0},
  conversationTopRow: {
    flexDirection: 'row',
    justifyContent: 'space-between',
    gap: 10,
  },
  conversationName: {
    flex: 1,
    fontSize: 14,
    fontWeight: '600',
    color: colors.ink,
  },
  conversationTime: {fontSize: 11, color: colors.muted},
  conversationBottomRow: {
    flexDirection: 'row',
    alignItems: 'center',
    gap: 8,
    marginTop: 3,
  },
  conversationPreview: {flex: 1, fontSize: 12, color: colors.inkSecondary},
  conversationPreviewUnread: {color: colors.ink, fontWeight: '500'},
  unreadPill: {
    minWidth: 18,
    paddingHorizontal: 6,
    borderRadius: 999,
    backgroundColor: colors.ink,
    alignItems: 'center',
  },
  unreadPillText: {fontSize: 10, fontWeight: '600', color: colors.white},
  conversationArrow: {fontSize: 12, color: colors.muted},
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
  avatarActive: {borderColor: colors.ink},
  avatarText: {
    fontSize: 13,
    fontWeight: '600',
    color: colors.inkSecondary,
  },
  avatarTextOnDark: {color: colors.white},
  thread: {flex: 1, minWidth: 0, minHeight: 0, backgroundColor: colors.surface},
  threadMobile: {width: '100%'},
  emptyThread: {
    flex: 1,
    alignItems: 'center',
    justifyContent: 'center',
    padding: 32,
    gap: 8,
  },
  chatHeader: {
    flexDirection: 'row',
    justifyContent: 'space-between',
    alignItems: 'center',
    gap: 10,
    paddingHorizontal: 12,
    paddingVertical: 8,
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
  backBtn: {paddingRight: 4, paddingVertical: 6},
  backText: {fontSize: 20, color: colors.ink},
  chatAvatar: {
    width: 36,
    height: 36,
    borderRadius: 18,
    backgroundColor: colors.ink,
    borderColor: colors.ink,
  },
  chatAvatarImg: {
    backgroundColor: colors.line,
  },
  chatNameCol: {flex: 1, minWidth: 0},
  chatName: {
    fontFamily: fontFamilies.serif,
    fontSize: 16,
    lineHeight: 20,
    fontWeight: '600',
    color: colors.ink,
  },
  chatMeta: {fontSize: 11, color: colors.muted, marginTop: 2},
  blockButton: {
    paddingVertical: 6,
    paddingHorizontal: 10,
    borderRadius: 999,
    borderWidth: 1,
    borderColor: colors.line,
  },
  block: {fontSize: 12, fontWeight: '500', color: colors.error},
  messageList: {flex: 1},
  messageListContent: {paddingHorizontal: 20, paddingVertical: 14},
  loadOlderBtn: {
    alignSelf: 'center',
    paddingVertical: 8,
    paddingHorizontal: 16,
    borderRadius: 999,
    borderWidth: 1,
    borderColor: colors.line,
    backgroundColor: colors.surfaceWarm,
    marginBottom: 8,
    minHeight: 34,
    justifyContent: 'center',
  },
  loadOlderText: {fontSize: 12, fontWeight: '500', color: colors.inkSecondary},
  mutualIntro: {alignItems: 'center', paddingVertical: 18, gap: 6},
  mutualHeartCircle: {
    width: 52,
    height: 52,
    borderRadius: 26,
    backgroundColor: colors.coralSoft,
    alignItems: 'center',
    justifyContent: 'center',
  },
  mutualHeartIcon: {fontSize: 20, color: colors.coralText},
  mutualTitle: {
    fontFamily: fontFamilies.serif,
    fontSize: 26,
    lineHeight: 32,
    fontWeight: '500',
    color: colors.ink,
  },
  mutualSubtitle: {
    fontSize: 13,
    lineHeight: 20,
    color: colors.inkSecondary,
    textAlign: 'center',
    maxWidth: 300,
  },
  dayRow: {flexDirection: 'row', alignItems: 'center', gap: 10, marginVertical: 12},
  dayLine: {flex: 1, height: 1, backgroundColor: colors.line},
  dayText: {
    fontSize: 10,
    fontWeight: '500',
    letterSpacing: 0.6,
    textTransform: 'uppercase',
    color: colors.muted,
  },
  messageRow: {flexDirection: 'row', marginVertical: 2},
  messageRowMine: {justifyContent: 'flex-end'},
  messageRowTheirs: {justifyContent: 'flex-start'},
  message: {
    padding: 14,
    borderRadius: 18,
    borderWidth: 1,
    borderColor: colors.line,
    marginVertical: 5,
    maxWidth: '90%',
  },
  sent: {
    backgroundColor: colors.ink,
    borderColor: colors.ink,
    alignSelf: 'flex-end',
    borderBottomRightRadius: 6,
  },
  sentBody: {fontSize: 14, lineHeight: 22, color: colors.white},
  received: {
    backgroundColor: colors.surfaceWarm,
    borderColor: colors.lineSoft,
    alignSelf: 'flex-start',
    borderBottomLeftRadius: 6,
  },
  sender: {fontSize: 11, fontWeight: '600', color: colors.coralText, marginBottom: 4},
  messageMetaRow: {
    flexDirection: 'row',
    justifyContent: 'flex-end',
    gap: 6,
    marginTop: 4,
  },
  messageTime: {fontSize: 10, color: colors.muted},
  messageTimeMine: {color: 'rgba(255,255,255,0.6)'},
  messageState: {fontSize: 10, fontWeight: '500', color: colors.muted},
  messageStateMine: {color: 'rgba(255,255,255,0.6)'},
  messageSeen: {color: colors.coralSoft},
  composer: {
    borderTopWidth: 1,
    borderTopColor: colors.line,
    paddingHorizontal: 16,
    paddingVertical: 12,
  },
  composerInput: {minHeight: 46, maxHeight: 140, textAlignVertical: 'top'},
  composerFooter: {
    flexDirection: 'row',
    alignItems: 'center',
    justifyContent: 'space-between',
    marginTop: 10,
  },
  counter: {fontSize: 11, color: colors.muted},
  sendButton: {marginTop: 0, paddingVertical: 10, paddingHorizontal: 20, minWidth: 84},
  disabled: {opacity: 0.45},
});

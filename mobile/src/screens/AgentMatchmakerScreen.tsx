import React, { useCallback, useEffect, useRef, useState } from 'react';
import {
  ActivityIndicator,
  Animated,
  KeyboardAvoidingView,
  Modal,
  Platform,
  Pressable,
  SafeAreaView,
  ScrollView,
  StyleSheet,
  Text,
  TextInput,
  useWindowDimensions,
  View,
} from 'react-native';
import { PersonaMatchCard } from '../components/PersonaMatchCard';
import { api, Interest } from '../lib/api';
import { recordInterest, useRealtime } from '../lib/realtime';
import {
  errorText,
  PersonaMatch,
  personaApi,
  percentage,
} from '../lib/persona';
import { colors, fontFamilies, ui } from '../lib/theme';

type Props = {
  userId: string;
  onEdit: () => void;
  onNavigateToPeopleChat?: () => void;
};

interface ChatMessage {
  id: string;
  role: 'user' | 'assistant';
  text: string;
  createdAt: string;
  matches?: PersonaMatch[];
  searchQuery?: string;
}

const QUICK_PROMPTS = [
  'มึงๆ มีหนุ่มตี๋จุฬาแนะนำไหม 🎓',
  'หาสาวฝรั่งสายลุย 🌍',
  'ขอคนไม่สูบบุหรี่ 🚭',
  'ชอบไปดูคอนเสิร์ตเหมือนกัน 🎵',
  'ทาสแมว/รักสัตว์ 🐾',
  'ขอคนสายสุขภาพ ฟิตเนส 💪',
];

export default function AgentMatchmakerScreen({ userId, onEdit, onNavigateToPeopleChat }: Props) {
  const { width } = useWindowDimensions();
  const isWideWeb = width >= 820;

  const [messages, setMessages] = useState<ChatMessage[]>([]);
  const [inputText, setInputText] = useState('');
  const [loading, setLoading] = useState(true);
  const [sending, setSending] = useState(false);
  const [partnerPrompt, setPartnerPrompt] = useState('');
  const [displayName, setDisplayName] = useState('');

  // Card interaction state
  const [sendingNoticeById, setSendingNoticeById] = useState<Record<string, boolean>>({});
  const [noticedById, setNoticedById] = useState<Record<string, boolean>>({});
  const [skippedById, setSkippedById] = useState<Record<string, boolean>>({});
  const [expandedCardId, setExpandedCardId] = useState<string | null>(null);

  const scrollViewRef = useRef<ScrollView>(null);
  const loadingProgress = useRef(new Animated.Value(0)).current;

  // Realtime interests to sync noticed status
  const { interests: liveInterests } = useRealtime();
  useEffect(() => {
    if (!liveInterests) return;
    const noticedMap: Record<string, boolean> = {};
    for (const item of liveInterests) {
      if (item.sender_id === userId) {
        noticedMap[item.recipient_id] = true;
      }
    }
    setNoticedById((prev) => ({ ...prev, ...noticedMap }));
  }, [liveInterests, userId]);

  // Loading animation
  useEffect(() => {
    if (!sending && !loading) return;
    loadingProgress.setValue(0);
    const anim = Animated.loop(
      Animated.sequence([
        Animated.timing(loadingProgress, { toValue: 1, duration: 900, useNativeDriver: false }),
        Animated.timing(loadingProgress, { toValue: 0, duration: 900, useNativeDriver: false }),
      ])
    );
    anim.start();
    return () => anim.stop();
  }, [sending, loading, loadingProgress]);

  // Auto scroll to bottom when messages update
  const scrollToBottom = useCallback(() => {
    setTimeout(() => {
      scrollViewRef.current?.scrollToEnd({ animated: true });
    }, 150);
  }, []);

  // Initial load: fetch persona and baseline matches
  useEffect(() => {
    let active = true;
    (async () => {
      try {
        setLoading(true);
        const personaData = await personaApi.get();
        if (!active) return;

        const pPrompt = personaData.partner_prompt || '';
        const name = personaData.identity?.display_name || personaData.persona?.self_profile?.display_name || 'แก';
        setPartnerPrompt(pPrompt);
        setDisplayName(name);

        // Fetch initial matches based on Prompt 2
        let initialMatches: PersonaMatch[] = [];
        try {
          const matchRes = await personaApi.matches();
          initialMatches = matchRes.matches || [];
        } catch {
          // fallback gracefully
        }

        const greetingText = `โย่ว ${name}! เราเป็น AI เพื่อนช่วยหาคู่ของแกเอง 🤖✨\n\nเราจำสเปคตั้งต้นที่แกบอกไว้ได้หมดแล้วนะ:\n"${pPrompt || 'คนที่เข้ากับเราได้ดี'}"\n\nเดี๋ยวเราโยนคนที่เข้าตามาให้ดูดิ๊ หรืออยากได้แบบไหนเป็นพิเศษ เช่น "มึงๆ มีหนุ่มตี๋จุฬาแนะนำไหม" พิมพ์บอกเราได้ตลอดเลยนะแก!`;

        setMessages([
          {
            id: 'init-1',
            role: 'assistant',
            text: greetingText,
            createdAt: new Date().toLocaleTimeString('th-TH', { hour: '2-digit', minute: '2-digit' }),
            matches: initialMatches,
          },
        ]);
      } catch (e) {
        setMessages([
          {
            id: 'err-init',
            role: 'assistant',
            text: 'ยินดีต้อนรับนะแก! ลองบอกสเปคคนที่กำลังตามหามาได้เลย เดี๋ยวเราสแกนหาให้!',
            createdAt: new Date().toLocaleTimeString('th-TH', { hour: '2-digit', minute: '2-digit' }),
          },
        ]);
      } finally {
        if (active) setLoading(false);
        scrollToBottom();
      }
    })();
    return () => {
      active = false;
    };
  }, [scrollToBottom]);

  // Send message to Agent
  const handleSendMessage = async (textToSend?: string) => {
    const text = (textToSend ?? inputText).trim();
    if (!text || sending) return;

    setInputText('');
    const userMsgId = `user-${Date.now()}`;
    const newMsg: ChatMessage = {
      id: userMsgId,
      role: 'user',
      text,
      createdAt: new Date().toLocaleTimeString('th-TH', { hour: '2-digit', minute: '2-digit' }),
    };

    const updatedMessages = [...messages, newMsg];
    setMessages(updatedMessages);
    scrollToBottom();
    setSending(true);

    try {
      // Build history for backend LLM
      const history = updatedMessages.slice(-6).map((m) => ({
        role: m.role,
        content: m.text,
      }));

      const res = await personaApi.agentChat(text, history);

      const agentMsg: ChatMessage = {
        id: `agent-${Date.now()}`,
        role: 'assistant',
        text: res.reply || 'จัดให้เลยแก! ลองดูคนพวกนี้ดิ๊',
        createdAt: new Date().toLocaleTimeString('th-TH', { hour: '2-digit', minute: '2-digit' }),
        matches: res.matches && res.matches.length > 0 ? res.matches : undefined,
        searchQuery: res.search_query || undefined,
      };

      setMessages((prev) => [...prev, agentMsg]);
    } catch (e) {
      const errMsg: ChatMessage = {
        id: `agent-err-${Date.now()}`,
        role: 'assistant',
        text: 'อุ๊ย ระบบสะดุดนิดนึงแก ลองพิมพ์บอกใหม่อีกทีดิ๊!',
        createdAt: new Date().toLocaleTimeString('th-TH', { hour: '2-digit', minute: '2-digit' }),
      };
      setMessages((prev) => [...prev, errMsg]);
    } finally {
      setSending(false);
      scrollToBottom();
    }
  };

  // Handle notice action on card
  const handleNotice = async (match: PersonaMatch) => {
    const candidateId = match.user_id;
    if (sendingNoticeById[candidateId] || noticedById[candidateId]) return;

    setSendingNoticeById((prev) => ({ ...prev, [candidateId]: true }));
    try {
      const response = await api<Interest>('/v1/interests', 'POST', {
        recipient_id: candidateId,
        note: `AI Match (${percentage(match.score)})`,
      });
      recordInterest(response);
      setNoticedById((prev) => ({ ...prev, [candidateId]: true }));

      // Agent friendly toast message in chat
      const candidateName = match.display_name || 'คนนี้';
      const cheerMsg: ChatMessage = {
        id: `notice-cheer-${Date.now()}`,
        role: 'assistant',
        text: `ส่ง Notice ให้ ${candidateName} เรียบร้อยแล้วแก! 🎉\nถ้าเขาตอบรับ Notice แชทจะไปขึ้นที่แท็บ "แชทกับคน" ทันทีนะ!`,
        createdAt: new Date().toLocaleTimeString('th-TH', { hour: '2-digit', minute: '2-digit' }),
      };
      setMessages((prev) => [...prev, cheerMsg]);
      scrollToBottom();
    } catch (e) {
      // already noticed or handled
      setNoticedById((prev) => ({ ...prev, [candidateId]: true }));
    } finally {
      setSendingNoticeById((prev) => ({ ...prev, [candidateId]: false }));
    }
  };

  // Handle skip action on card
  const handleSkip = (candidateId: string, name: string) => {
    setSkippedById((prev) => ({ ...prev, [candidateId]: true }));
  };

  return (
    <SafeAreaView style={styles.safeArea}>
      <KeyboardAvoidingView
        behavior={Platform.OS === 'ios' ? 'padding' : undefined}
        style={styles.keyboardContainer}
      >
        {/* Header */}
        <View style={styles.header}>
          <View style={styles.headerTitleRow}>
            <View style={styles.avatarCircle}>
              <Text style={styles.avatarIcon}>🤖</Text>
            </View>
            <View style={styles.headerTextGroup}>
              <View style={styles.nameBadgeRow}>
                <Text style={styles.headerName}>AI Wingman</Text>
                <View style={styles.onlinePill}>
                  <View style={styles.onlineDot} />
                  <Text style={styles.onlineText}>พร้อมหาคู่</Text>
                </View>
              </View>
              <Text style={styles.headerSubtitle} numberOfLines={1}>
                {partnerPrompt ? `สเปค: "${partnerPrompt}"` : 'เพื่อนซี้ AI ช่วยหาแฟน/หาคู่'}
              </Text>
            </View>
          </View>
        </View>

        {/* Chat Feed */}
        <ScrollView
          ref={scrollViewRef}
          style={styles.scrollArea}
          contentContainerStyle={[
            styles.scrollContent,
            isWideWeb && { maxWidth: 760, alignSelf: 'center', width: '100%' },
          ]}
          keyboardShouldPersistTaps="handled"
        >
          {loading && (
            <View style={styles.initialLoadingBox}>
              <ActivityIndicator size="small" color={colors.accent} />
              <Text style={styles.initialLoadingText}>กำลังโหลดข้อมูลสเปคและเตรียมผู้ช่วย AI...</Text>
            </View>
          )}

          {messages.map((msg) => {
            const isUser = msg.role === 'user';
            return (
              <View
                key={msg.id}
                style={[
                  styles.messageRow,
                  isUser ? styles.messageRowUser : styles.messageRowAgent,
                ]}
              >
                {!isUser && (
                  <View style={styles.agentAvatarMini}>
                    <Text style={{ fontSize: 13 }}>🤖</Text>
                  </View>
                )}
                <View style={[styles.bubbleWrapper, isUser && { alignItems: 'flex-end' }]}>
                  <View
                    style={[
                      styles.bubble,
                      isUser ? styles.bubbleUser : styles.bubbleAgent,
                    ]}
                  >
                    <Text
                      style={[
                        styles.bubbleText,
                        isUser ? styles.bubbleTextUser : styles.bubbleTextAgent,
                      ]}
                    >
                      {msg.text}
                    </Text>
                  </View>

                  <Text style={styles.timestampText}>{msg.createdAt}</Text>

                  {/* Embedded Match Cards inside Agent Message */}
                  {!isUser && msg.matches && msg.matches.length > 0 && (
                    <View style={styles.cardsStreamContainer}>
                      <Text style={styles.cardsStreamHeader}>
                        ✨ คัดมาให้ {msg.matches.length} คนที่ตรงใจแก:
                      </Text>
                      {msg.matches.map((item, index) => {
                        const isSkipped = !!skippedById[item.user_id];
                        const isNoticed = !!noticedById[item.user_id];
                        const isSending = !!sendingNoticeById[item.user_id];

                        if (isSkipped) {
                          return (
                            <View key={item.user_id} style={styles.skippedPlaceholder}>
                              <Text style={styles.skippedText}>
                                ✕ ข้าม {item.display_name} แล้ว
                              </Text>
                            </View>
                          );
                        }

                        return (
                          <View key={item.user_id} style={styles.cardContainer}>
                            <PersonaMatchCard
                              match={item}
                              slotIndex={index}
                              totalSlots={msg.matches?.length || 1}
                              isExpanded={expandedCardId === item.user_id}
                              isSending={!!sendingNoticeById[item.user_id]}
                              isNoticed={!!noticedById[item.user_id]}
                              onToggleExpand={() =>
                                setExpandedCardId(
                                  expandedCardId === item.user_id ? null : item.user_id
                                )
                              }
                              onNotice={async () => {
                                await handleNotice(item);
                                return true;
                              }}
                              onSwap={() => handleSkip(item.user_id, item.display_name)}
                            />
                          </View>
                        );
                      })}
                    </View>
                  )}
                </View>
              </View>
            );
          })}

          {sending && (
            <View style={[styles.messageRow, styles.messageRowAgent]}>
              <View style={styles.agentAvatarMini}>
                <Text style={{ fontSize: 13 }}>🤖</Text>
              </View>
              <View style={[styles.bubble, styles.bubbleAgent, { flexDirection: 'row', alignItems: 'center', gap: 6 }]}>
                <ActivityIndicator size="small" color={colors.accent} />
                <Text style={styles.bubbleTextAgent}>กำลังสแกนหาคนที่ตรงสเปค...</Text>
              </View>
            </View>
          )}
        </ScrollView>

        {/* Quick Suggestion Chips */}
        <View style={styles.quickPromptSection}>
          <ScrollView
            horizontal
            showsHorizontalScrollIndicator={false}
            contentContainerStyle={styles.quickPromptScroll}
          >
            {QUICK_PROMPTS.map((prompt, idx) => (
              <Pressable
                key={idx}
                onPress={() => handleSendMessage(prompt.replace(/[^\u0E00-\u0E7Fa-zA-Z0-9 ]/g, '').trim())}
                style={styles.quickChip}
              >
                <Text style={styles.quickChipText}>{prompt}</Text>
              </Pressable>
            ))}
          </ScrollView>
        </View>

        {/* Input Bar */}
        <View style={styles.inputBar}>
          <TextInput
            style={styles.textInput}
            value={inputText}
            onChangeText={setInputText}
            placeholder="บอกสเปคคนที่แกตามหา หรือคุยกับเรา..."
            placeholderTextColor="#9CA3AF"
            returnKeyType="send"
            onSubmitEditing={() => handleSendMessage()}
            editable={!sending}
          />
          <Pressable
            testID="agent-chat-send"
            accessibilityRole="button"
            accessibilityLabel="ส่งข้อความ"
            onPress={() => handleSendMessage()}
            disabled={!inputText.trim() || sending}
            style={[
              styles.sendButton,
              (!inputText.trim() || sending) && styles.sendButtonDisabled,
            ]}
          >
            <Text style={styles.sendButtonText}>ส่ง</Text>
          </Pressable>
        </View>
      </KeyboardAvoidingView>
    </SafeAreaView>
  );
}

const styles = StyleSheet.create({
  safeArea: {
    flex: 1,
    backgroundColor: '#FAF8F5',
  },
  keyboardContainer: {
    flex: 1,
  },
  header: {
    paddingHorizontal: 16,
    paddingVertical: 12,
    backgroundColor: '#FFFFFF',
    borderBottomWidth: 1,
    borderBottomColor: '#EDE8E1',
  },
  headerTitleRow: {
    flexDirection: 'row',
    alignItems: 'center',
    gap: 12,
  },
  avatarCircle: {
    width: 44,
    height: 44,
    borderRadius: 22,
    backgroundColor: '#F3E8E2',
    justifyContent: 'center',
    alignItems: 'center',
    borderWidth: 1.5,
    borderColor: colors.accent,
  },
  avatarIcon: {
    fontSize: 22,
  },
  headerTextGroup: {
    flex: 1,
  },
  nameBadgeRow: {
    flexDirection: 'row',
    alignItems: 'center',
    gap: 8,
  },
  headerName: {
    fontSize: 16,
    fontFamily: fontFamilies.display,
    fontWeight: '700',
    color: '#1C1917',
  },
  onlinePill: {
    flexDirection: 'row',
    alignItems: 'center',
    backgroundColor: '#DCFCE7',
    paddingHorizontal: 8,
    paddingVertical: 2,
    borderRadius: 10,
    gap: 4,
  },
  onlineDot: {
    width: 6,
    height: 6,
    borderRadius: 3,
    backgroundColor: '#16A34A',
  },
  onlineText: {
    fontSize: 10,
    fontWeight: '600',
    color: '#15803D',
  },
  headerSubtitle: {
    fontSize: 12,
    color: '#78716C',
    marginTop: 2,
  },
  scrollArea: {
    flex: 1,
  },
  scrollContent: {
    paddingHorizontal: 14,
    paddingVertical: 16,
  },
  initialLoadingBox: {
    flexDirection: 'row',
    alignItems: 'center',
    justifyContent: 'center',
    gap: 8,
    paddingVertical: 16,
  },
  initialLoadingText: {
    fontSize: 13,
    color: '#78716C',
  },
  messageRow: {
    flexDirection: 'row',
    marginVertical: 6,
    gap: 8,
  },
  messageRowAgent: {
    justifyContent: 'flex-start',
  },
  messageRowUser: {
    justifyContent: 'flex-end',
  },
  agentAvatarMini: {
    width: 28,
    height: 28,
    borderRadius: 14,
    backgroundColor: '#F3E8E2',
    justifyContent: 'center',
    alignItems: 'center',
    marginTop: 2,
  },
  bubbleWrapper: {
    maxWidth: '85%',
  },
  bubble: {
    paddingHorizontal: 14,
    paddingVertical: 10,
    borderRadius: 18,
  },
  bubbleAgent: {
    backgroundColor: '#FFFFFF',
    borderTopLeftRadius: 4,
    borderWidth: 1,
    borderColor: '#E7E2DA',
    shadowColor: '#000',
    shadowOffset: { width: 0, height: 1 },
    shadowOpacity: 0.04,
    shadowRadius: 2,
    elevation: 1,
  },
  bubbleUser: {
    backgroundColor: colors.coral,
    borderTopRightRadius: 4,
  },
  bubbleText: {
    fontSize: 14,
    lineHeight: 20,
  },
  bubbleTextAgent: {
    color: '#1C1917',
  },
  bubbleTextUser: {
    color: '#FFFFFF',
    fontWeight: '500',
  },
  timestampText: {
    fontSize: 10,
    color: '#A8A29E',
    marginTop: 3,
    marginHorizontal: 4,
  },
  cardsStreamContainer: {
    marginTop: 10,
    width: '100%',
  },
  cardsStreamHeader: {
    fontSize: 13,
    fontWeight: '700',
    color: '#57534E',
    marginBottom: 8,
  },
  cardContainer: {
    marginBottom: 16,
  },
  skippedPlaceholder: {
    backgroundColor: '#F5F5F4',
    paddingVertical: 10,
    paddingHorizontal: 14,
    borderRadius: 12,
    marginBottom: 10,
    alignItems: 'center',
  },
  skippedText: {
    fontSize: 12,
    color: '#A8A29E',
  },
  quickPromptSection: {
    backgroundColor: '#FFFFFF',
    paddingVertical: 6,
    borderTopWidth: 1,
    borderTopColor: '#EDE8E1',
  },
  quickPromptScroll: {
    paddingHorizontal: 12,
    gap: 8,
  },
  quickChip: {
    backgroundColor: '#F5F2EB',
    paddingHorizontal: 12,
    paddingVertical: 6,
    borderRadius: 16,
    borderWidth: 1,
    borderColor: '#E6E0D5',
  },
  quickChipText: {
    fontSize: 12,
    color: '#44403C',
    fontWeight: '500',
  },
  inputBar: {
    flexDirection: 'row',
    alignItems: 'center',
    paddingHorizontal: 12,
    paddingVertical: 8,
    backgroundColor: '#FFFFFF',
    borderTopWidth: 1,
    borderTopColor: '#EDE8E1',
    gap: 8,
  },
  textInput: {
    flex: 1,
    backgroundColor: '#F5F5F4',
    borderRadius: 20,
    paddingHorizontal: 16,
    paddingVertical: 9,
    fontSize: 14,
    color: '#1C1917',
  },
  sendButton: {
    backgroundColor: colors.coral,
    paddingHorizontal: 16,
    paddingVertical: 9,
    borderRadius: 20,
    justifyContent: 'center',
    alignItems: 'center',
  },
  sendButtonDisabled: {
    backgroundColor: '#D6D3D1',
  },
  sendButtonText: {
    color: '#FFFFFF',
    fontWeight: '700',
    fontSize: 13,
  },
  modalSafeArea: {
    flex: 1,
    backgroundColor: '#FFFFFF',
  },
  modalHeader: {
    flexDirection: 'row',
    justifyContent: 'space-between',
    alignItems: 'center',
    paddingHorizontal: 16,
    paddingVertical: 14,
    borderBottomWidth: 1,
    borderBottomColor: '#E7E2DA',
  },
  modalTitle: {
    fontSize: 18,
    fontWeight: '700',
    color: '#1C1917',
  },
  modalSubtitle: {
    fontSize: 12,
    color: colors.accent,
    fontWeight: '600',
    marginTop: 2,
  },
  modalCloseButton: {
    padding: 6,
  },
  modalCloseText: {
    fontSize: 14,
    color: '#78716C',
    fontWeight: '600',
  },
  modalBody: {
    flex: 1,
    padding: 16,
  },
  modalSection: {
    marginBottom: 20,
  },
  modalSectionTitle: {
    fontSize: 14,
    fontWeight: '700',
    color: '#1C1917',
    marginBottom: 10,
  },
  reasonRow: {
    flexDirection: 'row',
    alignItems: 'flex-start',
    gap: 8,
    marginBottom: 6,
  },
  reasonBullet: {
    color: '#16A34A',
    fontWeight: '700',
  },
  reasonText: {
    fontSize: 13,
    color: '#44403C',
    flex: 1,
    lineHeight: 18,
  },
  emptyReasonText: {
    fontSize: 13,
    color: '#78716C',
    fontStyle: 'italic',
  },
  sharedTagWrap: {
    flexDirection: 'row',
    flexWrap: 'wrap',
    gap: 6,
  },
  sharedTag: {
    backgroundColor: '#F5F2EB',
    paddingHorizontal: 10,
    paddingVertical: 4,
    borderRadius: 8,
    borderWidth: 1,
    borderColor: '#E6E0D5',
  },
  sharedTagText: {
    fontSize: 12,
    color: '#44403C',
  },
  bioText: {
    fontSize: 13,
    color: '#44403C',
    lineHeight: 20,
  },
  modalFooter: {
    padding: 16,
    borderTopWidth: 1,
    borderTopColor: '#E7E2DA',
  },
  modalNoticeButton: {
    backgroundColor: '#1C1917',
    paddingVertical: 14,
    borderRadius: 12,
    alignItems: 'center',
  },
  modalNoticeButtonDisabled: {
    backgroundColor: '#78716C',
  },
  modalNoticeButtonText: {
    color: '#FFFFFF',
    fontWeight: '700',
    fontSize: 14,
  },
});

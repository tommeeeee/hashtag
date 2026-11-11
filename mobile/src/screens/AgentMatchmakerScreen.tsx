import React, { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import {
  ActivityIndicator,
  KeyboardAvoidingView,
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
import { personaApi } from '../lib/persona';
import { colors, fontFamilies, brutalShadowSm } from '../design';

type Props = {
  onBack: () => void;
  onOpenResults: (freshBatch: boolean) => void;
  initialMessages?: ChatMessage[];
  onMessagesChange?: (messages: ChatMessage[]) => void;
};

export interface ChatMessage {
  id: string;
  role: 'user' | 'assistant';
  text: string;
  createdAt: string;
  readyToSearch?: boolean;
  promptUpdated?: boolean;
}

const QUICK_PROMPTS = [
  'อยากได้คนสูง 180 ขึ้นไป 📏',
  'ชอบคนฟังเพลงป๊อป 🎵',
  'ขอคนสายออกกำลังกาย 💪',
  'ทาสแมว รักสัตว์ 🐾',
  'ไม่เอาคนสูบบุหรี่ 🚭',
  'สเปคครบแล้ว หาเลย 🔍',
];

const timeNow = () =>
  new Date().toLocaleTimeString('th-TH', { hour: '2-digit', minute: '2-digit' });

export default function AgentMatchmakerScreen({
  onBack,
  onOpenResults,
  initialMessages,
  onMessagesChange,
}: Props) {
  const { width } = useWindowDimensions();
  const isWideWeb = width >= 820;

  const [messages, setMessages] = useState<ChatMessage[]>(initialMessages ?? []);
  const [inputText, setInputText] = useState('');
  const [loading, setLoading] = useState(true);
  const [sending, setSending] = useState(false);
  const [partnerPrompt, setPartnerPrompt] = useState('');
  const [displayName, setDisplayName] = useState('');

  const scrollViewRef = useRef<React.ComponentRef<typeof ScrollView>>(null);

  // The conversation outlives navigation to the results page and back.
  useEffect(() => {
    onMessagesChange?.(messages);
  }, [messages, onMessagesChange]);

  const todayLabel = useMemo(
    () => new Date().toLocaleDateString('th-TH', { day: 'numeric', month: 'long' }),
    [],
  );

  const scrollToBottom = useCallback(() => {
    setTimeout(() => {
      scrollViewRef.current?.scrollToEnd({ animated: true });
    }, 150);
  }, []);

  useEffect(() => {
    let active = true;
    (async () => {
      try {
        setLoading(true);
        const personaData = await personaApi.get();
        if (!active) return;
        const prompt = personaData.partner_prompt || '';
        const identityName = personaData.identity
          ? [personaData.identity.first_name, personaData.identity.last_name].filter(Boolean).join(' ')
          : '';
        const name = identityName || personaData.persona?.self_profile?.display_name || 'เพื่อน';
        setPartnerPrompt(prompt);
        setDisplayName(name);
        setMessages((prev) =>
          prev.length > 0
            ? prev
            : [
                {
                  id: 'init-1',
                  role: 'assistant',
                  text: `โย่ว ${name}! เราจำสเปคคนที่แกอยากเจอได้หมดแล้วนะ ("${prompt || 'คนที่เข้ากันได้ดี'}")\n\nอยากเพิ่มหรืออยากแก้อะไรบอกเราได้เลย เช่น "ขอคนสูง 180 สายดนตรี" เดี๋ยวเราอัปเดตสเปคให้ พอแกโอเคก็กดไปดู 5 คนที่เราคัดมาให้ได้เลยแก`,
                  createdAt: timeNow(),
                },
              ],
        );
      } catch {
        if (active) {
          setMessages((prev) =>
            prev.length > 0
              ? prev
              : [
                  {
                    id: 'err-init',
                    role: 'assistant',
                    text: 'ยินดีต้อนรับนะแก! บอกสเปคคนที่กำลังตามหามาได้เลย เดี๋ยวเราจดให้!',
                    createdAt: timeNow(),
                  },
                ],
          );
        }
      } finally {
        if (active) setLoading(false);
        scrollToBottom();
      }
    })();
    return () => {
      active = false;
    };
  }, [scrollToBottom]);

  const handleSendMessage = async (textToSend?: string) => {
    const text = (textToSend ?? inputText).trim();
    if (!text || sending) return;

    setInputText('');
    const userMsg: ChatMessage = { id: `user-${Date.now()}`, role: 'user', text, createdAt: timeNow() };
    const updated = [...messages, userMsg];
    setMessages(updated);
    scrollToBottom();
    setSending(true);

    try {
      const history = updated.slice(-6).map((m) => ({ role: m.role, content: m.text }));
      const res = await personaApi.agentChat(text, history);
      if (res.partner_prompt) setPartnerPrompt(res.partner_prompt);
      setMessages((prev) => [
        ...prev,
        {
          id: `agent-${Date.now()}`,
          role: 'assistant',
          text: res.reply || 'จดสเปคให้แล้วแก อยากเพิ่มอะไรอีกไหม หรือให้หาเลย?',
          createdAt: timeNow(),
          readyToSearch: res.ready_to_search === true,
          promptUpdated: res.prompt_updated === true,
        },
      ]);
    } catch {
      setMessages((prev) => [
        ...prev,
        {
          id: `agent-err-${Date.now()}`,
          role: 'assistant',
          text: 'อุ๊ย สัญญาณสะดุดนิดนึงแก ลองพิมพ์บอกใหม่อีกทีดิ๊!',
          createdAt: timeNow(),
        },
      ]);
    } finally {
      setSending(false);
      scrollToBottom();
    }
  };

  return (
    <SafeAreaView style={styles.safeArea}>
      <KeyboardAvoidingView
        behavior={Platform.OS === 'ios' ? 'padding' : undefined}
        style={styles.keyboardContainer}
      >
        <View style={styles.header}>
          <Pressable
            onPress={onBack}
            style={styles.headerSideButton}
            hitSlop={8}
            accessibilityRole="button"
            accessibilityLabel="ย้อนกลับ"
            testID="agent-chat-back"
          >
            <Text style={styles.headerBackArrow}>‹</Text>
            <Text style={styles.headerBackText}>กลับ</Text>
          </Pressable>

          <View style={styles.headerCenter}>
            <View style={styles.avatarRing}>
              <View style={styles.avatarCircle}>
                <Text style={styles.avatarText}>A</Text>
              </View>
              <View style={styles.avatarStatusDot} />
            </View>
            <Text style={styles.headerName}>Audrey</Text>
            <Text style={styles.headerSubtitle} numberOfLines={1}>
              เพื่อนซี้ที่ช่วยจัดสเปคให้แก
            </Text>
          </View>

          <View style={styles.headerSideButton}>
            <Text style={styles.headerEditText} numberOfLines={1}>
              {displayName || ' '}
            </Text>
          </View>
        </View>

        {!!partnerPrompt && (
          <View style={[styles.specBar, isWideWeb && styles.wideCenter]}>
            <Text style={styles.specBarLabel}>สเปคตอนนี้</Text>
            <Text style={styles.specBarText} numberOfLines={2}>
              {partnerPrompt}
            </Text>
          </View>
        )}

        <ScrollView
          ref={scrollViewRef}
          style={styles.scrollArea}
          contentContainerStyle={[styles.scrollContent, isWideWeb && styles.wideCenter]}
          keyboardShouldPersistTaps="handled"
        >
          <View style={styles.timeHeaderWrap}>
            <View style={styles.timeHeaderLine} />
            <Text style={styles.timeHeaderText}>วันนี้ · {todayLabel}</Text>
            <View style={styles.timeHeaderLine} />
          </View>

          {loading && (
            <View style={styles.initialLoadingBox}>
              <ActivityIndicator size="small" color={colors.coral} />
              <Text style={styles.initialLoadingText}>กำลังตาม Audrey มาคุยด้วย...</Text>
            </View>
          )}

          {messages.map((msg) => {
            const isUser = msg.role === 'user';
            return (
              <View
                key={msg.id}
                style={[styles.messageRow, isUser ? styles.messageRowUser : styles.messageRowAgent]}
              >
                <View style={[styles.bubbleWrapper, isUser && { alignItems: 'flex-end' }]}>
                  <View style={[styles.bubble, isUser ? styles.bubbleUser : styles.bubbleAgent]}>
                    <Text style={[styles.bubbleText, isUser ? styles.bubbleTextUser : styles.bubbleTextAgent]}>
                      {msg.text}
                    </Text>
                    <Text style={[styles.bubbleTime, isUser && styles.bubbleTimeUser]}>{msg.createdAt}</Text>
                  </View>

                  {msg.promptUpdated && (
                    <View style={styles.updatedPill}>
                      <Text style={styles.updatedPillText}>✓ อัปเดตสเปคในโปรไฟล์แล้ว</Text>
                    </View>
                  )}

                  {msg.readyToSearch && (
                    <Pressable
                      testID="open-match-results"
                      accessibilityRole="button"
                      accessibilityLabel="ดูคนที่คัดมาให้"
                      onPress={() => onOpenResults(msg.promptUpdated !== true)}
                      style={[styles.resultsCta, brutalShadowSm]}
                    >
                      <Text style={styles.resultsCtaText}>ดู 5 คนที่คัดมาให้</Text>
                      <Text style={styles.resultsCtaArrow}>→</Text>
                    </Pressable>
                  )}
                </View>
              </View>
            );
          })}

          {sending && (
            <View style={[styles.messageRow, styles.messageRowAgent]}>
              <View style={styles.bubbleWrapper}>
                <View style={[styles.bubble, styles.bubbleAgent, styles.typingBubble]}>
                  <ActivityIndicator size="small" color={colors.coral} />
                  <Text style={styles.typingText}>Audrey กำลังคิด...</Text>
                </View>
              </View>
            </View>
          )}
        </ScrollView>

        <View style={styles.quickPromptSection}>
          <ScrollView
            horizontal
            showsHorizontalScrollIndicator={false}
            contentContainerStyle={styles.quickPromptScroll}
          >
            {QUICK_PROMPTS.map((prompt, idx) => (
              <Pressable
                key={prompt}
                testID={`quick-prompt-${idx}`}
                onPress={() => handleSendMessage(prompt.replace(/[^\u0E00-\u0E7Fa-zA-Z0-9 ]/g, '').trim())}
                style={styles.quickChip}
                accessibilityRole="button"
              >
                <Text style={styles.quickChipText}>{prompt}</Text>
              </Pressable>
            ))}
          </ScrollView>
        </View>

        <View style={[styles.inputBar, isWideWeb && styles.wideCenter]}>
          <View style={styles.inputPillContainer}>
            <TextInput
              style={styles.textInput}
              value={inputText}
              onChangeText={setInputText}
              placeholder="บอกสเปคคนที่อยากเจอ เช่น หนุ่มตี๋สูง 180..."
              placeholderTextColor={colors.textMuted}
              returnKeyType="send"
              onSubmitEditing={() => handleSendMessage()}
              editable={!sending}
              accessibilityLabel="ข้อความถึง Audrey"
            />
          </View>

          <Pressable
            testID="agent-chat-send"
            accessibilityRole="button"
            accessibilityLabel="ส่งข้อความ"
            onPress={() => handleSendMessage()}
            disabled={!inputText.trim() || sending}
            style={[styles.sendCircle, (!inputText.trim() || sending) && styles.sendCircleDisabled]}
          >
            <Text
              style={[styles.sendArrowText, (!inputText.trim() || sending) && styles.sendArrowTextDisabled]}
            >
              ↑
            </Text>
          </Pressable>
        </View>
      </KeyboardAvoidingView>
    </SafeAreaView>
  );
}

const styles = StyleSheet.create({
  safeArea: {
    flex: 1,
    backgroundColor: colors.background,
  },
  keyboardContainer: {
    flex: 1,
  },
  wideCenter: {
    maxWidth: 680,
    alignSelf: 'center',
    width: '100%',
  },
  header: {
    flexDirection: 'row',
    alignItems: 'center',
    justifyContent: 'space-between',
    paddingHorizontal: 16,
    paddingTop: 10,
    paddingBottom: 12,
    backgroundColor: colors.surface,
    borderBottomWidth: StyleSheet.hairlineWidth,
    borderBottomColor: colors.border,
  },
  headerSideButton: {
    flexDirection: 'row',
    alignItems: 'center',
    minWidth: 64,
    paddingVertical: 4,
  },
  headerBackArrow: {
    color: colors.coralText,
    fontSize: 26,
    fontWeight: '400',
    lineHeight: 28,
    marginRight: 2,
  },
  headerBackText: {
    color: colors.coralText,
    fontSize: 14,
    fontWeight: '600',
  },
  headerEditText: {
    color: colors.textSecondary,
    fontSize: 14,
    fontWeight: '600',
    textAlign: 'right',
    width: '100%',
  },
  headerCenter: {
    alignItems: 'center',
    flex: 1,
    paddingHorizontal: 8,
  },
  avatarRing: {
    position: 'relative',
    marginBottom: 5,
  },
  avatarCircle: {
    width: 42,
    height: 42,
    borderRadius: 21,
    backgroundColor: colors.coralSoft,
    borderWidth: 1.5,
    borderColor: colors.coral,
    alignItems: 'center',
    justifyContent: 'center',
  },
  avatarText: {
    color: colors.coralText,
    fontFamily: fontFamilies.serif,
    fontSize: 19,
    fontWeight: '700',
  },
  avatarStatusDot: {
    position: 'absolute',
    bottom: 0,
    right: 0,
    width: 11,
    height: 11,
    borderRadius: 6,
    backgroundColor: colors.success,
    borderWidth: 2,
    borderColor: colors.surface,
  },
  headerName: {
    color: colors.text,
    fontFamily: fontFamilies.serif,
    fontSize: 16,
    fontWeight: '700',
    letterSpacing: 0.2,
  },
  headerSubtitle: {
    color: colors.textMuted,
    fontSize: 11,
    marginTop: 1,
  },
  specBar: {
    backgroundColor: colors.coralTint,
    paddingHorizontal: 16,
    paddingVertical: 9,
    borderBottomWidth: StyleSheet.hairlineWidth,
    borderBottomColor: colors.goldBorder,
  },
  specBarLabel: {
    fontSize: 10,
    fontWeight: '700',
    letterSpacing: 0.6,
    color: colors.coralText,
    marginBottom: 2,
  },
  specBarText: {
    fontSize: 13,
    lineHeight: 18,
    color: colors.textSecondary,
  },
  scrollArea: {
    flex: 1,
    backgroundColor: colors.surfaceWarm,
  },
  scrollContent: {
    paddingHorizontal: 16,
    paddingVertical: 12,
    gap: 2,
  },
  timeHeaderWrap: {
    flexDirection: 'row',
    alignItems: 'center',
    gap: 12,
    marginVertical: 14,
  },
  timeHeaderLine: {
    flex: 1,
    height: StyleSheet.hairlineWidth,
    backgroundColor: colors.border,
  },
  timeHeaderText: {
    color: colors.textMuted,
    fontSize: 11,
    fontWeight: '600',
    letterSpacing: 0.3,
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
    color: colors.textSecondary,
  },
  messageRow: {
    flexDirection: 'row',
    marginVertical: 5,
  },
  messageRowAgent: {
    justifyContent: 'flex-start',
  },
  messageRowUser: {
    justifyContent: 'flex-end',
  },
  bubbleWrapper: {
    maxWidth: '82%',
  },
  bubble: {
    paddingHorizontal: 14,
    paddingTop: 10,
    paddingBottom: 6,
    borderRadius: 20,
  },
  bubbleAgent: {
    backgroundColor: colors.surface,
    borderBottomLeftRadius: 7,
    borderWidth: 1,
    borderColor: colors.borderSoft,
    ...brutalShadowSm,
  },
  bubbleUser: {
    backgroundColor: colors.primary,
    borderBottomRightRadius: 7,
  },
  bubbleText: {
    fontSize: 15,
    lineHeight: 22,
  },
  bubbleTextAgent: {
    color: colors.text,
  },
  bubbleTextUser: {
    color: colors.white,
  },
  bubbleTime: {
    fontSize: 10,
    color: colors.textMuted,
    marginTop: 4,
    alignSelf: 'flex-end',
  },
  bubbleTimeUser: {
    color: 'rgba(255,255,255,0.55)',
  },
  typingBubble: {
    flexDirection: 'row',
    alignItems: 'center',
    gap: 8,
  },
  typingText: {
    fontSize: 13,
    color: colors.textSecondary,
    lineHeight: 18,
  },
  updatedPill: {
    alignSelf: 'flex-start',
    marginTop: 6,
    paddingHorizontal: 10,
    paddingVertical: 4,
    borderRadius: 999,
    backgroundColor: colors.surface,
    borderWidth: 1,
    borderColor: colors.goldBorder,
  },
  updatedPillText: {
    fontSize: 11,
    fontWeight: '600',
    color: colors.coralText,
  },
  resultsCta: {
    marginTop: 10,
    flexDirection: 'row',
    alignItems: 'center',
    justifyContent: 'space-between',
    gap: 10,
    backgroundColor: colors.coral,
    paddingHorizontal: 16,
    paddingVertical: 13,
    borderRadius: 16,
  },
  resultsCtaText: {
    color: colors.white,
    fontSize: 14,
    fontWeight: '700',
  },
  resultsCtaArrow: {
    color: colors.white,
    fontSize: 16,
    fontWeight: '700',
  },
  quickPromptSection: {
    backgroundColor: colors.surface,
    paddingVertical: 8,
    borderTopWidth: StyleSheet.hairlineWidth,
    borderTopColor: colors.borderSoft,
  },
  quickPromptScroll: {
    paddingHorizontal: 16,
    gap: 8,
  },
  quickChip: {
    backgroundColor: colors.surfaceSubtle,
    paddingHorizontal: 13,
    paddingVertical: 8,
    borderRadius: 999,
    borderWidth: 1,
    borderColor: colors.borderSoft,
  },
  quickChipText: {
    fontSize: 12,
    color: colors.text,
    fontWeight: '500',
  },
  inputBar: {
    flexDirection: 'row',
    alignItems: 'center',
    paddingHorizontal: 16,
    paddingTop: 8,
    paddingBottom: 10,
    backgroundColor: colors.surface,
    gap: 10,
  },
  inputPillContainer: {
    flex: 1,
    flexDirection: 'row',
    alignItems: 'center',
    backgroundColor: colors.surfaceSubtle,
    borderRadius: 21,
    borderWidth: 1,
    borderColor: colors.borderSoft,
    paddingHorizontal: 16,
    height: 42,
  },
  textInput: {
    flex: 1,
    color: colors.text,
    fontSize: 15,
    paddingVertical: 0,
  },
  sendCircle: {
    width: 38,
    height: 38,
    borderRadius: 19,
    backgroundColor: colors.coral,
    alignItems: 'center',
    justifyContent: 'center',
  },
  sendCircleDisabled: {
    backgroundColor: colors.borderSoft,
  },
  sendArrowText: {
    color: colors.white,
    fontSize: 18,
    fontWeight: '700',
    lineHeight: 20,
  },
  sendArrowTextDisabled: {
    color: colors.textMuted,
  },
});

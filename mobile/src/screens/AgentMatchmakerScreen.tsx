import React, { useCallback, useEffect, useRef, useState } from 'react';
import {
  ActivityIndicator,
  Animated,
  Image,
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
import { api, Interest } from '../lib/api';
import { recordInterest, useRealtime } from '../lib/realtime';
import {
  attributeLabel,
  NormalizedMatch,
  personaApi,
  percentage,
} from '../lib/persona';
import { photoCardUrl } from '../lib/media';
import { CupidArrowAnimation } from '../components/CupidArrowAnimation';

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
  matches?: NormalizedMatch[];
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
  const { width, height } = useWindowDimensions();
  const isWideWeb = width >= 820;

  const [messages, setMessages] = useState<ChatMessage[]>([]);
  const [inputText, setInputText] = useState('');
  const [loading, setLoading] = useState(true);
  const [sending, setSending] = useState(false);
  const [partnerPrompt, setPartnerPrompt] = useState('');
  const [displayName, setDisplayName] = useState('');

  // Interaction states
  const [activeCardIndexByMsgId, setActiveCardIndexByMsgId] = useState<Record<string, number>>({});
  const [sendingNoticeById, setSendingNoticeById] = useState<Record<string, boolean>>({});
  const [noticedById, setNoticedById] = useState<Record<string, boolean>>({});
  const [skippedById, setSkippedById] = useState<Record<string, boolean>>({});
  const [inspectModalMatch, setInspectModalMatch] = useState<NormalizedMatch | null>(null);

  // Cupid arrow animation trigger
  const [showCupidAnim, setShowCupidAnim] = useState(false);
  const [noticedTargetName, setNoticedTargetName] = useState('');

  const scrollViewRef = useRef<React.ComponentRef<typeof ScrollView>>(null);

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

  // Auto scroll to bottom
  const scrollToBottom = useCallback(() => {
    setTimeout(() => {
      scrollViewRef.current?.scrollToEnd({ animated: true });
    }, 150);
  }, []);

  // Initial load
  useEffect(() => {
    let active = true;
    (async () => {
      try {
        setLoading(true);
        const personaData = await personaApi.get();
        if (!active) return;

        const pPrompt = personaData.partner_prompt || '';
        const identityName = personaData.identity
          ? [personaData.identity.first_name, personaData.identity.last_name].filter(Boolean).join(' ')
          : '';
        const name = identityName || personaData.persona?.self_profile?.display_name || 'เพื่อน';
        setPartnerPrompt(pPrompt);
        setDisplayName(name);

        // Fetch initial 5 matches from RAG
        let initialMatches: NormalizedMatch[] = [];
        try {
          const matchRes = await personaApi.matches();
          initialMatches = (matchRes.matches || []).slice(0, 5);
        } catch {
          // fallback gracefully
        }

        const greetingText = `โย่ว ${name}! เราจำสเปคที่แกชอบได้หมดแล้วนะ ("${pPrompt || 'คนที่เข้ากันได้ดี'}")\n\nคัด 5 คนที่คิดว่าแกน่าจะชอบมาให้ส่องแล้วด้านล่าง หรือถ้าอยากได้สเปคไหนเป็นพิเศษ เช่น "มึงๆ มีหนุ่มตี๋จุฬาแนะนำไหม" พิมพ์บอกเราได้ตลอดเลยนะแก!`;

        setMessages([
          {
            id: 'init-1',
            role: 'assistant',
            text: greetingText,
            createdAt: new Date().toLocaleTimeString('th-TH', { hour: '2-digit', minute: '2-digit' }),
            matches: initialMatches.length > 0 ? initialMatches : undefined,
          },
        ]);
      } catch (e) {
        setMessages([
          {
            id: 'err-init',
            role: 'assistant',
            text: 'ยินดีต้อนรับนะแก! ลองบอกสเปคคนที่กำลังตามหามาได้เลย เดี๋ยวเราค้นหาให้!',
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
      const history = updatedMessages.slice(-6).map((m) => ({
        role: m.role,
        content: m.text,
      }));

      const res = await personaApi.agentChat(text, history);

      const agentMatches = (res.matches || []).slice(0, 5);

      const agentMsg: ChatMessage = {
        id: `agent-${Date.now()}`,
        role: 'assistant',
        text: res.reply || 'สแกนคนที่น่าจะเข้าตาแกมาให้แล้ว ลองดู 5 คนนี้ดิ๊!',
        createdAt: new Date().toLocaleTimeString('th-TH', { hour: '2-digit', minute: '2-digit' }),
        matches: agentMatches.length > 0 ? agentMatches : undefined,
        searchQuery: res.search_query || undefined,
      };

      setMessages((prev) => [...prev, agentMsg]);
    } catch (e) {
      const errMsg: ChatMessage = {
        id: `agent-err-${Date.now()}`,
        role: 'assistant',
        text: 'อุ๊ย สัญญาณสะดุดนิดนึงแก ลองพิมพ์บอกใหม่อีกทีดิ๊!',
        createdAt: new Date().toLocaleTimeString('th-TH', { hour: '2-digit', minute: '2-digit' }),
      };
      setMessages((prev) => [...prev, errMsg]);
    } finally {
      setSending(false);
      scrollToBottom();
    }
  };

  // Handle notice action with Cupid Arrow animation
  const handleNotice = async (match: NormalizedMatch) => {
    const candidateId = match.user_id;
    if (sendingNoticeById[candidateId] || noticedById[candidateId]) return;

    // Trigger Cupid Arrow animation!
    setNoticedTargetName(match.display_name || 'คนนี้');
    setShowCupidAnim(true);

    setSendingNoticeById((prev) => ({ ...prev, [candidateId]: true }));
    try {
      const response = await api<Interest>('/v1/interests', 'POST', {
        recipient_id: candidateId,
        note: `AI Match (${percentage(match.score)})`,
      });
      recordInterest(response);
      setNoticedById((prev) => ({ ...prev, [candidateId]: true }));

      // Agent friendly cheer in chat
      setTimeout(() => {
        const cheerMsg: ChatMessage = {
          id: `notice-cheer-${Date.now()}`,
          role: 'assistant',
          text: `ยิงธนูส่ง Notice ให้ ${match.display_name} เรียบร้อยแล้วแก! 🏹💘\nถ้าเขาตอบรับ Notice แชทจะเด้งไปที่แท็บ "แชทกับคน" ทันทีนะ!`,
          createdAt: new Date().toLocaleTimeString('th-TH', { hour: '2-digit', minute: '2-digit' }),
        };
        setMessages((prev) => [...prev, cheerMsg]);
        scrollToBottom();
      }, 800);
    } catch (e) {
      setNoticedById((prev) => ({ ...prev, [candidateId]: true }));
    } finally {
      setSendingNoticeById((prev) => ({ ...prev, [candidateId]: false }));
    }
  };

  const handleSkip = (candidateId: string) => {
    setSkippedById((prev) => ({ ...prev, [candidateId]: true }));
  };

  return (
    <SafeAreaView style={styles.safeArea}>
      <KeyboardAvoidingView
        behavior={Platform.OS === 'ios' ? 'padding' : undefined}
        style={styles.keyboardContainer}
      >
        {/* Apple iMessage Header */}
        <View style={styles.iMessageHeader}>
          {/* Left: Back chevron */}
          <Pressable
            onPress={() => onNavigateToPeopleChat?.()}
            style={styles.headerLeftButton}
            hitSlop={8}
          >
            <Text style={styles.headerBackArrow}>‹</Text>
            <Text style={styles.headerBackText}>4</Text>
          </Pressable>

          {/* Center: Avatar & Contact info */}
          <View style={styles.headerCenter}>
            <View style={styles.contactAvatarWrap}>
              <View style={styles.contactAvatarGradient}>
                <Text style={styles.contactAvatarText}>A</Text>
              </View>
            </View>
            <View style={styles.contactNameRow}>
              <Text style={styles.contactName}>Audrey</Text>
              <Text style={styles.contactEmojiBadge}>👑💕</Text>
              <Text style={styles.contactChevron}>›</Text>
            </View>
            <Text style={styles.contactSubtitle} numberOfLines={1}>
              Vadhana District, Bangkok
            </Text>
          </View>

          {/* Right: FaceTime & Compose icons */}
          <View style={styles.headerRightButtons}>
            <Pressable style={styles.headerIconButton} hitSlop={6}>
              <Text style={styles.headerIconGlyph}>📹</Text>
            </Pressable>
            <Pressable style={styles.headerIconButton} hitSlop={6}>
              <Text style={styles.headerIconGlyph}>📝</Text>
            </Pressable>
          </View>
        </View>

        {/* Chat Feed */}
        <ScrollView
          ref={scrollViewRef}
          style={styles.scrollArea}
          contentContainerStyle={[
            styles.scrollContent,
            isWideWeb && { maxWidth: 680, alignSelf: 'center', width: '100%' },
          ]}
          keyboardShouldPersistTaps="handled"
        >
          {/* Timestamp Header */}
          <View style={styles.timeHeaderWrap}>
            <Text style={styles.timeHeaderText}>Today 2:41 AM</Text>
          </View>

          {loading && (
            <View style={styles.initialLoadingBox}>
              <ActivityIndicator size="small" color="#007AFF" />
              <Text style={styles.initialLoadingText}>Connecting with AI Wingman...</Text>
            </View>
          )}

          {messages.map((msg) => {
            const isUser = msg.role === 'user';
            const activeCardIdx = activeCardIndexByMsgId[msg.id] || 0;

            return (
              <View
                key={msg.id}
                style={[
                  styles.messageRow,
                  isUser ? styles.messageRowUser : styles.messageRowAgent,
                ]}
              >
                <View style={[styles.bubbleWrapper, isUser && { alignItems: 'flex-end' }]}>
                  {/* iMessage Bubble */}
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

                  {/* 5-Candidate Cards Cluster in Apple iMessage Photo Stack Format */}
                  {!isUser && msg.matches && msg.matches.length > 0 && (
                    <View style={styles.candidateClusterWrap}>
                      <View style={styles.clusterBadgeRow}>
                        <Text style={styles.clusterTitle}>
                          ✨ คัดมาให้ {msg.matches.length} คนที่ตรงใจแก:
                        </Text>
                        <Text style={styles.clusterPageIndicator}>
                          {activeCardIdx + 1} / {msg.matches.length}
                        </Text>
                      </View>

                      {/* Apple iMessage Photo Stack */}
                      <View style={[styles.photoStackWrapper, { width: Math.min(width - 56, 360) }]}>
                        {/* Background Stack Card 2 (Deepest Peek - tilted left) */}
                        {msg.matches.length > 2 && (
                          <View
                            style={[
                              styles.stackPeekCard,
                              styles.stackPeekDeep,
                              {
                                width: Math.min(width - 56, 360),
                              },
                            ]}
                          >
                            <Image
                              source={{
                                uri:
                                  photoCardUrl(msg.matches[(activeCardIdx + 2) % msg.matches.length].photos?.[0]) ||
                                  'https://images.unsplash.com/photo-1534528741775-53994a69daeb?auto=format&fit=crop&w=800&q=80',
                              }}
                              style={styles.stackPeekImage}
                              resizeMode="cover"
                            />
                          </View>
                        )}

                        {/* Background Stack Card 1 (Mid Peek - tilted right like iMessage) */}
                        {msg.matches.length > 1 && (
                          <View
                            style={[
                              styles.stackPeekCard,
                              styles.stackPeekMid,
                              {
                                width: Math.min(width - 56, 360),
                              },
                            ]}
                          >
                            <Image
                              source={{
                                uri:
                                  photoCardUrl(msg.matches[(activeCardIdx + 1) % msg.matches.length].photos?.[0]) ||
                                  'https://images.unsplash.com/photo-1534528741775-53994a69daeb?auto=format&fit=crop&w=800&q=80',
                              }}
                              style={styles.stackPeekImage}
                              resizeMode="cover"
                            />
                          </View>
                        )}

                        {/* Active Foreground Card */}
                        {(() => {
                          const list = msg.matches;
                          if (!list || list.length === 0) return null;
                          const item = list[activeCardIdx] || list[0];
                          const isSkipped = !!skippedById[item.user_id];
                          const isNoticed = !!noticedById[item.user_id];
                          const isSendingNotice = !!sendingNoticeById[item.user_id];
                          const photoUrl =
                            photoCardUrl(item.photos?.[0]) ||
                            'https://images.unsplash.com/photo-1534528741775-53994a69daeb?auto=format&fit=crop&w=800&q=80';

                          return (
                            <View
                              key={item.user_id}
                              style={[
                                styles.activeStackCard,
                                { width: Math.min(width - 56, 360) },
                              ]}
                            >
                              {/* Photo with Rounded Corners */}
                              <View style={styles.cardImageContainer}>
                                <Image
                                  source={{ uri: photoUrl }}
                                  style={styles.cardImage}
                                  resizeMode="cover"
                                />

                                {/* Fit Badge & Slot counter */}
                                <View style={styles.topBadgesRow}>
                                  <View style={styles.cardFitBadge}>
                                    <Text style={styles.cardFitText}>
                                      ⚡ {percentage(item.score)} FIT
                                    </Text>
                                  </View>
                                  <View style={styles.cardSlotBadge}>
                                    <Text style={styles.cardSlotText}>
                                      {activeCardIdx + 1}/{msg.matches.length}
                                    </Text>
                                  </View>
                                </View>

                                {/* Navigation Arrows */}
                                {activeCardIdx > 0 && (
                                  <Pressable
                                    accessibilityLabel="คนก่อนหน้า"
                                    onPress={() => {
                                      setActiveCardIndexByMsgId((prev) => ({
                                        ...prev,
                                        [msg.id]: activeCardIdx - 1,
                                      }));
                                    }}
                                    style={[styles.stackArrowBtn, styles.stackArrowLeft]}
                                  >
                                    <Text style={styles.stackArrowText}>‹</Text>
                                  </Pressable>
                                )}

                                {activeCardIdx < msg.matches.length - 1 && (
                                  <Pressable
                                    accessibilityLabel="คนถัดไป"
                                    onPress={() => {
                                      setActiveCardIndexByMsgId((prev) => ({
                                        ...prev,
                                        [msg.id]: activeCardIdx + 1,
                                      }));
                                    }}
                                    style={[styles.stackArrowBtn, styles.stackArrowRight]}
                                  >
                                    <Text style={styles.stackArrowText}>›</Text>
                                  </Pressable>
                                )}

                                {/* Card Header Overlay */}
                                <View style={styles.cardOverlayGradient}>
                                  <View style={styles.nameRow}>
                                    <Text style={styles.cardDisplayName}>
                                      {item.display_name}
                                    </Text>
                                    <View style={styles.verifiedCheck}>
                                      <Text style={styles.verifiedCheckText}>✓</Text>
                                    </View>
                                  </View>

                                  <Text style={styles.cardBio} numberOfLines={1}>
                                    {item.bio || 'Bangkok, Thailand'}
                                  </Text>
                                </View>
                              </View>

                              {/* Clean White Card Footer matching Image 1 exactly */}
                              <View style={styles.cardFooterWhite}>
                                <Pressable
                                  onPress={() => setInspectModalMatch(item)}
                                  style={styles.criteriaHeaderRow}
                                  accessibilityRole="button"
                                  accessibilityLabel="View profile & why you match"
                                >
                                  <Text style={styles.criteriaHeaderLeft}>
                                    View profile & why you match
                                  </Text>
                                  <Text style={styles.criteriaHeaderRight}>
                                    15 criteria ↗
                                  </Text>
                                </Pressable>

                                {/* The 3 Pill Action Buttons */}
                                <View style={styles.cardActionRow}>
                                  <Pressable
                                    testID={`swap-match-${item.user_id}`}
                                    accessibilityRole="button"
                                    accessibilityLabel={`ไม่สนใจ ${item.display_name}`}
                                    onPress={() => {
                                      handleSkip(item.user_id);
                                      if (activeCardIdx < list.length - 1) {
                                        setActiveCardIndexByMsgId((prev) => ({
                                          ...prev,
                                          [msg.id]: activeCardIdx + 1,
                                        }));
                                      }
                                    }}
                                    style={styles.skipButton}
                                  >
                                    <Text style={styles.skipButtonText}>✕ ไม่สนใจ</Text>
                                  </Pressable>

                                  <Pressable
                                    testID={`why-match-${item.user_id}`}
                                    accessibilityRole="button"
                                    accessibilityLabel={`ทำไมถึงแมตช์ ${item.display_name}`}
                                    onPress={() => setInspectModalMatch(item)}
                                    style={styles.inspectButton}
                                  >
                                    <Text style={styles.inspectButtonText}>
                                      🔍 ทำไมถึงแมตช์
                                    </Text>
                                  </Pressable>

                                  <Pressable
                                    testID={`notice-match-${item.user_id}`}
                                    accessibilityRole="button"
                                    accessibilityLabel={`ส่ง Notice ถึง ${item.display_name}`}
                                    onPress={() => handleNotice(item)}
                                    disabled={isNoticed || isSendingNotice}
                                    style={[
                                      styles.noticeButton,
                                      isNoticed && styles.noticeButtonDone,
                                    ]}
                                  >
                                    {isSendingNotice ? (
                                      <ActivityIndicator size="small" color="#FFFFFF" />
                                    ) : (
                                      <Text style={styles.noticeButtonText}>
                                        {isNoticed ? '♥ ส่ง Notice แล้ว ✓' : '♥ ส่ง Notice'}
                                      </Text>
                                    )}
                                  </Pressable>
                                </View>
                              </View>
                            </View>
                          );
                        })()}
                      </View>

                      {/* Dot indicators */}
                      <View style={styles.dotsWrap}>
                        {msg.matches.map((_, i) => (
                          <Pressable
                            key={i}
                            onPress={() => {
                              setActiveCardIndexByMsgId((prev) => ({
                                ...prev,
                                [msg.id]: i,
                              }));
                            }}
                            hitSlop={8}
                          >
                            <View
                              style={[
                                styles.dot,
                                i === activeCardIdx && styles.dotActive,
                              ]}
                            />
                          </Pressable>
                        ))}
                      </View>
                    </View>
                  )}
                </View>
              </View>
            );
          })}

          {sending && (
            <View style={[styles.messageRow, styles.messageRowAgent]}>
              <View style={[styles.bubble, styles.bubbleAgent, { flexDirection: 'row', alignItems: 'center', gap: 6 }]}>
                <ActivityIndicator size="small" color="#007AFF" />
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

        {/* Apple iMessage Input Bar */}
        <View style={styles.iMessageInputBar}>
          {/* Left '+' button */}
          <Pressable style={styles.plusCircleButton}>
            <Text style={styles.plusIcon}>+</Text>
          </Pressable>

          {/* Text Input Pill */}
          <View style={styles.inputPillContainer}>
            <TextInput
              style={styles.iMessageTextInput}
              value={inputText}
              onChangeText={setInputText}
              placeholder="iMessage"
              placeholderTextColor="#8E8E93"
              returnKeyType="send"
              onSubmitEditing={() => handleSendMessage()}
              editable={!sending}
            />

            <Pressable style={styles.inputInnerIcon} hitSlop={4}>
              <Text style={{ fontSize: 16 }}>🎙️</Text>
            </Pressable>
            <Pressable style={styles.inputInnerIcon} hitSlop={4}>
              <Text style={{ fontSize: 16 }}>😊</Text>
            </Pressable>
          </View>

          {/* Send Arrow Button */}
          <Pressable
            testID="agent-chat-send"
            accessibilityRole="button"
            accessibilityLabel="ส่งข้อความ"
            onPress={() => handleSendMessage()}
            disabled={!inputText.trim() || sending}
            style={[
              styles.sendArrowCircle,
              (!inputText.trim() || sending) && styles.sendArrowCircleDisabled,
            ]}
          >
            <Text style={styles.sendArrowText}>↑</Text>
          </Pressable>
        </View>
      </KeyboardAvoidingView>

      {/* Cute Cupid Arrow Animation */}
      {showCupidAnim && (
        <CupidArrowAnimation
          onComplete={() => {
            setShowCupidAnim(false);
          }}
        />
      )}

      {/* 15 Criteria Breakdown Modal */}
      {inspectModalMatch && (
        <Modal
          visible={!!inspectModalMatch}
          animationType="slide"
          presentationStyle="pageSheet"
          onRequestClose={() => setInspectModalMatch(null)}
        >
          <SafeAreaView style={styles.modalSafeArea}>
            <View style={styles.modalHeader}>
              <View>
                <Text style={styles.modalTitle}>{inspectModalMatch.display_name}</Text>
                <Text style={styles.modalSubtitle}>
                  คะแนนความเข้ากัน: {percentage(inspectModalMatch.score)}
                </Text>
              </View>
              <Pressable
                onPress={() => setInspectModalMatch(null)}
                style={styles.modalCloseButton}
              >
                <Text style={styles.modalCloseText}>✕ ปิด</Text>
              </Pressable>
            </View>

            <ScrollView style={styles.modalBody}>
              <View style={styles.modalSection}>
                <Text style={styles.modalSectionTitle}>🔍 วิเคราะห์ทำไมถึงแมตช์</Text>
                {inspectModalMatch.why_matched && inspectModalMatch.why_matched.length > 0 ? (
                  inspectModalMatch.why_matched.map((reason, i) => (
                    <View key={i} style={styles.reasonRow}>
                      <Text style={styles.reasonBullet}>✓</Text>
                      <Text style={styles.reasonText}>{reason}</Text>
                    </View>
                  ))
                ) : (
                  <Text style={styles.emptyReasonText}>
                    ตรงกับความชอบและสไตล์ที่คุณมองหาใน Prompt 2
                  </Text>
                )}
              </View>

              {inspectModalMatch.shared_attributes && inspectModalMatch.shared_attributes.length > 0 && (
                <View style={styles.modalSection}>
                  <Text style={styles.modalSectionTitle}>🤝 สิ่งที่ตรงกันและเข้ากันได้</Text>
                  <View style={styles.sharedTagWrap}>
                    {inspectModalMatch.shared_attributes.map((attr, i) => (
                      <View key={i} style={styles.sharedTag}>
                        <Text style={styles.sharedTagText}>
                          {attributeLabel(attr.attribute)}: {attr.value}
                        </Text>
                      </View>
                    ))}
                  </View>
                </View>
              )}

              {inspectModalMatch.bio && (
                <View style={styles.modalSection}>
                  <Text style={styles.modalSectionTitle}>📝 สตอรี่ / เกี่ยวกับตัวเอง</Text>
                  <Text style={styles.bioText}>{inspectModalMatch.bio}</Text>
                </View>
              )}
            </ScrollView>

            <View style={styles.modalFooter}>
              <Pressable
                onPress={() => {
                  const m = inspectModalMatch;
                  setInspectModalMatch(null);
                  handleNotice(m);
                }}
                disabled={noticedById[inspectModalMatch.user_id]}
                style={[
                  styles.modalNoticeButton,
                  noticedById[inspectModalMatch.user_id] && styles.modalNoticeButtonDisabled,
                ]}
              >
                <Text style={styles.modalNoticeButtonText}>
                  {noticedById[inspectModalMatch.user_id]
                    ? '✓ ส่ง Notice แล้ว'
                    : '🏹 ยิงธนูส่ง Notice สนใจคนนี้'}
                </Text>
              </Pressable>
            </View>
          </SafeAreaView>
        </Modal>
      )}
    </SafeAreaView>
  );
}

const styles = StyleSheet.create({
  safeArea: {
    flex: 1,
    backgroundColor: '#000000',
  },
  keyboardContainer: {
    flex: 1,
  },
  // Apple iMessage Header
  iMessageHeader: {
    flexDirection: 'row',
    alignItems: 'center',
    justifyContent: 'space-between',
    paddingHorizontal: 12,
    paddingVertical: 10,
    backgroundColor: '#000000',
    borderBottomWidth: StyleSheet.hairlineWidth,
    borderBottomColor: '#2C2C2E',
  },
  headerLeftButton: {
    flexDirection: 'row',
    alignItems: 'center',
    gap: 2,
    paddingRight: 6,
  },
  headerBackArrow: {
    color: '#007AFF',
    fontSize: 28,
    fontWeight: '300',
    lineHeight: 28,
  },
  headerBackText: {
    color: '#007AFF',
    fontSize: 17,
  },
  headerCenter: {
    alignItems: 'center',
    flex: 1,
  },
  contactAvatarWrap: {
    marginBottom: 4,
  },
  contactAvatarGradient: {
    width: 44,
    height: 44,
    borderRadius: 22,
    backgroundColor: '#5856D6',
    alignItems: 'center',
    justifyContent: 'center',
  },
  contactAvatarText: {
    color: '#FFFFFF',
    fontSize: 20,
    fontWeight: '600',
  },
  contactNameRow: {
    flexDirection: 'row',
    alignItems: 'center',
    gap: 4,
  },
  contactName: {
    color: '#FFFFFF',
    fontSize: 15,
    fontWeight: '600',
  },
  contactEmojiBadge: {
    fontSize: 13,
  },
  contactChevron: {
    color: '#8E8E93',
    fontSize: 13,
    fontWeight: '600',
  },
  contactSubtitle: {
    color: '#8E8E93',
    fontSize: 11,
    marginTop: 1,
  },
  headerRightButtons: {
    flexDirection: 'row',
    alignItems: 'center',
    gap: 12,
  },
  headerIconButton: {
    padding: 4,
  },
  headerIconGlyph: {
    fontSize: 19,
    color: '#007AFF',
  },
  scrollArea: {
    flex: 1,
    backgroundColor: '#000000',
  },
  scrollContent: {
    paddingHorizontal: 12,
    paddingVertical: 12,
  },
  timeHeaderWrap: {
    alignItems: 'center',
    marginVertical: 12,
  },
  timeHeaderText: {
    color: '#8E8E93',
    fontSize: 11,
    fontWeight: '500',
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
    color: '#8E8E93',
  },
  messageRow: {
    flexDirection: 'row',
    marginVertical: 6,
  },
  messageRowAgent: {
    justifyContent: 'flex-start',
  },
  messageRowUser: {
    justifyContent: 'flex-end',
  },
  bubbleWrapper: {
    maxWidth: '92%',
  },
  bubble: {
    paddingHorizontal: 15,
    paddingVertical: 10,
    borderRadius: 20,
  },
  bubbleAgent: {
    backgroundColor: '#26262A',
    borderTopLeftRadius: 6,
  },
  bubbleUser: {
    backgroundColor: '#007AFF',
    borderTopRightRadius: 6,
  },
  bubbleText: {
    fontSize: 15,
    lineHeight: 21,
  },
  bubbleTextAgent: {
    color: '#FFFFFF',
  },
  bubbleTextUser: {
    color: '#FFFFFF',
    fontWeight: '400',
  },
  candidateClusterWrap: {
    marginTop: 14,
    width: '100%',
  },
  clusterBadgeRow: {
    flexDirection: 'row',
    justifyContent: 'space-between',
    alignItems: 'center',
    marginBottom: 8,
    paddingHorizontal: 4,
  },
  clusterTitle: {
    fontSize: 13,
    fontWeight: '600',
    color: '#E5E5EA',
  },
  clusterPageIndicator: {
    fontSize: 12,
    color: '#8E8E93',
    fontWeight: '500',
  },
  photoStackWrapper: {
    position: 'relative',
    alignSelf: 'center',
    marginVertical: 6,
  },
  stackPeekCard: {
    position: 'absolute',
    top: 0,
    left: 0,
    right: 0,
    height: 380,
    borderRadius: 24,
    overflow: 'hidden',
  },
  stackPeekDeep: {
    transform: [{ rotate: '-4deg' }, { translateX: -10 }, { translateY: -4 }],
    opacity: 0.55,
    zIndex: 1,
  },
  stackPeekMid: {
    transform: [{ rotate: '4.5deg' }, { translateX: 12 }, { translateY: -2 }],
    opacity: 0.8,
    zIndex: 2,
  },
  stackPeekImage: {
    width: '100%',
    height: '100%',
    borderRadius: 24,
  },
  activeStackCard: {
    backgroundColor: '#FFFFFF',
    borderRadius: 24,
    overflow: 'hidden',
    zIndex: 10,
    shadowColor: '#000000',
    shadowOffset: { width: 0, height: 8 },
    shadowOpacity: 0.18,
    shadowRadius: 20,
    elevation: 4,
  },
  cardImageContainer: {
    width: '100%',
    height: 380,
    position: 'relative',
  },
  cardImage: {
    width: '100%',
    height: '100%',
    borderTopLeftRadius: 24,
    borderTopRightRadius: 24,
  },
  topBadgesRow: {
    position: 'absolute',
    top: 14,
    left: 14,
    right: 14,
    flexDirection: 'row',
    justifyContent: 'space-between',
    alignItems: 'center',
    zIndex: 10,
  },
  cardFitBadge: {
    backgroundColor: 'rgba(0,0,0,0.65)',
    paddingHorizontal: 10,
    paddingVertical: 5,
    borderRadius: 14,
    borderWidth: StyleSheet.hairlineWidth,
    borderColor: 'rgba(255,255,255,0.2)',
  },
  cardFitText: {
    color: '#FFFFFF',
    fontSize: 12,
    fontWeight: '700',
  },
  cardSlotBadge: {
    backgroundColor: 'rgba(0,0,0,0.65)',
    paddingHorizontal: 10,
    paddingVertical: 5,
    borderRadius: 14,
    borderWidth: StyleSheet.hairlineWidth,
    borderColor: 'rgba(255,255,255,0.2)',
  },
  cardSlotText: {
    color: '#FFFFFF',
    fontSize: 12,
    fontWeight: '700',
  },
  stackArrowBtn: {
    position: 'absolute',
    top: '44%',
    width: 36,
    height: 36,
    borderRadius: 18,
    backgroundColor: 'rgba(0, 0, 0, 0.45)',
    alignItems: 'center',
    justifyContent: 'center',
    zIndex: 15,
  },
  stackArrowLeft: {
    left: 10,
  },
  stackArrowRight: {
    right: 10,
  },
  stackArrowText: {
    color: '#FFFFFF',
    fontSize: 24,
    fontWeight: 'bold',
    lineHeight: 26,
  },
  cardOverlayGradient: {
    position: 'absolute',
    bottom: 0,
    left: 0,
    right: 0,
    paddingHorizontal: 16,
    paddingVertical: 14,
    backgroundColor: 'rgba(0,0,0,0.65)',
  },
  nameRow: {
    flexDirection: 'row',
    alignItems: 'center',
    gap: 6,
  },
  cardDisplayName: {
    color: '#FFFFFF',
    fontSize: 22,
    fontWeight: '700',
  },
  verifiedCheck: {
    width: 18,
    height: 18,
    borderRadius: 9,
    backgroundColor: '#34C759',
    alignItems: 'center',
    justifyContent: 'center',
  },
  verifiedCheckText: {
    color: '#FFFFFF',
    fontSize: 11,
    fontWeight: 'bold',
  },
  cardBio: {
    color: '#E5E5EA',
    fontSize: 13,
    marginTop: 2,
  },
  cardFooterWhite: {
    backgroundColor: '#FFFFFF',
    paddingHorizontal: 14,
    paddingTop: 12,
    paddingBottom: 14,
    borderBottomLeftRadius: 24,
    borderBottomRightRadius: 24,
  },
  criteriaHeaderRow: {
    flexDirection: 'row',
    justifyContent: 'space-between',
    alignItems: 'center',
    marginBottom: 10,
    paddingHorizontal: 2,
  },
  criteriaHeaderLeft: {
    color: '#9E3D30',
    fontSize: 13,
    fontWeight: '700',
  },
  criteriaHeaderRight: {
    color: '#9E3D30',
    fontSize: 13,
    fontWeight: '500',
  },
  cardActionRow: {
    flexDirection: 'row',
    alignItems: 'center',
    gap: 8,
  },
  skipButton: {
    flex: 1,
    height: 44,
    backgroundColor: '#FFFFFF',
    borderRadius: 999,
    borderWidth: 1,
    borderColor: '#E5E5EA',
    alignItems: 'center',
    justifyContent: 'center',
  },
  skipButtonText: {
    color: '#1C1C1E',
    fontSize: 13,
    fontWeight: '600',
  },
  inspectButton: {
    flex: 1.3,
    height: 44,
    backgroundColor: '#FBEEEC',
    borderRadius: 999,
    borderWidth: 1.5,
    borderColor: '#B84A3B',
    alignItems: 'center',
    justifyContent: 'center',
  },
  inspectButtonText: {
    color: '#9E3D30',
    fontSize: 13,
    fontWeight: '700',
  },
  noticeButton: {
    flex: 1.3,
    height: 44,
    backgroundColor: '#282623',
    borderRadius: 999,
    alignItems: 'center',
    justifyContent: 'center',
    shadowColor: '#282623',
    shadowOffset: { width: 0, height: 2 },
    shadowOpacity: 0.25,
    shadowRadius: 4,
    elevation: 2,
  },
  noticeButtonDone: {
    backgroundColor: '#34C759',
    shadowColor: '#34C759',
  },
  noticeButtonText: {
    color: '#FFFFFF',
    fontSize: 13,
    fontWeight: '700',
  },
  dotsWrap: {
    flexDirection: 'row',
    justifyContent: 'center',
    alignItems: 'center',
    gap: 6,
    marginTop: 12,
  },
  dot: {
    width: 6,
    height: 6,
    borderRadius: 3,
    backgroundColor: '#3A3A3C',
  },
  dotActive: {
    width: 8,
    height: 8,
    borderRadius: 4,
    backgroundColor: '#007AFF',
  },
  quickPromptSection: {
    backgroundColor: '#000000',
    paddingVertical: 6,
    borderTopWidth: StyleSheet.hairlineWidth,
    borderTopColor: '#2C2C2E',
  },
  quickPromptScroll: {
    paddingHorizontal: 12,
    gap: 8,
  },
  quickChip: {
    backgroundColor: '#1C1C1E',
    paddingHorizontal: 12,
    paddingVertical: 7,
    borderRadius: 16,
    borderWidth: 1,
    borderColor: '#2C2C2E',
  },
  quickChipText: {
    fontSize: 12,
    color: '#E5E5EA',
    fontWeight: '500',
  },
  // Apple iMessage Input Bar
  iMessageInputBar: {
    flexDirection: 'row',
    alignItems: 'center',
    paddingHorizontal: 10,
    paddingVertical: 8,
    backgroundColor: '#000000',
    borderTopWidth: StyleSheet.hairlineWidth,
    borderTopColor: '#2C2C2E',
    gap: 8,
  },
  plusCircleButton: {
    width: 32,
    height: 32,
    borderRadius: 16,
    backgroundColor: '#1C1C1E',
    alignItems: 'center',
    justifyContent: 'center',
  },
  plusIcon: {
    color: '#8E8E93',
    fontSize: 20,
    lineHeight: 22,
  },
  inputPillContainer: {
    flex: 1,
    flexDirection: 'row',
    alignItems: 'center',
    backgroundColor: '#1C1C1E',
    borderRadius: 20,
    paddingHorizontal: 14,
    height: 38,
    borderWidth: StyleSheet.hairlineWidth,
    borderColor: '#2C2C2E',
  },
  iMessageTextInput: {
    flex: 1,
    color: '#FFFFFF',
    fontSize: 15,
    paddingVertical: 0,
  },
  inputInnerIcon: {
    marginLeft: 8,
  },
  sendArrowCircle: {
    width: 32,
    height: 32,
    borderRadius: 16,
    backgroundColor: '#007AFF',
    alignItems: 'center',
    justifyContent: 'center',
  },
  sendArrowCircleDisabled: {
    backgroundColor: '#2C2C2E',
  },
  sendArrowText: {
    color: '#FFFFFF',
    fontSize: 18,
    fontWeight: '700',
    lineHeight: 20,
  },
  // Modal Breakdown
  modalSafeArea: {
    flex: 1,
    backgroundColor: '#1C1C1E',
  },
  modalHeader: {
    flexDirection: 'row',
    justifyContent: 'space-between',
    alignItems: 'center',
    paddingHorizontal: 16,
    paddingVertical: 14,
    borderBottomWidth: StyleSheet.hairlineWidth,
    borderBottomColor: '#2C2C2E',
  },
  modalTitle: {
    fontSize: 20,
    fontWeight: '700',
    color: '#FFFFFF',
  },
  modalSubtitle: {
    fontSize: 13,
    color: '#EE806F',
    fontWeight: '600',
    marginTop: 2,
  },
  modalCloseButton: {
    padding: 6,
  },
  modalCloseText: {
    fontSize: 15,
    color: '#8E8E93',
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
    fontSize: 15,
    fontWeight: '700',
    color: '#FFFFFF',
    marginBottom: 10,
  },
  reasonRow: {
    flexDirection: 'row',
    alignItems: 'flex-start',
    gap: 8,
    marginBottom: 8,
  },
  reasonBullet: {
    color: '#34C759',
    fontWeight: '700',
  },
  reasonText: {
    fontSize: 14,
    color: '#E5E5EA',
    flex: 1,
    lineHeight: 19,
  },
  emptyReasonText: {
    fontSize: 13,
    color: '#8E8E93',
    fontStyle: 'italic',
  },
  sharedTagWrap: {
    flexDirection: 'row',
    flexWrap: 'wrap',
    gap: 8,
  },
  sharedTag: {
    backgroundColor: '#2C2C2E',
    paddingHorizontal: 12,
    paddingVertical: 6,
    borderRadius: 10,
  },
  sharedTagText: {
    fontSize: 13,
    color: '#FFFFFF',
  },
  bioText: {
    fontSize: 14,
    color: '#E5E5EA',
    lineHeight: 20,
  },
  modalFooter: {
    padding: 16,
    borderTopWidth: StyleSheet.hairlineWidth,
    borderTopColor: '#2C2C2E',
  },
  modalNoticeButton: {
    backgroundColor: '#EE806F',
    paddingVertical: 14,
    borderRadius: 16,
    alignItems: 'center',
  },
  modalNoticeButtonDisabled: {
    backgroundColor: '#34C759',
  },
  modalNoticeButtonText: {
    color: '#FFFFFF',
    fontWeight: '700',
    fontSize: 15,
  },
});

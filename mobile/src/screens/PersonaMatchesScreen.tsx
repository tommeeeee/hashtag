import React, {useCallback, useEffect, useMemo, useRef, useState} from 'react';
import {
  ActivityIndicator,
  Animated,
  Modal,
  Pressable,
  ScrollView,
  SafeAreaView,
  StyleSheet,
  Text,
  TextInput,
  useWindowDimensions,
  View,
} from 'react-native';
import {PersonaMatchCard} from '../components/PersonaMatchCard';
import {api, Interest} from '../lib/api';
import {recordInterest, useRealtime} from '../lib/realtime';
import {
  errorText,
  isMissingPersona,
  PersonaMatch,
  PersonaMatchResponse,
  personaApi,
  percentage,
} from '../lib/persona';
import {colors, fontFamilies, ui} from '../lib/theme';

type Props = {userId: string; onEdit: () => void};

const VISIBLE_DECK_SIZE = 5;

const probingSuggestions = [
  'Someone creative and kind',
  'A slow-burn romance',
  'My concert companion',
  '🐾 Someone who loves cats',
  '☕ Someone who enjoys cafés',
  '🚭 Only non-smokers',
  '🎨 Someone who loves art and music',
];

type SwapRecord = {
  slotIndex: number;
  swappedOutId: string;
  replacementId?: string;
};

export default function PersonaMatchesScreen({userId, onEdit}: Props) {
  const {width} = useWindowDimensions();
  const isWideWeb = width >= 820;
  const isCompactMobile = width < 440;

  const [response, setResponse] = useState<PersonaMatchResponse | null>(null);
  const [partnerPrompt, setPartnerPrompt] = useState('');
  const [conversationalInput, setConversationalInput] = useState('');
  const [loading, setLoading] = useState(true);
  const [searching, setSearching] = useState(false);
  const [pendingSearchPrompt, setPendingSearchPrompt] = useState('');
  const loadingProgress = useRef(new Animated.Value(0)).current;
  const [error, setError] = useState('');
  const [missing, setMissing] = useState(false);
  const [showMethod, setShowMethod] = useState(false);
  const [searchEditorOpen, setSearchEditorOpen] = useState(false);
  const [reload, setReload] = useState(0);
  useEffect(() => {
    if (!loading && !searching) return;
    loadingProgress.setValue(0);
    const animation = Animated.loop(Animated.sequence([
      Animated.timing(loadingProgress, {toValue: 1, duration: 1100, useNativeDriver: false}),
      Animated.timing(loadingProgress, {toValue: 0, duration: 1100, useNativeDriver: false}),
    ]));
    animation.start();
    return () => animation.stop();
  }, [loading, searching, loadingProgress]);

  // 5-Card Deck State for Primary Matches
  const [activeDeckIds, setActiveDeckIds] = useState<string[]>([]);
  const [reserveQueueIds, setReserveQueueIds] = useState<string[]>([]);
  const [swapHistory, setSwapHistory] = useState<SwapRecord[]>([]);
  const [selectedCardId, setSelectedCardId] = useState<string | null>(null);
  const [deckMode, setDeckMode] = useState<'deck' | 'focus'>('focus');
  const [showAlso, setShowAlso] = useState(false);
  const [alsoFocusIndex, setAlsoFocusIndex] = useState(0);

  // 5-Card Deck State for "You might also like"
  const [alsoDeckIds, setAlsoDeckIds] = useState<string[]>([]);
  const [alsoReserveIds, setAlsoReserveIds] = useState<string[]>([]);

  // Card Inspection & Notice (Interest) State
  const [expandedById, setExpandedById] = useState<Record<string, boolean>>({});
  const [sendingById, setSendingById] = useState<Record<string, boolean>>({});
  const [noticedById, setNoticedById] = useState<Record<string, boolean>>({});
  const [interestStatusById, setInterestStatusById] = useState<Record<string, string>>({});
  const [cardErrorById, setCardErrorById] = useState<Record<string, string>>({});

  const {interests: liveInterests} = useRealtime();
  useEffect(() => {
    const statuses: Record<string, string> = {};
    for (const interest of liveInterests) {
      if (interest.sender_id === userId) statuses[interest.recipient_id] = interest.status;
      else if (interest.status === 'accepted') statuses[interest.sender_id] = 'accepted';
    }
    setInterestStatusById(statuses);
    setNoticedById(Object.fromEntries(Object.keys(statuses).map(id => [id, true])));
  }, [liveInterests, userId]);

  const initializeDecks = useCallback((result: PersonaMatchResponse) => {
    setShowAlso(false);
    setSearchEditorOpen(false);
    setAlsoFocusIndex(0);
    const primaryIds = (result.matches || []).map(m => m.profile.id);
    const initialActive = primaryIds.slice(0, VISIBLE_DECK_SIZE);
    const initialReserve = primaryIds.slice(VISIBLE_DECK_SIZE);

    setActiveDeckIds(initialActive);
    setReserveQueueIds(initialReserve);
    setSwapHistory([]);
    setSelectedCardId(initialActive[0] || null);

    const secondaryIds = (result.also_like || []).map(m => m.profile.id);
    setAlsoDeckIds(secondaryIds.slice(0, VISIBLE_DECK_SIZE));
    setAlsoReserveIds(secondaryIds.slice(VISIBLE_DECK_SIZE));
  }, []);

  useEffect(() => {
    let active = true;
    setLoading(true);
    setError('');
    setMissing(false);
    setResponse(null);


    personaApi
      .get()
      .then(saved => {
        if (!active) return;
        setPartnerPrompt(saved.partner_prompt || '');
      })
      .catch(() => {});

    personaApi
      .matches()
      .then(result => {
        if (!active) return;
        setResponse(result);
        initializeDecks(result);
      })
      .catch(e => {
        if (active) {
          setError(errorText(e));
          setMissing(isMissingPersona(e));
        }
      })
      .finally(() => {
        if (active) setLoading(false);
      });

    return () => {
      active = false;
    };
  }, [userId, reload, initializeDecks]);

  const refresh = useCallback(() => setReload(value => value + 1), []);

  // Lookup maps for O(1) card retrieval
  const matchById = useMemo(() => {
    const map = new Map<string, PersonaMatch>();
    if (!response) return map;
    for (const m of response.matches || []) {
      map.set(m.profile.id, m);
    }
    for (const m of response.also_like || []) {
      map.set(m.profile.id, m);
    }
    return map;
  }, [response]);

  const activePrimaryMatches = useMemo(
    () =>
      activeDeckIds
        .map(id => matchById.get(id))
        .filter((m): m is PersonaMatch => Boolean(m)),
    [activeDeckIds, matchById]
  );

  const activeAlsoMatches = useMemo(
    () =>
      alsoDeckIds
        .map(id => matchById.get(id))
        .filter((m): m is PersonaMatch => Boolean(m)),
    [alsoDeckIds, matchById]
  );

  const focusedMatch = useMemo(() => {
    if (!activePrimaryMatches.length) return null;
    if (selectedCardId) {
      const found = activePrimaryMatches.find(m => m.profile.id === selectedCardId);
      if (found) return found;
    }
    return activePrimaryMatches[0];
  }, [activePrimaryMatches, selectedCardId]);

  const focusedSlotIndex = useMemo(() => {
    if (!focusedMatch) return 0;
    const idx = activePrimaryMatches.findIndex(
      m => m.profile.id === focusedMatch.profile.id
    );
    return idx >= 0 ? idx : 0;
  }, [activePrimaryMatches, focusedMatch]);

  // Conversational Search refinement (Prompt 2 Headline Feature)
  async function handleConversationalRefine(newCriteriaText?: string) {
    const textToAdd = (newCriteriaText || conversationalInput).trim();
    if (!textToAdd) return;

    setPendingSearchPrompt(textToAdd);
    setSearching(true);
    setError('');
    try {
      const newMatches = await personaApi.matches(textToAdd);
      setPartnerPrompt(textToAdd);
      setConversationalInput('');
      setResponse(newMatches);
      initializeDecks(newMatches);
    } catch (e) {
      setError(errorText(e));
    } finally {
      setSearching(false);
    }
  }

  // Toggle card detail expansion when user taps a card
  const handleToggleExpand = useCallback((id: string) => {
    setExpandedById(prev => ({...prev, [id]: !prev[id]}));
  }, []);

  // Select one of the 5 cards from the quick-selector strip and open its details
  const handleSelectSlot = useCallback((id: string) => {
    setSelectedCardId(id);
    setExpandedById(prev => ({...prev, [id]: true}));
  }, []);

  // Swap out a card from the active 5-card deck and pull the next candidate from the queue
  const handleSwapPrimary = useCallback(
    (swappedOutId: string) => {
      const slotIndex = activeDeckIds.indexOf(swappedOutId);
      if (slotIndex === -1) return;

      const nextReplacementId = reserveQueueIds[0];
      const nextActive = [...activeDeckIds];

      if (nextReplacementId) {
        nextActive[slotIndex] = nextReplacementId;
        setReserveQueueIds(prev => prev.slice(1));
        setSelectedCardId(nextReplacementId);
      } else {
        nextActive.splice(slotIndex, 1);
        const fallback =
          nextActive[Math.min(slotIndex, nextActive.length - 1)] || null;
        setSelectedCardId(fallback);
      }

      setActiveDeckIds(nextActive);
      setSwapHistory(prev => [
        ...prev,
        {slotIndex, swappedOutId, replacementId: nextReplacementId},
      ]);
    },
    [activeDeckIds, reserveQueueIds]
  );

  // Undo the most recent Swap action
  const handleUndoSwap = useCallback(() => {
    if (!swapHistory.length) return;
    const last = swapHistory[swapHistory.length - 1];
    setSwapHistory(prev => prev.slice(0, -1));

    if (last.replacementId) {
      setActiveDeckIds(prev =>
        prev.map(id => (id === last.replacementId ? last.swappedOutId : id))
      );
      setReserveQueueIds(prev => [last.replacementId!, ...prev]);
    } else {
      setActiveDeckIds(prev => {
        const copy = [...prev];
        const insertAt = Math.min(last.slotIndex, copy.length);
        copy.splice(insertAt, 0, last.swappedOutId);
        return copy;
      });
    }
    setSelectedCardId(last.swappedOutId);
  }, [swapHistory]);

  // Reset the 5-card deck back to the initial top 5
  const handleResetDeck = useCallback(() => {
    if (response) initializeDecks(response);
  }, [response, initializeDecks]);

  // Swap out a card in the "You might also like" deck
  const handleSwapAlso = useCallback(
    (swappedOutId: string) => {
      const slotIndex = alsoDeckIds.indexOf(swappedOutId);
      if (slotIndex === -1) return;
      const nextReplacementId = alsoReserveIds[0];
      const nextAlso = [...alsoDeckIds];
      if (nextReplacementId) {
        nextAlso[slotIndex] = nextReplacementId;
        setAlsoReserveIds(prev => prev.slice(1));
      } else {
        nextAlso.splice(slotIndex, 1);
      }
      setAlsoDeckIds(nextAlso);
    },
    [alsoDeckIds, alsoReserveIds]
  );

  // Send Notice (Interest) to a candidate
  const handleNotice = useCallback(async (candidateId: string) => {
    setSendingById(prev => ({...prev, [candidateId]: true}));
    setCardErrorById(prev => ({...prev, [candidateId]: ''}));
    try {
      const interest = await api<Interest>('/v1/interests', 'POST', {recipient_id: candidateId});
      if (interest.status === 'rejected') throw new Error('This interest was already declined.');
      if (interest.status === 'pending' && interest.sender_id !== userId) throw new Error('They already noticed you. Please respond in Connections.');
      recordInterest(interest);
      setInterestStatusById(prev => ({...prev, [candidateId]: interest.status}));
      setNoticedById(prev => ({...prev, [candidateId]: true}));
      return true;
    } catch (e) {
      setCardErrorById(prev => ({...prev, [candidateId]: errorText(e)}));
      return false;
    } finally {
      setSendingById(prev => ({...prev, [candidateId]: false}));
    }
  }, [userId]);

  return (
    <View style={s.wrap}>
      <Modal visible={loading || searching} animationType="fade" onRequestClose={() => {}}>
        <SafeAreaView style={s.loadingPage} accessibilityViewIsModal testID="matching-loading-screen">
          <View style={s.loadingBrand}>
            <View style={s.loadingBrandHeart}><Text style={s.loadingBrandHeartText}>♥</Text></View>
            <Text style={s.loadingBrandName}>hastag<Text style={{color: colors.coralText}}>#</Text></Text>
          </View>
          <View style={s.loadingCenter}>
            <View style={s.loadingHeart}><Text style={s.loadingHeartText}>♥</Text></View>
            <Text style={s.loadingPageEyebrow}>✦ READING BETWEEN THE LINES</Text>
            <Text accessibilityLiveRegion="polite" style={s.loadingPageTitle}>Finding someone{'\n'}who feels right.</Text>
            {!!(searching ? pendingSearchPrompt : partnerPrompt) && <Text numberOfLines={2} style={s.loadingPageQuery}>Looking for “{searching ? pendingSearchPrompt : partnerPrompt}”</Text>}
            <View accessibilityRole="progressbar" accessibilityLabel="Finding people who relate" style={s.loadingTrack}>
              <Animated.View style={[s.loadingLine, {transform: [{translateX: loadingProgress.interpolate({inputRange: [0, 1], outputRange: [0, 62]})}]}]} />
            </View>
          </View>
        </SafeAreaView>
      </Modal>
      {!!response && !searchEditorOpen && (
        <View style={s.searchSummary}>
          <View style={s.headerText}>
            <Text style={s.chatEyebrow}>YOU’RE LOOKING FOR</Text>
            <Text style={s.searchSummaryText} numberOfLines={1}>{partnerPrompt || 'People who fit your preferences'}</Text>
          </View>
          <Pressable accessibilityRole="button" accessibilityLabel="Refine your search" style={s.secondary} onPress={() => setSearchEditorOpen(true)}>
            <Text style={s.secondaryText}>Refine search</Text>
          </Pressable>
        </View>
      )}
      {(!response || searchEditorOpen) && <>
      {/* Screen Header (Luma Screenshot 1 Style) */}
      <View style={s.header}>
        <View style={s.headerText}>
          <Text style={s.eyebrow}>✦ MATCH DIFFERENTLY · PROMPT 2</Text>
          <Text style={s.heading}>Now, tell us who you’re looking for.</Text>
          <Text style={ui.subtitle}>
            Skip the endless swiping. Describe the person, feeling, or connection you’d love to find, then inspect your top 5 matched cards.
          </Text>
        </View>
        <Pressable
          accessibilityRole="button"
          accessibilityLabel="Edit your stories"
          style={s.secondary}
          onPress={onEdit}
        >
          <Text style={s.secondaryText}>Edit your stories 👤</Text>
        </Pressable>
      </View>

      {/* Conversational Search Box (Luma Screenshot 1 Card + Pills) */}
      <View style={[ui.card, s.chatCard]}>
        <View style={s.chatHeaderRow}>
          <Text style={s.chatEyebrow}>I’M LOOKING FOR...</Text>
          <Text style={s.chatSubtitle}>
            Tell the AI who you want to meet — your saved identity stays unchanged.
          </Text>
        </View>

        {!!partnerPrompt && (
          <View style={s.currentCriteriaBox}>
            <Text style={s.currentCriteriaLabel}>CURRENTLY LOOKING FOR</Text>
            <Text style={s.currentCriteriaText} numberOfLines={2}>
              “{partnerPrompt}”
            </Text>
          </View>
        )}

        {/* Story-style Input with Counter & Circular Submit */}
        <TextInput
          accessibilityLabel="Conversational partner search"
          testID="conversational-partner-input"
          style={[ui.input, s.chatInput]}
          multiline
          textAlignVertical="top"
          maxLength={1000}
          placeholder="A slow-burn romance, someone who loves bookstores, cafés, or weekend hikes…"
          placeholderTextColor={colors.muted}
          value={conversationalInput}
          onChangeText={setConversationalInput}
          editable={!searching}
        />
        <View style={s.searchFooterRow}>
          <Text style={s.searchCounter}>{conversationalInput.length}/1,000</Text>
          <Pressable
            accessibilityRole="button"
            accessibilityLabel="Send search refinement"
            disabled={searching || !conversationalInput.trim()}
            style={[
              s.searchSubmitCircle,
              (searching || !conversationalInput.trim()) && s.disabled,
            ]}
            onPress={() => void handleConversationalRefine()}
          >
            {searching ? (
              <ActivityIndicator color={colors.white} />
            ) : (
              <Text style={s.searchSubmitArrow}>→</Text>
            )}
          </Pressable>
        </View>

        <Text style={s.dreamyCaption}>
          Be as specific or dreamy as you like. We’ll handle the rest.
        </Text>
      </View>

      {/* AI probing prompt chips below the card */}
      <View style={s.probingWrap}>
        {probingSuggestions.map(suggestion => (
          <Pressable
            key={suggestion}
            accessibilityRole="button"
            accessibilityLabel={suggestion}
            disabled={searching}
            style={s.probingChip}
            onPress={() => {
              setConversationalInput(prev =>
                prev ? `${prev} ${suggestion}` : suggestion
              );
            }}
          >
            <Text style={s.probingChipText}>{suggestion}</Text>
          </Pressable>
        ))}
      </View>

      {!!response && <Pressable accessibilityRole="button" accessibilityLabel="Close search editor" style={s.secondary} onPress={() => setSearchEditorOpen(false)}>
        <Text style={s.secondaryText}>Back to introductions</Text>
      </Pressable>}
      </>}
      {/* Error View */}
      {!!error && (
        <View style={ui.card}>
          <Text accessibilityRole="alert" style={ui.error}>
            {error}
          </Text>
          <Pressable
            accessibilityRole="button"
            accessibilityLabel={missing ? 'Tell your stories' : 'Retry finding matches'}
            style={ui.button}
            onPress={missing ? onEdit : refresh}
          >
            <Text style={ui.buttonText}>
              {missing ? 'Tell your story →' : 'Try searching again'}
            </Text>
          </Pressable>
        </View>
      )}

      {/* Candidate Matches Deck */}
      {!!response && (
        <>
          {/* Primary Matches Section Header */}
          <View style={s.sectionHeading}>
            <View style={s.headerText}>
              <Text style={s.sectionEyebrow}>✦ YOUR DAILY INTRODUCTION</Text>
              <Text style={s.sectionTitle}>We found someone worth meeting.</Text>
              <Text style={s.sectionHint}>
                From {response.thresholds.primary}% · meet one person at a time. Interested, or pass?
              </Text>
            </View>
            <View style={s.deckCountersCol}>
              <Text style={s.countBadge}>
                {activePrimaryMatches.length} active / {response.matches.length}{' '}
                {response.matches.length === 1 ? 'match' : 'matches'}
              </Text>
              {reserveQueueIds.length > 0 && (
                <Text style={s.reserveBadge}>
                  +{reserveQueueIds.length} ready in Swap queue
                </Text>
              )}
            </View>
          </View>

          {/* 5-Person Quick Selector Strip & Deck Controls */}
          {deckMode === 'deck' && response.matches.length > 0 && (
            <View style={s.deckStageHeader}>
              <View style={s.deckToolbar}>
                <Text style={s.deckToolbarLabel}>
                  {reserveQueueIds.length > 0 ? `${reserveQueueIds.length} more people in your queue` : 'Take your time. One introduction at a time.'}
                </Text>
                <View style={s.deckToolbarActions}>
                  {swapHistory.length > 0 && (
                    <Pressable
                      testID="undo-swap-btn"
                      accessibilityRole="button"
                      accessibilityLabel="Undo last swap"
                      style={s.toolbarChip}
                      onPress={handleUndoSwap}
                    >
                      <Text style={s.toolbarChipText}>↶ Undo Swap</Text>
                    </Pressable>
                  )}
                  {swapHistory.length > 0 && (
                    <Pressable
                      testID="reset-deck-btn"
                      accessibilityRole="button"
                      accessibilityLabel="Reset top 5 cards"
                      style={s.toolbarChip}
                      onPress={handleResetDeck}
                    >
                      <Text style={s.toolbarChipText}>↻ Reset 5</Text>
                    </Pressable>
                  )}
                  {activePrimaryMatches.length > 1 && (
                    <View style={s.viewToggleGroup}>
                      <Pressable
                        testID="deck-mode-all"
                        accessibilityRole="button"
                        accessibilityLabel="Show 5 cards deck"
                        style={[
                          s.viewToggleBtn,
                          deckMode === 'deck' && s.viewToggleBtnActive,
                        ]}
                        onPress={() => setDeckMode('deck')}
                      >
                        <Text
                          style={[
                            s.viewToggleText,
                            deckMode === 'deck' && s.viewToggleTextActive,
                          ]}
                        >
                          Card grid
                        </Text>
                      </Pressable>
                      <Pressable
                        testID="deck-mode-focus"
                        accessibilityRole="button"
                        accessibilityLabel="Focus single card"
                        style={[
                          s.viewToggleBtn,
                        ]}
                        onPress={() => setDeckMode('focus')}
                      >
                        <Text
                          style={[
                            s.viewToggleText,
                          ]}
                        >
                          One at a time
                        </Text>
                      </Pressable>
                    </View>
                  )}
                </View>
              </View>

              {/* 5-Person Slot Strip */}
              {deckMode === 'deck' && activePrimaryMatches.length > 0 && (
                <ScrollView
                  horizontal
                  showsHorizontalScrollIndicator={false}
                  contentContainerStyle={s.slotStrip}
                >
                  {activePrimaryMatches.map((m, idx) => {
                    const id = m.profile.id;
                    const name = m.profile.display_name || `Match #${idx + 1}`;
                    const selected =
                      (selectedCardId || activePrimaryMatches[0]?.profile.id) === id;
                    const noticed = Boolean(noticedById[id]);

                    return (
                      <Pressable
                        key={id}
                        testID={`deck-slot-${idx + 1}`}
                        accessibilityRole="button"
                        accessibilityLabel={`Select slot ${idx + 1}: ${name}`}
                        style={[
                          s.slotMiniCard,
                          selected && s.slotMiniCardActive,
                          noticed && s.slotMiniCardNoticed,
                        ]}
                        onPress={() => handleSelectSlot(id)}
                      >
                        <View style={s.slotMiniTop}>
                          <Text
                            style={[
                              s.slotMiniNumber,
                              selected && s.slotMiniNumberActive,
                            ]}
                          >
                            #{idx + 1}
                          </Text>
                          <Text
                            style={[
                              s.slotMiniScore,
                              selected && s.slotMiniScoreActive,
                            ]}
                          >
                            {percentage(m.match_percent)}
                          </Text>
                        </View>
                        <View style={s.slotMiniIdentity}>
                          <View
                            style={[
                              s.slotMiniAvatar,
                              selected && s.slotMiniAvatarActive,
                            ]}
                          >
                            <Text
                              style={[
                                s.slotMiniAvatarText,
                                selected && s.slotMiniAvatarTextActive,
                              ]}
                            >
                              {Array.from(name)[0]?.toUpperCase() || '✦'}
                            </Text>
                          </View>
                          <View style={s.slotMiniNameCol}>
                            <Text
                              numberOfLines={1}
                              style={[
                                s.slotMiniName,
                                selected && s.slotMiniNameActive,
                              ]}
                            >
                              {name}
                            </Text>
                            <Text
                              numberOfLines={1}
                              style={[
                                s.slotMiniMeta,
                                selected && s.slotMiniMetaActive,
                              ]}
                            >
                              {noticed
                                ? '✦ Noticed'
                                : m.profile.occupation ||
                                  m.profile.country ||
                                  'Tap to inspect'}
                            </Text>
                          </View>
                        </View>
                      </Pressable>
                    );
                  })}
                </ScrollView>
              )}
            </View>
          )}

          {/* Empty State when no matches at all */}
          {!response.matches.length && (
            <View style={ui.card}>
              <Text style={s.emptyTitle}>No one has reached the threshold yet</Text>
              <Text style={s.methodText}>
                We never lower your hard requirements on your behalf. Add more context to the AI chat above
                to adjust your perspective or broaden the search.
              </Text>
            </View>
          )}

          {/* Empty State when all primary cards were swapped out */}
          {response.matches.length > 0 && !activePrimaryMatches.length && (
            <View style={[ui.card, s.allSwappedCard]}>
              <Text style={s.emptyTitle}>
                You’ve reviewed all {response.matches.length} matched cards in this batch
              </Text>
              <Text style={s.methodText}>
                Want to bring back your top 5 matched cards or refine your search criteria above?
              </Text>
              <View style={s.allSwappedActions}>
                <Pressable
                  accessibilityRole="button"
                  accessibilityLabel="Reset top 5 cards"
                  style={ui.button}
                  onPress={handleResetDeck}
                >
                  <Text style={ui.buttonText}>Bring back Top 5 Cards ↻</Text>
                </Pressable>
              </View>
            </View>
          )}

          {/* Primary Active Cards: Either 5-Card Deck (Responsive Grid/Stack) or 1-by-1 Focus */}
          {deckMode === 'focus' && focusedMatch ? (
            <View>
              <View style={s.focusNavRow}>
                <Pressable
                  accessibilityRole="button"
                  accessibilityLabel="Previous card in deck"
                  disabled={focusedSlotIndex <= 0}
                  style={[s.focusNavBtn, focusedSlotIndex <= 0 && s.disabled]}
                  onPress={() => {
                    const prev = activePrimaryMatches[focusedSlotIndex - 1];
                    if (prev) setSelectedCardId(prev.profile.id);
                  }}
                >
                  <Text style={s.focusNavText}>← Prev Card</Text>
                </Pressable>
                <Pressable accessibilityRole="button" accessibilityLabel="Switch to card grid" onPress={() => setDeckMode('deck')}>
                  <Text style={s.focusNavIndicator}>{focusedSlotIndex + 1} / {activePrimaryMatches.length} · Grid ⊞</Text>
                </Pressable>
                <Pressable
                  accessibilityRole="button"
                  accessibilityLabel="Next card in deck"
                  disabled={focusedSlotIndex >= activePrimaryMatches.length - 1}
                  style={[
                    s.focusNavBtn,
                    focusedSlotIndex >= activePrimaryMatches.length - 1 && s.disabled,
                  ]}
                  onPress={() => {
                    const next = activePrimaryMatches[focusedSlotIndex + 1];
                    if (next) setSelectedCardId(next.profile.id);
                  }}
                >
                  <Text style={s.focusNavText}>Next Card →</Text>
                </Pressable>
              </View>

              <PersonaMatchCard
                key={focusedMatch.profile.id}
                match={focusedMatch}
                slotIndex={focusedSlotIndex}
                totalSlots={activePrimaryMatches.length}
                isSelected={true}
                isExpanded={Boolean(expandedById[focusedMatch.profile.id])}
                isSending={Boolean(sendingById[focusedMatch.profile.id])}
                isNoticed={Boolean(noticedById[focusedMatch.profile.id])}
                interestStatus={interestStatusById[focusedMatch.profile.id]}
                error={cardErrorById[focusedMatch.profile.id]}
                reserveCount={reserveQueueIds.length}
                compactWidth={isCompactMobile}
                onSelectCard={() => setSelectedCardId(focusedMatch.profile.id)}
                onToggleExpand={() => handleToggleExpand(focusedMatch.profile.id)}
                onNotice={() => handleNotice(focusedMatch.profile.id)}
                onInterestComplete={() => {
                  const candidates = [...activePrimaryMatches.slice(focusedSlotIndex + 1), ...activePrimaryMatches.slice(0, focusedSlotIndex)];
                  const next = candidates.find(candidate => !noticedById[candidate.profile.id]);
                  if (!next) return false;
                  setSelectedCardId(next.profile.id);
                  return true;
                }}
                onSwap={() => handleSwapPrimary(focusedMatch.profile.id)}
              />
              {swapHistory.length > 0 && <Pressable accessibilityRole="button" accessibilityLabel="Undo last swap" style={s.secondary} onPress={handleUndoSwap}>
                <Text style={s.secondaryText}>↶ Undo pass</Text>
              </Pressable>}
            </View>
          ) : (
            <View style={[s.cardsDeckContainer, isWideWeb && s.cardsDeckGridWeb]}>
              {activePrimaryMatches.map((match, idx) => {
                const id = match.profile.id;
                const isSelected =
                  (selectedCardId || activePrimaryMatches[0]?.profile.id) === id;
                const isExpanded = Boolean(expandedById[id]);

                return (
                  <View
                    key={id}
                    style={[
                      s.cardWrapper,
                      isWideWeb && s.cardWrapperHalfWeb,
                    ]}
                  >
                    <PersonaMatchCard
                      match={match}
                      slotIndex={idx}
                      totalSlots={activePrimaryMatches.length}
                      isSelected={isSelected}
                      isExpanded={isExpanded}
                      isSending={Boolean(sendingById[id])}
                      isNoticed={Boolean(noticedById[id])}
                      interestStatus={interestStatusById[id]}
                      error={cardErrorById[id]}
                      reserveCount={reserveQueueIds.length}
                      compactWidth={isCompactMobile}
                      onSelectCard={() => setSelectedCardId(id)}
                      onToggleExpand={() => handleToggleExpand(id)}
                      onNotice={() => handleNotice(id)}
                      onSwap={() => handleSwapPrimary(id)}
                    />
                  </View>
                );
              })}
            </View>
          )}

          {/* "You Might Also Like" Section */}
          <View style={[s.sectionHeading, s.alsoHeading]}>
            <View style={s.headerText}>
              <Text style={s.sectionEyebrow}>EXPLORE BEYOND THRESHOLD</Text>
              <Text style={s.sectionTitle}>You might also like</Text>
              <Text style={s.sectionHint}>
                From {response.thresholds.also_like}% · something connects you even if the overall score is lower
              </Text>
            </View>
            <View style={s.deckCountersCol}>
              <Text style={s.countBadge}>
                {activeAlsoMatches.length} active / {response.also_like.length}{' '}
                {response.also_like.length === 1 ? 'person' : 'people'}
              </Text>
              {alsoReserveIds.length > 0 && (
                <Text style={s.reserveBadge}>
                  +{alsoReserveIds.length} in Swap queue
                </Text>
              )}
            </View>
          </View>

          <Text style={s.alsoNote}>
            Room for difference, while still honoring both people’s Dealbreaker criteria.
          </Text>
          {activeAlsoMatches.length > 0 && (
            <Pressable accessibilityRole="button" accessibilityLabel={showAlso ? 'Hide additional suggestions' : 'Show additional suggestions'} style={s.secondary} onPress={() => setShowAlso(value => !value)}>
              <Text style={s.secondaryText}>{showAlso ? 'Hide suggestions ↑' : `Explore ${response.also_like.length} more suggestions ↓`}</Text>
            </Pressable>
          )}

          {!response.also_like.length && (
            <View style={[ui.card, s.alsoEmpty]}>
              <Text style={s.methodText}>
                No one is in this score range yet. We’ll show people here when they meet the criteria and share a connection with you.
              </Text>
            </View>
          )}

          {showAlso && activeAlsoMatches.length > 0 && (
            <View style={[s.cardsDeckContainer, isWideWeb && s.cardsDeckGridWeb]}>
              {activeAlsoMatches.slice(Math.min(alsoFocusIndex, activeAlsoMatches.length - 1), Math.min(alsoFocusIndex, activeAlsoMatches.length - 1) + 1).map((match) => {
                const id = match.profile.id;
                const idx = activeAlsoMatches.findIndex(item => item.profile.id === id);
                const isExpanded = Boolean(expandedById[id]);
                return (
                  <View
                    key={id}
                    style={[
                      s.cardWrapper,
                      isWideWeb && s.cardWrapperFullWeb,
                    ]}
                  >
                    <PersonaMatchCard
                      match={match}
                      slotIndex={idx}
                      totalSlots={activeAlsoMatches.length}
                      alsoLike
                      isSelected={selectedCardId === id}
                      isExpanded={isExpanded}
                      isSending={Boolean(sendingById[id])}
                      isNoticed={Boolean(noticedById[id])}
                      interestStatus={interestStatusById[id]}
                      error={cardErrorById[id]}
                      reserveCount={alsoReserveIds.length}
                      compactWidth={isCompactMobile}
                      onSelectCard={() => setSelectedCardId(id)}
                      onToggleExpand={() => handleToggleExpand(id)}
                      onNotice={() => handleNotice(id)}
                      onSwap={() => handleSwapAlso(id)}
                    />
                  </View>
                );
              })}
              {activeAlsoMatches.length > 1 && (
                <Pressable accessibilityRole="button" accessibilityLabel="Next additional suggestion" style={s.secondary} onPress={() => setAlsoFocusIndex(value => (value + 1) % activeAlsoMatches.length)}>
                  <Text style={s.secondaryText}>Next suggestion →</Text>
                </Pressable>
              )}
            </View>
          )}

      {/* Matching Score Explanation Method Card */}
      {!!response && (
        <View style={s.methodCard}>
          {showMethod && <><Text style={s.methodTitle}>
            {response.score_label || 'Two-way alignment score (RECON Reciprocal)'}
          </Text>
          <Text style={s.methodText}>
            We measure alignment between the nodes both people described — not the probability of a relationship succeeding.
          </Text></>}
          <Pressable
            accessibilityRole="button"
            accessibilityLabel="How matching scores work"
            accessibilityState={{expanded: showMethod}}
            style={s.methodToggle}
            onPress={() => setShowMethod(value => !value)}
          >
            <Text style={s.methodLink}>
              {showMethod ? 'Hide scoring method −' : 'How scoring and thresholds work +'}
            </Text>
          </Pressable>
          {showMethod && (
            <View style={s.methodDetails}>
              <Text style={s.methodText}>
                • Strong alignment: from {response.thresholds.primary}%
              </Text>
              <Text style={s.methodText}>
                • You might also like: from {response.thresholds.also_like}% up to below{' '}
                {response.thresholds.primary}%
              </Text>
              <Text style={s.methodText}>
                • Every hard requirement (Dealbreaker) must pass on both sides. Any conflict lowers the score immediately.
              </Text>
              <Text style={s.methodText}>
                • The overall score considers both directions (Harmonic Mean): how well they match you and how well you match them.
              </Text>
            </View>
          )}
        </View>
      )}

          {/* Footer */}
          <View style={s.footer}>
            <Text style={s.footnote}>
              {Number.isFinite(response.pool_size)
                ? `Compared across ${response.pool_size} stories · `
                : ''}
              Scores change when you or the other person update your stories.
            </Text>
            <Pressable
              accessibilityRole="button"
              accessibilityLabel="Refresh matches"
              style={s.secondary}
              onPress={refresh}
            >
              <Text style={s.secondaryText}>Search again ↻</Text>
            </Pressable>
          </View>
        </>
      )}
    </View>
  );
}

const s = StyleSheet.create({
  searchSummary: {flexDirection: 'row', alignItems: 'center', gap: 12, backgroundColor: colors.surfaceWarm, padding: 14, borderRadius: 16, marginBottom: 8},
  searchSummaryText: {fontSize: 12, color: colors.inkSecondary, marginTop: 5},
  loadingPage: {flex: 1, backgroundColor: colors.bg},
  loadingBrand: {flexDirection: 'row', alignItems: 'center', gap: 8, paddingHorizontal: 24, paddingTop: 18},
  loadingBrandHeart: {width: 24, height: 24, borderRadius: 12, backgroundColor: colors.coral, alignItems: 'center', justifyContent: 'center'},
  loadingBrandHeartText: {fontSize: 12, color: colors.white},
  loadingBrandName: {fontFamily: fontFamilies.sans, fontSize: 17, fontWeight: '600', color: colors.ink},
  loadingCenter: {flex: 1, alignItems: 'center', justifyContent: 'center', paddingHorizontal: 28, paddingBottom: 42},
  loadingHeart: {width: 52, height: 52, borderRadius: 26, backgroundColor: colors.coralTint, alignItems: 'center', justifyContent: 'center', marginBottom: 28},
  loadingHeartText: {fontSize: 24, color: colors.coral},
  loadingPageEyebrow: {fontSize: 9, letterSpacing: 2, color: colors.coralText, fontWeight: '600', marginBottom: 22, textAlign: 'center'},
  loadingPageTitle: {fontFamily: fontFamilies.serif, fontSize: 36, lineHeight: 39, letterSpacing: -1.4, color: colors.ink, fontWeight: '500', textAlign: 'center'},
  loadingPageQuery: {fontFamily: fontFamilies.sans, fontSize: 11, lineHeight: 17, color: colors.inkSecondary, textAlign: 'center', maxWidth: 340, marginTop: 18},
  loadingTrack: {width: 96, height: 2, backgroundColor: colors.line, overflow: 'hidden', marginTop: 30},
  loadingLine: {width: 34, height: 2, backgroundColor: colors.coral},
  wrap: {width: '100%', maxWidth: 880, alignSelf: 'center'},
  header: {
    flexDirection: 'row',
    justifyContent: 'space-between',
    gap: 14,
    flexWrap: 'wrap',
    alignItems: 'flex-start',
    marginBottom: 10,
  },
  headerText: {flexShrink: 1, flex: 1, minWidth: 200},
  eyebrow: {
    fontSize: 11,
    letterSpacing: 1.8,
    color: colors.coralText,
    fontWeight: '600',
    marginBottom: 8,
  },
  heading: {
    fontFamily: fontFamilies.serif,
    fontSize: 34,
    lineHeight: 42,
    color: colors.ink,
    fontWeight: '500',
    letterSpacing: -0.6,
    marginBottom: 8,
  },
  secondary: {
    paddingHorizontal: 16,
    paddingVertical: 10,
    borderWidth: 1,
    borderColor: colors.lineStrong,
    borderRadius: 999,
    alignItems: 'center',
    backgroundColor: colors.surface,
  },
  secondaryText: {fontSize: 12, fontWeight: '600', color: colors.inkSecondary},

  // Conversational Search Card (Luma Screenshot 1)
  chatCard: {
    backgroundColor: colors.surface,
    borderWidth: 1,
    borderColor: colors.line,
    borderRadius: 24,
    padding: 24,
    marginBottom: 22,
  },
  chatHeaderRow: {
    marginBottom: 14,
  },
  chatEyebrow: {
    fontSize: 11,
    fontWeight: '600',
    letterSpacing: 1.5,
    color: colors.coralText,
    marginBottom: 4,
  },
  chatIcon: {fontSize: 20},
  chatTitleCol: {flex: 1},
  chatTitle: {fontSize: 14, fontWeight: '600', color: colors.ink},
  chatSubtitle: {fontSize: 13, color: colors.inkSecondary, marginTop: 2},
  currentCriteriaBox: {
    backgroundColor: colors.surfaceWarm,
    padding: 12,
    borderRadius: 14,
    borderWidth: 1,
    borderColor: colors.lineSoft,
    marginBottom: 14,
  },
  currentCriteriaLabel: {
    fontSize: 10,
    fontWeight: '600',
    letterSpacing: 1.2,
    color: colors.coralText,
    marginBottom: 3,
  },
  currentCriteriaText: {
    fontFamily: fontFamilies.serif,
    fontSize: 15,
    color: colors.ink,
    lineHeight: 22,
  },
  probingWrap: {
    flexDirection: 'row',
    flexWrap: 'wrap',
    gap: 8,
    marginBottom: 22,
  },
  probingChip: {
    backgroundColor: colors.surfaceWarm,
    borderWidth: 1,
    borderColor: colors.line,
    borderRadius: 999,
    paddingHorizontal: 14,
    paddingVertical: 8,
  },
  probingChipText: {fontSize: 12, fontWeight: '500', color: colors.inkSecondary},
  dreamyCaption: {
    fontSize: 12,
    color: colors.muted,
    textAlign: 'center',
    marginTop: 16,
  },
  chatInput: {
    minHeight: 120,
    paddingVertical: 14,
    paddingHorizontal: 16,
    fontFamily: fontFamilies.serif,
    fontSize: 18,
    lineHeight: 28,
    backgroundColor: colors.surfaceWarm,
    borderColor: colors.lineSoft,
    borderRadius: 16,
  },
  searchFooterRow: {
    flexDirection: 'row',
    alignItems: 'center',
    justifyContent: 'space-between',
    marginTop: 14,
  },
  searchCounter: {fontSize: 12, color: colors.muted},
  searchSubmitCircle: {
    width: 52,
    height: 52,
    borderRadius: 26,
    backgroundColor: colors.ink,
    alignItems: 'center',
    justifyContent: 'center',
  },
  searchSubmitArrow: {
    color: colors.white,
    fontSize: 20,
    fontWeight: '500',
    marginTop: -2,
  },
  loadingStageCard: {
    alignItems: 'center',
    paddingVertical: 44,
    paddingHorizontal: 24,
    borderRadius: 24,
  },
  blushHeartCircle: {
    width: 64,
    height: 64,
    borderRadius: 32,
    backgroundColor: colors.coralSoft,
    alignItems: 'center',
    justifyContent: 'center',
    marginBottom: 16,
  },
  blushHeartIcon: {
    fontSize: 24,
    color: colors.coralText,
  },
  loadingEyebrow: {
    fontSize: 11,
    fontWeight: '600',
    letterSpacing: 1.8,
    color: colors.coralText,
    marginBottom: 10,
  },
  loadingHeading: {
    fontFamily: fontFamilies.serif,
    fontSize: 32,
    lineHeight: 40,
    color: colors.ink,
    textAlign: 'center',
    marginBottom: 8,
  },
  loadingQuery: {
    fontSize: 14,
    color: colors.inkSecondary,
    textAlign: 'center',
  },

  // Scoring Explanations
  methodCard: {
    backgroundColor: colors.surfaceWarm,
    borderWidth: 1,
    borderColor: colors.line,
    borderRadius: 13,
    padding: 18,
    marginBottom: 22,
  },
  methodTitle: {
    fontSize: 13,
    lineHeight: 21,
    fontWeight: '600',
    color: colors.ink,
    marginBottom: 5,
  },
  methodText: {fontSize: 12, lineHeight: 22, color: colors.inkSecondary},
  methodToggle: {paddingVertical: 9, alignSelf: 'flex-start'},
  methodLink: {fontSize: 12, color: colors.coralText, textDecorationLine: 'underline'},
  methodDetails: {
    paddingTop: 7,
    gap: 7,
    borderTopWidth: 1,
    borderColor: colors.line,
  },
  loading: {
    fontSize: 13,
    lineHeight: 23,
    textAlign: 'center',
    color: colors.muted,
    marginTop: 16,
  },

  // Section Headers
  sectionHeading: {
    flexDirection: 'row',
    flexWrap: 'wrap',
    gap: 12,
    alignItems: 'flex-start',
    justifyContent: 'space-between',
    marginBottom: 14,
  },
  sectionEyebrow: {
    fontSize: 10,
    fontWeight: '700',
    letterSpacing: 1.5,
    color: colors.coralText,
    marginBottom: 4,
  },
  sectionTitle: {
    fontFamily: fontFamilies.serif,
    fontSize: 26,
    lineHeight: 34,
    fontWeight: '500',
    color: colors.ink,
    letterSpacing: -0.4,
  },
  sectionHint: {
    fontSize: 12,
    lineHeight: 19,
    color: colors.muted,
    marginTop: 3,
    flexShrink: 1,
  },
  deckCountersCol: {
    alignItems: 'flex-end',
    gap: 4,
  },
  countBadge: {
    fontSize: 11,
    fontWeight: '600',
    color: colors.inkSecondary,
    backgroundColor: colors.surfaceSubtle,
    borderWidth: 1,
    borderColor: colors.line,
    borderRadius: 999,
    paddingHorizontal: 10,
    paddingVertical: 4,
  },
  reserveBadge: {
    fontSize: 10,
    fontWeight: '600',
    color: colors.coralText,
    backgroundColor: colors.goldBg,
    borderWidth: 1,
    borderColor: colors.goldBorder,
    borderRadius: 999,
    paddingHorizontal: 9,
    paddingVertical: 3,
  },

  // 5-Person Quick Selector Strip
  deckStageHeader: {
    backgroundColor: colors.surfaceWarm,
    borderWidth: 1,
    borderColor: colors.line,
    borderRadius: 16,
    padding: 14,
    marginBottom: 18,
  },
  deckToolbar: {
    flexDirection: 'row',
    flexWrap: 'wrap',
    justifyContent: 'space-between',
    alignItems: 'center',
    gap: 10,
    marginBottom: 12,
  },
  deckToolbarLabel: {
    fontSize: 11,
    fontWeight: '600',
    color: colors.inkSecondary,
    flex: 1,
    minWidth: 180,
  },
  deckToolbarActions: {
    flexDirection: 'row',
    flexWrap: 'wrap',
    alignItems: 'center',
    gap: 8,
  },
  toolbarChip: {
    backgroundColor: colors.surface,
    borderWidth: 1,
    borderColor: colors.lineStrong,
    borderRadius: 8,
    paddingHorizontal: 10,
    paddingVertical: 6,
  },
  toolbarChipText: {
    fontSize: 11,
    fontWeight: '600',
    color: colors.ink,
  },
  viewToggleGroup: {
    flexDirection: 'row',
    backgroundColor: colors.surfaceSubtle,
    borderRadius: 9,
    padding: 2,
    borderWidth: 1,
    borderColor: colors.line,
  },
  viewToggleBtn: {
    paddingHorizontal: 10,
    paddingVertical: 5,
    borderRadius: 7,
  },
  viewToggleBtnActive: {
    backgroundColor: colors.surface,
  },
  viewToggleText: {
    fontSize: 11,
    fontWeight: '500',
    color: colors.muted,
  },
  viewToggleTextActive: {
    color: colors.ink,
    fontWeight: '700',
  },
  slotStrip: {
    flexDirection: 'row',
    gap: 10,
    paddingVertical: 2,
  },
  slotMiniCard: {
    width: 142,
    backgroundColor: colors.surface,
    borderWidth: 1,
    borderColor: colors.line,
    borderRadius: 12,
    padding: 10,
    gap: 7,
  },
  slotMiniCardActive: {
    backgroundColor: colors.primary,
    borderColor: colors.primary,
  },
  slotMiniCardNoticed: {
    borderColor: colors.successBorder,
  },
  slotMiniTop: {
    flexDirection: 'row',
    justifyContent: 'space-between',
    alignItems: 'center',
  },
  slotMiniNumber: {
    fontSize: 10,
    fontWeight: '700',
    color: colors.muted,
    letterSpacing: 0.5,
  },
  slotMiniNumberActive: {
    color: '#D4D4D8',
  },
  slotMiniScore: {
    fontSize: 12,
    fontWeight: '700',
    color: colors.coralText,
  },
  slotMiniScoreActive: {
    color: '#FDE68A',
  },
  slotMiniIdentity: {
    flexDirection: 'row',
    alignItems: 'center',
    gap: 8,
  },
  slotMiniAvatar: {
    width: 30,
    height: 30,
    borderRadius: 15,
    backgroundColor: colors.surfaceSubtle,
    borderWidth: 1,
    borderColor: colors.line,
    alignItems: 'center',
    justifyContent: 'center',
  },
  slotMiniAvatarActive: {
    backgroundColor: '#27272A',
    borderColor: '#3F3F46',
  },
  slotMiniAvatarText: {
    fontSize: 13,
    fontWeight: '700',
    color: colors.coralText,
  },
  slotMiniAvatarTextActive: {
    color: '#FDE68A',
  },
  slotMiniNameCol: {
    flex: 1,
    minWidth: 0,
  },
  slotMiniName: {
    fontSize: 13,
    fontWeight: '700',
    color: colors.ink,
  },
  slotMiniNameActive: {
    color: colors.white,
  },
  slotMiniMeta: {
    fontSize: 10,
    color: colors.muted,
    marginTop: 1,
  },
  slotMiniMetaActive: {
    color: '#D4D4D8',
  },

  // Focus Mode Navigation
  focusNavRow: {
    flexDirection: 'row',
    justifyContent: 'space-between',
    alignItems: 'center',
    gap: 10,
    marginBottom: 12,
  },
  focusNavBtn: {
    paddingHorizontal: 12,
    paddingVertical: 8,
    borderRadius: 9,
    backgroundColor: colors.surfaceSubtle,
    borderWidth: 1,
    borderColor: colors.lineStrong,
  },
  focusNavText: {
    fontSize: 12,
    fontWeight: '600',
    color: colors.ink,
  },
  focusNavIndicator: {
    fontSize: 12,
    fontWeight: '600',
    color: colors.muted,
  },

  // Responsive Cards Deck Layout
  cardsDeckContainer: {
    width: '100%',
  },
  cardsDeckGridWeb: {
    flexDirection: 'row',
    flexWrap: 'wrap',
    gap: 16,
    alignItems: 'flex-start',
  },
  cardWrapper: {
    width: '100%',
  },
  cardWrapperHalfWeb: {
    width: '48.8%',
    flexGrow: 1,
  },
  cardWrapperFullWeb: {
    width: '100%',
  },

  emptyTitle: {fontSize: 15, fontWeight: '600', color: colors.ink, marginBottom: 8},
  allSwappedCard: {
    alignItems: 'center',
    textAlign: 'center',
  },
  allSwappedActions: {
    marginTop: 6,
    width: '100%',
    maxWidth: 280,
  },
  alsoHeading: {marginTop: 26, marginBottom: 6},
  alsoNote: {fontSize: 12, color: colors.muted, lineHeight: 21, marginBottom: 16},
  alsoEmpty: {backgroundColor: colors.surfaceWarm},
  disabled: {opacity: 0.5},

  footer: {paddingVertical: 10, gap: 14, alignItems: 'center'},
  footnote: {
    fontSize: 10,
    lineHeight: 18,
    color: colors.muted,
    textAlign: 'center',
  },
});

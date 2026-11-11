import React, {memo, useEffect, useRef, useState} from 'react';
import {AccessibilityInfo, ActivityIndicator, Animated, Modal, PanResponder, Platform, Pressable, ScrollView, StyleSheet, Text, useWindowDimensions, View, ViewStyle} from 'react-native';
import PhotoGallery from './PhotoGallery';
import {matchDragDecision, MatchDecision} from '../lib/matchGesture';
import {attributeLabel, PersonaMatch, percentage, ScoreComponent} from '../lib/persona';
import {colors, fontFamilies, ui} from '../lib/theme';

export type PersonaMatchCardProps = {
  match: PersonaMatch;
  slotIndex?: number;
  totalSlots?: number;
  alsoLike?: boolean;
  isSelected?: boolean;
  isExpanded: boolean;
  isSending: boolean;
  isNoticed: boolean;
  interestStatus?: string;
  error?: string;
  reserveCount?: number;
  compactWidth?: boolean;
  onSelectCard?: () => void;
  onToggleExpand: () => void;
  onNotice: () => Promise<boolean>;
  onInterestComplete?: () => boolean;
  onSwap: () => void;
  onPrev?: () => void;
  onNext?: () => void;
};

type DetailTab = 'overview' | 'you' | 'them';
const isReverse = (c: ScoreComponent) => /reverse|candidate_to|their|them_to|backward/.test(c.direction.toLowerCase());

export const PersonaMatchCard = memo(function PersonaMatchCard({
  match, slotIndex, totalSlots, alsoLike = false, isSelected = false, isExpanded,
  isSending, isNoticed, interestStatus, error, reserveCount = 0, compactWidth = false,
  onSelectCard, onToggleExpand, onNotice, onInterestComplete, onSwap, onPrev, onNext,
}: PersonaMatchCardProps) {
  const {height, width} = useWindowDimensions();
  const drag = useRef(new Animated.ValueXY()).current;
  const entrance = useRef(new Animated.Value(0)).current;
  const cardWidth = useRef(width - 32);
  const busy = useRef(false);
  const alive = useRef(true);
  const reducedMotion = useRef(false);
  const [animating, setAnimating] = useState(false);
  const latest = useRef({isExpanded, isSending, isNoticed, onToggleExpand, onNotice, onInterestComplete, onSwap, onPrev, onNext});
  latest.current = {isExpanded, isSending, isNoticed, onToggleExpand, onNotice, onInterestComplete, onSwap, onPrev, onNext};
  useEffect(() => {
    alive.current = true;
    void AccessibilityInfo.isReduceMotionEnabled().then(value => {
      if (!alive.current) return;
      reducedMotion.current = value;
      Animated.timing(entrance, {toValue: 1, duration: value ? 0 : 180, useNativeDriver: Platform.OS !== 'web'}).start();
    }).catch(() => {if (alive.current) entrance.setValue(1);});
    const subscription = AccessibilityInfo.addEventListener('reduceMotionChanged', value => {reducedMotion.current = value;});
    return () => {alive.current = false; drag.stopAnimation(); entrance.stopAnimation(); subscription.remove();};
  }, [drag, entrance]);
  const nativeDriver = Platform.OS !== 'web';
  const resetDrag = () => {
    if (reducedMotion.current) drag.setValue({x: 0, y: 0});
    else Animated.spring(drag, {toValue: {x: 0, y: 0}, friction: 8, tension: 70, useNativeDriver: nativeDriver}).start();
  };
  const moveTo = (x: number) => new Promise<boolean>(resolve => {
    Animated.timing(drag, {toValue: {x, y: 0}, duration: reducedMotion.current ? 0 : 220, useNativeDriver: nativeDriver})
      .start(({finished}) => resolve(finished));
  });
  const decide = async (decision: MatchDecision) => {
    const current = latest.current;
    if (busy.current || current.isSending || (decision === 'interest' && current.isNoticed)) {resetDrag(); return;}
    busy.current = true;
    setAnimating(true);
    if (current.isExpanded) current.onToggleExpand();
    try {
      if (decision === 'interest') {
        // Keep the card visible while the API runs, and restore it on failure.
        resetDrag();
        const sent = await current.onNotice();
        if (!alive.current || !sent) return;
      }
      if (decision === 'pass') {
        // 200ms fade-out
        const finished = await new Promise<boolean>(resolve => {
          Animated.parallel([
            Animated.timing(entrance, {toValue: 0, duration: 200, useNativeDriver: nativeDriver}),
            Animated.timing(drag.x, {toValue: -width, duration: 200, useNativeDriver: nativeDriver}),
          ]).start(({finished}) => resolve(finished));
        });
        if (!alive.current || !finished) return;
        latest.current.onSwap();
      } else {
        const finished = await moveTo(reducedMotion.current ? 0 : width + cardWidth.current);
        if (!alive.current || !finished) return;
        latest.current.onInterestComplete?.();
      }
    } finally {
      if (alive.current) {
        drag.setValue({x: 0, y: 0});
        entrance.setValue(1);
        busy.current = false;
        setAnimating(false);
      }
    }
  };
  const decideRef = useRef(decide);
  decideRef.current = decide;
  const gestureStart = useRef<{x: number; y: number} | null>(null);
  const pan = useRef(PanResponder.create({
    onStartShouldSetPanResponderCapture: event => {
      gestureStart.current = event.nativeEvent.touches.length === 1
        ? {x: event.nativeEvent.pageX, y: event.nativeEvent.pageY} : null;
      return false;
    },
    onPanResponderStart: event => {
      if (event.nativeEvent.touches.length > 1) {gestureStart.current = null; resetDrag();}
    },
    onMoveShouldSetPanResponderCapture: event => {
      const start = gestureStart.current;
      if (!start || latest.current.isExpanded || latest.current.isSending || busy.current) return false;
      const dx = event.nativeEvent.pageX - start.x;
      const dy = event.nativeEvent.pageY - start.y;
      return Math.abs(dx) > 12 && Math.abs(dx) > Math.abs(dy) * 1.5;
    },
    onMoveShouldSetPanResponder: (_, gesture) => gestureStart.current != null && !latest.current.isExpanded && !latest.current.isSending && !busy.current
      && Math.abs(gesture.dx) > 12 && Math.abs(gesture.dx) > Math.abs(gesture.dy) * 1.5,
    onPanResponderMove: event => {
      if (!gestureStart.current) return;
      const dx = event.nativeEvent.pageX - gestureStart.current.x;
      const x = latest.current.isNoticed ? Math.min(0, dx) : dx;
      drag.setValue({x: reducedMotion.current ? 0 : x, y: 0});
    },
    onPanResponderRelease: event => {
      const start = gestureStart.current;
      gestureStart.current = null;
      if (!start) {
        resetDrag();
        return;
      }
      const dx = event.nativeEvent.pageX - start.x;
      if (Math.abs(dx) > 50) {
        if (dx < 0 && latest.current.onNext) {
          latest.current.onNext();
        } else if (dx > 0 && latest.current.onPrev) {
          latest.current.onPrev();
        }
      }
      resetDrag();
    },
    onPanResponderTerminate: resetDrag,
    onPanResponderTerminationRequest: () => true,
  })).current;

  const [tab, setTab] = useState<DetailTab>('overview');
  const [openCriterion, setOpenCriterion] = useState<string | null>(null);
  useEffect(() => {
    if (isExpanded) {
      setTab('overview');
      setOpenCriterion(null);
    }
  }, [isExpanded, match.profile.id]);
  const profile = match.profile;
  const name = profile.display_name || 'Someone with an interesting story';
  const reciprocal = match.assessment_mode === 'reciprocal' || match.reverse_percent != null;
  const isSoulmateMatch = match.match_percent >= 80;
  const metadata = [profile.occupation, profile.education, profile.country].filter(Boolean).join(' · ');
  const shared = (match.shared_attributes || []).filter((item, i, all) =>
    all.findIndex(other => other.attribute === item.attribute && other.value.toLowerCase() === item.value.toLowerCase()) === i);
  // Demographic matches are criteria, rather than shared interests.
  const interests = shared.filter(item => !/gender|age|country|smoking|location/.test(item.attribute.toLowerCase()));
  const commonValues = [...new Set(interests.map(item => item.value))];
  const yourCriteria = match.components.filter(c => !isReverse(c));
  const theirCriteria = match.components.filter(isReverse);
  const criteria = tab === 'you' ? yourCriteria : theirCriteria;
  const tabs: {id: DetailTab; label: string}[] = [
    {id: 'overview', label: 'Overview'},
    {id: 'you', label: `Your preferences (${yourCriteria.length})`},
    {id: 'them', label: `Their preferences (${theirCriteria.length})`},
  ];
  const openDetails = () => { if (busy.current || isSending) return; onSelectCard?.(); onToggleExpand(); };
  const decisionBar = (
    <View style={s.footer}>
      {!!error && <Text accessibilityRole="alert" style={ui.error}>{error}</Text>}
      <View style={s.actions}>
        <Pressable testID={`swap-match-${profile.id}`} accessibilityRole="button"
          accessibilityLabel={`ไม่สนใจ ${name}`} disabled={isSending || animating}
          style={[s.passButton, (isSending || animating) && s.disabled]} onPress={() => void decide('pass')}>
          <Text style={s.passLabel}>✕ ไม่สนใจ</Text>
        </Pressable>
        <Pressable testID={`why-match-${profile.id}`} accessibilityRole="button"
          accessibilityLabel={`ทำไมถึงแมตช์กับ ${name}`} disabled={isSending || animating}
          style={[s.whyButton, (isSending || animating) && s.disabled]} onPress={openDetails}>
          <Text style={s.whyLabel}>🔍 ทำไมถึงแมตช์</Text>
        </Pressable>
        <Pressable testID={`notice-match-${profile.id}`} accessibilityRole="button"
          accessibilityLabel={`ส่ง Notice ถึง ${name}`} disabled={isSending || isNoticed || animating}
          style={[s.interestButton, isNoticed && s.sentButton, isSending && s.disabled]}
          onPress={() => void decide('interest')}>
          {isSending ? <ActivityIndicator color={colors.white} /> : (
            <Text style={s.interestLabel}>{isNoticed ? (interestStatus === 'accepted' ? 'แมตช์แล้ว ✓' : interestStatus === 'rejected' ? 'ปฏิเสธแล้ว' : 'ส่ง Notice แล้ว ✓') : '♥ ส่ง Notice'}</Text>
          )}
        </Pressable>
      </View>
      {isNoticed && <Text accessibilityLiveRegion="polite" style={s.note}>{interestStatus === 'accepted' ? 'เชื่อมต่อกันแล้ว เริ่มคุยในหน้าแชทได้เลย' : interestStatus === 'rejected' ? 'คำขอถูกปฏิเสธแล้ว' : 'สามารถคุยกันได้เมื่ออีกฝ่ายตอบรับ Notice'}</Text>}
    </View>
  );

  return <Animated.View testID={`persona-match-${profile.id}`}
    {...pan.panHandlers}
    onLayout={event => {cardWidth.current = event.nativeEvent.layout.width;}}
    style={[s.card, alsoLike && s.alsoCard, isSelected && s.selectedCard, isSoulmateMatch && s.soulmateCard, compactWidth && s.compact,
      Platform.OS === 'web' && ({touchAction: 'pan-y', userSelect: 'none'} as ViewStyle),
      {opacity: entrance, transform: [{scale: entrance.interpolate({inputRange: [0, 1], outputRange: [0.97, 1]})}, {translateX: drag.x}, {rotate: drag.x.interpolate({inputRange: [-400, 0, 400], outputRange: ['-10deg', '0deg', '10deg'], extrapolate: 'clamp'})}]}]}>
    <PhotoGallery
      profileId={profile.id}
      name={name}
      initialPhotos={profile.photos}
      height={compactWidth ? 480 : 540}
      borderRadius={24}
      topOverlay={
        <View style={s.topOverlayRow}>
          {isSoulmateMatch ? (
            <View style={s.soulmateBadge}>
              <Text style={s.soulmateText}>✦ ตรงสเปกสูง · {percentage(match.match_percent)}</Text>
            </View>
          ) : (
            <View style={s.scoreBadge}>
              <Text style={s.scoreText}>⚡ {percentage(match.match_percent)} FIT</Text>
            </View>
          )}
          <View style={s.slotBadge}>
            <Text style={s.slotBadgeText}>{slotIndex == null ? 'RECOMMENDED' : `${slotIndex + 1}/${totalSlots || 5}`}</Text>
          </View>
        </View>
      }
      bottomOverlay={
        <View style={s.bottomInfo}>
          <View style={s.nameRow}>
            <Text style={s.name} numberOfLines={1}>{name}</Text>
            <View style={s.verifiedBadge}><Text style={s.verifiedCheck}>✓</Text></View>
          </View>
          {!!metadata && <Text style={s.meta} numberOfLines={1}>{metadata}</Text>}
          <Text style={s.conciseReason} numberOfLines={2}>
            {match.match_explanation?.summary || match.reason || (commonValues.length
              ? `จุดเด่น: ${commonValues.slice(0, 3).join(' · ')}`
              : 'ตรงกับความชอบที่คุณระบุไว้')}
          </Text>
          <Pressable
            accessibilityRole="button"
            accessibilityLabel={`View all details for ${name}`}
            accessibilityState={{expanded: isExpanded}}
            style={s.detailsButton}
            onPress={openDetails}
          >
            <Text style={s.detailsLabel}>ดูโปรไฟล์และเหตุผลที่แมตช์</Text>
            <Text style={s.detailsCount}>{match.components.length} ข้อ  ↗</Text>
          </Pressable>
        </View>
      }
    />

    {!isExpanded && decisionBar}

    <Modal visible={isExpanded} transparent animationType="fade" onRequestClose={onToggleExpand}>
      <View style={s.backdrop}>
        <View accessibilityViewIsModal style={[s.dialog, {height: Math.min(height - 32, 760)}]} testID="match-details-dialog">
          <View style={s.dialogHeader}>
            <View style={s.identity}>
              <Text style={s.eyebrow}>GET TO KNOW THEM</Text>
              <Text style={s.dialogName}>{name}</Text>
            </View>
            <Pressable accessibilityRole="button" accessibilityLabel="Close match details" onPress={onToggleExpand} style={s.close}>
              <Text style={s.closeLabel}>✕</Text>
            </Pressable>
          </View>
          <View accessibilityRole="tablist" style={s.tabs}>
            {tabs.map(item => <Pressable key={item.id} accessibilityRole="tab"
              accessibilityState={{selected: tab === item.id}} style={[s.tab, tab === item.id && s.activeTab]}
              onPress={() => {setTab(item.id); setOpenCriterion(null);}}>
              <Text style={[s.tabLabel, tab === item.id && s.activeTabLabel]}>{item.label}</Text>
            </Pressable>)}
          </View>
          <ScrollView key={tab} style={s.detailScroll} contentContainerStyle={s.detailContent}>
            {tab === 'overview' ? <>
              <PhotoGallery profileId={profile.id} name={name} initialPhotos={profile.photos} height={240} />
              {!!metadata && <Text style={s.fullMeta}>{metadata}</Text>}
              {isSoulmateMatch && (
                <View style={[s.soulmateBadge, {marginTop: 10}]}>
                  <Text style={s.soulmateText}>✦ ตรงสเปกสูง · เนื้อคู่</Text>
                </View>
              )}
              <Text style={s.note}>{reciprocal ? '⇄ Two-way fit (ความสมพงษ์แบบสองทาง)' : '→ Based on your preferences'}</Text>
              <View style={s.scores}>
                <FitScore label="เขาตรงสเปกคุณ" value={match.forward_percent} />
                <FitScore label="คุณตรงสเปกเขา" value={match.reverse_percent} />
              </View>
              {!!match.match_explanation?.score_note && (
                <Text style={s.note}>{match.match_explanation.score_note}</Text>
              )}
              {!(match.match_explanation?.score_note) && (
                <Text style={s.note}>Preference alignment is based on stated criteria, not a prediction of relationship success. Evidence coverage: {percentage(Math.round(match.coverage * 100))}.</Text>
              )}

              {/* Structured explanation sections */}
              <Text style={s.sectionLabel}>MATCH EXPLANATION</Text>
              <Text style={s.explanation}>{match.match_explanation?.summary || match.reason || 'See the preference tabs for all available criteria and evidence.'}</Text>

              {/* Shared interests & values */}
              {!!(match.match_explanation?.shared?.length || shared.length) && <>
                <Text style={s.sectionLabel}>COMMON GROUND (สิ่งที่ตรงกัน)</Text>
                <View style={s.chips}>
                  {match.match_explanation?.shared?.length
                    ? match.match_explanation.shared.map((item, i) => (
                        <View key={`shared-${i}`} style={s.chip}>
                          <Text style={s.chipText}>✓ {item.text}</Text>
                        </View>
                      ))
                    : shared.map((item, i) => (
                        <View key={`${item.attribute}-${i}`} style={s.chip}>
                          <Text style={s.chipText}>{attributeLabel(item.attribute)}: {item.value}</Text>
                        </View>
                      ))}
                </View>
              </>}

              {/* You to them */}
              {!!match.match_explanation?.you_to_them?.length && <>
                <Text style={s.sectionLabel}>เขาตรงกับสิ่งที่คุณมองหา (YOU → THEM)</Text>
                {match.match_explanation.you_to_them.map((item, i) => (
                  <View key={`y2t-${i}`} style={s.explanationRow}>
                    <Text style={s.explanationBullet}>•</Text>
                    <Text style={s.explanationText}><Text style={s.explanationHighlight}>{item.label}: </Text>{item.text}</Text>
                  </View>
                ))}
              </>}

              {/* Them to you */}
              {!!match.match_explanation?.them_to_you?.length && <>
                <Text style={s.sectionLabel}>คุณตรงกับสิ่งที่เขามองหา (THEM → YOU)</Text>
                {match.match_explanation.them_to_you.map((item, i) => (
                  <View key={`t2y-${i}`} style={s.explanationRow}>
                    <Text style={s.explanationBullet}>•</Text>
                    <Text style={s.explanationText}><Text style={s.explanationHighlight}>{item.label}: </Text>{item.text}</Text>
                  </View>
                ))}
              </>}

              {/* Differences */}
              {!!match.match_explanation?.differences?.length && <>
                <Text style={s.sectionLabel}>จุดที่ต่างกัน (DIFFERENCES)</Text>
                {match.match_explanation.differences.map((item, i) => (
                  <View key={`diff-${i}`} style={s.explanationRow}>
                    <Text style={[s.explanationBullet, {color: colors.inkSecondary}]}>•</Text>
                    <Text style={s.explanationText}><Text style={s.explanationHighlight}>{item.label}: </Text>{item.text}</Text>
                  </View>
                ))}
              </>}

              {/* Unknowns */}
              {!!match.match_explanation?.unknowns?.length && <>
                <Text style={s.sectionLabel}>ข้อมูลที่ยังไม่มี (UNKNOWNS)</Text>
                {match.match_explanation.unknowns.map((item, i) => (
                  <View key={`unk-${i}`} style={s.explanationRow}>
                    <Text style={[s.explanationBullet, {color: colors.inkSecondary}]}>?</Text>
                    <Text style={[s.explanationText, {color: colors.inkSecondary}]}><Text style={s.explanationHighlight}>{item.label}: </Text>{item.text}</Text>
                  </View>
                ))}
              </>}

              {/* Birth chart tie-breaker */}
              {!!match.match_explanation?.birth_chart && (
                <>
                  <Text style={s.sectionLabel}>ดวงสมพงษ์ (BIRTH CHART COMPATIBILITY)</Text>
                  <View style={s.birthChartCard}>
                    <Text style={s.birthChartTitle}>✦ {match.match_explanation.birth_chart.label}</Text>
                    <Text style={s.birthChartText}>{match.match_explanation.birth_chart.text}</Text>
                  </View>
                </>
              )}

              {!!profile.traits?.length && <>
                <Text style={s.sectionLabel}>FROM THEIR PROFILE</Text>
                {profile.traits.map((trait, i) => <Text key={`${trait}-${i}`} style={s.trait}>• {trait}</Text>)}
              </>}
            </> : <>
              <Text style={s.fullMeta}>{tab === 'you' ? 'What you’re looking for, compared with their profile.' : 'What they’re looking for, compared with your profile.'}</Text>
              <Text style={s.note}>Tap a criterion to see the requested value, profile value and supporting words.</Text>
              {criteria.length ? criteria.map((component, index) => {
                const key = `${tab}-${index}`;
                return <ComponentRow key={key} component={component} expanded={openCriterion === key}
                  onToggle={() => setOpenCriterion(openCriterion === key ? null : key)} />;
              }) : <Text style={s.empty}>No preferences available for this direction yet.</Text>}
            </>}
          </ScrollView>
          {decisionBar}
        </View>
      </View>
    </Modal>
  </Animated.View>;
});

function FitScore({label, value}: {label: string; value: number | null}) {
  return <View style={s.fitScore}><Text style={s.fitValue}>{value == null ? 'Unknown' : percentage(value)}</Text><Text style={s.note}>{label}</Text></View>;
}

function ComponentRow({component, expanded, onToggle}: {component: ScoreComponent; expanded: boolean; onToggle: () => void}) {
  const status = component.status.toLowerCase();
  const missing = /missing|unknown|insufficient|unavailable/.test(status);
  const conflicting = /conflict|mismatch|fail|not_met/.test(status);
  const label = missing ? 'No data yet' : conflicting ? 'Differs' : /related|partial/.test(status) ? 'Related'
    : /match|met|pass|exact|satisfied/.test(status) ? 'Aligned' : component.status;
  return <View style={s.criterion}>
    <Pressable accessibilityRole="button" accessibilityState={{expanded}} onPress={onToggle} style={s.criterionHeader}>
      <View style={s.identity}>
        <Text style={s.criterionLabel}>{attributeLabel(component.attribute)}</Text>
        <Text style={s.criterionPreview} numberOfLines={1}>{component.actual || 'Not known yet'}</Text>
      </View>
      <Text style={[s.status, missing && s.statusMissing, conflicting && s.statusConflict]}>{label}</Text>
      <Text style={s.chevron}>{expanded ? '−' : '+'}</Text>
    </Pressable>
    {expanded && <View style={s.criterionBody}>
      <Text style={s.valueLabel}>LOOKING FOR</Text><Text style={s.value}>{component.desired}</Text>
      <Text style={s.valueLabel}>PROFILE SAYS</Text><Text style={s.value}>{component.actual || 'Not known'}</Text>
      <Text style={s.valueLabel}>SUPPORTING WORDS</Text>
      <Text style={s.evidence}>{component.evidence ? `“${component.evidence}”` : 'No supporting quote available.'}</Text>
    </View>}
  </View>;
}

const s = StyleSheet.create({
  swipeOverlay: {position: 'absolute', top: 24, left: 20, right: 20, zIndex: 10, flexDirection: 'row', justifyContent: 'space-between'},
  swipeStamp: {borderWidth: 3, borderRadius: 8, padding: 8, fontWeight: '800', fontSize: 22, backgroundColor: colors.surface},
  passStamp: {color: colors.error, borderColor: colors.error, transform: [{rotate: '10deg'}]},
  interestStamp: {color: colors.success, borderColor: colors.success, transform: [{rotate: '-10deg'}]},
  card: {
    borderRadius: 24,
    padding: 0,
    marginBottom: 24,
    borderWidth: 0,
    backgroundColor: '#FFFFFF',
    shadowColor: '#000',
    shadowOffset: {width: 0, height: 6},
    shadowOpacity: 0.08,
    shadowRadius: 20,
    elevation: 3,
    overflow: 'hidden',
  },
  compact: {padding: 0},
  alsoCard: {backgroundColor: '#FFFFFF'},
  selectedCard: {borderColor: colors.coral},
  topOverlayRow: {
    flexDirection: 'row',
    justifyContent: 'space-between',
    alignItems: 'center',
    width: '100%',
  },
  slotBadge: {
    backgroundColor: 'rgba(0, 0, 0, 0.5)',
    paddingHorizontal: 10,
    paddingVertical: 5,
    borderRadius: 12,
  },
  slotBadgeText: {
    color: 'rgba(255, 255, 255, 0.85)',
    fontSize: 11,
    fontWeight: '600',
    letterSpacing: 0.8,
  },
  bottomInfo: {
    width: '100%',
  },
  nameRow: {
    flexDirection: 'row',
    alignItems: 'center',
    gap: 8,
  },
  name: {
    fontSize: 26,
    fontWeight: '800',
    color: '#FFFFFF',
    textShadowColor: 'rgba(0, 0, 0, 0.5)',
    textShadowOffset: {width: 0, height: 1},
    textShadowRadius: 3,
  },
  verifiedBadge: {
    width: 20,
    height: 20,
    borderRadius: 10,
    backgroundColor: '#34C759',
    alignItems: 'center',
    justifyContent: 'center',
  },
  verifiedCheck: {
    color: '#FFFFFF',
    fontSize: 11,
    fontWeight: '800',
  },
  meta: {
    fontSize: 14,
    color: 'rgba(255, 255, 255, 0.9)',
    marginTop: 3,
    fontWeight: '500',
  },
  scoreBadge: {
    backgroundColor: 'rgba(28, 28, 30, 0.75)',
    paddingHorizontal: 12,
    paddingVertical: 6,
    borderRadius: 16,
    borderWidth: 1,
    borderColor: 'rgba(255, 255, 255, 0.25)',
  },
  scoreText: {
    fontSize: 12,
    fontWeight: '700',
    color: '#FFFFFF',
    letterSpacing: 0.5,
  },
  detailsButton: {
    flexDirection: 'row',
    alignItems: 'center',
    justifyContent: 'space-between',
    backgroundColor: 'rgba(255, 255, 255, 0.18)',
    borderRadius: 12,
    paddingVertical: 8,
    paddingHorizontal: 12,
    marginTop: 4,
  },
  detailsLabel: {
    fontSize: 12,
    fontWeight: '600',
    color: '#FFFFFF',
  },
  detailsCount: {
    fontSize: 11,
    color: 'rgba(255, 255, 255, 0.85)',
  },
  footer: {
    paddingHorizontal: 12,
    paddingVertical: 14,
    backgroundColor: '#FFFFFF',
  },
  actions: {
    flexDirection: 'row',
    gap: 10,
  },
  passButton: {
    flex: 1,
    borderRadius: 999,
    borderWidth: 1,
    borderColor: '#E5E5EA',
    backgroundColor: '#FAFAFC',
    minHeight: 48,
    justifyContent: 'center',
    alignItems: 'center',
    paddingHorizontal: 8,
  },
  whyButton: {
    flex: 1.2,
    borderRadius: 999,
    borderWidth: 1,
    borderColor: colors.coralSoft,
    backgroundColor: colors.coralTint,
    minHeight: 48,
    justifyContent: 'center',
    alignItems: 'center',
    paddingHorizontal: 8,
  },
  interestButton: {
    flex: 1.3,
    borderRadius: 999,
    backgroundColor: colors.coral,
    minHeight: 48,
    justifyContent: 'center',
    alignItems: 'center',
    paddingHorizontal: 8,
    shadowColor: colors.coral,
    shadowOffset: {width: 0, height: 4},
    shadowOpacity: 0.25,
    shadowRadius: 8,
    elevation: 2,
  },
  sentButton: {backgroundColor: colors.success, shadowColor: colors.success},
  passLabel: {fontSize: 13, fontWeight: '700', color: colors.ink},
  whyLabel: {fontSize: 13, fontWeight: '700', color: colors.coralText},
  interestLabel: {fontSize: 13, fontWeight: '700', color: colors.white},
  disabled: {opacity: 0.5},
  note: {fontSize: 12, lineHeight: 18, color: colors.inkSecondary, marginTop: 8, textAlign: 'center'},
  soulmateCard: {
    borderColor: '#EE806F',
    borderWidth: 2,
    shadowColor: '#EE806F',
    shadowOpacity: 0.35,
    shadowRadius: 10,
    shadowOffset: {width: 0, height: 4},
    elevation: 6,
  },
  soulmateBadge: {
    backgroundColor: 'rgba(238, 128, 111, 0.95)',
    paddingHorizontal: 12,
    paddingVertical: 6,
    borderRadius: 16,
  },
  soulmateText: {
    color: '#FFFFFF',
    fontSize: 12,
    fontWeight: '700',
    letterSpacing: 0.5,
  },
  soulmateScoreBadge: {
    backgroundColor: '#EE806F',
  },
  soulmateScoreText: {
    color: '#FFFFFF',
  },
  conciseReason: {
    fontSize: 14,
    lineHeight: 20,
    color: colors.inkSecondary,
    marginTop: 10,
    marginBottom: 10,
  },
  explanationRow: {
    flexDirection: 'row',
    alignItems: 'flex-start',
    gap: 8,
    marginBottom: 8,
  },
  explanationBullet: {
    fontSize: 14,
    color: colors.coralText,
    fontWeight: '700',
    lineHeight: 20,
  },
  explanationText: {
    flex: 1,
    fontSize: 13,
    color: colors.ink,
    lineHeight: 20,
  },
  explanationHighlight: {
    fontWeight: '700',
    color: colors.ink,
  },
  birthChartCard: {
    backgroundColor: colors.surfaceWarm,
    borderRadius: 14,
    padding: 14,
    borderWidth: 1,
    borderColor: colors.goldBorder,
    marginTop: 6,
    marginBottom: 12,
  },
  birthChartTitle: {
    fontSize: 13,
    fontWeight: '700',
    color: colors.coralText,
    marginBottom: 4,
  },
  birthChartText: {
    fontSize: 13,
    lineHeight: 20,
    color: colors.ink,
  },
  backdrop: {flex: 1, backgroundColor: 'rgba(40,38,35,0.42)', alignItems: 'center', justifyContent: 'center', padding: 16},
  dialog: {width: '100%', maxWidth: 680, backgroundColor: colors.surface, borderRadius: 24, overflow: 'hidden', padding: 18},
  dialogHeader: {flexDirection: 'row', alignItems: 'center', gap: 12, marginBottom: 16},
  identity: {flex: 1},
  eyebrow: {fontSize: 10, fontWeight: '700', letterSpacing: 1.3, color: colors.inkSecondary},
  dialogName: {fontFamily: fontFamilies.serif, fontSize: 28, color: colors.ink, marginTop: 5},
  close: {width: 44, height: 44, borderRadius: 22, backgroundColor: colors.surfaceSubtle, justifyContent: 'center', alignItems: 'center'},
  closeLabel: {fontSize: 18, color: colors.ink},
  tabs: {flexDirection: 'row', borderBottomWidth: 1, borderColor: colors.line, gap: 4, paddingBottom: 10},
  tab: {flex: 1, paddingVertical: 11, paddingHorizontal: 4, borderRadius: 12, alignItems: 'center', justifyContent: 'center'},
  activeTab: {backgroundColor: colors.coralTint},
  tabLabel: {fontSize: 12, textAlign: 'center', color: colors.inkSecondary},
  activeTabLabel: {color: colors.coralText, fontWeight: '700'},
  detailScroll: {flex: 1, minHeight: 0},
  detailContent: {paddingVertical: 16, paddingRight: 6},
  fullMeta: {fontSize: 14, lineHeight: 22, color: colors.inkSecondary},
  scores: {flexDirection: 'row', gap: 10, marginTop: 16},
  fitScore: {flex: 1, padding: 14, borderRadius: 16, backgroundColor: colors.surfaceWarm},
  fitValue: {fontSize: 24, fontWeight: '700', color: colors.coralText},
  sectionLabel: {fontSize: 10, fontWeight: '700', letterSpacing: 1.3, color: colors.inkSecondary, marginTop: 24, marginBottom: 10},
  chips: {flexDirection: 'row', flexWrap: 'wrap', gap: 8},
  chip: {borderRadius: 999, borderWidth: 1, borderColor: colors.border, backgroundColor: colors.surfaceSubtle, paddingHorizontal: 12, paddingVertical: 6},
  chipText: {fontSize: 12, color: colors.text},
  trait: {fontSize: 14, color: colors.ink, lineHeight: 23, marginBottom: 4},
  explanation: {fontSize: 13, lineHeight: 22, color: colors.inkSecondary},
  criterion: {borderWidth: 1, borderColor: colors.line, borderRadius: 14, marginTop: 10, overflow: 'hidden'},
  criterionHeader: {flexDirection: 'row', alignItems: 'center', padding: 14, gap: 10, minHeight: 68},
  criterionLabel: {fontSize: 14, fontWeight: '600', color: colors.ink},
  criterionPreview: {fontSize: 12, color: colors.inkSecondary, marginTop: 5},
  status: {fontSize: 10, color: colors.success, backgroundColor: colors.successBg, paddingVertical: 4, paddingHorizontal: 8, borderRadius: 12},
  statusMissing: {color: colors.inkSecondary, backgroundColor: colors.surfaceSubtle},
  statusConflict: {color: colors.error, backgroundColor: colors.errorBg},
  chevron: {fontSize: 20, color: colors.inkSecondary},
  criterionBody: {padding: 14, paddingTop: 0},
  valueLabel: {fontSize: 9, letterSpacing: 1, color: colors.inkSecondary, marginTop: 12},
  value: {fontSize: 14, color: colors.ink, marginTop: 5, lineHeight: 21},
  evidence: {fontSize: 14, color: colors.inkSecondary, lineHeight: 22, borderLeftWidth: 2, borderColor: colors.goldBorder, paddingLeft: 10, marginTop: 8},
  empty: {paddingVertical: 24, fontSize: 14, color: colors.inkSecondary},
});

import React, {useCallback, useEffect, useMemo, useRef, useState} from 'react';
import {
  AccessibilityInfo,
  ActivityIndicator,
  AppState,
  AppStateStatus,
  Modal,
  Pressable,
  SafeAreaView,
  ScrollView,
  StyleSheet,
  useWindowDimensions,
  View,
} from 'react-native';
import * as Sharing from 'expo-sharing';
import {captureRef} from 'react-native-view-shot';
import {api, GeneratedChartRevision, GeneratedCharts, ProfileDetailsResponse, getGeneratedCharts} from '../lib/api';
import {getShareableFacts, getRevisionSignature, StoryCard, StoryFact, buildStoryDeck} from '../lib/storyDeck';
import {storage} from '../platform/storage';
import {colors, fontFamilies} from '../design';
import {Text} from '../ui/Text';
import {Button} from '../ui/Button';

type Props = {
  userId: string;
  onClose: () => void;
  onOpenDiscover: () => void;
  onAddSpecs: () => void;
  onOpenBirthSettings: () => void;
};

type ThemeMode = 'editorial' | 'noir';
type ScreenMode = 'stories' | 'deep-read' | 'share';
type StoryPalette = {
  background: string;
  surface: string;
  text: string;
  muted: string;
  line: string;
  accent: string;
};

const progressKey = (userId: string, signature: string) =>
  `hastag_story_progress_v1:${userId}:${signature}`;

function revisionList(charts: GeneratedCharts): GeneratedChartRevision[] {
  return Object.values(charts).filter(
    (revision): revision is GeneratedChartRevision => Boolean(revision),
  );
}

function factStatusLabel(status: string) {
  if (status === 'ambiguous') return 'ค่าที่อาจเปลี่ยน';
  if (status === 'user_corrected') return 'แก้ไขโดยคุณ';
  if (status === 'observed') return 'ข้อมูลที่บันทึก';
  return 'คำนวณแล้ว';
}

function NatalWheel({facts, palette}: {facts: StoryFact[]; palette: StoryPalette}) {
  const positions = facts.flatMap(fact => {
    const match = fact.key.match(/^western\.([^.]+)\.position$/);
    const degrees = Number(fact.value);
    return match && Number.isFinite(degrees) && degrees >= 0 && degrees < 360
      ? [{fact, body: match[1], degrees}]
      : [];
  });
  if (!positions.length) return null;
  const center = 100;
  const radius = 72;
  return (
    <View
      accessible
      accessibilityLabel={`แผนภาพวงล้อดวงดาวจากตำแหน่งที่คำนวณได้ ${positions.length} จุด`}
      style={styles.wheel}>
      <View style={[styles.wheelRing, {borderColor: palette.line}]} />
      <View style={[styles.wheelCore, {borderColor: palette.line}]} />
      {positions.map(({fact, body, degrees}) => {
        const radians = (degrees - 90) * Math.PI / 180;
        const left = center + Math.cos(radians) * radius - 14;
        const top = center + Math.sin(radians) * radius - 14;
        return (
          <View
            key={fact.id}
            accessible
            accessibilityLabel={`${body}, ${degrees.toFixed(1)} องศา`}
            style={[styles.wheelPoint, {left, top, backgroundColor: palette.accent}]}>
            <Text style={styles.wheelPointText}>{body.slice(0, 1).toUpperCase()}</Text>
          </View>
        );
      })}
      <Text style={[styles.wheelCaption, {color: palette.muted}]}>ตำแหน่งองศาจริง · ไม่แสดงเรือนที่ยังไม่ได้คำนวณ</Text>
    </View>
  );
}

function PillarGrid({facts, palette}: {facts: StoryFact[]; palette: StoryPalette}) {
  const pillarNames: Record<string, string> = {
    'bazi.year_pillar': 'ปี',
    'bazi.month_pillar': 'เดือน',
    'bazi.day_pillar': 'วัน',
    'bazi.hour_pillar': 'เวลา',
  };
  const pillars = facts.filter(fact => fact.key in pillarNames);
  if (!pillars.length) return null;
  return (
    <View
      accessible
      accessibilityLabel={`ผังเสาปาจื่อที่มีข้อมูล ${pillars.length} เสา`}
      style={styles.pillarGrid}>
      {pillars.map(fact => (
        <View key={fact.id} style={[styles.pillarCell, {borderColor: palette.line}]}>
          <Text style={[styles.pillarLabel, {color: palette.accent}]}>{pillarNames[fact.key]}</Text>
          <Text style={[styles.pillarValue, {color: palette.text}]}>{fact.value}</Text>
        </View>
      ))}
    </View>
  );
}

function MatrixNodes({facts, palette}: {facts: StoryFact[]; palette: StoryPalette}) {
  const nodes = facts.flatMap(fact => {
    const point = fact.key.match(/(?:^|[._])([ABCDE])$/i)?.[1]?.toUpperCase();
    return point ? [{fact, point}] : [];
  });
  if (!nodes.length) return null;
  return (
    <View
      accessible
      accessibilityLabel={`ผัง Matrix ${nodes.map(node => `${node.point} ${node.fact.value}`).join(', ')}`}
      style={styles.matrixNodes}>
      {nodes.map(({fact, point}) => (
        <View key={fact.id} style={[styles.matrixNode, {borderColor: palette.line, backgroundColor: palette.surface}]}>
          <Text style={[styles.matrixNodeLabel, {color: palette.accent}]}>{point}</Text>
          <Text style={[styles.matrixNodeValue, {color: palette.text}]}>{fact.value}</Text>
        </View>
      ))}
    </View>
  );
}

export default function StoriesScreen({
  userId,
  onClose,
  onOpenDiscover,
  onAddSpecs,
  onOpenBirthSettings,
}: Props) {
  const {width: windowWidth, height: windowHeight} = useWindowDimensions();
  const [charts, setCharts] = useState<GeneratedCharts | null>(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState('');
  const [detailsError, setDetailsError] = useState('');
  const [mbti, setMbti] = useState('');
  const [mbtiConsent, setMbtiConsent] = useState(false);
  const [currentIndex, setCurrentIndex] = useState(0);
  const [theme, setTheme] = useState<ThemeMode>('editorial');
  const [mode, setMode] = useState<ScreenMode>('stories');
  const [autoplay, setAutoplay] = useState(false);
  const [paused, setPaused] = useState(true);
  const [reduceMotion, setReduceMotion] = useState(true);
  const [appState, setAppState] = useState<AppStateStatus>(
    AppState.currentState === 'active' ? 'active' : 'background',
  );
  const [selectedSystem, setSelectedSystem] = useState('');
  const [shareSelection, setShareSelection] = useState<string[]>([]);
  const [sharing, setSharing] = useState(false);
  const [shareError, setShareError] = useState('');
  const [revisionEpoch, setRevisionEpoch] = useState(0);
  const shareCardRef = useRef<React.ComponentRef<typeof View>>(null);
  const holdTriggered = useRef(false);

  useEffect(() => {
    let active = true;
    getGeneratedCharts()
      .then(result => {
        if (!active) return;
        const nextRevisions = revisionList(result);
        const nextDeck = buildStoryDeck(nextRevisions);
        const saved = Number(storage.getItemSync(
          progressKey(userId, getRevisionSignature(nextRevisions)),
        ) || 0);
        setCurrentIndex(Number.isFinite(saved) && nextDeck.length
          ? Math.min(Math.max(0, saved), nextDeck.length - 1)
          : 0);
        setCharts(result);
      })
      .catch(reason => {
        if (active) setError(reason instanceof Error ? reason.message : 'โหลด revision ของดวงไม่สำเร็จ');
      })
      .finally(() => {
        if (active) setLoading(false);
      });
    return () => {
      active = false;
    };
  }, [revisionEpoch, userId]);

  useEffect(() => {
    let active = true;
    api<ProfileDetailsResponse>('/v1/profile/details')
      .then(result => {
        if (!active) return;
        setMbti(result.details.mbti_type || '');
        setMbtiConsent(result.details.mbti_display_consent);
      })
      .catch(reason => {
        if (active) setDetailsError(reason instanceof Error ? reason.message : 'โหลดสิทธิ์แสดง MBTI ไม่สำเร็จ');
      });
    return () => {
      active = false;
    };
  }, []);

  useEffect(() => {
    let active = true;
    AccessibilityInfo.isReduceMotionEnabled()
      .then(enabled => {
        if (active) setReduceMotion(enabled);
      })
      .catch(() => {
        if (active) setReduceMotion(true);
      });
    const subscription = AccessibilityInfo.addEventListener('reduceMotionChanged', setReduceMotion);
    return () => {
      active = false;
      subscription.remove();
    };
  }, []);

  useEffect(() => {
    const subscription = AppState.addEventListener('change', setAppState);
    return () => subscription.remove();
  }, []);

  const revisions = useMemo(() => charts ? revisionList(charts) : [], [charts]);
  const signature = useMemo(() => getRevisionSignature(revisions), [revisions]);
  const deck = useMemo(() => {
    const cards = buildStoryDeck(revisions);
    if (!mbtiConsent || !mbti) return cards;
    const resonanceIndex = cards.findIndex(card => card.kind === 'resonance');
    if (resonanceIndex < 0) return cards;
    return cards.map((card, index) => index === resonanceIndex
      ? {
          ...card,
          facts: [...card.facts, {
            id: 'profile:mbti',
            key: 'mbti_type',
            label: 'MBTI · ยินยอมให้แสดง',
            value: mbti,
            status: 'user_corrected',
            system: 'profile_details',
            revision: 0,
          }],
        }
      : card);
  }, [mbti, mbtiConsent, revisions]);
  const shareFacts = useMemo(() => {
    const facts = getShareableFacts(revisions);
    if (mbtiConsent && mbti) {
      facts.push({
        id: 'profile:mbti',
        key: 'mbti_type',
        label: 'MBTI',
        value: mbti,
        status: 'user_corrected',
        system: 'profile_details',
        revision: 0,
      });
    }
    return facts;
  }, [mbti, mbtiConsent, revisions]);
  const selectedFacts = useMemo(
    () => shareFacts.filter(fact => shareSelection.includes(fact.id)),
    [shareFacts, shareSelection],
  );
  const selectedRevision = revisions.find(item => item.system === selectedSystem) || revisions[0];
  const uniqueDeepFacts = selectedRevision ? getShareableFacts([selectedRevision]) : [];
  const storyWidth = Math.max(220, Math.min(windowWidth - 32, 420));
  const shareWidth = Math.max(160, Math.min(windowWidth - 64, 324, (windowHeight - 420) * 9 / 16));
  const shareHeight = shareWidth * 16 / 9;
  const dark = theme === 'noir';
  const palette = dark ? {
    background: '#171613',
    surface: '#211F1B',
    text: '#F6F1E8',
    muted: '#C4BEB2',
    line: '#48433A',
    accent: '#E8B78B',
  } : {
    background: '#FAF9F6',
    surface: '#FFFFFF',
    text: '#22201D',
    muted: '#625F58',
    line: '#DDD9D0',
    accent: '#9C5D45',
  };

  useEffect(() => {
    if (!signature || !deck.length) return;
    storage.setItemSync(progressKey(userId, signature), String(currentIndex));
  }, [currentIndex, deck.length, signature, userId]);

  const move = useCallback((delta: number) => {
    setCurrentIndex(index => Math.min(Math.max(index + delta, 0), deck.length - 1));
  }, [deck.length]);

  useEffect(() => {
    if (!autoplay || paused || reduceMotion || mode !== 'stories' || appState !== 'active' || deck.length < 2) return;
    if (currentIndex >= deck.length - 1) return;
    const timer = setTimeout(() => {
      move(1);
      if (currentIndex + 1 === deck.length - 1) setPaused(true);
    }, 6000);
    return () => clearTimeout(timer);
  }, [appState, autoplay, currentIndex, deck.length, mode, move, paused, reduceMotion]);

  function openShare() {
    setMode('share');
    setPaused(true);
    setShareSelection([]);
    setShareError('');
  }

  function toggleShareFact(fact: StoryFact) {
    setShareSelection(current => {
      if (current.includes(fact.id)) return current.filter(id => id !== fact.id);
      if (current.length >= 5) return current;
      return [...current, fact.id];
    });
  }

  async function shareImage() {
    if (!shareCardRef.current || !selectedFacts.length) return;
    setSharing(true);
    setShareError('');
    try {
      const available = await Sharing.isAvailableAsync();
      if (!available) {
        setShareError('อุปกรณ์นี้ยังแชร์ไฟล์ภาพไม่ได้ ภาพตัวอย่างที่เลือกยังอยู่บนหน้าจอนี้');
        return;
      }
      const uri = await captureRef(shareCardRef, {
        format: 'png',
        quality: 1,
        result: 'tmpfile',
        width: 1080,
        height: 1920,
      });
      await Sharing.shareAsync(uri, {
        mimeType: 'image/png',
        UTI: 'public.png',
        dialogTitle: 'แชร์เรื่องราว Hashtag',
      });
    } catch (reason) {
      setShareError(reason instanceof Error ? reason.message : 'สร้างหรือแชร์ภาพไม่สำเร็จ');
    } finally {
      setSharing(false);
    }
  }

  function renderFact(fact: StoryFact, index: number, share = false) {
    return (
      <View
        key={`${fact.id}:${index}`}
        style={[styles.factRow, {borderColor: palette.line}]}
        accessible
        accessibilityLabel={`${fact.label}: ${fact.value}. ${factStatusLabel(fact.status)}`}>
        <View style={styles.factTopline}>
          <Text style={[styles.factLabel, {color: palette.accent}]}>{fact.label}</Text>
          {!share && <Text style={[styles.factStatus, {color: palette.muted}]}>{factStatusLabel(fact.status)}</Text>}
        </View>
        <Text style={[styles.factValue, {color: palette.text}]}>{fact.value}</Text>
        {!share && fact.ruleId ? (
          <Text style={[styles.factStatus, {color: palette.muted}]}>กฎ {fact.ruleId}</Text>
        ) : null}
      </View>
    );
  }

  const activeCard: StoryCard | undefined = deck[currentIndex];

  return (
    <Modal
      visible
      animationType={reduceMotion ? 'none' : 'slide'}
      onRequestClose={onClose}>
      <SafeAreaView style={[styles.root, {backgroundColor: palette.background}]}>
        <View style={[styles.header, {borderColor: palette.line}]}>
          <Pressable accessibilityRole="button" accessibilityLabel="ปิดเรื่องราว" onPress={onClose} style={styles.headerAction}>
            <Text style={[styles.headerActionText, {color: palette.text}]}>ปิด</Text>
          </Pressable>
          <Text accessibilityRole="header" style={[styles.headerTitle, {color: palette.text}]}>STORIES · ดวงของคุณ</Text>
          <Pressable
            accessibilityRole="button"
            accessibilityLabel={dark ? 'เปลี่ยนเป็นธีมสว่าง' : 'เปลี่ยนเป็นธีม Noir'}
            onPress={() => setTheme(dark ? 'editorial' : 'noir')}
            style={styles.headerAction}>
            <Text style={[styles.headerActionText, {color: palette.text}]}>{dark ? 'สว่าง' : 'Noir'}</Text>
          </Pressable>
        </View>

        {mode === 'stories' ? (
          <>
            <View
              accessibilityRole="progressbar"
              accessibilityLabel={`เรื่องที่ ${deck.length ? currentIndex + 1 : 0} จาก ${deck.length}`}
              accessibilityValue={{min: 0, max: deck.length, now: deck.length ? currentIndex + 1 : 0}}
              style={styles.progressRow}>
              {deck.map((card, index) => (
                <Pressable
                  key={card.id}
                  accessibilityRole="button"
                  accessibilityLabel={`ไปเรื่องที่ ${index + 1}: ${card.title}`}
                  accessibilityState={{selected: index === currentIndex}}
                  onPress={() => { setCurrentIndex(index); setPaused(true); }}
                  style={[styles.progressTrack, {backgroundColor: palette.line}]}>
                  <View style={[styles.progressFill, {
                    width: index <= currentIndex ? '100%' : '0%',
                    backgroundColor: palette.accent,
                  }]} />
                </Pressable>
              ))}
            </View>
            <View style={[styles.deckActions, {width: storyWidth}]}>
              <Text style={[styles.chapterCount, {color: palette.muted}]}>
                {deck.length ? `${String(currentIndex + 1).padStart(2, '0')} / ${String(deck.length).padStart(2, '0')}` : '00 / 00'}
              </Text>
              <View style={styles.actionGroup}>
                <Pressable
                  accessibilityRole="button"
                  accessibilityLabel={reduceMotion ? 'ปิดเล่นอัตโนมัติตามการตั้งค่าลดการเคลื่อนไหว' : autoplay ? 'ปิดเล่นอัตโนมัติ' : 'เปิดเล่นอัตโนมัติ'}
                  accessibilityState={{checked: autoplay, disabled: reduceMotion}}
                  disabled={reduceMotion}
                  onPress={() => {
                    setAutoplay(value => !value);
                    setPaused(false);
                  }}
                  style={styles.smallAction}>
                  <Text style={[styles.smallActionText, {color: reduceMotion ? palette.muted : palette.text}]}>
                    {reduceMotion ? 'ปิดตามลดการเคลื่อนไหว' : autoplay ? 'เล่นอัตโนมัติ ✓' : 'เล่นอัตโนมัติ'}
                  </Text>
                </Pressable>
                <Pressable
                  accessibilityRole="button"
                  accessibilityLabel={paused ? 'เล่นต่อ' : 'หยุดชั่วคราว'}
                  onPress={() => setPaused(value => !value)}
                  style={styles.smallAction}>
                  <Text style={[styles.smallActionText, {color: palette.text}]}>{paused ? 'เล่นต่อ' : 'หยุด'}</Text>
                </Pressable>
              </View>
            </View>

            {loading ? (
              <View style={styles.center}>
                <ActivityIndicator color={palette.accent} accessibilityLabel="กำลังโหลด chart revisions" />
                <Text style={[styles.message, {color: palette.muted}]}>กำลังเปิด revision ของคุณ…</Text>
              </View>
            ) : error ? (
              <View style={styles.center}>
                <Text accessibilityRole="alert" style={[styles.message, {color: palette.text}]}>{error}</Text>
                <Button title="ลองอีกครั้ง" onPress={() => {
                  setLoading(true);
                  setError('');
                  setRevisionEpoch(epoch => epoch + 1);
                }} />
              </View>
            ) : !activeCard ? (
              <View style={styles.center}>
                <Text accessibilityRole="header" style={[styles.emptyTitle, {color: palette.text}]}>ยังไม่มีเรื่องราวจากดวง</Text>
                <Text style={[styles.message, {color: palette.muted}]}>
                  เมื่อยินยอมและคำนวณ chart revision แล้ว เรื่องราวจะแสดงจากข้อเท็จจริงที่บันทึกไว้เท่านั้น
                </Text>
                <Button title="ไปตั้งค่าดวง" onPress={onOpenBirthSettings} />
              </View>
            ) : (
              <ScrollView
                contentContainerStyle={[styles.storyScroll, {width: storyWidth}]}
                showsVerticalScrollIndicator={false}>
                <View style={[styles.storyCard, {backgroundColor: palette.surface, borderColor: palette.line}]}>
                  <Text style={[styles.eyebrow, {color: palette.accent}]}>{activeCard.kind.toUpperCase()} · REVISION จริง</Text>
                  <Text accessibilityRole="header" style={[styles.storyTitle, {color: palette.text}]}>{activeCard.title}</Text>
                  <Text style={[styles.storySubtitle, {color: palette.muted}]}>{activeCard.subtitle}</Text>
                  {activeCard.kind === 'natal' ? <NatalWheel facts={activeCard.facts} palette={palette} /> : null}
                  {activeCard.kind === 'bazi' ? <PillarGrid facts={activeCard.facts} palette={palette} /> : null}
                  {activeCard.kind === 'arcana' ? <MatrixNodes facts={activeCard.facts} palette={palette} /> : null}
                  {activeCard.facts.map((fact, index) => renderFact(fact, index))}
                  {activeCard.kind === 'resonance' ? (
                    <Text style={[styles.notice, {color: palette.muted}]}>
                      นี่คือการวางข้อมูลที่คำนวณแยกศาสตร์ไว้ข้างกัน ไม่ใช่ข้อสรุปเรื่องคู่หรือคะแนน
                    </Text>
                  ) : null}
                  {activeCard.kind === 'summary' ? (
                    <View style={styles.summaryActions}>
                      <Button title="หาคนที่ดวงเข้ากัน" onPress={onOpenDiscover} style={styles.fullButton} />
                      <Button title="เพิ่มสเปค" variant="outline" onPress={onAddSpecs} style={styles.fullButton} />
                    </View>
                  ) : null}
                </View>
                <View style={styles.controls}>
                  <Button title="← ก่อนหน้า" variant="outline" disabled={currentIndex === 0} onPress={() => move(-1)} style={styles.controlButton} />
                  <Button
                    title="อ่านลึก"
                    variant="secondary"
                    onPress={() => { setMode('deep-read'); setPaused(true); }}
                    style={styles.controlButton}
                  />
                  <Button
                    title={currentIndex === deck.length - 1 ? 'แชร์' : 'ถัดไป →'}
                    disabled={currentIndex === deck.length - 1 && !shareFacts.length}
                    onPress={() => {
                      if (holdTriggered.current) {
                        holdTriggered.current = false;
                        return;
                      }
                      if (currentIndex === deck.length - 1) openShare();
                      else move(1);
                    }}
                    onLongPress={() => {
                      holdTriggered.current = true;
                      setPaused(true);
                    }}
                    onPressOut={() => setTimeout(() => { holdTriggered.current = false; }, 0)}
                    style={styles.controlButton}
                  />
                </View>
                <View style={styles.secondaryActions}>
                  <Pressable accessibilityRole="button" onPress={() => setMode('deep-read')} style={styles.textAction}>
                    <Text style={[styles.textActionText, {color: palette.accent}]}>สารบัญและที่มาของผล</Text>
                  </Pressable>
                  <Pressable accessibilityRole="button" onPress={openShare} style={styles.textAction}>
                    <Text style={[styles.textActionText, {color: palette.accent}]}>เลือกข้อมูลสำหรับแชร์</Text>
                  </Pressable>
                  <Pressable accessibilityRole="button" onPress={() => { setCurrentIndex(0); setPaused(true); }} style={styles.textAction}>
                    <Text style={[styles.textActionText, {color: palette.accent}]}>เล่นตั้งแต่ต้น</Text>
                  </Pressable>
                  {currentIndex < deck.length - 1 ? (
                    <Pressable accessibilityRole="button" onPress={() => { setCurrentIndex(deck.length - 1); setPaused(true); }} style={styles.textAction}>
                      <Text style={[styles.textActionText, {color: palette.accent}]}>ข้ามไปสรุป</Text>
                    </Pressable>
                  ) : null}
                </View>
              </ScrollView>
            )}
          </>
        ) : mode === 'deep-read' ? (
          <View style={styles.modeContainer}>
            <View style={styles.modeTitleRow}>
              <View>
                <Text style={[styles.eyebrow, {color: palette.accent}]}>DEEP READ · อ่านลึก</Text>
                <Text accessibilityRole="header" style={[styles.modeTitle, {color: palette.text}]}>สารบัญและที่มาของผล</Text>
              </View>
              <Pressable accessibilityRole="button" accessibilityLabel="กลับสู่เรื่องราว" onPress={() => setMode('stories')}>
                <Text style={[styles.headerActionText, {color: palette.accent}]}>กลับ</Text>
              </Pressable>
            </View>
            <ScrollView contentContainerStyle={styles.deepReadScroll}>
              <ScrollView horizontal contentContainerStyle={styles.systemTabs} showsHorizontalScrollIndicator={false}>
                {revisions.map(revision => (
                  <Pressable
                    key={`${revision.system}:${revision.revision}`}
                    accessibilityRole="tab"
                    accessibilityState={{selected: selectedRevision?.system === revision.system}}
                    onPress={() => setSelectedSystem(revision.system)}
                    style={[styles.systemTab, {
                      backgroundColor: selectedRevision?.system === revision.system ? palette.text : palette.surface,
                      borderColor: palette.line,
                    }]}>
                    <Text style={{color: selectedRevision?.system === revision.system ? palette.background : palette.text}}>
                      {revision.system} · r{revision.revision}
                    </Text>
                  </Pressable>
                ))}
              </ScrollView>
              {selectedRevision ? (
                <View style={[styles.provenanceCard, {backgroundColor: palette.surface, borderColor: palette.line}]}>
                  <Text style={[styles.provenanceTitle, {color: palette.text}]}>{selectedRevision.school}</Text>
                  <Text style={[styles.notice, {color: palette.muted}]}>
                    {selectedRevision.system} · revision {selectedRevision.revision} · {selectedRevision.calculation_version}
                  </Text>
                  <Text style={[styles.notice, {color: palette.muted}]}>
                    สถานะตรวจทาน: {selectedRevision.review?.status || 'ไม่ระบุ'}
                  </Text>
                </View>
              ) : null}
              {uniqueDeepFacts.map((fact, index) => renderFact(fact, index))}
              {selectedRevision?.uncertainties?.map((uncertainty, index) => (
                <View key={`uncertainty:${index}`} style={[styles.uncertainty, {borderColor: palette.line}]}>
                  <Text style={[styles.factLabel, {color: palette.accent}]}>ขอบเขตของการคำนวณ</Text>
                  <Text style={[styles.factValue, {color: palette.text}]}>{uncertainty}</Text>
                </View>
              ))}
            </ScrollView>
          </View>
        ) : (
          <ScrollView contentContainerStyle={styles.shareModeContainer} showsVerticalScrollIndicator>
            <View style={styles.modeTitleRow}>
              <View>
                <Text style={[styles.eyebrow, {color: palette.accent}]}>PRIVATE BY DEFAULT</Text>
                <Text accessibilityRole="header" style={[styles.modeTitle, {color: palette.text}]}>เลือกสิ่งที่ยินยอมแชร์</Text>
              </View>
              <Pressable accessibilityRole="button" accessibilityLabel="กลับสู่เรื่องราว" onPress={() => setMode('stories')}>
                <Text style={[styles.headerActionText, {color: palette.accent}]}>กลับ</Text>
              </Pressable>
            </View>
            <Text style={[styles.notice, {color: palette.muted}]}>
              เลือกได้ไม่เกิน 5 ข้อ ข้อมูลวันเวลาเกิด เมือง พิกัด ชื่อ ID และ MBTI ที่ยังไม่ได้ยินยอมจะแสดงไม่ได้ ภาพนี้สร้างจากข้อที่เลือกเท่านั้น
            </Text>
            {detailsError ? (
              <Text accessibilityRole="alert" style={[styles.notice, {color: colors.error}]}>{detailsError}</Text>
            ) : null}
            <ScrollView style={[styles.shareChoices, {maxHeight: Math.max(96, Math.min(180, windowHeight * 0.24))}]} contentContainerStyle={styles.shareChoicesContent}>
              {shareFacts.map(fact => {
                const checked = shareSelection.includes(fact.id);
                const limitReached = shareSelection.length >= 5 && !checked;
                return (
                  <Pressable
                    key={fact.id}
                    accessibilityRole="checkbox"
                    accessibilityState={{checked, disabled: limitReached}}
                    accessibilityLabel={`แชร์ ${fact.label}: ${fact.value}`}
                    disabled={limitReached}
                    onPress={() => toggleShareFact(fact)}
                    style={[styles.choiceRow, {borderColor: palette.line, opacity: limitReached ? 0.5 : 1}]}>
                    <View style={[styles.checkbox, {borderColor: checked ? palette.accent : palette.line, backgroundColor: checked ? palette.accent : 'transparent'}]}>
                      {checked ? <Text style={styles.checkmark}>✓</Text> : null}
                    </View>
                    <View style={styles.choiceCopy}>
                      <Text style={[styles.factLabel, {color: palette.text}]}>{fact.label}</Text>
                      <Text style={[styles.choiceValue, {color: palette.muted}]}>{fact.value}</Text>
                    </View>
                  </Pressable>
                );
              })}
              {!shareFacts.length ? (
                <Text style={[styles.notice, {color: palette.muted}]}>ไม่มีข้อเท็จจริงที่ปลอดภัยให้เลือกแชร์ในตอนนี้</Text>
              ) : null}
            </ScrollView>
            <View style={styles.sharePreviewSection}>
              <Text style={[styles.factLabel, {color: palette.text}]}>ตัวอย่างภาพ 9:16</Text>
              <View
                ref={shareCardRef}
                collapsable={false}
                style={[styles.shareCard, {
                  width: shareWidth,
                  height: shareHeight,
                  backgroundColor: palette.background,
                  borderColor: palette.line,
                }]}>
                <View style={styles.shareCardHeader}>
                  <Text style={[styles.shareBrand, {color: palette.accent}]}>HASHTAG · STORIES</Text>
                  <Text style={[styles.shareCardTitle, {color: palette.text}]}>เรื่องราวจากดวงของฉัน</Text>
                </View>
                <View style={styles.shareCardFacts}>
                  {selectedFacts.map((fact, index) => renderFact(fact, index, true))}
                  {!selectedFacts.length ? (
                    <Text style={[styles.sharePlaceholder, {color: palette.muted}]}>เลือกข้อเท็จจริงที่ต้องการแชร์</Text>
                  ) : null}
                </View>
                <Text style={[styles.shareFootnote, {color: palette.muted}]}>แนวโน้มเพื่อการทบทวนตัวเอง · ไม่ใช่คำทำนาย</Text>
              </View>
            </View>
            {!!shareError && <Text accessibilityRole="alert" style={[styles.notice, {color: colors.error}]}>{shareError}</Text>}
            <View style={styles.shareActions}>
              <Button title="กลับ" variant="outline" onPress={() => setMode('stories')} style={styles.shareAction} />
              <Button
                title={sharing ? 'กำลังสร้างภาพ…' : 'แชร์ภาพ'}
                loading={sharing}
                disabled={!selectedFacts.length || sharing}
                onPress={shareImage}
                style={styles.shareAction}
              />
            </View>
          </ScrollView>
        )}
      </SafeAreaView>
    </Modal>
  );
}

const styles = StyleSheet.create({
  root: {flex: 1, paddingTop: 8},
  header: {
    minHeight: 48,
    paddingHorizontal: 18,
    flexDirection: 'row',
    alignItems: 'center',
    justifyContent: 'space-between',
    borderBottomWidth: StyleSheet.hairlineWidth,
  },
  headerTitle: {fontSize: 12, fontWeight: '700', letterSpacing: 1.2},
  headerAction: {minWidth: 48, minHeight: 44, justifyContent: 'center'},
  headerActionText: {fontSize: 14, fontWeight: '600'},
  progressRow: {flexDirection: 'row', gap: 4, paddingHorizontal: 16, paddingTop: 12},
  progressTrack: {height: 28, borderRadius: 2, flex: 1, overflow: 'hidden', justifyContent: 'center'},
  progressFill: {height: 4, borderRadius: 2},
  deckActions: {alignSelf: 'center', flexDirection: 'row', justifyContent: 'space-between', alignItems: 'center', paddingVertical: 10},
  chapterCount: {fontSize: 12, fontVariant: ['tabular-nums'], letterSpacing: 1.1},
  actionGroup: {flexDirection: 'row', alignItems: 'center', gap: 8},
  smallAction: {minHeight: 36, justifyContent: 'center', paddingHorizontal: 8},
  smallActionText: {fontSize: 12, fontWeight: '600'},
  center: {flex: 1, alignItems: 'center', justifyContent: 'center', padding: 28, gap: 16},
  message: {fontSize: 16, lineHeight: 25, textAlign: 'center'},
  emptyTitle: {fontFamily: fontFamilies.serif, fontSize: 27, lineHeight: 38, textAlign: 'center'},
  storyScroll: {alignSelf: 'center', paddingBottom: 30},
  storyCard: {padding: 22, borderWidth: 1, borderRadius: 22, gap: 10},
  eyebrow: {fontSize: 11, fontWeight: '700', letterSpacing: 1.5},
  storyTitle: {fontFamily: fontFamilies.serif, fontSize: 29, lineHeight: 39, fontWeight: '500'},
  storySubtitle: {fontSize: 15, lineHeight: 23, marginBottom: 8},
  wheel: {width: 200, height: 220, alignSelf: 'center', marginVertical: 6},
  wheelRing: {position: 'absolute', left: 8, top: 8, width: 184, height: 184, borderWidth: 1, borderRadius: 92},
  wheelCore: {position: 'absolute', left: 46, top: 46, width: 108, height: 108, borderWidth: 1, borderRadius: 54},
  wheelPoint: {position: 'absolute', width: 28, height: 28, borderRadius: 14, alignItems: 'center', justifyContent: 'center'},
  wheelPointText: {color: '#FFFFFF', fontSize: 10, fontWeight: '700'},
  wheelCaption: {position: 'absolute', bottom: 0, width: '100%', fontSize: 11, lineHeight: 16, textAlign: 'center'},
  pillarGrid: {flexDirection: 'row', flexWrap: 'wrap', gap: 8, marginVertical: 4},
  pillarCell: {flexBasis: '47%', flexGrow: 1, minWidth: 108, minHeight: 88, borderWidth: 1, borderRadius: 12, padding: 12, gap: 8},
  pillarLabel: {fontSize: 12, fontWeight: '700'},
  pillarValue: {fontSize: 15, lineHeight: 22},
  matrixNodes: {flexDirection: 'row', flexWrap: 'wrap', justifyContent: 'center', gap: 8, marginVertical: 4},
  matrixNode: {minWidth: 58, minHeight: 58, borderWidth: 1, borderRadius: 29, alignItems: 'center', justifyContent: 'center', padding: 8},
  matrixNodeLabel: {fontSize: 11, fontWeight: '700'},
  matrixNodeValue: {fontSize: 17, fontWeight: '700'},
  factRow: {borderTopWidth: StyleSheet.hairlineWidth, paddingTop: 12, paddingBottom: 10, gap: 5},
  factTopline: {flexDirection: 'row', justifyContent: 'space-between', alignItems: 'flex-start', gap: 10},
  factLabel: {fontSize: 13, lineHeight: 20, fontWeight: '700'},
  factStatus: {fontSize: 11, lineHeight: 17},
  factValue: {fontSize: 17, lineHeight: 27},
  notice: {fontSize: 13, lineHeight: 21, marginTop: 8},
  summaryActions: {gap: 10, marginTop: 14},
  fullButton: {width: '100%'},
  controls: {flexDirection: 'row', gap: 8, marginTop: 14},
  controlButton: {flex: 1, minWidth: 0},
  secondaryActions: {flexDirection: 'row', justifyContent: 'space-between', flexWrap: 'wrap', gap: 12, marginTop: 10},
  textAction: {minHeight: 44, justifyContent: 'center', paddingHorizontal: 4},
  textActionText: {fontSize: 13, fontWeight: '600'},
  modeContainer: {flex: 1, paddingHorizontal: 18, paddingTop: 18, paddingBottom: 10},
  shareModeContainer: {paddingHorizontal: 18, paddingTop: 18, paddingBottom: 20},
  modeTitleRow: {flexDirection: 'row', alignItems: 'center', justifyContent: 'space-between', gap: 12},
  modeTitle: {fontFamily: fontFamilies.serif, fontSize: 24, lineHeight: 34, marginTop: 4},
  deepReadScroll: {paddingBottom: 24, gap: 10},
  systemTabs: {gap: 8, paddingVertical: 12},
  systemTab: {paddingHorizontal: 12, paddingVertical: 10, borderRadius: 99, borderWidth: 1},
  provenanceCard: {padding: 16, borderRadius: 14, borderWidth: 1, marginBottom: 8},
  provenanceTitle: {fontFamily: fontFamilies.serif, fontSize: 19, lineHeight: 27},
  uncertainty: {padding: 12, borderWidth: 1, borderRadius: 12, gap: 6},
  shareChoices: {maxHeight: 180, marginTop: 8},
  shareChoicesContent: {gap: 4, paddingBottom: 8},
  choiceRow: {minHeight: 56, flexDirection: 'row', alignItems: 'center', gap: 12, paddingVertical: 8, borderBottomWidth: StyleSheet.hairlineWidth},
  checkbox: {width: 24, height: 24, borderWidth: 1, borderRadius: 6, alignItems: 'center', justifyContent: 'center'},
  checkmark: {color: '#FFFFFF', fontSize: 15, fontWeight: '700'},
  choiceCopy: {flex: 1, gap: 2},
  choiceValue: {fontSize: 13, lineHeight: 19},
  sharePreviewSection: {alignItems: 'center', gap: 8, paddingVertical: 8},
  shareCard: {borderWidth: 1, borderRadius: 16, padding: 18, justifyContent: 'space-between', overflow: 'hidden'},
  shareCardHeader: {gap: 10},
  shareBrand: {fontSize: 10, fontWeight: '700', letterSpacing: 1.6},
  shareCardTitle: {fontFamily: fontFamilies.serif, fontSize: 21, lineHeight: 30},
  shareCardFacts: {flex: 1, justifyContent: 'center'},
  sharePlaceholder: {fontSize: 14, lineHeight: 22, textAlign: 'center'},
  shareFootnote: {fontSize: 10, lineHeight: 15, textAlign: 'center'},
  shareActions: {flexDirection: 'row', gap: 10, paddingTop: 6},
  shareAction: {flex: 1},
});

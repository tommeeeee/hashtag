import React, { useCallback, useEffect, useRef, useState } from 'react';
import {
  ActivityIndicator,
  Image,
  Modal,
  Pressable,
  SafeAreaView,
  ScrollView,
  StyleSheet,
  Text,
  View,
} from 'react-native';
import { api, Interest } from '../lib/api';
import { recordInterest } from '../lib/realtime';
import { NormalizedMatch, percentage, personaApi } from '../lib/persona';
import { FALLBACK_PHOTO, photoCardUrl } from '../lib/media';
import { storage } from '../platform/storage';
import { CupidArrowAnimation } from '../components/CupidArrowAnimation';
import MatchDetailModal from '../components/MatchDetailModal';
import { colors, fontFamilies, brutalShadow, brutalShadowSm } from '../design';

export type MatchBatch = {
  id: string;
  prompt: string;
  fetchedAt: number;
  matches: NormalizedMatch[];
};

export type ResultsRequest = { id: number; fresh: boolean };

type Props = {
  batches: MatchBatch[];
  onBatchesChange: (batches: MatchBatch[]) => void;
  onBack: () => void;
  request?: ResultsRequest | null;
  onRequestHandled?: () => void;
};

const PRO_KEY = 'hashtag_pro_mock';
const BATCH_SIZE = 5;

const timeLabel = (ts: number) =>
  new Date(ts).toLocaleTimeString('th-TH', { hour: '2-digit', minute: '2-digit' });

export default function MatchResultsScreen({
  batches,
  onBatchesChange,
  onBack,
  request,
  onRequestHandled,
}: Props) {
  const [loading, setLoading] = useState(batches.length === 0);
  const [error, setError] = useState('');
  const [notice, setNotice] = useState('');
  const [detail, setDetail] = useState<{ match: NormalizedMatch; batchIndex: number } | null>(null);
  const [noticedById, setNoticedById] = useState<Record<string, boolean>>({});
  const [sendingNotice, setSendingNotice] = useState(false);
  const [noticeError, setNoticeError] = useState('');
  const [showCupid, setShowCupid] = useState(false);
  const [showPro, setShowPro] = useState(false);
  const [isPro, setIsPro] = useState(() => storage.getItemSync(PRO_KEY) === 'true');
  const ranOnce = useRef(false);

  // A batch belongs to the Prompt 2 it was searched with: when the agent revises the spec,
  // a fresh batch is pushed on top and the previous five slide down the stack.
  const loadBatch = useCallback(
    async (promptOverride?: string, force = false) => {
      setLoading(true);
      setError('');
      setNotice('');
      try {
        let prompt = promptOverride;
        if (prompt === undefined) {
          const persona = await personaApi.get();
          prompt = (persona.partner_prompt || '').trim();
        }
        if (!force && batches.length > 0 && batches[0].prompt === prompt) return;
        const exclude = Array.from(
          new Set(batches.flatMap((b) => b.matches.map((m) => m.user_id))),
        );
        const res = await personaApi.matches(
          prompt && prompt.length >= 3 ? prompt : undefined,
          exclude,
        );
        const seen = new Set<string>();
        const picks: NormalizedMatch[] = [];
        for (const candidate of [...(res.matches || []), ...(res.also_like || [])]) {
          if (picks.length >= BATCH_SIZE) break;
          if (!candidate.user_id || seen.has(candidate.user_id)) continue;
          seen.add(candidate.user_id);
          picks.push(candidate);
        }
        if (picks.length > 0) {
          onBatchesChange([
            { id: `batch-${Date.now()}`, prompt: prompt || '', fetchedAt: Date.now(), matches: picks },
            ...batches,
          ]);
        } else if (batches.length === 0) {
          setError(res.search_limited ? 'ยังค้นหาคนไม่ครบ ลองค้นหาใหม่อีกครั้งนะ' : 'ยังหาคนที่ตรงสเปคไม่ได้ ลองคุยกับ Hashtag เพื่อปรับสเปคอีกนิดนะ');
        } else {
          setNotice(res.search_limited ? 'ยังค้นหาคนไม่ครบ ลองค้นหาใหม่อีกครั้งนะ' : 'ยังไม่พบคนเพิ่มที่ผ่านเงื่อนไข ลองปรับสเปคกับ Hashtag ดูนะ');
        }
      } catch (error) {
        const message = error instanceof Error ? error.message : 'โหลดรายชื่อไม่สำเร็จ ลองใหม่อีกครั้งนะ';
        if (batches.length === 0) setError(message);
        else setNotice(message);
      } finally {
        setLoading(false);
      }
    },

    [batches, onBatchesChange],
  );

  const requestId = request?.id ?? 0;
  useEffect(() => {
    if (!request && ranOnce.current) return;
    ranOnce.current = true;
    const fresh = request?.fresh === true;
    loadBatch(undefined, fresh).then(() => onRequestHandled?.());
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [requestId]);

  const unlockPro = () => {
    storage.setItemSync(PRO_KEY, 'true');
    setIsPro(true);
    setShowPro(false);
  };

  const handleNotice = async (match: NormalizedMatch) => {
    if (sendingNotice || noticedById[match.user_id]) return;
    setSendingNotice(true);
    setNoticeError('');
    try {
      const response = await api<Interest>('/v1/interests', 'POST', {
        recipient_id: match.user_id,
        note: match.ranking_available === false ? 'ผ่านเงื่อนไขที่ระบุ' : `AI Match (${percentage(match.score)})`,
      });
      recordInterest(response);
      setNoticedById((prev) => ({ ...prev, [match.user_id]: true }));
      setDetail(null);
      setShowCupid(true);
    } catch {
      // Only mark success after the API confirms. On failure keep the modal open
      // so the user can retry, instead of silently showing "sent".
      setNoticeError('ส่ง Notice ไม่สำเร็จ ลองใหม่อีกครั้งนะ');
    } finally {
      setSendingNotice(false);
    }
  };

  const onNoticePress = (match: NormalizedMatch, batchIndex: number) => {
    // Notices on an older batch are a Pro perk; the latest batch stays free.
    if (batchIndex > 0 && !isPro) {
      setDetail(null);
      setShowPro(true);
      return;
    }
    handleNotice(match);
  };

  return (
    <SafeAreaView style={styles.safeArea}>
      <View style={styles.header}>
        <Pressable
          onPress={onBack}
          style={styles.backButton}
          hitSlop={8}
          accessibilityRole="button"
          accessibilityLabel="กลับไปคุยกับ Hashtag"
          testID="results-back"
        >
          <Text style={styles.backArrow}>‹</Text>
          <Text style={styles.backText}>แชท</Text>
        </Pressable>
        <View style={styles.headerCenter}>
          <Text style={styles.headerTitle}>คนที่คัดมาให้</Text>
          <Text style={styles.headerSubtitle}>
            {batches.length > 0 ? `${batches.length} ชุด · ${batches.reduce((n, b) => n + b.matches.length, 0)} คน` : 'กำลังคัดคนให้แก'}
          </Text>
        </View>
        <View style={styles.backButton}>
          <Text style={styles.proBadgeText}>{isPro ? 'PRO' : ''}</Text>
        </View>
      </View>

      <ScrollView style={styles.scroll} contentContainerStyle={styles.scrollContent}>
        {loading && (
          <View style={styles.stateBox}>
            <ActivityIndicator size="small" color={colors.coral} />
            <Text style={styles.stateText}>Hashtag กำลังคัดคนที่ตรงสเปคให้แก...</Text>
          </View>
        )}

        {!!error && !loading && (
          <View style={styles.stateBox}>
            <Text style={styles.stateText}>{error}</Text>
          </View>
        )}

        {!!notice && !loading && (
          <View style={styles.stateBox}>
            <Text style={styles.stateText}>{notice}</Text>
          </View>
        )}

        {batches.length > 0 && !loading && (
          <Pressable
            testID="fetch-more-batch"
            accessibilityRole="button"
            accessibilityLabel="ขออีก 5 คนจากสเปคล่าสุด"
            onPress={() => loadBatch(batches[0].prompt, true)}
            style={[styles.moreButton, brutalShadowSm]}
          >
            <Text style={styles.moreButtonText}>✦ ขออีก 5 คนจากสเปคล่าสุด</Text>
            <Text style={styles.moreButtonArrow}>→</Text>
          </Pressable>
        )}

        {batches.map((batch, batchIndex) => {
          const isLatest = batchIndex === 0;
          const locked = !isLatest && !isPro;
          return (
            <View key={batch.id} style={styles.batchSection}>
              <View style={[styles.batchHeader, isLatest ? styles.batchHeaderLatest : styles.batchHeaderOld]}>
                <Text style={[styles.batchHeaderText, isLatest && styles.batchHeaderTextLatest]}>
                  {isLatest ? '✦ ชุดล่าสุด' : `ชุดที่ ${batchIndex + 1} · ${timeLabel(batch.fetchedAt)}`}
                </Text>
                {locked && <Text style={styles.batchLockText}>🔒 Notice ต้องเป็น Pro</Text>}
              </View>
              {!!batch.prompt && (
                <Text style={styles.batchPrompt} numberOfLines={2}>
                  สเปค: {batch.prompt || 'คนที่เข้ากันได้ดี'}
                </Text>
              )}

              <View style={[styles.listCard, brutalShadowSm]}>
                {batch.matches.map((match, idx) => {
                  const noticed = !!noticedById[match.user_id];
                  return (
                    <Pressable
                      key={match.user_id}
                      testID={`result-row-${match.user_id}`}
                      accessibilityRole="button"
                      accessibilityLabel={`ดูรายละเอียด ${match.display_name}`}
                      onPress={() => setDetail({ match, batchIndex })}
                      style={[styles.row, idx < batch.matches.length - 1 && styles.rowBorder]}
                    >
                      <Image
                        source={{ uri: photoCardUrl(match.photos?.[0]) || FALLBACK_PHOTO }}
                        style={styles.rowPhoto}
                        resizeMode="cover"
                      />
                      <View style={styles.rowBody}>
                        <View style={styles.rowNameLine}>
                          <Text style={styles.rowName} numberOfLines={1}>
                            {match.display_name}
                          </Text>
                          <View style={styles.rowFitBadge}>
                            <Text style={styles.rowFitText}>{match.ranking_available === false ? 'ผ่านเงื่อนไข' : percentage(match.score)}</Text>
                          </View>
                        </View>
                        <Text style={styles.rowBio} numberOfLines={1}>
                          {match.bio || 'Bangkok, Thailand'}
                        </Text>
                        <Text style={styles.rowReason} numberOfLines={1}>
                          {noticed ? '✓ ส่ง Notice แล้ว' : match.reason || 'ตรงสเปคที่แกบอก Hashtag'}
                        </Text>
                      </View>
                      <Text style={styles.rowChevron}>›</Text>
                    </Pressable>
                  );
                })}
              </View>
            </View>
          );
        })}
      </ScrollView>

      {showCupid && <CupidArrowAnimation onComplete={() => setShowCupid(false)} />}

      <MatchDetailModal
        match={detail?.match ?? null}
        noticed={!!detail && !!noticedById[detail.match.user_id]}
        sendingNotice={sendingNotice}
        noticeError={noticeError}
        locked={!!detail && detail.batchIndex > 0 && !isPro}
        onClose={() => { setDetail(null); setNoticeError(''); }}
        onNotice={match => detail && onNoticePress(match, detail.batchIndex)}
      />

      <Modal visible={showPro} animationType="fade" transparent onRequestClose={() => setShowPro(false)}>
        <View style={styles.proBackdrop}>
          <View style={[styles.proCard, brutalShadow]}>
            <Text style={styles.proEyebrow}>✦ HASHTAG# PRO</Text>
            <Text style={styles.proTitle}>Notice คนในชุดก่อนหน้าได้ไม่จำกัด</Text>
            <Text style={styles.proBody}>
              สเปคเปลี่ยน คนชุดใหม่ก็มาทับชุดเก่า ถ้าเจอคนที่ใช่จากชุดก่อนหน้า Pro จะปลดล็อกให้กด Notice ได้เลย
            </Text>
            <View style={styles.proPerkList}>
              {['Notice คนจากทุกชุดในสแตก', 'เห็นคนที่แมตช์ย้อนหลังไม่จำกัด', 'badge Pro ในโปรไฟล์'].map((perk) => (
                <View key={perk} style={styles.proPerkRow}>
                  <Text style={styles.proPerkCheck}>✓</Text>
                  <Text style={styles.proPerkText}>{perk}</Text>
                </View>
              ))}
            </View>
            <Text style={styles.proPrice}>฿199 / เดือน</Text>
            <Pressable
              testID="pro-subscribe-mock"
              accessibilityRole="button"
              onPress={unlockPro}
              style={styles.proCta}
            >
              <Text style={styles.proCtaText}>สมัครเลย (Mock)</Text>
            </Pressable>
            <Pressable
              accessibilityRole="button"
              onPress={() => setShowPro(false)}
              style={styles.proLater}
            >
              <Text style={styles.proLaterText}>ยังไม่ตอนนี้</Text>
            </Pressable>
          </View>
        </View>
      </Modal>
    </SafeAreaView>
  );
}

const styles = StyleSheet.create({
  safeArea: {
    flex: 1,
    backgroundColor: colors.surfaceWarm,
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
  backButton: {
    flexDirection: 'row',
    alignItems: 'center',
    minWidth: 64,
    paddingVertical: 4,
  },
  backArrow: {
    color: colors.coralText,
    fontSize: 26,
    lineHeight: 28,
    marginRight: 2,
  },
  backText: {
    color: colors.coralText,
    fontSize: 14,
    fontWeight: '600',
  },
  headerCenter: {
    flex: 1,
    alignItems: 'center',
    paddingHorizontal: 8,
  },
  headerTitle: {
    fontFamily: fontFamilies.serif,
    fontSize: 17,
    fontWeight: '700',
    color: colors.text,
  },
  headerSubtitle: {
    fontSize: 11,
    color: colors.textMuted,
    marginTop: 2,
  },
  proBadgeText: {
    color: colors.coralText,
    fontSize: 11,
    fontWeight: '700',
    letterSpacing: 0.6,
    textAlign: 'right',
    width: '100%',
  },
  scroll: {
    flex: 1,
  },
  scrollContent: {
    paddingHorizontal: 16,
    paddingTop: 14,
    paddingBottom: 32,
  },
  stateBox: {
    flexDirection: 'row',
    alignItems: 'center',
    justifyContent: 'center',
    gap: 8,
    paddingVertical: 40,
  },
  stateText: {
    fontSize: 13,
    color: colors.textSecondary,
  },
  moreButton: {
    flexDirection: 'row',
    alignItems: 'center',
    justifyContent: 'space-between',
    backgroundColor: colors.coral,
    borderRadius: 16,
    paddingHorizontal: 18,
    paddingVertical: 14,
    marginBottom: 18,
  },
  moreButtonText: {
    fontSize: 14,
    fontWeight: '700',
    color: colors.white,
  },
  moreButtonArrow: {
    fontSize: 16,
    fontWeight: '700',
    color: colors.white,
  },
  batchSection: {
    marginBottom: 22,
  },
  batchHeader: {
    flexDirection: 'row',
    alignItems: 'center',
    justifyContent: 'space-between',
    paddingHorizontal: 4,
    paddingVertical: 7,
    marginBottom: 6,
    borderRadius: 10,
  },
  batchHeaderLatest: {
    backgroundColor: colors.coralTint,
  },
  batchHeaderOld: {
    backgroundColor: colors.surfaceSubtle,
  },
  batchHeaderText: {
    fontSize: 12,
    fontWeight: '700',
    color: colors.textSecondary,
  },
  batchHeaderTextLatest: {
    color: colors.coralText,
  },
  batchLockText: {
    fontSize: 11,
    fontWeight: '600',
    color: colors.textMuted,
  },
  batchPrompt: {
    fontSize: 12,
    lineHeight: 17,
    color: colors.textMuted,
    paddingHorizontal: 4,
    marginBottom: 8,
  },
  listCard: {
    backgroundColor: colors.surface,
    borderRadius: 20,
    borderWidth: 1,
    borderColor: colors.borderSoft,
    overflow: 'hidden',
  },
  row: {
    flexDirection: 'row',
    alignItems: 'center',
    gap: 12,
    paddingHorizontal: 12,
    paddingVertical: 12,
  },
  rowBorder: {
    borderBottomWidth: StyleSheet.hairlineWidth,
    borderBottomColor: colors.borderSoft,
  },
  rowPhoto: {
    width: 56,
    height: 70,
    borderRadius: 14,
    backgroundColor: colors.surfaceSubtle,
  },
  rowBody: {
    flex: 1,
    gap: 3,
  },
  rowNameLine: {
    flexDirection: 'row',
    alignItems: 'center',
    gap: 8,
  },
  rowName: {
    fontFamily: fontFamilies.serif,
    fontSize: 16,
    fontWeight: '700',
    color: colors.text,
    flexShrink: 1,
  },
  rowFitBadge: {
    backgroundColor: colors.coral,
    paddingHorizontal: 8,
    paddingVertical: 3,
    borderRadius: 999,
  },
  rowFitText: {
    color: colors.white,
    fontSize: 10,
    fontWeight: '700',
  },
  rowBio: {
    fontSize: 12,
    color: colors.textSecondary,
  },
  rowReason: {
    fontSize: 11,
    color: colors.textMuted,
  },
  rowChevron: {
    fontSize: 24,
    color: colors.borderStrong,
    lineHeight: 26,
  },
  proBackdrop: {
    flex: 1,
    backgroundColor: 'rgba(28,28,30,0.45)',
    justifyContent: 'flex-end',
  },
  proCard: {
    margin: 24,
    backgroundColor: colors.surface,
    borderRadius: 26,
    padding: 22,
    alignSelf: 'center',
    width: '100%',
    maxWidth: 420,
  },
  proEyebrow: {
    fontSize: 11,
    fontWeight: '700',
    letterSpacing: 1,
    color: colors.coralText,
    marginBottom: 8,
  },
  proTitle: {
    fontFamily: fontFamilies.serif,
    fontSize: 22,
    fontWeight: '700',
    color: colors.text,
    lineHeight: 29,
  },
  proBody: {
    fontSize: 13,
    lineHeight: 20,
    color: colors.textSecondary,
    marginTop: 8,
  },
  proPerkList: {
    marginTop: 14,
    gap: 8,
  },
  proPerkRow: {
    flexDirection: 'row',
    alignItems: 'center',
    gap: 8,
  },
  proPerkCheck: {
    color: colors.success,
    fontWeight: '700',
    fontSize: 13,
  },
  proPerkText: {
    fontSize: 13,
    color: colors.text,
  },
  proPrice: {
    fontFamily: fontFamilies.serif,
    fontSize: 26,
    fontWeight: '700',
    color: colors.text,
    marginTop: 16,
  },
  proCta: {
    marginTop: 12,
    backgroundColor: colors.coral,
    paddingVertical: 15,
    borderRadius: 999,
    alignItems: 'center',
  },
  proCtaText: {
    color: colors.white,
    fontSize: 15,
    fontWeight: '700',
  },
  proLater: {
    marginTop: 10,
    paddingVertical: 10,
    alignItems: 'center',
  },
  proLaterText: {
    color: colors.textMuted,
    fontSize: 13,
    fontWeight: '600',
  },
});

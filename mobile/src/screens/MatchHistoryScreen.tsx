import React, {useEffect, useState} from 'react';
import {ActivityIndicator, Image, Pressable, StyleSheet, Text, View} from 'react-native';
import {Interest, mediaUrl} from '../lib/api';
import InterestActivity, {interestTime} from '../components/InterestActivity';
import {interestStatusLabel} from '../lib/interestHistory';
import {refreshInbox, useRealtime} from '../lib/realtime';
import {
  errorText,
  MatchHistoryResponse,
  MatchHistoryItem,
  MatchInsightsResponse,
  MatchLanguage,
  personaApi,
  percentage,
} from '../lib/persona';
import {colors, fontFamilies, ui} from '../lib/theme';

type Props = {userId: string; onDiscover: () => void};

const copy: Record<
  MatchLanguage,
  {
    eyebrow: string;
    heading: string;
    loading: string;
    search: string;
    retry: string;
    people: (count: number) => string;
    empty: string;
    week: string;
    impressions: (count: number) => string;
    sharedTitle: string;
    reviewTitle: string;
    lastSeen: string;
  }
> = {
  en: {
    eyebrow: 'YOUR CONNECTIONS · PERSONAL ANALYTICS',
    heading: 'Match history.',
    loading: 'Loading your weekly insights…',
    search: 'Find more people',
    retry: 'Try again',
    people: count => `${count} ${count === 1 ? 'person' : 'people'}`,
    empty: 'No saved matches yet.',
    week: 'Week of',
    impressions: count => `${count} candidate impressions`,
    sharedTitle: 'What your matches share',
    reviewTitle: 'Review candidates',
    lastSeen: 'Last seen',
  },
  th: {
    eyebrow: 'ข้อมูลวิเคราะห์เฉพาะคุณ',
    heading: 'ประวัติการเชื่อมต่อ',
    loading: 'กำลังโหลดข้อมูลประจำสัปดาห์…',
    search: 'หาคนเพิ่ม',
    retry: 'ลองอีกครั้ง',
    people: count => `${count} คน`,
    empty: 'ยังไม่มีการ match ที่ถูกบันทึก',
    week: 'สัปดาห์ของวันที่',
    impressions: count => `แสดงผลรายชื่อทั้งหมด ${count} ครั้ง`,
    sharedTitle: 'สิ่งที่คุณและคนที่ match มีร่วมกัน',
    reviewTitle: 'รีวิวรายชื่อที่เคยพบ',
    lastSeen: 'พบล่าสุดเมื่อ',
  },
};

function formatDate(value: string, language: MatchLanguage) {
  const date = new Date(value);
  if (Number.isNaN(date.getTime())) return value;
  return date.toLocaleDateString(language === 'th' ? 'th-TH' : 'en-GB', {
    day: 'numeric',
    month: 'short',
    year: 'numeric',
  });
}

export default function MatchHistoryScreen({userId, onDiscover}: Props) {
  const [language, setLanguage] = useState<MatchLanguage>('en');
  const [history, setHistory] = useState<MatchHistoryResponse | null>(null);
  const [insights, setInsights] = useState<MatchInsightsResponse | null>(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState('');
  const realtime = useRealtime();
  const interests = realtime.interests;
  const interestLoading = realtime.loading;
  const interestError = realtime.error;
  const [showInsights, setShowInsights] = useState(false);
  const [historyVisibleCount, setHistoryVisibleCount] = useState(6);
  const text = copy[language];

  useEffect(() => {
    let active = true;
    setLoading(true);
    setError('');

    Promise.all([personaApi.history(language), personaApi.insights(language)])
      .then(([historyResult, insightResult]) => {
        if (!active) return;
        setHistory(historyResult);
        setInsights(insightResult);
      })
      .catch(reason => {
        if (active) setError(errorText(reason));
      })
      .finally(() => {
        if (active) setLoading(false);
      });

    return () => {
      active = false;
    };
  }, [language, userId]);

  return (
    <View style={s.wrap}>
      <View style={s.header}>
        <View style={s.headerText}>
          <Text style={s.eyebrow}>{text.eyebrow}</Text>
          <Text style={s.heading}>{text.heading}</Text>
        </View>
        <View style={s.languageSwitch}>
          {(['en', 'th'] as const).map(code => (
            <Pressable
              key={code}
              accessibilityRole="button"
              accessibilityLabel={code === 'en' ? 'English' : 'ไทย'}
              testID={`match-history-lang-${code}`}
              onPress={() => setLanguage(code)}
              style={[s.languageTab, language === code && s.languageTabActive]}
            >
              <Text style={[s.languageText, language === code && s.languageTextActive]}>
                {code === 'en' ? 'EN' : 'ไทย'}
              </Text>
            </Pressable>
          ))}
        </View>
      </View>

      <InterestActivity interests={interests} userId={userId} language={language} loading={interestLoading} error={interestError} onRefresh={() => void refreshInbox()} />
      <Pressable accessibilityRole="button" accessibilityLabel="Toggle weekly insights" accessibilityState={{expanded: showInsights}} style={s.insightsToggle} onPress={() => setShowInsights(value => !value)}>
        <Text style={s.insightKind}>{showInsights ? '−' : '+'} {language === 'th' ? 'ข้อมูลเชิงลึกประจำสัปดาห์' : 'Weekly matching insights'}</Text>
      </Pressable>
      {loading && (
        <View style={ui.card}>
          <ActivityIndicator color={colors.coral} />
          <Text accessibilityLiveRegion="polite" style={{padding: 24, alignItems: 'center'}}>
            {text.loading}
          </Text>
        </View>
      )}

      {!!error && (
        <View style={ui.card}>
          <Text accessibilityRole="alert" style={ui.error}>
            {error}
          </Text>
          <Pressable accessibilityRole="button" style={ui.button} onPress={onDiscover}>
            <Text style={ui.buttonText}>{text.search}</Text>
          </Pressable>
        </View>
      )}

      {showInsights && !loading && !error && insights && (
        <View testID="match-insights-card" style={[ui.card, s.insightCard]}>
          <Text style={s.insightTitle}>{insights.title}</Text>
          <Text testID="match-insight-headline" style={s.headline}>
            {insights.headline}
          </Text>
          <Text style={s.summary}>{insights.summary}</Text>
          <View style={s.statRow}>
            <View style={s.stat}>
              <Text style={s.statValue}>{text.people(insights.matched_people)}</Text>
              <Text style={s.statLabel}>{language === 'th' ? 'คนไม่ซ้ำ' : 'Unique people'}</Text>
            </View>
            <View style={s.stat}>
              <Text style={s.statValue}>{text.impressions(insights.impression_count)}</Text>
              <Text style={s.statLabel}>{language === 'th' ? 'ทั้งหมด' : 'All impressions'}</Text>
            </View>
          </View>
          <Text style={s.period}>
            {text.week} {formatDate(insights.week_start, language)}
          </Text>
          <Text style={s.note}>{insights.note}</Text>

          {!!insights.insights.length && (
            <>
              <Text style={s.sectionTitle}>{text.sharedTitle}</Text>
              {insights.insights.slice(0, 8).map(insight => (
                <View
                  key={`${insight.kind}-${insight.attribute}-${insight.value}`}
                  testID={`match-insight-${insight.kind}-${insight.value}`}
                  style={s.insightRow}
                >
                  <View style={s.insightCopy}>
                    <Text style={s.insightKind}>{insight.title}</Text>
                    <Text style={s.insightValue}>{insight.text}</Text>
                  </View>
                  <Text style={s.insightCount}>{insight.people}</Text>
                </View>
              ))}
            </>
          )}
        </View>
      )}

      {!loading && !error && history && (
        <View style={s.section}>
          <Text style={s.sectionTitle}>{text.reviewTitle}</Text>
          <Text style={s.note}>{history.note}</Text>
          {!history.items.length && <Text style={s.empty}>{text.empty}</Text>}
          {history.items.slice(0, historyVisibleCount).map(item => (
            <HistoryCard key={item.id} item={item} language={language} userId={userId} interest={!interestLoading && !interestError ? interests.find(interest => interest.sender_id === item.candidate_id || interest.recipient_id === item.candidate_id) : undefined} />
          ))}

          {historyVisibleCount < history.items.length && <Pressable accessibilityRole="button" style={s.insightsToggle} onPress={() => setHistoryVisibleCount(value => value + 6)}>
            <Text style={s.insightKind}>{language === 'th' ? 'ดูรายชื่อเพิ่มเติม' : 'Show more candidates'} ({history.items.length - historyVisibleCount}) ↓</Text>
          </Pressable>}
          <View style={s.qualityNoteRow}>
            <Text style={s.qualitySpark}>✦</Text>
            <Text style={s.qualityText}>
              We choose quality over quantity.{'\n'}Your next thoughtful introduction is always grounded in your story.
            </Text>
          </View>
        </View>
      )}
    </View>
  );
}

function HistoryCard({item, language, userId, interest}: {item: MatchHistoryItem; language: MatchLanguage; userId: string; interest?: Interest}) {
  const name = item.profile?.display_name || item.candidate_id.slice(0, 8);
  const subtitleParts = [
    item.profile?.occupation,
    item.profile?.country,
    `${percentage(item.match_percent)} aligned`,
  ].filter(Boolean);
  const photoUrl = item.profile?.photos?.find(p => p.urls?.thumb || p.urls?.card);

  return (
    <View testID={`match-history-item-${item.candidate_id}`} style={[ui.card, s.historyItemCard]}>
      <View style={s.cardHeader}>
        <View style={s.identity}>
          <View style={s.avatarSquare}>
            {photoUrl ? (
              <Image
                accessibilityLabel={`${name}, saved match photo`}
                source={{uri: mediaUrl(photoUrl.urls.thumb || photoUrl.urls.card || '')}}
                style={s.avatarPhoto}
              />
            ) : (
              <Text style={s.avatarLetter}>{Array.from(name)[0]?.toUpperCase() || '✦'}</Text>
            )}
          </View>
          <View style={s.identityText}>
            <Text style={s.statusEyebrow}>
              {formatDate(item.matched_at, language).toUpperCase()} ·{' '}
              {language === 'th' ? 'บันทึกแล้ว' : 'SAVED'}
            </Text>
            <Text style={s.name}>{name}</Text>
            <Text style={s.meta} numberOfLines={1}>{subtitleParts.join(' · ')}</Text>
          </View>
        </View>

        <View style={s.rightActionCol}>
          <View style={s.heartCircleBadge}>
            <Text style={s.heartCircleIcon}>♥</Text>
          </View>

        </View>
      </View>
      {interest && <View style={s.interestBadge}>
        <Text style={s.insightKind}>{interestStatusLabel(interest.status, interest.sender_id === userId, language)}</Text>
        <Text style={s.note}>{interest.sender_id === userId ? (language === 'th' ? 'คุณส่งเมื่อ ' : 'You sent interest '): (language === 'th' ? 'ได้รับเมื่อ ' : 'Received ')}{interestTime(interest.created_at, language)}</Text>
      </View>}
    </View>
  );
}

const s = StyleSheet.create({
  interestBadge: {marginTop: 12, borderTopWidth: 1, borderColor: colors.lineSoft, paddingTop: 10},
  insightsToggle: {paddingVertical: 14},
  wrap: {width: '100%', maxWidth: 880, alignSelf: 'center'},
  header: {
    flexDirection: 'row',
    flexWrap: 'wrap',
    gap: 14,
    justifyContent: 'space-between',
    alignItems: 'flex-start',
    marginBottom: 20,
  },
  headerText: {flexShrink: 1},
  eyebrow: {
    fontSize: 11,
    letterSpacing: 1.8,
    color: colors.coralText,
    fontWeight: '600',
    marginBottom: 8,
  },
  heading: {
    fontFamily: fontFamilies.serif,
    fontSize: 38,
    lineHeight: 44,
    color: colors.ink,
    fontWeight: '500',
    letterSpacing: -0.6,
  },
  languageSwitch: {
    flexDirection: 'row',
    borderWidth: 1,
    borderColor: colors.line,
    borderRadius: 999,
    padding: 4,
    backgroundColor: colors.surfaceSubtle,
  },
  languageTab: {
    borderRadius: 999,
    paddingHorizontal: 14,
    paddingVertical: 7,
  },
  languageTabActive: {backgroundColor: colors.surface},
  languageText: {fontSize: 12, fontWeight: '600', color: colors.muted},
  languageTextActive: {color: colors.ink},
  insightCard: {
    backgroundColor: colors.surface,
    borderColor: colors.line,
    borderRadius: 24,
  },
  insightTitle: {
    fontSize: 11,
    fontWeight: '600',
    letterSpacing: 1.4,
    textTransform: 'uppercase',
    color: colors.coralText,
    marginBottom: 8,
  },
  headline: {
    fontFamily: fontFamilies.serif,
    fontSize: 28,
    lineHeight: 36,
    fontWeight: '500',
    color: colors.ink,
  },
  summary: {fontSize: 14, lineHeight: 22, color: colors.inkSecondary, marginTop: 8},
  statRow: {flexDirection: 'row', flexWrap: 'wrap', gap: 12, marginTop: 16},
  stat: {
    flex: 1,
    minWidth: 170,
    padding: 14,
    backgroundColor: colors.surfaceWarm,
    borderRadius: 16,
    borderWidth: 1,
    borderColor: colors.lineSoft,
  },
  statValue: {
    fontFamily: fontFamilies.serif,
    fontSize: 18,
    fontWeight: '500',
    color: colors.ink,
  },
  statLabel: {fontSize: 11, color: colors.muted, marginTop: 3},
  period: {fontSize: 12, color: colors.muted, marginTop: 14},
  note: {fontSize: 12, lineHeight: 20, color: colors.muted, marginTop: 8},
  section: {marginTop: 20},
  sectionTitle: {
    fontFamily: fontFamilies.serif,
    fontSize: 22,
    fontWeight: '500',
    color: colors.ink,
    marginTop: 20,
    marginBottom: 8,
  },
  insightRow: {
    flexDirection: 'row',
    alignItems: 'center',
    gap: 12,
    paddingVertical: 11,
    borderTopWidth: 1,
    borderColor: colors.lineSoft,
  },
  insightCopy: {flex: 1},
  insightKind: {fontSize: 11, color: colors.coralText, fontWeight: '600'},
  insightValue: {fontSize: 13, lineHeight: 21, color: colors.inkSecondary, marginTop: 3},
  insightCount: {
    fontFamily: fontFamilies.serif,
    fontSize: 20,
    fontWeight: '500',
    color: colors.ink,
  },
  historyItemCard: {
    borderRadius: 18,
    padding: 14,
    marginBottom: 10,
  },
  cardHeader: {
    flexDirection: 'row',
    alignItems: 'center',
    justifyContent: 'space-between',
    gap: 12,
  },
  identity: {flexDirection: 'row', alignItems: 'center', gap: 12, flex: 1, minWidth: 180},
  identityText: {flex: 1},
  avatarSquare: {
    width: 54,
    height: 54,
    borderRadius: 14,
    alignItems: 'center',
    justifyContent: 'center',
    backgroundColor: '#C59B8C',
    overflow: 'hidden',
  },
  avatarPhoto: {width: '100%', height: '100%'},
  avatarLetter: {
    fontFamily: fontFamilies.serif,
    fontSize: 24,
    fontWeight: '500',
    color: colors.white,
  },
  statusEyebrow: {
    fontSize: 9,
    fontWeight: '600',
    letterSpacing: 1.1,
    color: colors.coralText,
    marginBottom: 2,
  },
  name: {
    fontFamily: fontFamilies.serif,
    fontSize: 19,
    lineHeight: 24,
    fontWeight: '500',
    color: colors.ink,
  },
  meta: {fontSize: 11, color: colors.muted, marginTop: 2},
  rightActionCol: {
    flexDirection: 'row',
    alignItems: 'center',
    gap: 8,
  },
  heartCircleBadge: {
    width: 36,
    height: 36,
    borderRadius: 18,
    borderWidth: 1,
    borderColor: colors.coralSoft,
    backgroundColor: colors.coralTint,
    alignItems: 'center',
    justifyContent: 'center',
  },
  heartCircleIcon: {
    fontSize: 14,
    color: colors.coralText,
  },
  chevron: {fontSize: 20, color: colors.muted, marginTop: -2},
  empty: {fontSize: 13, color: colors.muted},
  qualityNoteRow: {
    flexDirection: 'row',
    alignItems: 'center',
    gap: 10,
    marginTop: 18,
    paddingHorizontal: 8,
  },
  qualitySpark: {
    fontSize: 14,
    color: colors.coralText,
  },
  qualityText: {
    fontFamily: fontFamilies.serif,
    fontSize: 14,
    lineHeight: 21,
    color: colors.muted,
  },
});

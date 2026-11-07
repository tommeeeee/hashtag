import React, {useEffect, useState} from 'react';
import {ActivityIndicator, Pressable, StyleSheet, Text, View} from 'react-native';
import {
  errorText,
  MatchHistoryResponse,
  MatchHistoryItem,
  MatchInsightsResponse,
  MatchLanguage,
  personaApi,
  percentage,
} from '../lib/persona';
import {colors, ui} from '../lib/theme';

type Props = {userId: string; onDiscover: () => void};

const copy: Record<MatchLanguage, {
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
}> = {
  en: {
    eyebrow: 'PERSONAL ANALYTICS',
    heading: 'Your matches, saved for review',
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
    heading: 'บันทึกคนที่ match ไว้ให้กลับมาดูทีหลัง',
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

function formatDateTime(value: string, language: MatchLanguage) {
  const date = new Date(value);
  if (Number.isNaN(date.getTime())) return value;
  return date.toLocaleString(language === 'th' ? 'th-TH' : 'en-GB', {
    day: 'numeric',
    month: 'short',
    hour: '2-digit',
    minute: '2-digit',
  });
}

export default function MatchHistoryScreen({userId, onDiscover}: Props) {
  const [language, setLanguage] = useState<MatchLanguage>('en');
  const [history, setHistory] = useState<MatchHistoryResponse | null>(null);
  const [insights, setInsights] = useState<MatchInsightsResponse | null>(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState('');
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

      {loading && (
        <View style={ui.card}>
          <ActivityIndicator color={colors.primary} />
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

      {!loading && !error && insights && (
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
          {history.items.map(item => (
            <HistoryCard key={item.id} item={item} language={language} />
          ))}
        </View>
      )}
    </View>
  );
}

function HistoryCard({item, language}: {item: MatchHistoryItem; language: MatchLanguage}) {
  const name = item.profile?.display_name || item.candidate_id.slice(0, 8);
  return (
    <View testID={`match-history-item-${item.candidate_id}`} style={ui.card}>
      <View style={s.cardHeader}>
        <View style={s.identity}>
          <View style={s.avatar}>
            <Text style={s.avatarLetter}>{Array.from(name)[0]?.toUpperCase() || '✦'}</Text>
          </View>
          <View style={s.identityText}>
            <Text style={s.name}>{name}</Text>
            <Text style={s.meta}>
              {percentage(item.match_percent)} · {item.tier}
            </Text>
          </View>
        </View>
        <Text style={s.savedBadge}>
          {language === 'th' ? 'บันทึกแล้ว' : 'Saved'}
        </Text>
      </View>
      {!!item.shared_attributes?.length && (
        <View style={s.tags}>
          {item.shared_attributes.slice(0, 6).map(attribute => (
            <View key={`${attribute.attribute}-${attribute.value}`} style={s.tag}>
              <Text style={s.tagText}>{attribute.value}</Text>
            </View>
          ))}
        </View>
      )}
      <Text style={s.lastSeen}>
        {copy[language].lastSeen} {formatDateTime(item.matched_at, language)}
      </Text>
    </View>
  );
}

const s = StyleSheet.create({
  wrap: {width: '100%', maxWidth: 880, alignSelf: 'center'},
  header: {
    flexDirection: 'row',
    flexWrap: 'wrap',
    gap: 14,
    justifyContent: 'space-between',
    alignItems: 'flex-start',
    marginBottom: 16,
  },
  headerText: {flexShrink: 1},
  eyebrow: {
    fontSize: 10,
    letterSpacing: 2,
    color: colors.gold,
    fontWeight: '600',
    marginBottom: 8,
  },
  heading: {
    fontSize: 26,
    lineHeight: 36,
    color: colors.ink,
    fontWeight: '600',
    letterSpacing: -0.5,
  },
  languageSwitch: {
    flexDirection: 'row',
    borderWidth: 1,
    borderColor: colors.line,
    borderRadius: 9,
    padding: 3,
    backgroundColor: colors.surfaceSubtle,
  },
  languageTab: {
    borderRadius: 7,
    paddingHorizontal: 13,
    paddingVertical: 8,
  },
  languageTabActive: {backgroundColor: colors.surface},
  languageText: {fontSize: 12, fontWeight: '600', color: colors.muted},
  languageTextActive: {color: colors.ink},
  insightCard: {backgroundColor: colors.surfaceWarm, borderColor: colors.goldBorder},
  insightTitle: {fontSize: 14, fontWeight: '600', color: colors.ink, marginBottom: 8},
  headline: {fontSize: 24, lineHeight: 34, fontWeight: '600', color: colors.gold},
  summary: {fontSize: 13, lineHeight: 22, color: colors.inkSecondary, marginTop: 8},
  statRow: {flexDirection: 'row', flexWrap: 'wrap', gap: 12, marginTop: 16},
  stat: {flex: 1, minWidth: 170, padding: 12, backgroundColor: colors.surface, borderRadius: 10},
  statValue: {fontSize: 14, fontWeight: '600', color: colors.ink},
  statLabel: {fontSize: 11, color: colors.muted, marginTop: 3},
  period: {fontSize: 12, color: colors.muted, marginTop: 14},
  note: {fontSize: 12, lineHeight: 20, color: colors.muted, marginTop: 8},
  section: {marginTop: 20},
  sectionTitle: {fontSize: 17, fontWeight: '600', color: colors.ink, marginTop: 20, marginBottom: 8},
  insightRow: {
    flexDirection: 'row',
    alignItems: 'center',
    gap: 12,
    paddingVertical: 11,
    borderTopWidth: 1,
    borderColor: colors.lineSoft,
  },
  insightCopy: {flex: 1},
  insightKind: {fontSize: 11, color: colors.gold, fontWeight: '600'},
  insightValue: {fontSize: 13, lineHeight: 21, color: colors.inkSecondary, marginTop: 3},
  insightCount: {fontSize: 18, fontWeight: '600', color: colors.ink},
  cardHeader: {
    flexDirection: 'row',
    alignItems: 'center',
    justifyContent: 'space-between',
    gap: 12,
    flexWrap: 'wrap',
    marginBottom: 12,
  },
  identity: {flexDirection: 'row', alignItems: 'center', gap: 11, flex: 1, minWidth: 180},
  identityText: {flex: 1},
  avatar: {
    width: 44,
    height: 44,
    borderRadius: 22,
    alignItems: 'center',
    justifyContent: 'center',
    backgroundColor: colors.surfaceSubtle,
    borderWidth: 1,
    borderColor: colors.line,
  },
  avatarLetter: {fontSize: 18, fontWeight: '600', color: colors.gold},
  name: {fontSize: 16, fontWeight: '600', color: colors.ink},
  meta: {fontSize: 11, color: colors.muted, marginTop: 3},
  savedBadge: {fontSize: 11, fontWeight: '600', color: colors.success},
  tags: {flexDirection: 'row', flexWrap: 'wrap', gap: 6},
  tag: {
    borderRadius: 18,
    paddingHorizontal: 10,
    paddingVertical: 5,
    backgroundColor: colors.surfaceSubtle,
  },
  tagText: {fontSize: 11, color: colors.inkSecondary},
  lastSeen: {fontSize: 11, color: colors.muted, marginTop: 12},
  empty: {fontSize: 13, color: colors.muted},
});

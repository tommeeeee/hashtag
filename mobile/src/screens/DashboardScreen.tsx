import React, {useEffect, useMemo, useState} from 'react';
import {ActivityIndicator, Pressable, StyleSheet, Text, View} from 'react-native';
import {api, Conversation, Interest} from '../lib/api';
import {
  errorText,
  MatchHistoryItem,
  MatchHistoryResponse,
  MatchInsightsResponse,
  personaApi,
  percentage,
} from '../lib/persona';
import {colors, fontFamilies, ui, useBreakpoint} from '../lib/theme';

type Props = {
  userId: string;
  displayName?: string;
  onOpenHistory: () => void;
  onOpenDiscover: () => void;
  onOpenConnections: () => void;
  onOpenChat?: () => void;
};

const DAY_LABELS = ['Mon', 'Tue', 'Wed', 'Thu', 'Fri', 'Sat', 'Sun'];

function greeting() {
  const h = new Date().getHours();
  if (h < 12) return 'Good morning';
  if (h < 18) return 'Good afternoon';
  return 'Good evening';
}

/** Monday-based weekday index (0 = Mon … 6 = Sun). */
function weekdayIndex(date: Date) {
  return (date.getDay() + 6) % 7;
}

function startOfWeek(now = new Date()) {
  const d = new Date(now);
  d.setHours(0, 0, 0, 0);
  d.setDate(d.getDate() - weekdayIndex(d));
  return d;
}

function qualityLabel(score: number) {
  if (score >= 85) return 'EXCELLENT';
  if (score >= 70) return 'STRONG';
  if (score >= 50) return 'PROMISING';
  return 'EARLY DAYS';
}

export default function DashboardScreen({
  userId,
  displayName,
  onOpenHistory,
  onOpenDiscover,
  onOpenConnections,
  onOpenChat,
}: Props) {
  const {isMobile} = useBreakpoint();
  const [insights, setInsights] = useState<MatchInsightsResponse | null>(null);
  const [history, setHistory] = useState<MatchHistoryResponse | null>(null);
  const [conversations, setConversations] = useState<Conversation[]>([]);
  const [interests, setInterests] = useState<Interest[]>([]);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState('');

  useEffect(() => {
    let active = true;
    setLoading(true);
    setError('');
    Promise.allSettled([
      personaApi.insights('en'),
      personaApi.history('en', 100),
      api<{conversations: Conversation[]}>('/v1/conversations'),
      api<{interests: Interest[]}>('/v1/interests'),
    ]).then(([ins, hist, conv, intr]) => {
      if (!active) return;
      if (ins.status === 'fulfilled') setInsights(ins.value);
      if (hist.status === 'fulfilled') setHistory(hist.value);
      if (conv.status === 'fulfilled') setConversations(conv.value.conversations || []);
      if (intr.status === 'fulfilled') setInterests(intr.value.interests || []);
      if (ins.status === 'rejected' && hist.status === 'rejected') {
        setError(errorText(ins.reason));
      }
      setLoading(false);
    });
    return () => {
      active = false;
    };
  }, [userId]);

  const items: MatchHistoryItem[] = history?.items || [];

  // Weekly activity: count of matches per weekday in the current week
  const weekly = useMemo(() => {
    const counts = new Array(7).fill(0);
    const start = startOfWeek().getTime();
    for (const item of items) {
      const t = new Date(item.matched_at);
      if (Number.isNaN(t.getTime()) || t.getTime() < start) continue;
      counts[weekdayIndex(t)] += 1;
    }
    const max = Math.max(1, ...counts);
    const peak = counts.indexOf(Math.max(...counts));
    return {counts, max, peak, total: counts.reduce((a, b) => a + b, 0)};
  }, [items]);

  const matchQuality = useMemo(() => {
    if (!items.length) return null;
    const sum = items.reduce((acc, i) => acc + (i.match_percent || 0), 0);
    return Math.round(sum / items.length);
  }, [items]);

  const pendingIncoming = interests.filter(
    i => i.recipient_id === userId && i.status === 'pending'
  ).length;
  const mutual = conversations.length;
  const unreadMessages = conversations.reduce((a, c) => a + (c.unread_count || 0), 0);
  const peopleMatched = insights?.matched_people ?? weekly.total;
  const impressions = insights?.impression_count ?? 0;

  const recent = items.slice(0, 3);
  const firstName = (displayName || '').trim().split(/\s+/)[0];

  if (loading) {
    return (
      <View style={[ui.card, s.loadingCard]}>
        <ActivityIndicator color={colors.coral} accessibilityLabel="Loading your week" />
        <Text style={s.muted}>Gathering your week at a glance…</Text>
      </View>
    );
  }

  return (
    <View style={s.wrap} testID="dashboard">
      <Text style={s.eyebrow}>YOUR WEEK AT A GLANCE</Text>
      <Text style={s.greeting}>
        {greeting()}
        {firstName ? `,\n${firstName}.` : '.'}
      </Text>

      {!!error && (
        <Text accessibilityRole="alert" style={ui.error}>
          {error}
        </Text>
      )}

      {/* Stat grid: 2 columns on mobile, 4 on wide screens */}
      <View style={s.statGrid}>
        <StatCard
          dark
          icon="✦"
          value={peopleMatched}
          label="People matched"
          caption={insights?.summary ? 'This week' : 'Keep your story fresh'}
          wide={!isMobile}
          onPress={onOpenHistory}
        />
        <StatCard
          icon="♡"
          value={mutual}
          label={'Mutual\nconnections'}
          caption={
            pendingIncoming > 0
              ? `${pendingIncoming} waiting on your reply`
              : 'Both said yes'
          }
          wide={!isMobile}
          onPress={onOpenConnections}
        />
        <StatCard
          icon="→"
          iconTone="sage"
          value={conversations.filter(c => !!c.last_message).length}
          label="Conversations"
          caption={unreadMessages > 0 ? `${unreadMessages} unread messages` : 'All caught up'}
          wide={!isMobile}
          onPress={onOpenChat || onOpenConnections}
        />
        <StatCard
          icon="◉"
          value={impressions}
          label="Candidate impressions"
          caption={
            weekly.total > 0 ? `Most active on ${DAY_LABELS[weekly.peak]}` : 'Quiet week so far'
          }
          wide={!isMobile}
        />
      </View>

      <View style={[s.row, !isMobile && s.rowWide]}>
        {/* Weekly activity */}
        <View style={[ui.card, s.panel, !isMobile && s.panelHalf]}>
          <View style={s.panelHeader}>
            <Text style={s.panelEyebrow}>WEEKLY ACTIVITY</Text>
            {weekly.total > 0 && (
              <View style={s.trendPill}>
                <Text style={s.trendText}>↑ {weekly.total} this week</Text>
              </View>
            )}
          </View>
          <Text style={s.panelTitle}>
            {weekly.total > 0 ? 'Your profile is getting noticed.' : 'A calm start to the week.'}
          </Text>
          <View style={s.bars}>
            {weekly.counts.map((count, idx) => {
              const pct = count / weekly.max;
              const isPeak = idx === weekly.peak && count > 0;
              return (
                <View key={DAY_LABELS[idx]} style={s.barCol}>
                  <View style={s.barTrack}>
                    <View
                      style={[
                        s.barFill,
                        {height: `${Math.max(18, pct * 100)}%`},
                        isPeak && s.barFillPeak,
                      ]}
                    />
                  </View>
                  <Text style={s.barLabel}>{DAY_LABELS[idx]}</Text>
                </View>
              );
            })}
          </View>
        </View>

        {/* Match quality ring */}
        <View style={[ui.card, s.panel, s.qualityPanel, !isMobile && s.panelHalf]}>
          <Text style={[s.panelEyebrow, s.selfStart]}>MATCH QUALITY</Text>
          <View style={s.ringOuter}>
            <View style={s.ringInner}>
              <Text style={s.ringValue}>{matchQuality == null ? '—' : percentage(matchQuality)}</Text>
              <Text style={s.ringCaption}>
                {matchQuality == null ? 'NO DATA YET' : qualityLabel(matchQuality)}
              </Text>
            </View>
          </View>
          <Text style={s.qualityText}>
            {matchQuality == null
              ? 'Run a search to see how well your matches align with your values.'
              : `Average two-way alignment across your ${items.length} saved ${
                  items.length === 1 ? 'match' : 'matches'
                }.`}
          </Text>
          <Pressable
            accessibilityRole="button"
            accessibilityLabel="View match history"
            onPress={onOpenHistory}
            style={s.linkRow}
          >
            <Text style={s.linkText}>View match history</Text>
            <Text style={s.linkChevron}>›</Text>
          </Pressable>
        </View>
      </View>

      {/* Recent activity */}
      <View style={[ui.card, s.panel]}>
        <View style={s.panelHeader}>
          <Text style={s.panelEyebrow}>RECENT ACTIVITY</Text>
          <Pressable accessibilityRole="button" accessibilityLabel="See all" onPress={onOpenHistory}>
            <Text style={s.seeAll}>See all</Text>
          </Pressable>
        </View>
        <Text style={s.panelTitle}>Little moments,{'\n'}meaningful progress.</Text>

        {recent.length === 0 ? (
          <Pressable
            accessibilityRole="button"
            accessibilityLabel="Start discovering"
            onPress={onOpenDiscover}
            style={s.activityRow}
          >
            <View style={[s.activityAvatar, s.activityAvatarBlush]}>
              <Text style={s.activitySpark}>✦</Text>
            </View>
            <View style={s.activityBody}>
              <Text style={s.activityTitle}>Your first introduction is waiting</Text>
              <Text style={s.activityMeta}>Tell us who you’re looking for to get started.</Text>
            </View>
          </Pressable>
        ) : (
          recent.map(item => {
            const name = item.profile?.display_name || item.candidate_id.slice(0, 8);
            return (
              <Pressable
                key={item.id}
                accessibilityRole="button"
                accessibilityLabel={`Open match ${name}`}
                onPress={onOpenHistory}
                style={s.activityRow}
              >
                <View style={s.activityAvatar}>
                  <Text style={s.activityLetter}>{Array.from(name)[0]?.toUpperCase() || '✦'}</Text>
                </View>
                <View style={s.activityBody}>
                  <Text style={s.activityTitle}>You matched with {name}</Text>
                  <Text style={s.activityMeta}>
                    {percentage(item.match_percent)} alignment · {item.tier}
                  </Text>
                </View>
                <View style={s.chevronCircle}>
                  <Text style={s.linkChevron}>›</Text>
                </View>
              </Pressable>
            );
          })
        )}

        {weekly.total > 0 && (
          <View style={s.activityRow}>
            <View style={[s.activityAvatar, s.activityAvatarBlush]}>
              <Text style={s.activitySpark}>✦</Text>
            </View>
            <View style={s.activityBody}>
              <Text style={s.activityTitle}>Your profile had a strong week</Text>
              <Text style={s.activityMeta}>
                {weekly.total} new {weekly.total === 1 ? 'match' : 'matches'} since Monday.
              </Text>
            </View>
          </View>
        )}
      </View>
    </View>
  );
}

function StatCard({
  icon,
  value,
  label,
  caption,
  dark = false,
  wide = false,
  iconTone,
  onPress,
}: {
  icon: string;
  value: number;
  label: string;
  caption: string;
  dark?: boolean;
  wide?: boolean;
  iconTone?: 'sage';
  onPress?: () => void;
}) {
  return (
    <Pressable
      accessibilityRole={onPress ? 'button' : undefined}
      accessibilityLabel={`${value} ${label.replace('\n', ' ')}`}
      disabled={!onPress}
      onPress={onPress}
      style={({pressed}) => [
        s.statCard,
        wide && s.statCardWide,
        dark && s.statCardDark,
        pressed && {opacity: 0.9},
      ]}
    >
      <View
        style={[
          s.statIcon,
          dark && s.statIconDark,
          iconTone === 'sage' && s.statIconSage,
        ]}
      >
        <Text style={[s.statIconText, dark && s.statIconTextDark]}>{icon}</Text>
      </View>
      <Text style={[s.statValue, dark && s.textOnDark]}>{value}</Text>
      <Text style={[s.statLabel, dark && s.textOnDark]}>{label}</Text>
      <Text style={[s.statCaption, dark && s.captionOnDark]}>{caption}</Text>
    </Pressable>
  );
}

const s = StyleSheet.create({
  wrap: {width: '100%', maxWidth: 880, alignSelf: 'center'},
  loadingCard: {alignItems: 'center', paddingVertical: 40, gap: 12},
  muted: {fontSize: 13, color: colors.muted},
  eyebrow: {
    fontSize: 11,
    letterSpacing: 1.8,
    fontWeight: '600',
    color: colors.muted,
    marginBottom: 10,
  },
  greeting: {
    fontFamily: fontFamilies.serif,
    fontSize: 40,
    lineHeight: 46,
    letterSpacing: -0.8,
    fontWeight: '500',
    color: colors.ink,
    marginBottom: 22,
  },
  statGrid: {
    flexDirection: 'row',
    flexWrap: 'wrap',
    gap: 12,
    marginBottom: 16,
  },
  statCard: {
    flexBasis: '47%',
    flexGrow: 1,
    minHeight: 150,
    backgroundColor: colors.surface,
    borderWidth: 1,
    borderColor: colors.line,
    borderRadius: 22,
    padding: 16,
  },
  statCardWide: {flexBasis: '22%'},
  statCardDark: {backgroundColor: colors.primary, borderColor: colors.primary},
  statIcon: {
    width: 30,
    height: 30,
    borderRadius: 15,
    backgroundColor: colors.coralTint,
    alignItems: 'center',
    justifyContent: 'center',
    marginBottom: 22,
  },
  statIconDark: {backgroundColor: colors.coralSoft},
  statIconSage: {backgroundColor: '#E5EFE3'},
  statIconText: {fontSize: 13, color: colors.coralText},
  statIconTextDark: {color: colors.coralText},
  statValue: {
    fontFamily: fontFamilies.serif,
    fontSize: 32,
    lineHeight: 36,
    fontWeight: '500',
    color: colors.ink,
  },
  statLabel: {fontSize: 12, lineHeight: 16, color: colors.ink, marginTop: 4},
  statCaption: {fontSize: 10, color: colors.muted, marginTop: 'auto', paddingTop: 10},
  textOnDark: {color: colors.white},
  captionOnDark: {color: 'rgba(255,255,255,0.6)'},
  row: {gap: 16},
  rowWide: {flexDirection: 'row', alignItems: 'stretch'},
  panel: {borderRadius: 24, padding: 22, marginBottom: 16},
  panelHalf: {flex: 1},
  panelHeader: {
    flexDirection: 'row',
    justifyContent: 'space-between',
    alignItems: 'center',
    marginBottom: 8,
  },
  panelEyebrow: {fontSize: 10, letterSpacing: 1.6, fontWeight: '600', color: colors.muted},
  selfStart: {alignSelf: 'flex-start', marginBottom: 16},
  panelTitle: {
    fontFamily: fontFamilies.serif,
    fontSize: 24,
    lineHeight: 31,
    fontWeight: '500',
    color: colors.ink,
    marginBottom: 18,
  },
  trendPill: {
    backgroundColor: '#E5EFE3',
    borderRadius: 999,
    paddingHorizontal: 9,
    paddingVertical: 3,
  },
  trendText: {fontSize: 10, fontWeight: '600', color: colors.success},
  bars: {flexDirection: 'row', gap: 8, height: 110, alignItems: 'flex-end'},
  barCol: {flex: 1, alignItems: 'center', gap: 6, height: '100%'},
  barTrack: {
    flex: 1,
    width: '100%',
    backgroundColor: colors.surfaceSubtle,
    borderRadius: 6,
    justifyContent: 'flex-end',
    overflow: 'hidden',
  },
  barFill: {width: '100%', backgroundColor: '#DCD3C7', borderRadius: 6},
  barFillPeak: {backgroundColor: colors.coral},
  barLabel: {fontSize: 9, color: colors.muted},
  qualityPanel: {alignItems: 'center'},
  ringOuter: {
    width: 128,
    height: 128,
    borderRadius: 64,
    borderWidth: 6,
    borderColor: colors.coral,
    alignItems: 'center',
    justifyContent: 'center',
    marginBottom: 14,
  },
  ringInner: {alignItems: 'center'},
  ringValue: {
    fontFamily: fontFamilies.serif,
    fontSize: 30,
    fontWeight: '500',
    color: colors.ink,
  },
  ringCaption: {fontSize: 8, letterSpacing: 1.2, color: colors.muted, marginTop: 2},
  qualityText: {
    fontSize: 12,
    lineHeight: 18,
    color: colors.inkSecondary,
    textAlign: 'center',
    maxWidth: 260,
  },
  linkRow: {flexDirection: 'row', alignItems: 'center', gap: 6, marginTop: 12, paddingVertical: 6},
  linkText: {fontSize: 12, fontWeight: '500', color: colors.ink},
  linkChevron: {fontSize: 16, color: colors.ink},
  seeAll: {fontSize: 12, color: colors.inkSecondary},
  activityRow: {
    flexDirection: 'row',
    alignItems: 'center',
    gap: 12,
    paddingVertical: 14,
    borderTopWidth: 1,
    borderTopColor: colors.lineSoft,
    minHeight: 44,
  },
  activityAvatar: {
    width: 40,
    height: 40,
    borderRadius: 20,
    backgroundColor: '#C59B8C',
    alignItems: 'center',
    justifyContent: 'center',
  },
  activityAvatarBlush: {backgroundColor: colors.coralTint},
  activityLetter: {fontFamily: fontFamilies.serif, fontSize: 17, color: colors.white},
  activitySpark: {fontSize: 14, color: colors.coralText},
  activityBody: {flex: 1, minWidth: 0},
  activityTitle: {fontSize: 13, fontWeight: '600', color: colors.ink},
  activityMeta: {fontSize: 11, color: colors.muted, marginTop: 2},
  chevronCircle: {
    width: 32,
    height: 32,
    borderRadius: 16,
    borderWidth: 1,
    borderColor: colors.line,
    alignItems: 'center',
    justifyContent: 'center',
  },
});

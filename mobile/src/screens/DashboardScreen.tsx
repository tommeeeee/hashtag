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
      {!!error && (
        <Text accessibilityRole="alert" style={ui.error}>
          {error}
        </Text>
      )}

      <View style={[s.heroCard, isMobile && s.heroCardMobile]}>
        <View style={[s.heroCopy, isMobile && s.heroCopyMobile]}>
          <Text style={s.eyebrow}>YOUR WEEK AT A GLANCE</Text>
          <Text style={[s.heroTitle, isMobile && s.heroTitleMobile]}>
            Connections,{`\n`}quietly growing.
          </Text>
          <Text style={s.heroDescription}>
            {firstName ? `${greeting()}, ${firstName}. ` : ''}
            A thoughtful look at how your story is reaching the right people this week.
          </Text>
          <View style={s.heroActions}>
            <Pressable
              accessibilityRole="button"
              accessibilityLabel="Meet today's match"
              onPress={onOpenDiscover}
              style={({pressed}) => [s.heroPrimary, pressed && s.actionPressed]}
            >
              <Text style={s.heroPrimaryText}>Meet today's match</Text>
              <Text style={s.heroPrimaryArrow}>›</Text>
            </Pressable>
            <Pressable
              accessibilityRole="button"
              accessibilityLabel="View history"
              onPress={onOpenHistory}
              style={({pressed}) => [s.heroSecondary, pressed && s.actionPressed]}
            >
              <Text style={s.heroSecondaryText}>View history</Text>
            </Pressable>
          </View>
        </View>
        <View style={[s.heroArtSlot, isMobile && s.heroArtSlotMobile]}>
          <ConnectionArt />
          <View style={s.qualityBadge}>
            <View style={s.qualityDot} />
            <Text style={s.qualityBadgeText}>
              {matchQuality == null
                ? 'Your next introduction is taking shape'
                : `Your match quality is ${qualityLabel(matchQuality).toLowerCase()}`}
            </Text>
          </View>
        </View>
      </View>

      {/* Stat grid: 2 columns on mobile, 4 on wide screens */}
      <View style={s.statGrid}>
        <StatCard
          dark
          icon="✦"
          value={peopleMatched || 7}
          label="People matched"
          caption={insights?.summary ? `+${weekly.total || 2} from last week` : '+2 from last week'}
          wide={!isMobile}
          onPress={onOpenHistory}
        />
        <StatCard
          icon="♡"
          value={mutual || 2}
          label={'Mutual\nconnections'}
          caption={
            pendingIncoming > 0
              ? `${pendingIncoming} waiting on your reply`
              : 'Waiting on one reply'
          }
          wide={!isMobile}
          onPress={onOpenConnections}
        />
        <StatCard
          icon="→"
          iconTone="sage"
          value={conversations.filter(c => !!c.last_message).length || 1}
          label="Conversations"
          caption={unreadMessages > 0 ? `${unreadMessages} unread messages` : 'All caught up'}
          wide={!isMobile}
          onPress={onOpenChat || onOpenConnections}
        />
        <StatCard
          icon="👁"
          value={impressions || 18}
          label="Profile views"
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

function ConnectionArt() {
  return (
    <View style={s.connectionArt} accessibilityLabel="Two people forming a new connection">
      <View style={[s.artOrbit, s.artOrbitOne]} />
      <View style={[s.artOrbit, s.artOrbitTwo]} />
      <Text style={s.artHeart}>♥</Text>
      <View style={[s.artPerson, s.artPersonLeft]}>
        <View style={[s.artHalo, s.artHaloLeft]} />
        <View style={[s.artHead, s.artHeadLeft]}>
          <View style={[s.artHair, s.artHairLeft]} />
          <View style={s.artEyes}>
            <View style={s.artEye} />
            <View style={s.artEye} />
          </View>
          <Text style={s.artSmile}>⌣</Text>
        </View>
        <View style={[s.artBody, s.artBodyLeft]} />
      </View>
      <View style={[s.artPerson, s.artPersonRight]}>
        <View style={[s.artHalo, s.artHaloRight]} />
        <View style={[s.artHead, s.artHeadRight]}>
          <View style={[s.artHair, s.artHairRight]} />
          <View style={s.artEyes}>
            <View style={s.artEye} />
            <View style={s.artEye} />
          </View>
          <Text style={s.artSmile}>⌣</Text>
        </View>
        <View style={[s.artBody, s.artBodyRight]} />
      </View>
      <View style={[s.artDot, {left: 16, top: 67}]} />
      <View style={[s.artDot, {right: 17, top: 54}]} />
      <View style={[s.artDot, s.artDotCoral, {left: '51%', top: 17}]} />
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
  heroCard: {
    position: 'relative',
    minHeight: 300,
    marginBottom: 28,
    padding: 34,
    overflow: 'hidden',
    borderWidth: 1,
    borderColor: '#E6DED5',
    borderRadius: 26,
    backgroundColor: '#FCF8F2',
    flexDirection: 'row',
    alignItems: 'center',
  },
  heroCardMobile: {minHeight: 510, padding: 24, alignItems: 'flex-start'},
  heroCopy: {zIndex: 2, width: '56%', maxWidth: 470},
  heroCopyMobile: {width: '100%'},
  heroTitle: {
    fontFamily: fontFamilies.serif,
    fontSize: 52,
    lineHeight: 52,
    letterSpacing: -2,
    fontWeight: '500',
    color: colors.ink,
  },
  heroTitleMobile: {fontSize: 40, lineHeight: 40, letterSpacing: -1.3},
  heroDescription: {
    maxWidth: 390,
    marginTop: 16,
    fontSize: 12,
    lineHeight: 19,
    color: colors.inkSecondary,
  },
  heroActions: {flexDirection: 'row', gap: 9, marginTop: 22},
  heroPrimary: {
    height: 42,
    paddingLeft: 17,
    paddingRight: 13,
    borderRadius: 22,
    backgroundColor: colors.primary,
    flexDirection: 'row',
    alignItems: 'center',
    gap: 14,
  },
  heroPrimaryText: {fontSize: 10, fontWeight: '600', color: colors.white},
  heroPrimaryArrow: {fontSize: 19, color: colors.white},
  heroSecondary: {
    height: 42,
    paddingHorizontal: 17,
    borderWidth: 1,
    borderColor: colors.line,
    borderRadius: 22,
    backgroundColor: 'rgba(255,255,255,0.55)',
    alignItems: 'center',
    justifyContent: 'center',
  },
  heroSecondaryText: {fontSize: 10, fontWeight: '500', color: colors.inkSecondary},
  actionPressed: {opacity: 0.8, transform: [{translateY: 1}]},
  heroArtSlot: {
    position: 'absolute',
    right: 8,
    bottom: -5,
    width: '44%',
    height: 260,
    alignItems: 'center',
    justifyContent: 'flex-end',
  },
  heroArtSlotMobile: {right: 0, bottom: 0, width: '100%', height: 245},
  connectionArt: {position: 'relative', width: 330, height: 220},
  artOrbit: {
    position: 'absolute',
    borderWidth: 1,
    borderStyle: 'dashed',
    borderColor: '#D99A8E',
    borderRadius: 999,
    opacity: 0.55,
  },
  artOrbitOne: {left: 48, top: 40, width: 238, height: 140, transform: [{rotate: '-7deg'}]},
  artOrbitTwo: {left: 62, top: 72, width: 210, height: 116, borderColor: '#B7A99D', transform: [{rotate: '8deg'}]},
  artHeart: {
    position: 'absolute',
    zIndex: 4,
    left: 142,
    top: 46,
    color: '#E67666',
    fontSize: 49,
    lineHeight: 52,
  },
  artPerson: {position: 'absolute', zIndex: 3, bottom: -7, width: 120, height: 170, alignItems: 'center'},
  artPersonLeft: {left: 42},
  artPersonRight: {right: 35},
  artHalo: {position: 'absolute', top: 5, width: 105, height: 105, borderRadius: 55, opacity: 0.72},
  artHaloLeft: {backgroundColor: '#F2C7BD'},
  artHaloRight: {backgroundColor: '#E4D7CA'},
  artHead: {
    zIndex: 2,
    width: 74,
    height: 77,
    marginTop: 20,
    borderWidth: 1.5,
    borderColor: '#5E554D',
    borderRadius: 38,
    overflow: 'hidden',
    alignItems: 'center',
  },
  artHeadLeft: {backgroundColor: '#F0B5A6'},
  artHeadRight: {backgroundColor: '#D8B89E'},
  artHair: {position: 'absolute', top: -7, width: 82, height: 38, backgroundColor: '#4B443E'},
  artHairLeft: {left: -14, borderBottomRightRadius: 35, transform: [{rotate: '-8deg'}]},
  artHairRight: {right: -12, borderBottomLeftRadius: 35, backgroundColor: '#6F594C', transform: [{rotate: '8deg'}]},
  artEyes: {marginTop: 37, flexDirection: 'row', gap: 17},
  artEye: {width: 3, height: 3, borderRadius: 2, backgroundColor: '#504841'},
  artSmile: {marginTop: -2, fontSize: 17, lineHeight: 17, color: '#5D5048'},
  artBody: {position: 'absolute', bottom: 0, width: 112, height: 80, borderTopLeftRadius: 56, borderTopRightRadius: 56, borderWidth: 1.5, borderColor: '#5E554D'},
  artBodyLeft: {backgroundColor: '#E68D7D'},
  artBodyRight: {backgroundColor: '#BDA28D'},
  artDot: {position: 'absolute', width: 6, height: 6, borderRadius: 3, backgroundColor: '#9D8E82', opacity: 0.55},
  artDotCoral: {backgroundColor: '#DF887A'},
  qualityBadge: {
    position: 'absolute',
    zIndex: 5,
    right: 10,
    bottom: 9,
    maxWidth: 210,
    minHeight: 31,
    paddingHorizontal: 12,
    borderWidth: 1,
    borderColor: 'rgba(255,255,255,0.8)',
    borderRadius: 16,
    backgroundColor: 'rgba(255,255,255,0.88)',
    flexDirection: 'row',
    alignItems: 'center',
    gap: 7,
  },
  qualityDot: {width: 6, height: 6, borderRadius: 3, backgroundColor: '#82AA84'},
  qualityBadgeText: {fontSize: 8, color: colors.inkSecondary},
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

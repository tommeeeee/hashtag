import React, {memo} from 'react';
import {ActivityIndicator, Pressable, StyleSheet, Text, View} from 'react-native';
import {Interest} from '../lib/api';
import {refreshInbox, respondToInterest, useRealtime, wsStatusLabel} from '../lib/realtime';
import {colors, ui} from '../lib/theme';

function InterestRow({
  interest,
  updating,
  disabled,
  onRespond,
}: {
  interest: Interest;
  updating: boolean;
  disabled: boolean;
  onRespond: (id: string, accept: boolean) => void;
}) {
  const profile = interest.sender_profile;
  return (
    <View style={s.notice}>
      <Text style={ui.text}>{profile?.display_name || 'A new person'} noticed you.</Text>
      {profile && (
        <Text style={[ui.text, s.interestDetails]}>
          {profile.occupation} · {profile.country}{'\n'}{profile.hobbies.join(' · ')}
        </Text>
      )}
      <Text style={s.hint}>Accept to open a private conversation in Chat.</Text>
      <View style={ui.row}>
        <Pressable
          accessibilityRole="button"
          accessibilityLabel={`Accept interest ${interest.id}`}
          testID={`accept-${interest.id}`}
          disabled={disabled}
          style={[ui.button, s.compact, disabled && s.disabled]}
          onPress={() => onRespond(interest.id, true)}
        >
          <Text style={ui.buttonText}>{updating ? 'Updating…' : 'Accept'}</Text>
        </Pressable>
        <Pressable
          accessibilityRole="button"
          accessibilityLabel={`Decline interest ${interest.id}`}
          disabled={disabled}
          style={[s.outline, s.compact]}
          onPress={() => onRespond(interest.id, false)}
        >
          <Text style={s.link}>Decline</Text>
        </Pressable>
      </View>
    </View>
  );
}

const MemoInterestRow = memo(InterestRow);

export default function SocialScreen({userId}: {userId: string}) {
  const {interests, loading, error, action, wsStatus} = useRealtime();
  const incoming = interests.filter(i => i.recipient_id === userId && i.status === 'pending');
  const outgoing = interests.filter(i => i.sender_id === userId && i.status === 'pending');

  return (
    <View>
      <View style={s.headerBlock}>
        <Text style={ui.title}>A connection starts with two yeses.</Text>
        <Text style={[ui.subtitle, {marginBottom: 14}]}>
          Review interest here. Your conversations are in Chat.
        </Text>
        <View style={s.toolbarRow}>
          <View style={s.wsBadge}>
            <View style={[s.statusDot, wsStatus === 'connected' ? s.dotConnected : s.dotReconnecting]} />
            <Text style={s.wsStatusText}>{wsStatusLabel(wsStatus)}</Text>
          </View>
          <Pressable
            accessibilityRole="button"
            accessibilityLabel="Refresh"
            style={s.outline}
            onPress={() => void refreshInbox()}
          >
            <Text style={s.link}>Refresh</Text>
          </Pressable>
        </View>
      </View>

      {!!error && <Text accessibilityRole="alert" style={ui.error}>{error}</Text>}
      {loading && <ActivityIndicator accessibilityLabel="Loading connections" color={colors.primary} />}

      <View style={ui.card}>
        <View style={s.cardHeaderRow}>
          <Text style={s.section}>Interested in you</Text>
          <View style={s.countPill}>
            <Text style={s.countPillText}>{incoming.length}</Text>
          </View>
        </View>
        {!incoming.length && !loading && (
          <Text style={[ui.text, s.emptyText]}>No pending interest yet.</Text>
        )}
        {incoming.map(i => (
          <MemoInterestRow
            key={i.id}
            interest={i}
            updating={action === i.id}
            disabled={!!action}
            onRespond={(id, accept) => void respondToInterest(id, accept)}
          />
        ))}
        {outgoing.length > 0 && (
          <Text style={s.hint}>
            {outgoing.length} notice{outgoing.length === 1 ? '' : 's'} sent · waiting for their response.
          </Text>
        )}
      </View>
    </View>
  );
}

const s = StyleSheet.create({
  headerBlock: {marginBottom: 18},
  toolbarRow: {
    flexDirection: 'row',
    justifyContent: 'space-between',
    alignItems: 'center',
    flexWrap: 'wrap',
    gap: 10,
  },
  wsBadge: {
    flexDirection: 'row',
    alignItems: 'center',
    backgroundColor: colors.surfaceSubtle,
    borderWidth: 1,
    borderColor: colors.line,
    borderRadius: 999,
    paddingVertical: 5,
    paddingHorizontal: 11,
  },
  statusDot: {width: 7, height: 7, borderRadius: 4, marginRight: 6},
  dotConnected: {backgroundColor: colors.turf},
  dotReconnecting: {backgroundColor: colors.gold},
  wsStatusText: {fontSize: 11, fontWeight: '400', color: colors.muted},
  cardHeaderRow: {
    flexDirection: 'row',
    justifyContent: 'space-between',
    alignItems: 'center',
    marginBottom: 8,
  },
  countPill: {
    backgroundColor: colors.surfaceSubtle,
    borderWidth: 1,
    borderColor: colors.line,
    borderRadius: 999,
    paddingVertical: 2,
    paddingHorizontal: 9,
  },
  countPillText: {fontSize: 11, fontWeight: '600', color: colors.inkSecondary},
  emptyText: {color: colors.inkSecondary, fontSize: 14},
  section: {fontSize: 17, fontWeight: '600', color: colors.ink},
  hint: {
    fontSize: 12,
    lineHeight: 19,
    color: colors.muted,
    marginBottom: 10,
    marginTop: 4,
  },
  outline: {
    borderColor: colors.line,
    borderWidth: 1,
    paddingVertical: 9,
    paddingHorizontal: 15,
    borderRadius: 999,
    backgroundColor: colors.surface,
  },
  link: {fontSize: 13, color: colors.ink, fontWeight: '500'},
  notice: {borderTopWidth: 1, borderColor: colors.line, paddingVertical: 14},
  interestDetails: {color: colors.inkSecondary, fontSize: 13, marginTop: 2, lineHeight: 21},
  compact: {marginTop: 5, justifyContent: 'center'},
  disabled: {opacity: 0.45},
});

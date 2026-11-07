import PhotoGallery from '../components/PhotoGallery';
import React, {memo, useCallback, useEffect, useState} from 'react';
import {ActivityIndicator, Pressable, StyleSheet, Text, TextInput, View} from 'react-native';
import {api} from '../lib/api';
import {
  attributeLabel,
  errorText,
  isMissingPersona,
  PersonaMatch,
  PersonaMatchResponse,
  personaApi,
  percentage,
  ScoreComponent,
} from '../lib/persona';
import {colors, ui} from '../lib/theme';

type Props = {userId: string; onEdit: () => void};

const probingSuggestions = [
  '🐾 Someone who loves cats',
  '☕ Someone who enjoys cafés',
  '🚭 Only non-smokers',
  '🎨 Someone who loves art and music',
];

export default function PersonaMatchesScreen({userId, onEdit}: Props) {
  const [response, setResponse] = useState<PersonaMatchResponse | null>(null);
  const [partnerPrompt, setPartnerPrompt] = useState('');
  const [conversationalInput, setConversationalInput] = useState('');
  const [isRefining, setIsRefining] = useState(false);
  const [loading, setLoading] = useState(true);
  const [searching, setSearching] = useState(false);
  const [error, setError] = useState('');
  const [missing, setMissing] = useState(false);
  const [showMethod, setShowMethod] = useState(false);
  const [reload, setReload] = useState(0);

  useEffect(() => {
    let active = true;
    setLoading(true);
    setError('');
    setMissing(false);
    setResponse(null);

    // Fetch saved persona for conversation context
    personaApi
      .get()
      .then(saved => {
        if (!active) return;
        setPartnerPrompt(saved.partner_prompt || '');
      })
      .catch(() => {});

    // Fetch reciprocal matches
    personaApi
      .matches()
      .then(result => {
        if (active) setResponse(result);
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
  }, [userId, reload]);

  const refresh = useCallback(() => setReload(value => value + 1), []);

  // Conversational Search refinement (Prompt 2 Headline Feature)
  async function handleConversationalRefine(newCriteriaText?: string) {
    const textToAdd = (newCriteriaText || conversationalInput).trim();
    if (!textToAdd) return;

    setSearching(true);
    setError('');
    try {
      // This is a query, not a profile edit. Keep the confirmed identity immutable.
      const newMatches = await personaApi.matches(textToAdd);
      setPartnerPrompt(textToAdd);
      setConversationalInput('');
      setIsRefining(false);
      setResponse(newMatches);
    } catch (e) {
      setError(errorText(e));
    } finally {
      setSearching(false);
    }
  }

  return (
    <View style={s.wrap}>
      {/* Screen Header */}
      <View style={s.header}>
        <View style={s.headerText}>
          <Text style={s.eyebrow}>CONVERSATIONAL SEARCH · PROMPT 2</Text>
          <Text style={s.heading}>Find people who relate to you</Text>
          <Text style={ui.subtitle}>
            Tell the AI who you want to meet. We extract your criteria and compare them with the other person's identity.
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

      {/* Conversational Search Box (Prompt 2 Feature) */}
      <View style={[ui.card, s.chatCard]}>
        <View style={s.chatHeaderRow}>
          <Text style={s.chatIcon}>💬</Text>
          <View style={s.chatTitleCol}>
            <Text style={s.chatTitle}>Tell the AI who you want to meet</Text>
            <Text style={s.chatSubtitle}>
              Describe your search for this time. Your saved identity stays unchanged.
            </Text>
          </View>
        </View>

        {!!partnerPrompt && (
          <View style={s.currentCriteriaBox}>
            <Text style={s.currentCriteriaLabel}>Currently looking for:</Text>
            <Text style={s.currentCriteriaText} numberOfLines={2}>
              {partnerPrompt}
            </Text>
          </View>
        )}

        {/* AI probing prompt chips */}
        <View style={s.probingWrap}>
          {probingSuggestions.map(suggestion => (
            <Pressable
              key={suggestion}
              accessibilityRole="button"
              accessibilityLabel={suggestion}
              disabled={searching}
              style={s.probingChip}
              onPress={() => {
                setConversationalInput(prev => (prev ? `${prev} ${suggestion}` : suggestion));
                setIsRefining(true);
              }}
            >
              <Text style={s.probingChipText}>{suggestion}</Text>
            </Pressable>
          ))}
        </View>

        {/* Input Bar */}
        <View style={s.inputRow}>
          <TextInput
            accessibilityLabel="Conversational partner search"
            testID="conversational-partner-input"
            style={[ui.input, s.chatInput]}
            placeholder="e.g. someone who loves camping, doesn't drink, and has pets..."
            placeholderTextColor={colors.muted}
            value={conversationalInput}
            onChangeText={setConversationalInput}
            editable={!searching}
            onSubmitEditing={() => void handleConversationalRefine()}
          />
          <Pressable
            accessibilityRole="button"
            accessibilityLabel="Send search refinement"
            disabled={searching || !conversationalInput.trim()}
            style={[
              ui.button,
              s.chatSendBtn,
              (searching || !conversationalInput.trim()) && s.disabled,
            ]}
            onPress={() => void handleConversationalRefine()}
          >
            {searching ? (
              <ActivityIndicator color={colors.white} />
            ) : (
              <Text style={ui.buttonText}>Search ✦</Text>
            )}
          </Pressable>
        </View>
      </View>

      {/* Matching Score Explanation Method Card */}
      {!!response && (
        <View style={s.methodCard}>
          <Text style={s.methodTitle}>
            {response.score_label || 'Two-way alignment score (RECON Reciprocal)'}
          </Text>
          <Text style={s.methodText}>
            We measure alignment between the nodes both people described — not the probability of a relationship succeeding.
          </Text>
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

      {/* Loading Indicator */}
      {loading && (
        <View style={ui.card}>
          <ActivityIndicator accessibilityLabel="Finding people who relate" color={colors.primary} />
          <Text accessibilityLiveRegion="polite" style={s.loading}>
            Matching your preference nodes with other people using RAG Reciprocal…
          </Text>
        </View>
      )}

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
            <Text style={ui.buttonText}>{missing ? 'Tell your story →' : 'Try searching again'}</Text>
          </Pressable>
        </View>
      )}

      {/* Candidate Matches */}
      {!!response && (
        <>
          {/* Primary Matches Section */}
          <View style={s.sectionHeading}>
            <View>
              <Text style={s.sectionTitle}>Aligned with you</Text>
              <Text style={s.sectionHint}>
                From {response.thresholds.primary}% · meets the required criteria on both sides
              </Text>
            </View>
            <Text style={s.count}>{response.matches.length} {response.matches.length === 1 ? 'person' : 'people'}</Text>
          </View>

          {!response.matches.length && (
            <View style={ui.card}>
              <Text style={s.emptyTitle}>No one has reached the threshold yet</Text>
              <Text style={s.methodText}>
                We never lower your hard requirements on your behalf. Add more context to the AI chat above
                to adjust your perspective or broaden the search.
              </Text>
            </View>
          )}

          {response.matches.map(match => (
            <MatchCard key={match.profile.id} match={match} />
          ))}

          {/* "You Might Also Like" Section */}
          <View style={[s.sectionHeading, s.alsoHeading]}>
            <View style={s.headerText}>
              <Text style={s.sectionTitle}>You might also like</Text>
              <Text style={s.sectionHint}>
                From {response.thresholds.also_like}% · something connects you even if the overall score is lower
              </Text>
            </View>
            <Text style={s.count}>{response.also_like.length} {response.also_like.length === 1 ? 'person' : 'people'}</Text>
          </View>

          <Text style={s.alsoNote}>
            Room for difference, while still honoring both people's Dealbreaker criteria.
          </Text>

          {!response.also_like.length && (
            <View style={[ui.card, s.alsoEmpty]}>
              <Text style={s.methodText}>
                No one is in this score range yet. We'll show people here when they meet the criteria and share a connection with you.
              </Text>
            </View>
          )}

          {response.also_like.map(match => (
            <MatchCard key={match.profile.id} match={match} alsoLike />
          ))}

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

const MatchCard = memo(function MatchCard({match, alsoLike = false}: {match: PersonaMatch; alsoLike?: boolean}) {
  const [expanded, setExpanded] = useState(false);
  const [sending, setSending] = useState(false);
  const [sent, setSent] = useState(false);
  const [error, setError] = useState('');

  const profile = match.profile;
  const name = profile.display_name || 'Someone with an interesting story';
  const coverage = percentage(match.coverage * 100);
  const facts = [profile.occupation, profile.education, profile.country].filter(Boolean).join(' · ');

  async function sendInterest() {
    setSending(true);
    setError('');
    try {
      await api('/v1/interests', 'POST', {recipient_id: profile.id});
      setSent(true);
    } catch (e) {
      setError(errorText(e));
    } finally {
      setSending(false);
    }
  }

  return (
    <View testID={`persona-match-${profile.id}`} style={[ui.card, alsoLike && s.alsoCard]}>
      <PhotoGallery profileId={profile.id} name={name} />
      {/* Top Header Row */}
      <View style={s.cardHeader}>
        <View style={s.identity}>
          <View style={[s.avatar, alsoLike && s.alsoAvatar]}>
            <Text style={s.avatarLetter}>{Array.from(name)[0]?.toUpperCase() || '✦'}</Text>
          </View>
          <View style={s.identityText}>
            <Text style={s.name}>{name}</Text>
            {!!facts && <Text style={s.profileFacts}>{facts}</Text>}
          </View>
        </View>

        <View style={s.scoreBadge}>
          <Text
            accessibilityLabel={`Match score ${percentage(match.match_percent)}`}
            style={s.score}
          >
            {percentage(match.match_percent)}
          </Text>
          <Text style={s.scoreCaption}>Alignment</Text>
        </View>
      </View>

      {/* Match Reason Summary */}
      <Text style={s.reason}>{match.reason}</Text>

      {/* Extracted Trait Tags */}
      {!!profile.traits?.length && (
        <View style={s.tags}>
          {profile.traits.slice(0, 8).map((trait, index) => (
            <View key={`${trait}-${index}`} style={s.tag}>
              <Text style={s.tagText}>{trait}</Text>
            </View>
          ))}
        </View>
      )}

      {/* Two-Way Fit Breakdown */}
      <View style={s.directions}>
        <View style={s.direction}>
          <Text style={s.directionLabel}>They match what you're looking for</Text>
          <Text style={s.directionValue}>{percentage(match.forward_percent)}</Text>
        </View>
        <View style={s.direction}>
          <Text style={s.directionLabel}>You match what they're looking for</Text>
          <Text style={s.directionValue}>{match.reverse_percent == null ? 'Unknown' : percentage(match.reverse_percent)}</Text>
        </View>
      </View>

      {/* Coverage & Expand Details Toggle */}
      <View style={s.coverage}>
        <Text style={s.coverageText}>Comparison coverage {coverage}</Text>
        <Pressable
          accessibilityRole="button"
          accessibilityLabel={`Why you relate to ${name}`}
          accessibilityState={{expanded}}
          style={s.detailsButton}
          onPress={() => setExpanded(value => !value)}
        >
          <Text style={s.detailsLink}>
            {expanded ? 'Hide details −' : 'See match reasons +'}
          </Text>
        </Pressable>
      </View>

      {/* Matched Node Pairs with Verbatim Evidence */}
      {expanded && (
        <View style={s.components}>
          {match.components?.length ? (
            match.components.map((component, index) => (
              <ComponentRow
                key={`${component.direction}-${component.attribute}-${index}`}
                component={component}
              />
            ))
          ) : (
            <Text style={s.methodText}>No further details in the stories yet.</Text>
          )}
        </View>
      )}

      {!!error && (
        <Text accessibilityRole="alert" style={ui.error}>
          {error}
        </Text>
      )}

      {/* Action Interest Button */}
      <Pressable
        accessibilityRole="button"
        accessibilityLabel={`Interested in ${name}`}
        disabled={sending || sent}
        style={[ui.button, sent && s.sentButton, sending && s.disabled]}
        onPress={() => void sendInterest()}
      >
        {sending ? (
          <ActivityIndicator color={colors.white} />
        ) : (
          <Text style={[ui.buttonText, sent && s.sentText]}>
            {sent ? 'Interest sent ✓' : 'I would like to connect →'}
          </Text>
        )}
      </Pressable>

      {sent && (
        <Text accessibilityLiveRegion="polite" style={s.sentNote}>
          They'll be notified, and you can start chatting once they accept.
        </Text>
      )}
    </View>
  );
});

function ComponentRow({component}: {component: ScoreComponent}) {
  const status = component.status.toLowerCase();
  const missing = /missing|unknown|insufficient|unavailable/.test(status);
  const conflicting = /conflict|mismatch|fail|not_met/.test(status);
  const isReverse = /reverse|candidate_to|their|them_to|backward/.test(
    component.direction.toLowerCase()
  );
  const label = missing
    ? 'No data yet'
    : conflicting
    ? 'Differs'
    : /related|partial/.test(status)
    ? 'Related'
    : /match|met|pass|exact|satisfied/.test(status)
    ? 'Aligned'
    : component.status;

  return (
    <View style={s.component}>
      <View style={s.componentHeader}>
        <Text style={s.componentLabel}>{attributeLabel(component.attribute)}</Text>
        <Text style={[s.status, missing && s.missing, conflicting && s.conflict]}>{label}</Text>
      </View>
      <Text style={s.componentDirection}>
        {isReverse ? 'What they look for in you' : 'What you look for in them'}
      </Text>
      <Text style={s.componentText}>Looking for: {component.desired}</Text>
      <Text style={s.componentText}>Shared: {component.actual || 'Not known'}</Text>
      {!!component.evidence && <Text style={s.evidence}>“{component.evidence}”</Text>}
    </View>
  );
}

const s = StyleSheet.create({
  wrap: {width: '100%', maxWidth: 880, alignSelf: 'center'},
  header: {
    flexDirection: 'row',
    justifyContent: 'space-between',
    gap: 14,
    flexWrap: 'wrap',
    alignItems: 'flex-start',
    marginBottom: 10,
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
    fontSize: 28,
    lineHeight: 38,
    color: colors.ink,
    fontWeight: '600',
    letterSpacing: -0.5,
    marginBottom: 8,
  },
  secondary: {
    paddingHorizontal: 15,
    paddingVertical: 10,
    borderWidth: 1,
    borderColor: colors.lineStrong,
    borderRadius: 9,
    alignItems: 'center',
    backgroundColor: colors.surfaceSubtle,
  },
  secondaryText: {fontSize: 12, fontWeight: '500', color: colors.inkSecondary},

  // Conversational Search Card
  chatCard: {
    backgroundColor: colors.surfaceWarm,
    borderWidth: 1,
    borderColor: colors.goldBorder,
    borderRadius: 14,
    padding: 18,
    marginBottom: 20,
  },
  chatHeaderRow: {
    flexDirection: 'row',
    alignItems: 'center',
    gap: 10,
    marginBottom: 10,
  },
  chatIcon: {fontSize: 20},
  chatTitleCol: {flex: 1},
  chatTitle: {fontSize: 14, fontWeight: '600', color: colors.ink},
  chatSubtitle: {fontSize: 12, color: colors.muted, marginTop: 2},
  currentCriteriaBox: {
    backgroundColor: colors.surface,
    padding: 10,
    borderRadius: 8,
    borderWidth: 1,
    borderColor: colors.lineSoft,
    marginBottom: 10,
  },
  currentCriteriaLabel: {fontSize: 10, fontWeight: '600', color: colors.gold, marginBottom: 2},
  currentCriteriaText: {fontSize: 12, color: colors.inkSecondary, lineHeight: 18},
  probingWrap: {
    flexDirection: 'row',
    flexWrap: 'wrap',
    gap: 7,
    marginBottom: 12,
  },
  probingChip: {
    backgroundColor: colors.surfaceSubtle,
    borderWidth: 1,
    borderColor: colors.line,
    borderRadius: 18,
    paddingHorizontal: 11,
    paddingVertical: 6,
  },
  probingChipText: {fontSize: 11, color: colors.inkSecondary},
  inputRow: {
    flexDirection: 'row',
    flexWrap: 'wrap',
    gap: 8,
    alignItems: 'center',
  },
  chatInput: {
    flexGrow: 1,
    flexShrink: 1,
    flexBasis: 180,
    minWidth: 0,
    minHeight: 46,
    paddingVertical: 10,
    paddingHorizontal: 14,
    fontSize: 14,
  },
  chatSendBtn: {
    paddingHorizontal: 18,
    minHeight: 46,
    justifyContent: 'center',
    alignItems: 'center',
  },

  // Scoring Explanations
  methodCard: {
    backgroundColor: colors.surfaceWarm,
    borderWidth: 1,
    borderColor: colors.line,
    borderRadius: 13,
    padding: 18,
    marginBottom: 25,
  },
  methodTitle: {fontSize: 13, lineHeight: 21, fontWeight: '600', color: colors.ink, marginBottom: 5},
  methodText: {fontSize: 12, lineHeight: 22, color: colors.inkSecondary},
  methodToggle: {paddingVertical: 9, alignSelf: 'flex-start'},
  methodLink: {fontSize: 12, color: colors.gold, textDecorationLine: 'underline'},
  methodDetails: {paddingTop: 7, gap: 7, borderTopWidth: 1, borderColor: colors.line},
  loading: {fontSize: 13, lineHeight: 23, textAlign: 'center', color: colors.muted, marginTop: 16},

  // Section Headers
  sectionHeading: {
    flexDirection: 'row',
    flexWrap: 'wrap',
    gap: 12,
    alignItems: 'center',
    justifyContent: 'space-between',
    marginBottom: 15,
  },
  sectionTitle: {fontSize: 19, lineHeight: 28, fontWeight: '600', color: colors.ink},
  sectionHint: {fontSize: 11, lineHeight: 19, color: colors.muted, marginTop: 4, flexShrink: 1},
  count: {fontSize: 12, color: colors.muted},
  emptyTitle: {fontSize: 15, fontWeight: '500', color: colors.ink, marginBottom: 8},
  alsoHeading: {marginTop: 22, marginBottom: 6},
  alsoNote: {fontSize: 12, color: colors.muted, lineHeight: 21, marginBottom: 16},
  alsoEmpty: {backgroundColor: colors.surfaceWarm},
  alsoCard: {borderColor: colors.goldBorder},

  // Match Cards
  cardHeader: {
    flexDirection: 'row',
    gap: 14,
    justifyContent: 'space-between',
    alignItems: 'flex-start',
    flexWrap: 'wrap',
    marginBottom: 14,
  },
  identity: {flexDirection: 'row', gap: 12, alignItems: 'center', flex: 1, minWidth: 160},
  identityText: {flex: 1},
  avatar: {
    width: 48,
    height: 48,
    borderRadius: 24,
    backgroundColor: colors.surfaceSubtle,
    alignItems: 'center',
    justifyContent: 'center',
    borderWidth: 1,
    borderColor: colors.line,
  },
  alsoAvatar: {backgroundColor: colors.goldBg, borderColor: colors.goldBorder},
  avatarLetter: {fontSize: 20, fontWeight: '500', color: colors.gold},
  name: {fontSize: 18, fontWeight: '600', color: colors.ink, lineHeight: 26},
  profileFacts: {fontSize: 11, lineHeight: 19, color: colors.muted, marginTop: 2},
  scoreBadge: {alignItems: 'flex-end'},
  score: {fontSize: 30, fontWeight: '500', color: colors.gold, letterSpacing: -1},
  scoreCaption: {fontSize: 9, color: colors.muted, marginTop: 2},
  reason: {fontSize: 14, lineHeight: 24, color: colors.inkSecondary, marginBottom: 14},
  tags: {flexDirection: 'row', flexWrap: 'wrap', gap: 6, marginBottom: 16},
  tag: {
    borderRadius: 20,
    paddingHorizontal: 11,
    paddingVertical: 5,
    backgroundColor: colors.surfaceSubtle,
  },
  tagText: {fontSize: 11, color: colors.inkSecondary},

  // Fit directions
  directions: {
    flexDirection: 'row',
    gap: 12,
    borderTopWidth: 1,
    borderColor: colors.lineSoft,
    paddingTop: 14,
  },
  direction: {flex: 1, minWidth: 0, gap: 4},
  directionLabel: {fontSize: 10, lineHeight: 18, color: colors.muted},
  directionValue: {fontSize: 16, fontWeight: '500', color: colors.ink},
  coverage: {
    marginTop: 11,
    flexDirection: 'row',
    gap: 8,
    justifyContent: 'space-between',
    alignItems: 'center',
    flexWrap: 'wrap',
  },
  coverageText: {fontSize: 10, color: colors.muted},
  detailsButton: {paddingVertical: 8},
  detailsLink: {fontSize: 11, color: colors.gold, textDecorationLine: 'underline'},
  components: {marginTop: 9, borderTopWidth: 1, borderColor: colors.line},
  component: {paddingVertical: 12, borderBottomWidth: 1, borderColor: colors.lineSoft},
  componentHeader: {flexDirection: 'row', gap: 9, justifyContent: 'space-between'},
  componentLabel: {fontSize: 12, fontWeight: '600', color: colors.ink},
  status: {fontSize: 10, color: colors.success, flexShrink: 1},
  missing: {color: colors.muted},
  conflict: {color: colors.gold},
  componentDirection: {fontSize: 10, color: colors.muted, marginTop: 3, marginBottom: 4},
  componentText: {fontSize: 12, lineHeight: 20, color: colors.inkSecondary},
  evidence: {fontSize: 11, lineHeight: 18, color: colors.muted, fontStyle: 'italic', marginTop: 4},
  sentButton: {backgroundColor: colors.surfaceSubtle, borderWidth: 1, borderColor: colors.line},
  sentText: {color: colors.inkSecondary},
  sentNote: {fontSize: 11, color: colors.muted, textAlign: 'center', marginTop: 8, lineHeight: 18},
  disabled: {opacity: 0.55},

  footer: {paddingVertical: 10, gap: 14, alignItems: 'center'},
  footnote: {fontSize: 10, lineHeight: 18, color: colors.muted, textAlign: 'center'},
});

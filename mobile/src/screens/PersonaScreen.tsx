import React, {useEffect, useMemo, useState} from 'react';
import {ActivityIndicator, Pressable, StyleSheet, Text, TextInput, View} from 'react-native';
import ProfileIdentity from '../components/ProfileIdentity';
import {IdentityFields, identityPrefix, MAX_SELF_STORY_LENGTH, prepareSelfStory} from '../lib/personaStory';
import {colors, fontFamilies, ui} from '../lib/theme';
import {
  DiscoveredAttribute,
  errorText,
  extractPartnerAttributes,
  extractSelfAttributes,
  getFilterBadgeConfig,
  groupAttributesByDimension,
  isMissingPersona,
  Persona,
  PersonaDraft,
  personaApi,
} from '../lib/persona';

type Props = {onSaved: (persona?: Persona) => void};
const MAX_LENGTH = MAX_SELF_STORY_LENGTH;

export default function PersonaScreen({onSaved}: Props) {
  const [selfPrompt, setSelfPrompt] = useState('');
  const [identity, setIdentity] = useState<IdentityFields>({name: '', age: '', location: '', occupation: ''});
  const [identityLocked, setIdentityLocked] = useState({name: false, lastName: false, age: false});
  const [partnerPrompt, setPartnerPrompt] = useState('');
  const [adult, setAdult] = useState(false);
  const [isEditing, setIsEditing] = useState(false);
  const [activeTab, setActiveTab] = useState<'self' | 'partner'>('self');
  const [acceptObservations, setAcceptObservations] = useState(false);

  const [draft, setDraft] = useState<PersonaDraft | null>(null);
  const [savedPersona, setSavedPersona] = useState<Persona | null>(null);
  const [loading, setLoading] = useState(true);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState('');
  const [loadError, setLoadError] = useState(false);
  const [reload, setReload] = useState(0);
  const selfStory = prepareSelfStory(identity, selfPrompt);
  const storyLimitError = selfStory.overLimit
    ? `Your story and personal details total ${selfStory.length.toLocaleString()} characters. Please shorten them to ${MAX_LENGTH.toLocaleString()} characters or fewer.`
    : '';

  useEffect(() => {
    let active = true;
    setLoading(true);
    setLoadError(false);
    personaApi
      .get()
      .then(result => {
        if (!active) return;
        const self = result.persona?.self_profile;
        const fields: IdentityFields = {
          name: result.identity?.first_name ?? (self?.display_name || '').split(' ')[0],
          lastName: result.identity?.last_name ?? (self?.display_name || '').split(' ').slice(1).join(' '),
          age: (result.identity?.age ?? self?.age) != null ? String(result.identity?.age ?? self?.age) : '',
          location: result.identity?.location ?? self?.country ?? '',
          occupation: result.identity?.current_activity ?? self?.occupation ?? '',
        };
        setIdentity(fields);
        setIdentityLocked({name: !!fields.name, lastName: !!fields.lastName, age: !!fields.age});
        const savedPrefix = identityPrefix(fields);
        const savedPrompt = result.self_prompt || '';
        setSelfPrompt(savedPrefix && savedPrompt.startsWith(savedPrefix) ? savedPrompt.slice(savedPrefix.length) : savedPrompt);
        setPartnerPrompt(result.partner_prompt || '');
        setSavedPersona(result.persona);
        setAcceptObservations(result.persona?.analysis?.observations_reviewed || false);
        setAdult(true);
        setIsEditing(false);
      })
      .catch(e => {
        if (active && !isMissingPersona(e)) {
          setError(errorText(e));
          setLoadError(true);
        } else if (active) {
          // First-time onboarding user
          setIsEditing(true);
        }
      })
      .finally(() => {
        if (active) setLoading(false);
      });
    return () => {
      active = false;
    };
  }, [reload]);

  async function handleExtract() {
    setError('');
    const trimmedSelf = selfPrompt.trim();
    if (!trimmedSelf) {
      setError('Please share a little about yourself first — what you enjoy, your lifestyle, or your interests.');
      return;
    }
    if (selfStory.overLimit) {
      setError(storyLimitError);
      return;
    }
    if (!adult) {
      setError('Please confirm that you are 18 or older.');
      return;
    }

    setBusy(true);
    try {
      // Prompt 1 extraction: pass self_prompt and companion partner_prompt (or friendly default)
      const companionPartner = partnerPrompt.trim();
      const result = await personaApi.extract(selfStory.prompt, companionPartner, {
        first_name: identity.name,
        last_name: identity.lastName || '',
        age: identity.age ? Number(identity.age) : null,
        location: identity.location,
        current_activity: identity.occupation,
      });
      setDraft(result);
      setAcceptObservations(false);
      setSavedPersona(null);
      setIsEditing(false);
    } catch (e) {
      setError(errorText(e));
    } finally {
      setBusy(false);
    }
  }

  async function handleConfirm() {
    if (!draft) {
      if (savedPersona) onSaved(savedPersona);
      return;
    }
    setBusy(true);
    setError('');
    try {
      const result = await personaApi.confirm(draft.draft_id, acceptObservations);
      onSaved(result.persona);
    } catch (e) {
      setError(errorText(e));
    } finally {
      setBusy(false);
    }
  }

  const persona = draft?.persona || savedPersona;
  const selfAttributes = useMemo(
    () => extractSelfAttributes(persona?.self_profile),
    [persona]
  );
  const partnerAttributes = useMemo(
    () => extractPartnerAttributes(persona?.partner_preferences),
    [persona]
  );

  if (loading) {
    return (
      <View style={[ui.card, s.loadingCard]}>
        <View style={s.blushHeartCircle}>
          <Text style={s.blushHeartIcon}>♥</Text>
        </View>
        <ActivityIndicator accessibilityLabel="Loading your story" color={colors.coral} />
        <Text style={s.loading}>Opening your story…</Text>
      </View>
    );
  }

  if (loadError) {
    return (
      <View style={ui.card}>
        <Text accessibilityRole="alert" style={ui.error}>
          {error}
        </Text>
        <Pressable
          accessibilityRole="button"
          accessibilityLabel="Retry loading persona"
          style={ui.button}
          onPress={() => {
            setError('');
            setReload(value => value + 1);
          }}
        >
          <Text style={ui.buttonText}>Try again</Text>
        </Pressable>
      </View>
    );
  }

  return (
    <View style={s.wrap}>
      {/* Luma Editorial Centered Header */}
      <View style={s.intro}>
        <Text style={s.eyebrow}>✦ LET US GET TO KNOW YOU · PROMPT 1</Text>
        <Text style={s.heading}>
          {isEditing
            ? 'First, tell us\nwho you are.'
            : 'Your identity,\nas we understand it.'}
        </Text>
        <Text style={s.introSubtitle}>
          {isEditing
            ? 'The more honest and detailed you are, the better someone can discover what makes you wonderfully you.'
            : 'We only show what was found in your story. Nothing is added or guessed.'}
        </Text>
      </View>

      {!!error && (
        <Text accessibilityRole="alert" style={ui.error}>
          {error}
        </Text>
      )}

      {/* Editing Mode: Story Input & Agent Extraction (Luma Screenshot 2 Style) */}
      {isEditing ? (
        <View style={[ui.card, s.storyEditorCard]}>
          {/* Warm Callout Banner */}
          <View style={s.warmCalloutBox}>
            <View style={s.calloutSparkCircle}>
              <Text style={s.calloutSparkIcon}>✦</Text>
            </View>
            <Text style={s.calloutText}>
              Talk about what lights you up, how you spend your days, what you value, and the little things people should know about you.
            </Text>
          </View>

          <ProfileIdentity
            value={identity}
            locked={identityLocked}
            onChange={(field, text) => setIdentity(prev => ({...prev, [field]: text}))}
          />
          <Text style={s.note}>First name, last name and age lock after their first save. Location and current activity can be updated anytime.</Text>

          <Text style={s.cardEyebrow}>THIS IS ME...</Text>
          <Text style={ui.title}>What does your world look like?</Text>
          <Text style={ui.subtitle}>
            Share freely — everyday life, what you enjoy, favorite activities, your work, pets, food,
            and the values you hold.
          </Text>

          <TextInput
            accessibilityLabel="About you"
            testID="self-prompt"
            multiline
            textAlignVertical="top"
            maxLength={MAX_LENGTH}
            placeholder="I'm the kind of person who plans trips around bookstores and good food. My friends would say I'm…"
            placeholderTextColor={colors.muted}
            value={selfPrompt}
            onChangeText={value => {
              setSelfPrompt(value);
              setDraft(null);
            }}
            style={[ui.input, s.textarea]}
          />
          {!!storyLimitError && (
            <Text accessibilityRole="alert" style={ui.error}>{storyLimitError}</Text>
          )}

          {/* Age 18+ Confirmation */}
          <Pressable
            accessibilityRole="checkbox"
            accessibilityLabel="I am 18 or older"
            accessibilityState={{checked: adult}}
            aria-checked={adult}
            disabled={busy}
            onPress={() => setAdult(value => !value)}
            style={s.consent}
          >
            <View style={[s.checkbox, adult && s.checked]}>
              <Text style={s.tick}>{adult ? '✓' : ''}</Text>
            </View>
            <Text style={s.consentText}>
              I am 18 or older and want to use this story to find someone who understands me.
            </Text>
          </Pressable>

          <Text style={s.note}>
            Your story becomes lifestyle, taste, and value nodes used for RAG matching —
            no rigid fields required.
          </Text>

          {/* Bottom Action Row with Counter & Circular Submit */}
          <View style={s.editorFooterRow}>
            <Text style={s.counter}>
              {selfStory.length.toLocaleString()}/{MAX_LENGTH.toLocaleString()} · Includes personal details
            </Text>

            <Pressable
              accessibilityRole="button"
              accessibilityLabel="Analyze with AI"
              disabled={busy || !selfPrompt.trim() || selfStory.overLimit}
              style={[s.submitCircle, (busy || !selfPrompt.trim() || selfStory.overLimit) && s.disabled]}
              onPress={() => void handleExtract()}
            >
              {busy ? (
                <ActivityIndicator color={colors.white} />
              ) : (
                <Text style={s.submitArrow}>→</Text>
              )}
            </Pressable>
          </View>

          {busy && (
            <Text accessibilityLiveRegion="polite" style={s.loading}>
              Reading your story and extracting each dimension…
            </Text>
          )}

          {persona && (
            <Pressable
              accessibilityRole="button"
              accessibilityLabel="Cancel edit"
              disabled={busy}
              style={s.linkButton}
              onPress={() => setIsEditing(false)}
            >
              <Text style={s.link}>Cancel and view saved details</Text>
            </Pressable>
          )}
        </View>
      ) : (
        /* Review / Profile View Mode: Pure Dynamic Discovered Node Cards */
        persona && (
          <View>
            {persona.analysis ? (
              <View style={ui.card} testID="persona-analysis">
                <Text style={s.cardEyebrow}>YOUR STORY · LLM SUMMARY</Text>
                <Text style={ui.title}>A fuller picture of you</Text>
                <Text style={ui.text}>{persona.analysis.self_summary}</Text>
                {!!persona.analysis.partner_summary && (
                  <>
                    <Text style={ui.label}>WHO YOU HOPE TO MEET</Text>
                    <Text style={ui.text}>{persona.analysis.partner_summary}</Text>
                  </>
                )}
                <Text style={ui.label}>PERSONALITY OBSERVATIONS</Text>
                <Text style={s.note}>These are interpretations of your story, not verified personality facts. Review them before including them in matching.</Text>
                {persona.analysis.personality_observations.map((observation, index) => (
                  <View key={`${observation.trait_key}-${index}`} style={s.emptyBox}>
                    <Text style={s.itemTitle}>{observation.trait_key.replace(/_/g, ' ')}</Text>
                    <Text style={ui.text}>{observation.interpretation}</Text>
                    <Text style={s.note}>{observation.basis === 'inferred' ? 'Tentative interpretation' : 'Based on stated behavior'} · Uncertainty: {observation.uncertainty}</Text>
                    {observation.evidence.map((quote, quoteIndex) => <Text key={quoteIndex} style={s.evidenceQuote}>“{quote}”</Text>)}
                    {!!observation.alternative_explanation && <Text style={s.note}>Another interpretation: {observation.alternative_explanation}</Text>}
                  </View>
                ))}
                {persona.analysis.unknowns.map((unknown, index) => <Text key={index} style={s.note}>• {unknown}</Text>)}
                {!!draft && persona.analysis.personality_observations.length > 0 && (
                  <Pressable accessibilityRole="checkbox" accessibilityLabel="Include reviewed personality observations in matching" accessibilityState={{checked: acceptObservations}} disabled={busy} onPress={() => setAcceptObservations(value => !value)} style={s.consent}>
                    <View style={[s.checkbox, acceptObservations && s.checked]}><Text style={s.tick}>{acceptObservations ? '✓' : ''}</Text></View>
                    <Text style={s.consentText}>I reviewed these observations and want to include them in matching.</Text>
                  </Pressable>
                )}
                <Text style={s.note}>{persona.analysis.provenance?.mode === 'provider' ? `Analyzed by ${persona.analysis.provenance.model}` : 'Analysis provider unavailable'}</Text>
              </View>
            ) : (
              <Text style={s.note}>Demo or older profile: no LLM summary is available. Edit and analyze your story to generate one.</Text>
            )}
            {/* Tab Selector between Self Profile & Partner Preferences */}
            <View style={s.tabSelector}>
              <Pressable
                accessibilityRole="button"
                accessibilityLabel="Self identity nodes"
                style={[s.tabButton, activeTab === 'self' && s.tabButtonActive]}
                onPress={() => setActiveTab('self')}
              >
                <Text style={[s.tabButtonText, activeTab === 'self' && s.tabButtonTextActive]}>
                  👤 Your identity ({selfAttributes.length})
                </Text>
              </Pressable>
              <Pressable
                accessibilityRole="button"
                accessibilityLabel="Partner preference nodes"
                style={[s.tabButton, activeTab === 'partner' && s.tabButtonActive]}
                onPress={() => setActiveTab('partner')}
              >
                <Text style={[s.tabButtonText, activeTab === 'partner' && s.tabButtonTextActive]}>
                  🤍 Who you want to meet ({partnerAttributes.length})
                </Text>
              </Pressable>
            </View>

            {/* Self Nodes Card */}
            {activeTab === 'self' && (
              <View style={ui.card}>
                <View style={s.cardHeaderRow}>
                  <View>
                    <Text style={s.cardEyebrow}>✦ SELF IDENTITY NODES</Text>
                    <Text style={ui.title}>What we found about you</Text>
                  </View>
                  <Pressable
                    accessibilityRole="button"
                    accessibilityLabel="Edit self story"
                    style={s.smallEditBtn}
                    onPress={() => setIsEditing(true)}
                  >
                    <Text style={s.smallEditBtnText}>Edit story ✎</Text>
                  </Pressable>
                </View>

                <DiscoveredAttributesSection
                  attributes={selfAttributes}
                  showFilterBadge={false}
                  emptyText="No details extracted yet. Tap edit to add more — lifestyle, education, or pets."
                />
              </View>
            )}

            {/* Partner Nodes Card */}
            {activeTab === 'partner' && (
              <View style={ui.card}>
                <View style={s.cardHeaderRow}>
                  <View>
                    <Text style={s.cardEyebrow}>✦ PARTNER PREFERENCE NODES</Text>
                    <Text style={ui.title}>Your ideal person</Text>
                  </View>
                  <Pressable
                    accessibilityRole="button"
                    accessibilityLabel="Edit partner preferences"
                    style={s.smallEditBtn}
                    onPress={() => onSaved()}
                  >
                    <Text style={s.smallEditBtnText}>Refine with AI ✦</Text>
                  </Pressable>
                </View>

                <DiscoveredAttributesSection
                  attributes={partnerAttributes}
                  showFilterBadge={true}
                  emptyText="No ideal-person criteria yet. Visit Discover to chat with the AI about what you are looking for."
                />
              </View>
            )}

            {/* Clarification Follow-up Probing Questions */}
            {!!persona.follow_up_questions?.length && (
              <View style={[ui.card, s.followup]}>
                <Text style={s.itemTitle}>Want us to know you more deeply?</Text>
                <Text style={s.note}>
                  You don't have to answer now — add more to your story whenever you're ready.
                </Text>
                {persona.follow_up_questions.slice(0, 3).map((question, index) => (
                  <Text key={index} style={s.question}>
                    ↳ {question}
                  </Text>
                ))}
              </View>
            )}

            <Text style={s.note}>
              Explicit details and tentative personality observations are kept separate. You can edit your story and analyze it again.
            </Text>

            {/* Final Confirmation / Action Button */}
            <Pressable
              accessibilityRole="button"
              accessibilityLabel="Confirm and find matches"
              disabled={busy}
              style={[ui.button, busy && s.disabled]}
              onPress={() => void handleConfirm()}
            >
              {busy ? (
                <ActivityIndicator color={colors.white} />
              ) : (
                <Text style={ui.buttonText}>
                  {draft ? 'Save and find matches →' : 'Go to matching →'}
                </Text>
              )}
            </Pressable>
          </View>
        )
      )}
    </View>
  );
}

function DiscoveredAttributesSection({
  attributes,
  showFilterBadge = false,
  emptyText,
}: {
  attributes: DiscoveredAttribute[];
  showFilterBadge?: boolean;
  emptyText: string;
}) {
  if (!attributes || attributes.length === 0) {
    return (
      <View style={s.emptyBox}>
        <Text style={s.emptyNote}>{emptyText}</Text>
      </View>
    );
  }

  const groups = useMemo(() => groupAttributesByDimension(attributes), [attributes]);

  return (
    <View style={s.attributeGroups}>
      {groups.map(group => (
        <View key={group.dimension} style={s.dimGroup}>
          <View style={s.dimHeader}>
            <Text style={s.dimIcon}>{group.icon}</Text>
            <Text style={s.dimTitle}>{group.label}</Text>
            <View style={s.dimCountBadge}>
              <Text style={s.dimCountText}>{group.items.length}</Text>
            </View>
          </View>
          <View style={s.dimCardsList}>
            {group.items.map((attr, idx) => (
              <DiscoveredCard
                key={`${attr.dimension}-${attr.label}-${idx}`}
                attribute={attr}
                showFilterBadge={showFilterBadge}
              />
            ))}
          </View>
        </View>
      ))}
    </View>
  );
}

function DiscoveredCard({
  attribute,
  showFilterBadge = false,
}: {
  attribute: DiscoveredAttribute;
  showFilterBadge?: boolean;
}) {
  const filterCfg = getFilterBadgeConfig(attribute.filter_type);
  const confidencePercent = attribute.evidence && Number.isFinite(attribute.confidence)
    ? Math.round(Math.max(0, Math.min(1, attribute.confidence)) * 100)
    : null;

  return (
    <View style={s.attrCard}>
      <View style={s.attrTopRow}>
        <View style={s.attrLabelCol}>
          <Text style={s.attrLabel}>{attribute.label}</Text>
          <Text style={s.attrValue}>{attribute.value}</Text>
        </View>
        <View style={s.attrBadges}>
          {showFilterBadge && (
            <View
              style={[
                s.filterBadge,
                {backgroundColor: filterCfg.bgColor, borderColor: filterCfg.borderColor},
              ]}
            >
              <Text style={[s.filterBadgeText, {color: filterCfg.textColor}]}>
                {filterCfg.shortLabel}
              </Text>
            </View>
          )}
          {confidencePercent != null && (
            <View style={s.confidencePill}>
              <Text style={s.confidenceText}>Model estimate {confidencePercent}%</Text>
            </View>
          )}
        </View>
      </View>

      {/* Verbatim quote evidence from the user prompt */}
      {!!attribute.evidence && (
        <View style={s.evidenceRow}>
          <Text style={s.evidenceQuote}>“{attribute.evidence}”</Text>
        </View>
      )}

      {/* Optional ontology path tag */}
      {!!attribute.ontology_path && (
        <View style={s.metaRow}>
          <Text style={s.ontologyText}>🏷 {attribute.ontology_path}</Text>
        </View>
      )}
    </View>
  );
}

const s = StyleSheet.create({
  wrap: {width: '100%', maxWidth: 820, alignSelf: 'center'},
  loadingCard: {alignItems: 'center', paddingVertical: 40, gap: 12},
  blushHeartCircle: {
    width: 56,
    height: 56,
    borderRadius: 28,
    backgroundColor: colors.coralSoft,
    alignItems: 'center',
    justifyContent: 'center',
    marginBottom: 4,
  },
  blushHeartIcon: {fontSize: 22, color: colors.coralText},
  intro: {marginBottom: 22, alignItems: 'center'},
  eyebrow: {
    fontSize: 11,
    fontWeight: '600',
    color: colors.coralText,
    letterSpacing: 1.8,
    marginBottom: 10,
    textAlign: 'center',
  },
  heading: {
    fontFamily: fontFamilies.serif,
    fontSize: 36,
    lineHeight: 44,
    color: colors.ink,
    fontWeight: '500',
    letterSpacing: -0.6,
    marginBottom: 10,
    textAlign: 'center',
  },
  introSubtitle: {
    fontSize: 15,
    lineHeight: 23,
    color: colors.inkSecondary,
    textAlign: 'center',
    maxWidth: 500,
  },
  storyEditorCard: {
    borderRadius: 24,
    padding: 26,
  },
  warmCalloutBox: {
    flexDirection: 'row',
    alignItems: 'flex-start',
    gap: 12,
    backgroundColor: colors.surfaceWarm,
    borderRadius: 16,
    padding: 16,
    marginBottom: 20,
    borderWidth: 1,
    borderColor: colors.lineSoft,
  },
  calloutSparkCircle: {
    width: 30,
    height: 30,
    borderRadius: 15,
    backgroundColor: colors.coralSoft,
    alignItems: 'center',
    justifyContent: 'center',
    marginTop: 2,
  },
  calloutSparkIcon: {
    color: colors.coralText,
    fontSize: 13,
  },
  calloutText: {
    flex: 1,
    fontSize: 13,
    lineHeight: 20,
    color: colors.inkSecondary,
  },
  cardEyebrow: {
    fontSize: 11,
    letterSpacing: 1.5,
    fontWeight: '600',
    color: colors.coralText,
    marginBottom: 8,
  },
  cardHeaderRow: {
    flexDirection: 'row',
    justifyContent: 'space-between',
    alignItems: 'flex-start',
    marginBottom: 14,
    gap: 10,
  },
  smallEditBtn: {
    paddingHorizontal: 14,
    paddingVertical: 7,
    borderRadius: 999,
    borderWidth: 1,
    borderColor: colors.lineStrong,
    backgroundColor: colors.surfaceSubtle,
  },
  smallEditBtnText: {
    fontSize: 12,
    color: colors.inkSecondary,
    fontWeight: '500',
  },
  textarea: {
    minHeight: 180,
    fontFamily: fontFamilies.serif,
    fontSize: 18,
    lineHeight: 28,
    padding: 18,
    backgroundColor: colors.surfaceWarm,
    borderColor: colors.lineSoft,
    borderRadius: 18,
  },
  editorFooterRow: {
    marginTop: 18,
    flexDirection: 'row',
    alignItems: 'center',
    justifyContent: 'space-between',
    flexWrap: 'wrap',
    gap: 12,
  },
  counter: {fontSize: 12, color: colors.muted},
  submitCircle: {
    width: 56,
    height: 56,
    borderRadius: 28,
    backgroundColor: colors.ink,
    alignItems: 'center',
    justifyContent: 'center',
  },
  submitArrow: {
    color: colors.white,
    fontSize: 22,
    fontWeight: '500',
    marginTop: -2,
  },
  consent: {flexDirection: 'row', gap: 12, alignItems: 'flex-start', marginTop: 18},
  checkbox: {
    width: 22,
    height: 22,
    borderWidth: 1,
    borderColor: colors.lineStrong,
    borderRadius: 6,
    alignItems: 'center',
    justifyContent: 'center',
  },
  checked: {backgroundColor: colors.coral, borderColor: colors.coral},
  tick: {fontSize: 14, color: colors.white},
  consentText: {flex: 1, fontSize: 13, lineHeight: 21, color: colors.inkSecondary},
  note: {fontSize: 12, lineHeight: 20, color: colors.muted, marginTop: 12, marginBottom: 4},
  linkButton: {paddingVertical: 12, alignItems: 'center'},
  link: {fontSize: 13, color: colors.inkSecondary, textDecorationLine: 'underline'},
  disabled: {opacity: 0.55},
  loading: {fontSize: 13, color: colors.muted, textAlign: 'center', marginTop: 12},
  tabSelector: {
    flexDirection: 'row',
    gap: 8,
    marginBottom: 18,
    backgroundColor: colors.surfaceSubtle,
    borderRadius: 999,
    padding: 5,
    borderWidth: 1,
    borderColor: colors.line,
  },
  tabButton: {
    flex: 1,
    paddingVertical: 9,
    alignItems: 'center',
    justifyContent: 'center',
    borderRadius: 999,
  },
  tabButtonActive: {
    backgroundColor: colors.surface,
    borderWidth: 1,
    borderColor: colors.line,
  },
  tabButtonText: {
    fontSize: 12,
    fontWeight: '500',
    color: colors.muted,
  },
  tabButtonTextActive: {
    color: colors.ink,
    fontWeight: '600',
  },
  emptyBox: {
    paddingVertical: 18,
    paddingHorizontal: 12,
    backgroundColor: colors.surfaceWarm,
    borderRadius: 14,
    marginVertical: 8,
  },
  emptyNote: {fontSize: 13, lineHeight: 22, color: colors.muted, textAlign: 'center'},
  attributeGroups: {marginTop: 6, gap: 16},
  dimGroup: {gap: 8},
  dimHeader: {
    flexDirection: 'row',
    alignItems: 'center',
    gap: 7,
    paddingBottom: 6,
    borderBottomWidth: 1,
    borderColor: colors.lineSoft,
  },
  dimIcon: {fontSize: 14},
  dimTitle: {fontSize: 13, fontWeight: '600', color: colors.ink, flex: 1},
  dimCountBadge: {
    backgroundColor: colors.surfaceSubtle,
    borderRadius: 12,
    paddingHorizontal: 7,
    paddingVertical: 2,
  },
  dimCountText: {fontSize: 10, fontWeight: '600', color: colors.muted},
  dimCardsList: {gap: 8, marginTop: 4},
  attrCard: {
    backgroundColor: colors.surfaceWarm,
    borderRadius: 14,
    borderWidth: 1,
    borderColor: colors.lineSoft,
    padding: 14,
  },
  attrTopRow: {
    flexDirection: 'row',
    justifyContent: 'space-between',
    alignItems: 'flex-start',
    gap: 10,
    flexWrap: 'wrap',
  },
  attrLabelCol: {flex: 1, minWidth: 140},
  attrLabel: {fontSize: 11, color: colors.coralText, fontWeight: '600', marginBottom: 2},
  attrValue: {
    fontFamily: fontFamilies.serif,
    fontSize: 16,
    fontWeight: '500',
    color: colors.ink,
    lineHeight: 22,
  },
  attrBadges: {flexDirection: 'row', gap: 6, alignItems: 'center', flexWrap: 'wrap'},
  filterBadge: {paddingVertical: 3, paddingHorizontal: 8, borderRadius: 16, borderWidth: 1},
  filterBadgeText: {fontSize: 10, fontWeight: '600'},
  confidencePill: {
    paddingVertical: 3,
    paddingHorizontal: 7,
    borderRadius: 16,
    backgroundColor: colors.surfaceSubtle,
    borderWidth: 1,
    borderColor: colors.line,
  },
  confidenceText: {fontSize: 10, color: colors.muted, fontWeight: '500'},
  evidenceRow: {marginTop: 8, paddingLeft: 8, borderLeftWidth: 2, borderColor: colors.goldBorder},
  evidenceQuote: {fontSize: 12, lineHeight: 19, color: colors.inkSecondary, fontStyle: 'italic'},
  metaRow: {marginTop: 6, flexDirection: 'row', flexWrap: 'wrap'},
  ontologyText: {fontSize: 10, color: colors.muted},
  itemTitle: {fontSize: 14, fontWeight: '600', color: colors.ink, flexShrink: 1, lineHeight: 21},
  followup: {backgroundColor: colors.surfaceWarm, marginTop: 12},
  question: {fontSize: 14, color: colors.ink, lineHeight: 23, marginTop: 10},
});

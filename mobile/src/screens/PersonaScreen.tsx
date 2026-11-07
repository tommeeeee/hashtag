import React, {useEffect, useMemo, useState} from 'react';
import {ActivityIndicator, Pressable, StyleSheet, Text, TextInput, View} from 'react-native';
import {colors, ui} from '../lib/theme';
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

type Props = {onSaved: () => void};
const MAX_LENGTH = 6000;

export default function PersonaScreen({onSaved}: Props) {
  const [selfPrompt, setSelfPrompt] = useState('');
  const [partnerPrompt, setPartnerPrompt] = useState('');
  const [adult, setAdult] = useState(false);
  const [isEditing, setIsEditing] = useState(false);
  const [activeTab, setActiveTab] = useState<'self' | 'partner'>('self');

  const [draft, setDraft] = useState<PersonaDraft | null>(null);
  const [savedPersona, setSavedPersona] = useState<Persona | null>(null);
  const [loading, setLoading] = useState(true);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState('');
  const [loadError, setLoadError] = useState(false);
  const [reload, setReload] = useState(0);

  useEffect(() => {
    let active = true;
    setLoading(true);
    setLoadError(false);
    personaApi
      .get()
      .then(result => {
        if (!active) return;
        setSelfPrompt(result.self_prompt || '');
        setPartnerPrompt(result.partner_prompt || '');
        setSavedPersona(result.persona);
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
    if (!adult) {
      setError('Please confirm that you are 18 or older.');
      return;
    }

    setBusy(true);
    try {
      // Prompt 1 extraction: pass self_prompt and companion partner_prompt (or friendly default)
      const companionPartner = partnerPrompt.trim();
      const result = await personaApi.extract(trimmedSelf, companionPartner);
      setDraft(result);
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
      if (savedPersona) onSaved();
      return;
    }
    setBusy(true);
    setError('');
    try {
      await personaApi.confirm(draft.draft_id);
      onSaved();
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
      <View style={ui.card}>
        <ActivityIndicator accessibilityLabel="Loading your story" color={colors.primary} />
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
      {/* Editorial Header */}
      <View style={s.intro}>
        <Text style={s.eyebrow}>YOUR STORY · PROMPT 1</Text>
        <Text style={s.heading}>
          {isEditing
            ? 'Tell your story\nin your own words'
            : 'Your identity,\nas we understand it'}
        </Text>
        <Text style={ui.subtitle}>
          {isEditing
            ? 'No field-by-field forms. Just tell your story and AI will extract the nodes used for matching.'
            : 'We only show what was found in your story. Nothing is added or guessed.'}
        </Text>
      </View>

      {!!error && (
        <Text accessibilityRole="alert" style={ui.error}>
          {error}
        </Text>
      )}

      {/* Editing Mode: Story Input & Agent Extraction */}
      {isEditing ? (
        <View style={ui.card}>
          <Text style={s.cardEyebrow}>01 / TELL YOUR STORY</Text>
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
            placeholder="e.g. I'm Mali, 28, based in Bangkok. I studied architecture, love reading philosophy, brew pour-over coffee every morning, and have two cats. On weekends I go hiking. I'm an introvert who can talk all night over craft beer with close friends…"
            placeholderTextColor={colors.muted}
            value={selfPrompt}
            onChangeText={value => {
              setSelfPrompt(value);
              setDraft(null);
            }}
            style={[ui.input, s.textarea]}
          />
          <Text style={s.counter}>
            {selfPrompt.length.toLocaleString()} / {MAX_LENGTH.toLocaleString()}
          </Text>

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

          <Pressable
            accessibilityRole="button"
            accessibilityLabel="Analyze with AI"
            disabled={busy || !selfPrompt.trim()}
            style={[ui.button, (busy || !selfPrompt.trim()) && s.disabled]}
            onPress={() => void handleExtract()}
          >
            {busy ? (
              <ActivityIndicator color={colors.white} />
            ) : (
              <Text style={ui.buttonText}>Understand me ✦</Text>
            )}
          </Pressable>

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
                    <Text style={s.cardEyebrow}>SELF IDENTITY NODES</Text>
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
                    <Text style={s.cardEyebrow}>PARTNER PREFERENCE NODES</Text>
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
              Only nodes the AI extracted from your own words are shown. There is no fixed form.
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
  const confidencePercent = Math.round(
    Math.max(0, Math.min(1, attribute.confidence || 0.9)) * 100
  );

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
          {confidencePercent > 0 && (
            <View style={s.confidencePill}>
              <Text style={s.confidenceText}>Confidence {confidencePercent}%</Text>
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
  intro: {marginBottom: 16},
  eyebrow: {
    fontSize: 10,
    fontWeight: '600',
    color: colors.gold,
    letterSpacing: 2,
    marginBottom: 8,
  },
  heading: {
    fontSize: 30,
    lineHeight: 40,
    color: colors.ink,
    fontWeight: '600',
    letterSpacing: -0.6,
    marginBottom: 8,
  },
  cardEyebrow: {
    fontSize: 10,
    letterSpacing: 1.3,
    fontWeight: '600',
    color: colors.gold,
    marginBottom: 10,
  },
  cardHeaderRow: {
    flexDirection: 'row',
    justifyContent: 'space-between',
    alignItems: 'flex-start',
    marginBottom: 14,
    gap: 10,
  },
  smallEditBtn: {
    paddingHorizontal: 12,
    paddingVertical: 6,
    borderRadius: 8,
    borderWidth: 1,
    borderColor: colors.lineStrong,
    backgroundColor: colors.surfaceSubtle,
  },
  smallEditBtnText: {
    fontSize: 12,
    color: colors.inkSecondary,
    fontWeight: '500',
  },
  textarea: {minHeight: 180, fontSize: 15, lineHeight: 25, padding: 14},
  counter: {fontSize: 10, color: colors.muted, textAlign: 'right', marginTop: 8},
  consent: {flexDirection: 'row', gap: 12, alignItems: 'flex-start', marginTop: 18},
  checkbox: {
    width: 22,
    height: 22,
    borderWidth: 1,
    borderColor: colors.lineStrong,
    borderRadius: 5,
    alignItems: 'center',
    justifyContent: 'center',
  },
  checked: {backgroundColor: colors.primary, borderColor: colors.primary},
  tick: {fontSize: 14, color: colors.white},
  consentText: {flex: 1, fontSize: 13, lineHeight: 21, color: colors.inkSecondary},
  note: {fontSize: 12, lineHeight: 20, color: colors.muted, marginTop: 12, marginBottom: 4},
  linkButton: {paddingVertical: 12, alignItems: 'center'},
  link: {fontSize: 13, color: colors.inkSecondary, textDecorationLine: 'underline'},
  disabled: {opacity: 0.55},
  loading: {fontSize: 12, color: colors.muted, textAlign: 'center', marginTop: 12},
  tabSelector: {
    flexDirection: 'row',
    gap: 8,
    marginBottom: 16,
    backgroundColor: colors.surfaceSubtle,
    borderRadius: 10,
    padding: 4,
    borderWidth: 1,
    borderColor: colors.line,
  },
  tabButton: {
    flex: 1,
    paddingVertical: 8,
    alignItems: 'center',
    justifyContent: 'center',
    borderRadius: 7,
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
    borderRadius: 10,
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
    borderRadius: 11,
    borderWidth: 1,
    borderColor: colors.lineSoft,
    padding: 13,
  },
  attrTopRow: {
    flexDirection: 'row',
    justifyContent: 'space-between',
    alignItems: 'flex-start',
    gap: 10,
    flexWrap: 'wrap',
  },
  attrLabelCol: {flex: 1, minWidth: 140},
  attrLabel: {fontSize: 11, color: colors.muted, fontWeight: '500', marginBottom: 2},
  attrValue: {fontSize: 15, fontWeight: '600', color: colors.ink, lineHeight: 22},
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
  itemTitle: {fontSize: 13, fontWeight: '600', color: colors.ink, flexShrink: 1, lineHeight: 21},
  followup: {backgroundColor: colors.surfaceWarm, marginTop: 12},
  question: {fontSize: 14, color: colors.ink, lineHeight: 23, marginTop: 10},
});

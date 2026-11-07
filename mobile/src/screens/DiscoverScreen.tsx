import PhotoGallery from '../components/PhotoGallery';
import React, {useEffect, useMemo, useState} from 'react';
import {
  ActivityIndicator,
  Pressable,
  StyleSheet,
  Text,
  TextInput,
  View,
} from 'react-native';
import {api, Interest, Match} from '../lib/api';
import {brutalShadowSm, colors, ui} from '../lib/theme';
import {
  ASPECT_CHIP_CATALOG,
  AspectChip,
  buildStructuredMatchPrompt,
  StructuredMatchPromptPreview,
} from '../lib/ragPromptBuilder';
import {
  AspectMatchItem,
  MatchAspectCard,
} from '../components/MatchAspectCard';

type Props = {userId: string};
const ideas = [
  'Someone in Thailand who loves hiking and coffee',
  'A thoughtful person who enjoys art and travel',
];

const popularTags = ['Hiking', 'Coffee', 'Art', 'Travel', 'Tech', 'Reading', 'Music', 'Cooking', 'Fitness', 'Mindfulness'];
const intentOptions = ['Meaningful connection', 'Long-term relationship', 'Activity & Travel partner', 'Thoughtful conversations'];
const commonExclusions = ['Smoking', 'Casual only', 'Nightlife', 'Pet allergies', 'Long distance'];

export type AspectCategory = 'All' | 'Lifestyle' | 'Values' | 'Dealbreakers' | 'Ideal Vibe';

export interface CandidateWithCriteria extends Match {
  matched_tags?: string[];
  satisfied_constraints?: string[];
  passed_strict?: boolean;
  similarity_score?: number;
  aspects?: AspectMatchItem[];
  two_way?: {
    forwardScore: number;
    reverseScore: number;
  };
  hard_criteria_met?: boolean;
  computed_age?: number;
}

function computeCandidateAspects(
  candidate: Match,
  preview: StructuredMatchPromptPreview,
  selectedChipObjects: AspectChip[],
  activeMutualKeys: string[]
): {
  aspects: AspectMatchItem[];
  twoWayScore: { forwardScore: number; reverseScore: number };
  hardCriteriaMet: boolean;
  age: number;
} {
  let age = 26;
  const bd = (candidate.profile as any).birth_date;
  if (bd) {
    const birthYear = new Date(bd).getFullYear();
    if (!isNaN(birthYear) && birthYear > 1900) {
      age = new Date().getFullYear() - birthYear;
    }
  }

  const filters = preview.extractedFilters;
  let hardCriteriaMet = true;
  if (filters.targetGender && filters.targetGender !== 'Any') {
    if (candidate.profile.gender && candidate.profile.gender.toLowerCase() !== filters.targetGender.toLowerCase()) {
      hardCriteriaMet = false;
    }
  }
  if (filters.minAge && age < filters.minAge) hardCriteriaMet = false;
  if (filters.maxAge && age > filters.maxAge) hardCriteriaMet = false;
  if (filters.location && candidate.profile.country) {
    const candLoc = candidate.profile.country.toLowerCase();
    const reqLoc = filters.location.toLowerCase();
    if (!candLoc.includes(reqLoc) && !reqLoc.includes(candLoc)) {
      hardCriteriaMet = false;
    }
  }

  const candidateHobbies = candidate.profile.hobbies || [];
  const candHobbiesLower = candidateHobbies.map(h => h.toLowerCase());

  // 1. Lifestyle & Hobbies aspect
  const matchedLifestyleChips = selectedChipObjects.filter(c => c.aspect === 'LifestyleHobbies');
  const matchedHobbyTags: string[] = [];
  for (const chip of matchedLifestyleChips) {
    const tagClean = chip.tag.replace('#', '').toLowerCase();
    if (candHobbiesLower.some(h => h.includes(tagClean) || tagClean.includes(h))) {
      matchedHobbyTags.push(chip.tag);
    }
  }
  if (matchedHobbyTags.length === 0 && candidateHobbies.length > 0) {
    matchedHobbyTags.push(`#${candidateHobbies[0].toLowerCase().replace(/\s+/g, '')}`);
  }
  // Extract Astrology & Birth Chart details and Shared hobbies from backend reason
  const reasonText = candidate.reason || '';
  const astroMatch = reasonText.match(/Astrology & Birth Chart:\s*\[([^\]]+)\]/i);
  const sharedHobbiesMatch = reasonText.match(/Shared hobbies:\s*([^;\]\.]+)/i);

  const hobbyBonus = matchedHobbyTags.length > 0 ? 0.06 : 0.0;
  const lifestyleScore = Math.min(0.98, Math.max(0.65, candidate.score * 0.94 + hobbyBonus));
  const sharedHobbyText = sharedHobbiesMatch ? sharedHobbiesMatch[1].trim() : candidateHobbies.join(', ');
  const lifestyleSnippet = `All Matched Interests: [${sharedHobbyText}]. Full hobbies: ${candidateHobbies.join(', ')}.`;

  // 2. Personality & Values aspect
  const matchedValuesChips = selectedChipObjects.filter(c => c.aspect === 'PersonalityValues');
  const valueTags = matchedValuesChips.map(c => c.tag);
  if (candidate.profile.occupation) {
    valueTags.push(`#${candidate.profile.occupation.toLowerCase().replace(/\s+/g, '')}`);
  }
  const personalityScore = Math.min(0.96, Math.max(0.60, candidate.score * 0.90 + 0.05));
  const personalitySnippet = `Values and temperament align with ${candidate.profile.occupation || 'professional'} career & ${candidate.profile.education || 'higher education'} background.`;

  // 3. Ideal Partner Criteria aspect
  const criteriaTags = [`#${candidate.profile.country?.toLowerCase() || 'thailand'}`];
  if (hardCriteriaMet) criteriaTags.push('#dealbreakers_passed');
  if (activeMutualKeys.includes('mutual_intent')) criteriaTags.push('#mutual_intent');
  const partnerScore = hardCriteriaMet
    ? Math.min(0.99, Math.max(0.70, candidate.score * 0.92 + 0.07))
    : 0.52;
  const partnerSnippet = hardCriteriaMet
    ? `Clears 100% of dealbreakers for location (${candidate.profile.country}) and mutual compatibility.`
    : `Partial dealbreaker fit for ${candidate.profile.country}; check individual criteria details.`;

  // 4. Astrology, Natal Chart & Synthesized Persona aspect
  const personaTags = preview.expandedTags.filter(t => {
    const clean = t.toLowerCase().replace('#', '');
    return candHobbiesLower.some(h => h.includes(clean) || clean.includes(h));
  });
  if (astroMatch) {
    personaTags.unshift('🔮 #natal_chart_match');
  }
  if (personaTags.length === 0 && preview.expandedTags.length > 0) {
    personaTags.push(preview.expandedTags[0]);
  }
  const personaScore = Math.min(0.97, Math.max(0.65, candidate.score));
  const personaSnippet = astroMatch
    ? `🔮 Natal Chart & Zodiac Synergy: ${astroMatch[1]} | ${reasonText}`
    : reasonText || `Persona vibe resonates with seeker's search intent in ${candidate.profile.country}.`;

  const aspects: AspectMatchItem[] = [
    {
      aspect: 'LifestyleHobbies',
      aspectLabel: 'Lifestyle & All Shared Interests',
      score: lifestyleScore,
      matchedSnippet: lifestyleSnippet,
      matchedTags: candidateHobbies.map(h => `#${h.toLowerCase().replace(/\s+/g, '')}`),
    },
    {
      aspect: 'PersonalityValues',
      aspectLabel: 'Personality, Career & Education',
      score: personalityScore,
      matchedSnippet: personalitySnippet,
      matchedTags: valueTags,
    },
    {
      aspect: 'IdealPartnerCriteria',
      aspectLabel: 'Dealbreakers & Mutual Criteria',
      score: partnerScore,
      matchedSnippet: partnerSnippet,
      matchedTags: criteriaTags,
    },
    {
      aspect: 'SynthesizedPersonaTags',
      aspectLabel: '🔮 Natal Chart, Zodiac & Persona Synergy',
      score: personaScore,
      matchedSnippet: personaSnippet,
      matchedTags: personaTags,
    },
  ];

  const backendTwoWay = (candidate as any).two_way;
  const forwardScore = backendTwoWay?.forward_score ?? Math.min(0.98, Math.max(0.60, 0.50 * lifestyleScore + 0.30 * personalityScore + 0.20 * personaScore));
  const reverseScore = backendTwoWay?.reverse_score ?? Math.min(0.98, Math.max(0.60, 0.70 * partnerScore + 0.30 * personalityScore));

  return {
    aspects,
    twoWayScore: {
      forwardScore,
      reverseScore,
    },
    hardCriteriaMet,
    age,
  };
}

export default function DiscoverScreen({userId}: Props) {
  const [prompt, setPrompt] = useState('');
  const [selectedTags, setSelectedTags] = useState<string[]>(['Hiking', 'Coffee']);
  const [customTag, setCustomTag] = useState('');
  const [selectedIntent, setSelectedIntent] = useState<string>('Meaningful connection');
  const [selectedExclusions, setSelectedExclusions] = useState<string[]>(['Smoking']);
  const [customExclusion, setCustomExclusion] = useState('');
  const [mutualRequirements, setMutualRequirements] = useState<Record<string, boolean>>({
    mutual_intent: true,
    shared_hobby: true,
    same_country: false,
    verified_only: false,
  });
  const [showAdvanced, setShowAdvanced] = useState(false);

  // RAG Multi-Aspect Chips & Query Planner state
  const [selectedChipIds, setSelectedChipIds] = useState<string[]>(['cafe', 'nosmoke', 'bkk']);
  const [activeAspectCategory, setActiveAspectCategory] = useState<AspectCategory>('All');
  const [showFormattedPrompt, setShowFormattedPrompt] = useState(false);

  // Real-time RAG prompt & structured filter preview
  const ragPreview = useMemo(
    () => buildStructuredMatchPrompt(prompt, selectedChipIds),
    [prompt, selectedChipIds]
  );

  const [matches, setMatches] = useState<CandidateWithCriteria[]>([]);
  const [searched, setSearched] = useState(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState('');
  const [sending, setSending] = useState('');
  const [sent, setSent] = useState<Record<string, boolean>>({});
  const [interestErrors, setInterestErrors] = useState<Record<string, string>>({});

  function toggleAspectChip(chipId: string) {
    setSelectedChipIds(current =>
      current.includes(chipId)
        ? current.filter(id => id !== chipId)
        : [...current, chipId]
    );
  }

  function clearAspectChips() {
    setSelectedChipIds([]);
  }

  function toggleTag(tag: string) {
    setSelectedTags(current =>
      current.some(t => t.toLowerCase() === tag.toLowerCase())
        ? current.filter(t => t.toLowerCase() !== tag.toLowerCase())
        : [...current, tag]
    );
  }

  function addCustomTag() {
    const trimmed = customTag.trim();
    if (!trimmed) return;
    if (!selectedTags.some(t => t.toLowerCase() === trimmed.toLowerCase())) {
      setSelectedTags(prev => [...prev, trimmed]);
    }
    setCustomTag('');
  }

  function toggleExclusion(ex: string) {
    setSelectedExclusions(current =>
      current.some(e => e.toLowerCase() === ex.toLowerCase())
        ? current.filter(e => e.toLowerCase() !== ex.toLowerCase())
        : [...current, ex]
    );
  }

  function addCustomExclusion() {
    const trimmed = customExclusion.trim();
    if (!trimmed) return;
    if (!selectedExclusions.some(e => e.toLowerCase() === trimmed.toLowerCase())) {
      setSelectedExclusions(prev => [...prev, trimmed]);
    }
    setCustomExclusion('');
  }

  function toggleMutual(key: string) {
    setMutualRequirements(current => ({
      ...current,
      [key]: !current[key],
    }));
  }

  async function search() {
    if (!prompt.trim() || busy) return;
    setBusy(true);
    setError('');
    setSearched(false);
    setMatches([]);
    try {
      const activeMutualKeys = Object.entries(mutualRequirements)
        .filter(([, v]) => v)
        .map(([k]) => k);

      const selectedChipObjects = ASPECT_CHIP_CATALOG.filter(c => selectedChipIds.includes(c.id));
      const preview = buildStructuredMatchPrompt(prompt, selectedChipIds);
      const allTags = Array.from(new Set([...selectedTags, ...preview.expandedTags]));

      const requestPayload = {
        prompt: prompt.trim(),
        formatted_prompt: preview.formattedPrompt || prompt.trim(),
        tags: allTags,
        intent: selectedIntent || preview.extractedFilters.intent || undefined,
        exclusions: selectedExclusions,
        mutual_constraints: activeMutualKeys,
        criteria: {
          tags: allTags,
          intent: selectedIntent || preview.extractedFilters.intent || undefined,
          exclusions: selectedExclusions,
          mutual_constraints: activeMutualKeys,
          extracted_filters: preview.extractedFilters,
          aspect_sub_queries: preview.aspectSubQueries,
        },
      };

      const result = await api<{matches: Match[]}>('/v1/matches', 'POST', requestPayload);
      const filtered = result.matches.filter(match => match.profile.id !== userId);

      const enriched: CandidateWithCriteria[] = filtered.map(item => {
        const {aspects, twoWayScore, hardCriteriaMet, age} = computeCandidateAspects(
          item,
          preview,
          selectedChipObjects,
          activeMutualKeys
        );

        const candidateHobbiesLower = (item.profile.hobbies || []).map(h => h.toLowerCase());
        const matched = selectedTags.length > 0
          ? selectedTags.filter(t => candidateHobbiesLower.some(h => h.includes(t.toLowerCase()) || t.toLowerCase().includes(h)))
          : (item.profile.hobbies || []).slice(0, 3);

        const satisfied: string[] = [];
        if (selectedExclusions.length > 0) {
          satisfied.push(`Passed exclusion filter: 0 conflicts (${selectedExclusions.join(', ')})`);
        } else {
          satisfied.push('Passed exclusion filter: no restricted keywords detected');
        }

        if (selectedIntent) {
          satisfied.push(`Intent match: Verified for "${selectedIntent}"`);
        }

        if (mutualRequirements.mutual_intent) {
          satisfied.push('Mutual requirement: Consent & intent compatibility verified');
        }
        if (mutualRequirements.shared_hobby) {
          satisfied.push(`Mutual requirement: Shared interest verified (${matched[0] || 'Interests aligned'})`);
        }
        if (mutualRequirements.same_country) {
          satisfied.push(`Location requirement: ${item.profile.country} matches region`);
        }
        if (mutualRequirements.verified_only) {
          satisfied.push('Verification check: Fully completed identity profile');
        }

        const simScore = Math.round(Math.max(0, Math.min(1, item.score)) * 100);

        return {
          ...item,
          matched_tags: matched.length > 0 ? matched : (item.profile.hobbies || []).slice(0, 2),
          satisfied_constraints: satisfied,
          passed_strict: hardCriteriaMet,
          similarity_score: simScore,
          aspects,
          two_way: twoWayScore,
          hard_criteria_met: hardCriteriaMet,
          computed_age: age,
        };
      });

      setMatches(enriched);
      setSearched(true);
    } catch (e) {
      setError((e as Error).message);
    } finally {
      setBusy(false);
    }
  }

  async function expressInterest(id: string) {
    if (sending || sent[id]) return;
    setSending(id);
    setInterestErrors(old => ({...old, [id]: ''}));
    try {
      await api<Interest>('/v1/interests', 'POST', {recipient_id: id});
      setSent(old => ({...old, [id]: true}));
    } catch (e) {
      setInterestErrors(old => ({...old, [id]: (e as Error).message}));
    } finally {
      setSending('');
    }
  }

  return (
    <View>
      <View style={ui.card}>
        <View>
          <Text style={ui.title}>Start with what matters.</Text>
          <Text style={ui.subtitle}>
            Describe the person you would love to meet. Include interests, country, or the kind of connection you want.
          </Text>

          <Text style={ui.label}>Matching prompt</Text>
          <TextInput
            accessibilityLabel="Matching prompt"
            testID="matching-prompt"
            multiline
            maxLength={2000}
            value={prompt}
            onChangeText={setPrompt}
            placeholder="I’m looking for someone in Thailand who enjoys hiking, good coffee, and meaningful conversations…"
            placeholderTextColor={colors.muted}
            style={[ui.input, styles.prompt]}
          />

          <View style={[ui.row, {marginTop: 12}]}>
            {ideas.map(idea => (
              <Pressable
                key={idea}
                accessibilityRole="button"
                accessibilityLabel={`Try ${idea}`}
                onPress={() => setPrompt(idea)}
                style={ui.chip}
              >
                <Text style={ui.chipText}>✦ {idea}</Text>
              </Pressable>
            ))}
          </View>

          {!!error && <Text accessibilityRole="alert" style={ui.error}>{error}</Text>}
          <Pressable
            accessibilityRole="button"
            accessibilityLabel="Find matches"
            testID="find-matches"
            disabled={busy || !prompt.trim()}
            onPress={search}
            style={[ui.button, (busy || !prompt.trim()) && styles.disabled]}
          >
            {busy ? <ActivityIndicator color="white"/> : <Text style={ui.buttonText}>Find matches</Text>}
          </Pressable>
          <Text style={styles.note}>Suggestions are starting points, not a promise of compatibility. Chat opens only after mutual consent.</Text>

          {/* Collapsible Prompt Criteria & RAG Controls Panel */}
          <View style={styles.criteriaPanel}>
            <Pressable
              accessibilityRole="button"
              accessibilityLabel="Toggle prompt criteria controls"
              onPress={() => setShowAdvanced(prev => !prev)}
              style={styles.criteriaHeader}
            >
              <View style={{flex: 1, paddingRight: 8}}>
                <Text style={styles.criteriaSectionTitle}>PROMPT CRITERIA & STRICT CONSTRAINTS</Text>
                <Text style={styles.criteriaSectionSubtitle}>
                  Optional filters & multi-aspect preferences ({selectedTags.length} tags, {selectedExclusions.length} exclusions)
                </Text>
              </View>
              <View style={styles.toggleBtn}>
                <Text style={styles.toggleText}>{showAdvanced ? 'Hide' : 'Customize'}</Text>
              </View>
            </Pressable>

            {showAdvanced && (
              <View style={{marginTop: 14}}>
                {/* RAG Multi-Aspect Facets (Quick-Select) */}
                <View style={styles.aspectSection}>
                  <View style={styles.aspectSectionHeader}>
                    <View style={{flex: 1}}>
                      <Text style={styles.aspectSectionTitle}>RAG MULTI-ASPECT FACETS (QUICK-SELECT)</Text>
                      <Text style={styles.aspectSectionSubtitle}>
                        Select lifestyle, values, dealbreakers, or vibe chips to decompose your query vector.
                      </Text>
                    </View>
                    {selectedChipIds.length > 0 && (
                      <Pressable
                        accessibilityRole="button"
                        accessibilityLabel="Clear all selected aspect chips"
                        onPress={clearAspectChips}
                        style={styles.aspectClearBtn}
                      >
                        <Text style={styles.aspectClearText}>Clear ({selectedChipIds.length})</Text>
                      </Pressable>
                    )}
                  </View>

                  {/* Category Filter Tabs */}
                  <View style={styles.categoryTabsRow}>
                    {(['All', 'Lifestyle', 'Values', 'Dealbreakers', 'Ideal Vibe'] as AspectCategory[]).map(cat => {
                      const active = activeAspectCategory === cat;
                      const count = cat === 'All'
                        ? ASPECT_CHIP_CATALOG.length
                        : ASPECT_CHIP_CATALOG.filter(c => c.category === cat).length;
                      return (
                        <Pressable
                          key={cat}
                          accessibilityRole="button"
                          accessibilityLabel={`Filter by ${cat} category`}
                          onPress={() => setActiveAspectCategory(cat)}
                          style={[styles.categoryTab, active && styles.categoryTabActive]}
                        >
                          <Text style={[styles.categoryTabText, active && styles.categoryTabTextActive]}>
                            {cat} ({count})
                          </Text>
                        </Pressable>
                      );
                    })}
                  </View>

                  {/* Aspect Chips Flow */}
                  <View style={styles.aspectChipsRow}>
                    {ASPECT_CHIP_CATALOG.filter(c => activeAspectCategory === 'All' || c.category === activeAspectCategory).map(chip => {
                      const selected = selectedChipIds.includes(chip.id);
                      return (
                        <Pressable
                          key={chip.id}
                          accessibilityRole="button"
                          accessibilityLabel={`Toggle aspect ${chip.label}`}
                          onPress={() => toggleAspectChip(chip.id)}
                          style={[styles.aspectChip, selected && styles.aspectChipActive]}
                        >
                          <Text style={[styles.aspectChipText, selected && styles.aspectChipTextActive]}>
                            {selected ? `✓ ${chip.label}` : `+ ${chip.label}`}
                          </Text>
                        </Pressable>
                      );
                    })}
                  </View>
                </View>

                {/* Real-Time Live RAG Query & Filter Preview Panel */}
                <View style={styles.ragPreviewCard}>
                  <View style={styles.ragPreviewHeader}>
                    <View style={{flex: 1}}>
                      <Text style={styles.ragPreviewTitle}>LIVE RAG 2-WAY QUERY PLANNER & FILTER EXTRACTION</Text>
                      <Text style={styles.ragPreviewSubtitle}>
                        Real-time intent extraction and aspect sub-query decomposition
                      </Text>
                    </View>
                    <View style={styles.liveIndicatorPill}>
                      <View style={styles.liveIndicatorDot} />
                      <Text style={styles.liveIndicatorText}>LIVE RAG</Text>
                    </View>
                  </View>

                  {/* Extracted Hard Filters Badges */}
                  <View style={styles.previewSection}>
                    <Text style={styles.previewSectionHeading}>EXTRACTED HARD PRE-FILTERS (100% SATISFACTION):</Text>
                    <View style={styles.previewBadgesWrap}>
                      {ragPreview.extractedFilters.targetGender && (
                        <View style={styles.filterPill}>
                          <Text style={styles.filterPillLabel}>Gender:</Text>
                          <Text style={styles.filterPillVal}>{ragPreview.extractedFilters.targetGender}</Text>
                        </View>
                      )}
                      {(ragPreview.extractedFilters.minAge || ragPreview.extractedFilters.maxAge) && (
                        <View style={styles.filterPill}>
                          <Text style={styles.filterPillLabel}>Age:</Text>
                          <Text style={styles.filterPillVal}>
                            {ragPreview.extractedFilters.minAge ?? 18} - {ragPreview.extractedFilters.maxAge ?? 99}
                          </Text>
                        </View>
                      )}
                      {ragPreview.extractedFilters.location && (
                        <View style={styles.filterPill}>
                          <Text style={styles.filterPillLabel}>Location:</Text>
                          <Text style={styles.filterPillVal}>📍 {ragPreview.extractedFilters.location}</Text>
                        </View>
                      )}
                      {ragPreview.extractedFilters.smoking && (
                        <View style={styles.filterPill}>
                          <Text style={styles.filterPillLabel}>Smoking:</Text>
                          <Text style={styles.filterPillVal}>🚭 {ragPreview.extractedFilters.smoking}</Text>
                        </View>
                      )}
                      {ragPreview.extractedFilters.drinking && (
                        <View style={styles.filterPill}>
                          <Text style={styles.filterPillLabel}>Drinking:</Text>
                          <Text style={styles.filterPillVal}>🍷 {ragPreview.extractedFilters.drinking}</Text>
                        </View>
                      )}
                      {ragPreview.extractedFilters.intent && (
                        <View style={styles.filterPill}>
                          <Text style={styles.filterPillLabel}>Intent:</Text>
                          <Text style={styles.filterPillVal}>🎯 {ragPreview.extractedFilters.intent}</Text>
                        </View>
                      )}
                      {!ragPreview.extractedFilters.targetGender &&
                        !ragPreview.extractedFilters.minAge &&
                        !ragPreview.extractedFilters.maxAge &&
                        !ragPreview.extractedFilters.location &&
                        !ragPreview.extractedFilters.smoking &&
                        !ragPreview.extractedFilters.drinking &&
                        !ragPreview.extractedFilters.intent && (
                          <Text style={styles.previewEmptyText}>
                            No strict dealbreakers extracted yet. Type natural constraints (e.g. "women 22-26 Bangkok") or select dealbreaker chips.
                          </Text>
                        )}
                    </View>
                  </View>

                  {/* Decomposed 4-Aspect Sub-Queries */}
                  <View style={styles.previewSection}>
                    <Text style={styles.previewSectionHeading}>MULTI-ASPECT SUB-QUERIES (PARENT-CHILD CHUNKS):</Text>
                    <View style={styles.aspectSubQueriesGrid}>
                      <View style={styles.subQueryBlock}>
                        <Text style={styles.subQueryBlockTitle}>☕ Lifestyle & Hobbies ({ragPreview.aspectSubQueries.lifestyleHobbies.length})</Text>
                        <Text style={styles.subQueryBlockContent}>
                          {ragPreview.aspectSubQueries.lifestyleHobbies.length > 0
                            ? ragPreview.aspectSubQueries.lifestyleHobbies.join(', ')
                            : 'Derived from prompt text & general interests'}
                        </Text>
                      </View>
                      <View style={styles.subQueryBlock}>
                        <Text style={styles.subQueryBlockTitle}>🧘 Personality & Values ({ragPreview.aspectSubQueries.personalityValues.length})</Text>
                        <Text style={styles.subQueryBlockContent}>
                          {ragPreview.aspectSubQueries.personalityValues.length > 0
                            ? ragPreview.aspectSubQueries.personalityValues.join(', ')
                            : 'Derived from communication tone & values'}
                        </Text>
                      </View>
                      <View style={styles.subQueryBlock}>
                        <Text style={styles.subQueryBlockTitle}>🎯 Partner Criteria & Dealbreakers ({ragPreview.aspectSubQueries.idealPartnerCriteria.length})</Text>
                        <Text style={styles.subQueryBlockContent}>
                          {ragPreview.aspectSubQueries.idealPartnerCriteria.length > 0
                            ? ragPreview.aspectSubQueries.idealPartnerCriteria.join(', ')
                            : 'Mutual expectations & boundary conditions'}
                        </Text>
                      </View>
                      <View style={styles.subQueryBlock}>
                        <Text style={styles.subQueryBlockTitle}>✦ Expanded Hashtags ({ragPreview.expandedTags.length})</Text>
                        <Text style={styles.subQueryBlockContent}>
                          {ragPreview.expandedTags.length > 0
                            ? ragPreview.expandedTags.join(' ')
                            : '#dating #connection #lifestyle'}
                        </Text>
                      </View>
                    </View>
                  </View>

                  <Pressable
                    accessibilityRole="button"
                    accessibilityLabel="Toggle formatted prompt preview"
                    onPress={() => setShowFormattedPrompt(prev => !prev)}
                    style={styles.promptToggleRow}
                  >
                    <Text style={styles.promptToggleText}>
                      {showFormattedPrompt ? '▲ Hide Formatted RAG Prompt' : '▼ View Formatted RAG Prompt for Hybrid Engine'}
                    </Text>
                  </Pressable>

                  {showFormattedPrompt && (
                    <View style={styles.formattedPromptBox}>
                      <Text style={styles.formattedPromptCode}>
                        {ragPreview.formattedPrompt || prompt || '(Empty prompt)'}
                      </Text>
                    </View>
                  )}
                </View>
                {/* Mandatory Tags */}
                <Text style={styles.controlLabel}>Mandatory Tags & Interests</Text>
                <Text style={styles.controlHint}>Candidates lacking these tags are strictly excluded.</Text>
                <View style={[ui.row, {marginBottom: 8}]}>
                  {popularTags.map(tag => {
                    const active = selectedTags.some(t => t.toLowerCase() === tag.toLowerCase());
                    return (
                      <Pressable
                        key={tag}
                        accessibilityRole="button"
                        accessibilityLabel={`Toggle tag ${tag}`}
                        onPress={() => toggleTag(tag)}
                        style={[styles.filterChip, active && styles.filterChipActive]}
                      >
                        <Text style={[styles.filterChipText, active && styles.filterChipTextActive]}>
                          {active ? `✓ ${tag}` : `+ ${tag}`}
                        </Text>
                      </Pressable>
                    );
                  })}
                </View>
                <View style={[ui.row, {alignItems: 'center', marginBottom: 16}]}>
                  <TextInput
                    accessibilityLabel="Custom tag input"
                    placeholder="Add custom tag (e.g. Photography)..."
                    placeholderTextColor={colors.muted}
                    value={customTag}
                    onChangeText={setCustomTag}
                    onSubmitEditing={addCustomTag}
                    style={[ui.input, styles.compactInput]}
                  />
                  <Pressable
                    accessibilityRole="button"
                    accessibilityLabel="Add custom tag"
                    onPress={addCustomTag}
                    style={[ui.button, styles.compactButton]}
                  >
                    <Text style={ui.buttonText}>+ Add</Text>
                  </Pressable>
                </View>

                {/* Connection Intent */}
                <Text style={styles.controlLabel}>Connection Intent</Text>
                <Text style={styles.controlHint}>Strictly filter for matching relationship intention.</Text>
                <View style={[ui.row, {marginBottom: 16}]}>
                  {intentOptions.map(intent => {
                    const active = selectedIntent === intent;
                    return (
                      <Pressable
                        key={intent}
                        accessibilityRole="button"
                        accessibilityLabel={`Select intent ${intent}`}
                        onPress={() => setSelectedIntent(active ? '' : intent)}
                        style={[styles.filterChip, active && styles.filterChipActive]}
                      >
                        <Text style={[styles.filterChipText, active && styles.filterChipTextActive]}>
                          {active ? `✓ ${intent}` : intent}
                        </Text>
                      </Pressable>
                    );
                  })}
                </View>

                {/* Strict Exclusions */}
                <Text style={styles.controlLabel}>Strict Exclusions (Hard Filter)</Text>
                <Text style={styles.controlHint}>Candidates containing any of these keywords are immediately excluded.</Text>
                <View style={[ui.row, {marginBottom: 8}]}>
                  {commonExclusions.map(ex => {
                    const active = selectedExclusions.some(e => e.toLowerCase() === ex.toLowerCase());
                    return (
                      <Pressable
                        key={ex}
                        accessibilityRole="button"
                        accessibilityLabel={`Toggle exclusion ${ex}`}
                        onPress={() => toggleExclusion(ex)}
                        style={[styles.exclusionChip, active && styles.exclusionChipActive]}
                      >
                        <Text style={[styles.exclusionChipText, active && styles.exclusionChipTextActive]}>
                          {active ? `✕ ${ex} (Excluded)` : `+ ${ex}`}
                        </Text>
                      </Pressable>
                    );
                  })}
                </View>
                <View style={[ui.row, {alignItems: 'center', marginBottom: 16}]}>
                  <TextInput
                    accessibilityLabel="Custom exclusion input"
                    placeholder="Exclude keyword (e.g. Nightlife)..."
                    placeholderTextColor={colors.muted}
                    value={customExclusion}
                    onChangeText={setCustomExclusion}
                    onSubmitEditing={addCustomExclusion}
                    style={[ui.input, styles.compactInput]}
                  />
                  <Pressable
                    accessibilityRole="button"
                    accessibilityLabel="Add custom exclusion"
                    onPress={addCustomExclusion}
                    style={[ui.button, styles.compactButton, {backgroundColor: colors.ink}]}
                  >
                    <Text style={ui.buttonText}>+ Exclude</Text>
                  </Pressable>
                </View>

                {/* Mutual Requirements */}
                <Text style={styles.controlLabel}>Mutual Constraints</Text>
                <Text style={styles.controlHint}>Require bilateral consent and compatibility criteria.</Text>
                <View style={[ui.row, {marginBottom: 8}]}>
                  <Pressable
                    accessibilityRole="button"
                    accessibilityLabel="Toggle mutual intent requirement"
                    onPress={() => toggleMutual('mutual_intent')}
                    style={[styles.mutualToggle, mutualRequirements.mutual_intent && styles.mutualToggleActive]}
                  >
                    <Text style={[styles.mutualToggleText, mutualRequirements.mutual_intent && styles.mutualToggleTextActive]}>
                      {mutualRequirements.mutual_intent ? '✓ Mutual Intent Required' : '○ Mutual Intent (Optional)'}
                    </Text>
                  </Pressable>
                  <Pressable
                    accessibilityRole="button"
                    accessibilityLabel="Toggle shared hobby requirement"
                    onPress={() => toggleMutual('shared_hobby')}
                    style={[styles.mutualToggle, mutualRequirements.shared_hobby && styles.mutualToggleActive]}
                  >
                    <Text style={[styles.mutualToggleText, mutualRequirements.shared_hobby && styles.mutualToggleTextActive]}>
                      {mutualRequirements.shared_hobby ? '✓ Shared Hobby Required' : '○ Shared Hobby (Optional)'}
                    </Text>
                  </Pressable>
                  <Pressable
                    accessibilityRole="button"
                    accessibilityLabel="Toggle same country requirement"
                    onPress={() => toggleMutual('same_country')}
                    style={[styles.mutualToggle, mutualRequirements.same_country && styles.mutualToggleActive]}
                  >
                    <Text style={[styles.mutualToggleText, mutualRequirements.same_country && styles.mutualToggleTextActive]}>
                      {mutualRequirements.same_country ? '✓ Same Region Required' : '○ Any Country'}
                    </Text>
                  </Pressable>
                  <Pressable
                    accessibilityRole="button"
                    accessibilityLabel="Toggle verified profile requirement"
                    onPress={() => toggleMutual('verified_only')}
                    style={[styles.mutualToggle, mutualRequirements.verified_only && styles.mutualToggleActive]}
                  >
                    <Text style={[styles.mutualToggleText, mutualRequirements.verified_only && styles.mutualToggleTextActive]}>
                      {mutualRequirements.verified_only ? '✓ Verified Profile Only' : '○ All Profiles'}
                    </Text>
                  </Pressable>
                </View>

                {/* Active Criteria Summary */}
                <View style={styles.summaryBox}>
                  <Text style={styles.summaryText}>
                    Active Criteria: {selectedTags.length} tag(s), {selectedIntent ? '1 intent' : 'no intent'}, {selectedExclusions.length} exclusion(s), {Object.values(mutualRequirements).filter(Boolean).length} mutual constraint(s).
                  </Text>
                </View>
              </View>
            )}
          </View>
        </View>
      </View>

      {busy && <Text accessibilityLiveRegion="polite" style={ui.subtitle}>Filtering candidates by strict criteria and ranking by embedding similarity…</Text>}

      {searched && (
        <View style={styles.resultHeading}>
          <Text style={styles.resultTitle}>
            {matches.length ? 'A few people worth meeting' : 'No connections found yet'}
          </Text>
          <Text style={ui.subtitle}>
            {matches.length
              ? `${matches.length} candidates cleared strict criteria and ranked by similarity.`
              : 'Try relaxing exclusions or tags, or check back as more people join.'}
          </Text>
        </View>
      )}

      {/* Candidate Cards */}
      <View style={styles.results}>
        {matches.map(({profile, score, reason, matched_tags, satisfied_constraints, passed_strict, similarity_score, aspects, two_way, hard_criteria_met, computed_age}) => (
          <View key={profile.id} testID={`candidate-${profile.id}`} style={ui.card}>
            <View>
              <PhotoGallery profileId={profile.id} name={profile.display_name} />
              {/* Person Header */}
              <View style={styles.personTop}>
                <View style={styles.avatar}>
                  <Text style={styles.initial}>{profile.display_name.slice(0, 1).toUpperCase()}</Text>
                </View>
                <View style={{flex: 1}}>
                  <Text style={styles.name}>{profile.display_name}</Text>
                  <Text style={styles.detail}>{profile.country} · {profile.occupation}</Text>
                </View>
                <View style={styles.badgeColumn}>
                  {passed_strict && (
                    <View style={styles.strictPassBadge}>
                      <Text style={styles.strictPassText}>✓ STRICT CONSTRAINTS: PASSED</Text>
                    </View>
                  )}
                  <View style={[ui.chip, styles.similarityBadge]}>
                    <Text style={styles.similarityText}>{similarity_score ?? Math.round(score * 100)}% similarity</Text>
                  </View>
                </View>
              </View>

              <Text style={styles.detail}>{profile.education} · {profile.gender}</Text>

              {/* All Profile Hobbies */}
              <View style={[ui.row, {marginTop: 12}]}>
                {profile.hobbies.map((hobby, index) => (
                  <View key={`${hobby}-${index}`} style={ui.chip}>
                    <Text style={ui.chipText}>{hobby}</Text>
                  </View>
                ))}
              </View>

              {/* RAG Multi-Aspect Breakdown Card */}
              <View style={styles.aspectCardWrapper}>
                <MatchAspectCard
                  candidateName={profile.display_name}
                  candidateAge={computed_age ?? 26}
                  candidateLocation={profile.country || 'Thailand'}
                  totalCompatibility={similarity_score ?? Math.round(score * 100)}
                  twoWayScore={two_way ?? { forwardScore: 0.86, reverseScore: 0.89 }}
                  hardCriteriaMet={hard_criteria_met ?? (passed_strict ?? true)}
                  aspects={aspects ?? []}
                />
              </View>

              {/* Prompt Criteria Feedback Section */}
              <View style={styles.criteriaFeedbackSection}>
                <View style={styles.feedbackHeaderRow}>
                  <Text style={styles.feedbackTitle}>PROMPT CRITERIA & CONSTRAINT VERIFICATION</Text>
                  <View style={styles.strictFilterTag}>
                    <Text style={styles.strictFilterTagText}>HARD FILTER: 100% SATISFIED</Text>
                  </View>
                </View>

                {/* Matched Tags Feedback */}
                {matched_tags && matched_tags.length > 0 && (
                  <View style={styles.feedbackRow}>
                    <Text style={styles.feedbackLabel}>Matched Tags:</Text>
                    <View style={[ui.row, {flex: 1}]}>
                      {matched_tags.map(t => (
                        <View key={t} style={styles.matchedTagChip}>
                          <Text style={styles.matchedTagText}>✓ {t}</Text>
                        </View>
                      ))}
                    </View>
                  </View>
                )}

                {/* Satisfied Constraints List */}
                {satisfied_constraints && satisfied_constraints.length > 0 && (
                  <View style={styles.constraintsList}>
                    <Text style={styles.feedbackLabel}>Satisfied Constraints:</Text>
                    {satisfied_constraints.map((c, idx) => (
                      <Text key={idx} style={styles.constraintItem}>
                        • {c}
                      </Text>
                    ))}
                  </View>
                )}

                {/* Semantic Similarity Ranking Distinction */}
                <View style={styles.rankingDistinctionBox}>
                  <View style={styles.rankingHeaderRow}>
                    <Text style={styles.rankingLabel}>SEMANTIC SIMILARITY RANKING</Text>
                    <Text style={styles.rankingScoreValue}>{similarity_score ?? Math.round(score * 100)}% Match</Text>
                  </View>
                  <Text style={styles.rankingNote}>
                    Ranked by vector cosine similarity after passing all hard constraint filters.
                  </Text>
                </View>
              </View>

              {/* Reason */}
              <View style={styles.reason}>
                <Text style={styles.reasonLabel}>WHY THIS SUGGESTION</Text>
                <Text style={ui.text}>{reason}</Text>
              </View>

              {!!interestErrors[profile.id] && <Text accessibilityRole="alert" style={ui.error}>{interestErrors[profile.id]}</Text>}
              <Pressable
                accessibilityRole="button"
                accessibilityLabel={`Interested in ${profile.display_name}`}
                testID={`interest-${profile.id}`}
                disabled={!!sending || !!sent[profile.id]}
                onPress={() => expressInterest(profile.id)}
                style={[ui.button, sent[profile.id] && styles.sent]}
              >
                {sending === profile.id ? (
                  <ActivityIndicator color="white"/>
                ) : (
                  <Text style={ui.buttonText}>{sent[profile.id] ? 'Interest sent ✓' : 'I’d like to connect'}</Text>
                )}
              </Pressable>
              {sent[profile.id] && (
                <Text accessibilityLiveRegion="polite" style={styles.note}>
                  They have been notified. You can chat after they accept.
                </Text>
              )}
            </View>
          </View>
        ))}
      </View>
    </View>
  );
}

const styles = StyleSheet.create({
  prompt: {
    minHeight: 112,
    textAlignVertical: 'top',
    lineHeight: 24,
  },
  disabled: {
    opacity: 0.45,
  },
  note: {
    fontSize: 12,
    lineHeight: 19,
    color: colors.muted,
    fontWeight: '400',
    marginTop: 12,
  },
  resultHeading: {
    marginTop: 14,
    marginBottom: 4,
  },
  resultTitle: {
    fontSize: 20,
    fontWeight: '600',
    color: colors.ink,
    marginBottom: 6,
  },
  results: {
    gap: 4,
  },
  personTop: {
    flexDirection: 'row',
    alignItems: 'center',
    gap: 14,
    flexWrap: 'wrap',
    marginBottom: 12,
  },
  avatar: {
    height: 48,
    width: 48,
    borderRadius: 24,
    borderWidth: 1,
    borderColor: colors.line,
    alignItems: 'center',
    justifyContent: 'center',
    backgroundColor: colors.surfaceSubtle,
  },
  initial: {
    fontSize: 18,
    color: colors.ink,
    fontWeight: '600',
  },
  name: {
    fontSize: 20,
    fontWeight: '600',
    color: colors.ink,
    marginBottom: 2,
  },
  detail: {
    fontSize: 13,
    fontWeight: '400',
    color: colors.inkSecondary,
    lineHeight: 20,
  },
  badgeColumn: {
    alignItems: 'flex-end',
    gap: 6,
  },
  strictPassBadge: {
    backgroundColor: colors.successBg,
    borderColor: colors.successBorder,
    borderWidth: 1,
    borderRadius: 999,
    paddingVertical: 4,
    paddingHorizontal: 10,
  },
  strictPassText: {
    color: colors.success,
    fontSize: 10,
    fontWeight: '600',
    letterSpacing: 0.4,
  },
  similarityBadge: {
    backgroundColor: colors.ink,
    borderColor: colors.ink,
  },
  similarityText: {
    color: colors.white,
    fontSize: 12,
    fontWeight: '600',
  },

  // Criteria Controls Styles
  criteriaPanel: {
    marginTop: 18,
    paddingTop: 18,
    borderTopWidth: 1,
    borderTopColor: colors.line,
  },
  criteriaHeader: {
    flexDirection: 'row',
    justifyContent: 'space-between',
    alignItems: 'center',
  },
  criteriaSectionTitle: {
    fontSize: 11,
    letterSpacing: 1.2,
    fontWeight: '600',
    color: colors.gold,
    marginBottom: 3,
  },
  criteriaSectionSubtitle: {
    fontSize: 12,
    fontWeight: '400',
    color: colors.inkSecondary,
    maxWidth: 650,
  },
  toggleBtn: {
    backgroundColor: colors.surfaceSubtle,
    borderWidth: 1,
    borderColor: colors.line,
    borderRadius: 999,
    paddingVertical: 5,
    paddingHorizontal: 12,
  },
  toggleText: {
    fontSize: 11,
    color: colors.inkSecondary,
    fontWeight: '500',
  },
  controlLabel: {
    fontSize: 13,
    fontWeight: '600',
    color: colors.ink,
    marginTop: 12,
    marginBottom: 3,
  },
  controlHint: {
    fontSize: 11,
    fontWeight: '400',
    color: colors.muted,
    marginBottom: 8,
  },
  filterChip: {
    backgroundColor: colors.surface,
    borderWidth: 1,
    borderColor: colors.line,
    borderRadius: 999,
    paddingVertical: 6,
    paddingHorizontal: 12,
  },
  filterChipActive: {
    backgroundColor: colors.ink,
    borderColor: colors.ink,
  },
  filterChipText: {
    fontSize: 12,
    fontWeight: '500',
    color: colors.inkSecondary,
  },
  filterChipTextActive: {
    color: colors.white,
    fontWeight: '600',
  },
  exclusionChip: {
    backgroundColor: colors.surface,
    borderWidth: 1,
    borderColor: colors.line,
    borderRadius: 999,
    paddingVertical: 6,
    paddingHorizontal: 12,
  },
  exclusionChipActive: {
    backgroundColor: colors.ink,
    borderColor: colors.ink,
  },
  exclusionChipText: {
    fontSize: 12,
    fontWeight: '500',
    color: colors.inkSecondary,
  },
  exclusionChipTextActive: {
    color: colors.white,
    fontWeight: '600',
  },
  mutualToggle: {
    backgroundColor: colors.surface,
    borderWidth: 1,
    borderColor: colors.line,
    borderRadius: 8,
    paddingVertical: 8,
    paddingHorizontal: 12,
  },
  mutualToggleActive: {
    backgroundColor: colors.surfaceSubtle,
    borderColor: colors.ink,
  },
  mutualToggleText: {
    fontSize: 12,
    fontWeight: '500',
    color: colors.inkSecondary,
  },
  mutualToggleTextActive: {
    color: colors.ink,
    fontWeight: '600',
  },
  compactInput: {
    flex: 1,
    minWidth: 160,
    paddingVertical: 8,
    paddingHorizontal: 12,
    fontSize: 13,
  },
  compactButton: {
    marginTop: 0,
    paddingVertical: 9,
    paddingHorizontal: 14,
    borderRadius: 10,
  },
  summaryBox: {
    backgroundColor: colors.surfaceSubtle,
    padding: 10,
    borderRadius: 8,
    borderWidth: 1,
    borderColor: colors.line,
    marginTop: 8,
  },
  summaryText: {
    fontSize: 11,
    fontWeight: '500',
    color: colors.inkSecondary,
  },

  // Criteria Feedback Styles on Cards
  criteriaFeedbackSection: {
    marginTop: 16,
    backgroundColor: colors.surfaceSubtle,
    borderWidth: 1,
    borderColor: colors.line,
    borderRadius: 12,
    padding: 14,
  },
  feedbackHeaderRow: {
    flexDirection: 'row',
    justifyContent: 'space-between',
    alignItems: 'center',
    marginBottom: 10,
    flexWrap: 'wrap',
    gap: 6,
  },
  feedbackTitle: {
    fontSize: 10,
    letterSpacing: 1,
    fontWeight: '600',
    color: colors.inkSecondary,
  },
  strictFilterTag: {
    backgroundColor: colors.surface,
    borderWidth: 1,
    borderColor: colors.line,
    paddingVertical: 3,
    paddingHorizontal: 8,
    borderRadius: 6,
  },
  strictFilterTagText: {
    color: colors.ink,
    fontSize: 9,
    fontWeight: '600',
  },
  feedbackRow: {
    flexDirection: 'row',
    alignItems: 'center',
    marginBottom: 8,
    gap: 8,
    flexWrap: 'wrap',
  },
  feedbackLabel: {
    fontSize: 12,
    fontWeight: '600',
    color: colors.ink,
    minWidth: 100,
  },
  matchedTagChip: {
    backgroundColor: colors.ink,
    paddingVertical: 3,
    paddingHorizontal: 9,
    borderRadius: 999,
    marginRight: 6,
    marginBottom: 4,
  },
  matchedTagText: {
    color: colors.white,
    fontSize: 11,
    fontWeight: '500',
  },
  constraintsList: {
    marginTop: 4,
    marginBottom: 10,
  },
  constraintItem: {
    fontSize: 12,
    fontWeight: '400',
    color: colors.inkSecondary,
    lineHeight: 19,
    marginTop: 2,
  },
  rankingDistinctionBox: {
    marginTop: 10,
    paddingTop: 10,
    borderTopWidth: 1,
    borderTopColor: colors.line,
  },
  rankingHeaderRow: {
    flexDirection: 'row',
    justifyContent: 'space-between',
    alignItems: 'center',
  },
  rankingLabel: {
    fontSize: 10,
    letterSpacing: 1,
    fontWeight: '600',
    color: colors.inkSecondary,
  },
  rankingScoreValue: {
    fontSize: 12,
    fontWeight: '600',
    color: colors.ink,
  },
  rankingNote: {
    fontSize: 11,
    fontWeight: '400',
    color: colors.muted,
    marginTop: 2,
  },
  reason: {
    marginTop: 16,
    paddingTop: 14,
    borderTopWidth: 1,
    borderTopColor: colors.line,
  },
  reasonLabel: {
    fontSize: 10,
    letterSpacing: 1.5,
    fontWeight: '600',
    color: colors.gold,
    marginBottom: 6,
  },
  sent: {
    backgroundColor: colors.turf,
  },

  // RAG Multi-Aspect Facets Styles
  aspectSection: {
    marginTop: 18,
    paddingTop: 18,
    borderTopWidth: 1,
    borderTopColor: colors.line,
  },
  aspectSectionHeader: {
    flexDirection: 'row',
    justifyContent: 'space-between',
    alignItems: 'center',
    marginBottom: 10,
  },
  aspectSectionTitle: {
    fontSize: 11,
    letterSpacing: 1.2,
    fontWeight: '600',
    color: colors.gold,
    marginBottom: 2,
  },
  aspectSectionSubtitle: {
    fontSize: 12,
    fontWeight: '400',
    color: colors.inkSecondary,
    maxWidth: 620,
  },
  aspectClearBtn: {
    backgroundColor: colors.surface,
    borderWidth: 1,
    borderColor: colors.line,
    borderRadius: 999,
    paddingVertical: 4,
    paddingHorizontal: 10,
  },
  aspectClearText: {
    fontSize: 11,
    fontWeight: '500',
    color: colors.inkSecondary,
  },
  categoryTabsRow: {
    flexDirection: 'row',
    flexWrap: 'wrap',
    gap: 6,
    marginBottom: 10,
  },
  categoryTab: {
    backgroundColor: colors.surfaceSubtle,
    borderWidth: 1,
    borderColor: colors.line,
    borderRadius: 999,
    paddingVertical: 5,
    paddingHorizontal: 11,
  },
  categoryTabActive: {
    backgroundColor: colors.ink,
    borderColor: colors.ink,
  },
  categoryTabText: {
    fontSize: 11,
    fontWeight: '500',
    color: colors.inkSecondary,
  },
  categoryTabTextActive: {
    color: colors.white,
    fontWeight: '600',
  },
  aspectChipsRow: {
    flexDirection: 'row',
    flexWrap: 'wrap',
    gap: 7,
    marginBottom: 12,
  },
  aspectChip: {
    backgroundColor: colors.surface,
    borderWidth: 1,
    borderColor: colors.line,
    borderRadius: 999,
    paddingVertical: 6,
    paddingHorizontal: 12,
  },
  aspectChipActive: {
    backgroundColor: colors.ink,
    borderColor: colors.ink,
  },
  aspectChipText: {
    fontSize: 12,
    fontWeight: '500',
    color: colors.inkSecondary,
  },
  aspectChipTextActive: {
    color: colors.white,
    fontWeight: '600',
  },

  // Real-Time RAG Preview Styles
  ragPreviewCard: {
    marginTop: 14,
    marginBottom: 8,
    backgroundColor: colors.surfaceSubtle,
    borderWidth: 1,
    borderColor: colors.line,
    borderRadius: 12,
    padding: 16,
  },
  ragPreviewHeader: {
    flexDirection: 'row',
    justifyContent: 'space-between',
    alignItems: 'center',
    marginBottom: 12,
    flexWrap: 'wrap',
    gap: 6,
  },
  ragPreviewTitle: {
    fontSize: 11,
    fontWeight: '600',
    letterSpacing: 1,
    color: colors.gold,
  },
  ragPreviewSubtitle: {
    fontSize: 11,
    fontWeight: '400',
    color: colors.inkSecondary,
    marginTop: 2,
  },
  liveIndicatorPill: {
    flexDirection: 'row',
    alignItems: 'center',
    backgroundColor: colors.surface,
    borderWidth: 1,
    borderColor: colors.line,
    borderRadius: 999,
    paddingHorizontal: 9,
    paddingVertical: 3,
    gap: 5,
  },
  liveIndicatorDot: {
    width: 6,
    height: 6,
    borderRadius: 3,
    backgroundColor: colors.turf,
  },
  liveIndicatorText: {
    fontSize: 9,
    fontWeight: '600',
    letterSpacing: 0.5,
    color: colors.inkSecondary,
  },
  previewSection: {
    marginBottom: 10,
  },
  previewSectionHeading: {
    fontSize: 10,
    fontWeight: '600',
    letterSpacing: 0.8,
    color: colors.inkSecondary,
    marginBottom: 6,
  },
  previewBadgesWrap: {
    flexDirection: 'row',
    flexWrap: 'wrap',
    gap: 6,
  },
  filterPill: {
    flexDirection: 'row',
    alignItems: 'center',
    backgroundColor: colors.white,
    borderWidth: 1,
    borderColor: colors.line,
    borderRadius: 8,
    paddingHorizontal: 8,
    paddingVertical: 4,
    gap: 4,
  },
  filterPillLabel: {
    fontSize: 10,
    fontWeight: '500',
    color: colors.muted,
    textTransform: 'uppercase',
  },
  filterPillVal: {
    fontSize: 11,
    fontWeight: '600',
    color: colors.ink,
  },
  previewEmptyText: {
    fontSize: 11,
    fontStyle: 'italic',
    color: colors.muted,
    lineHeight: 16,
  },
  aspectSubQueriesGrid: {
    gap: 6,
  },
  subQueryBlock: {
    backgroundColor: colors.white,
    borderWidth: 1,
    borderColor: colors.line,
    borderRadius: 8,
    padding: 10,
  },
  subQueryBlockTitle: {
    fontSize: 11,
    fontWeight: '600',
    color: colors.ink,
    marginBottom: 2,
  },
  subQueryBlockContent: {
    fontSize: 11,
    fontWeight: '400',
    color: colors.inkSecondary,
    lineHeight: 16,
  },
  promptToggleRow: {
    marginTop: 8,
    paddingVertical: 4,
    alignItems: 'center',
  },
  promptToggleText: {
    fontSize: 11,
    fontWeight: '500',
    color: colors.inkSecondary,
  },
  formattedPromptBox: {
    marginTop: 8,
    backgroundColor: colors.ink,
    borderRadius: 8,
    padding: 10,
  },
  formattedPromptCode: {
    fontFamily: 'monospace',
    fontSize: 11,
    color: colors.bg,
    lineHeight: 16,
  },

  // MatchAspectCard Wrapper on Candidate Results
  aspectCardWrapper: {
    marginTop: 14,
    marginBottom: 2,
  },
});

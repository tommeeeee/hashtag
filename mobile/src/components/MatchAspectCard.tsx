import React, { useState } from 'react';
import { View, Text, StyleSheet, TouchableOpacity } from 'react-native';
import { colors } from '../lib/theme';

export interface AspectMatchItem {
  aspect: 'LifestyleHobbies' | 'PersonalityValues' | 'IdealPartnerCriteria' | 'SynthesizedPersonaTags';
  aspectLabel: string;
  score: number; // 0 to 1 or 0 to 100
  matchedSnippet: string;
  matchedTags: string[];
}

export interface MatchAspectCardProps {
  candidateName: string;
  candidateAge: number;
  candidateLocation: string;
  avatarUrl?: string;
  totalCompatibility: number; // e.g. 94%
  twoWayScore: {
    forwardScore: number;
    reverseScore: number;
  };
  hardCriteriaMet: boolean;
  aspects: AspectMatchItem[];
  onPressProfile?: () => void;
}

export const MatchAspectCard: React.FC<MatchAspectCardProps> = ({
  candidateName,
  candidateAge,
  candidateLocation,
  totalCompatibility,
  twoWayScore,
  hardCriteriaMet,
  aspects,
  onPressProfile,
}) => {
  const [expanded, setExpanded] = useState<boolean>(true);

  const displayTotal = totalCompatibility <= 1.0 ? Math.round(totalCompatibility * 100) : Math.round(totalCompatibility);
  const forwardPercent = twoWayScore.forwardScore <= 1.0 ? Math.round(twoWayScore.forwardScore * 100) : Math.round(twoWayScore.forwardScore);
  const reversePercent = twoWayScore.reverseScore <= 1.0 ? Math.round(twoWayScore.reverseScore * 100) : Math.round(twoWayScore.reverseScore);

  return (
    <View style={styles.card}>
      {/* Header */}
      <View style={styles.headerRow}>
        <View style={styles.nameBlock}>
          <Text style={styles.candidateName}>
            {candidateName}, {candidateAge}
          </Text>
          <Text style={styles.candidateLocation}>📍 {candidateLocation}</Text>
        </View>
        <View style={styles.compatBadge}>
          <Text style={styles.compatNumber}>{displayTotal}%</Text>
          <Text style={styles.compatLabel}>Match</Text>
        </View>
      </View>

      {/* Hard Criteria Status */}
      <View style={styles.statusRow}>
        {hardCriteriaMet ? (
          <View style={styles.criteriaBadgeMet}>
            <Text style={styles.criteriaTextMet}>✓ Meets all dealbreakers</Text>
          </View>
        ) : (
          <View style={styles.criteriaBadgeWarning}>
            <Text style={styles.criteriaTextWarning}>⚠ Check dealbreakers</Text>
          </View>
        )}
      </View>

      {/* Two-Way Compatibility Bar */}
      <View style={styles.twoWayContainer}>
        <Text style={styles.sectionTitle}>Two-Way Mutual Compatibility</Text>
        <View style={styles.twoWayScores}>
          <View style={styles.twoWayItem}>
            <Text style={styles.twoWayLabel}>Forward Match (You → Them):</Text>
            <Text style={styles.twoWayValue}>{forwardPercent}%</Text>
          </View>
          <View style={styles.progressBarBg}>
            <View style={[styles.progressBarFill, { width: `${Math.min(100, Math.max(0, forwardPercent))}%` }]} />
          </View>

          <View style={[styles.twoWayItem, { marginTop: 6 }]}>
            <Text style={styles.twoWayLabel}>Reverse Fit (Them → You):</Text>
            <Text style={styles.twoWayValue}>{reversePercent}%</Text>
          </View>
          <View style={styles.progressBarBg}>
            <View
              style={[
                styles.progressBarFill,
                { width: `${Math.min(100, Math.max(0, reversePercent))}%`, backgroundColor: colors.gold },
              ]}
            />
          </View>
        </View>
      </View>

      {/* Aspect Decomposition Accordion Toggle */}
      <TouchableOpacity
        style={styles.toggleRow}
        onPress={() => setExpanded(!expanded)}
        activeOpacity={0.7}
      >
        <Text style={styles.toggleText}>
          {expanded ? '▲ Hide Aspect Breakdown' : '▼ View Matched Aspects & Snippets'}
        </Text>
      </TouchableOpacity>

      {/* Aspect Breakdown List */}
      {expanded && (
        <View style={styles.aspectsList}>
          {aspects.map((item, index) => {
            const aspectScorePercent =
              item.score <= 1.0 ? Math.round(item.score * 100) : Math.round(item.score);

            return (
              <View key={`${item.aspect}-${index}`} style={styles.aspectItem}>
                <View style={styles.aspectHeader}>
                  <Text style={styles.aspectTitle}>{item.aspectLabel}</Text>
                  <Text style={styles.aspectScore}>{aspectScorePercent}%</Text>
                </View>

                {item.matchedSnippet ? (
                  <Text style={styles.snippetText}>"{item.matchedSnippet}"</Text>
                ) : null}

                {item.matchedTags && item.matchedTags.length > 0 ? (
                  <View style={styles.tagWrap}>
                    {item.matchedTags.map((tag, tIdx) => (
                      <View key={tIdx} style={styles.tagPill}>
                        <Text style={styles.tagText}>{tag}</Text>
                      </View>
                    ))}
                  </View>
                ) : null}
              </View>
            );
          })}
        </View>
      )}

      {/* Action Button */}
      {onPressProfile && (
        <TouchableOpacity style={styles.viewProfileBtn} onPress={onPressProfile} activeOpacity={0.8}>
          <Text style={styles.viewProfileBtnText}>View Full Profile</Text>
        </TouchableOpacity>
      )}
    </View>
  );
};

const styles = StyleSheet.create({
  card: {
    backgroundColor: colors.white,
    borderColor: colors.line,
    borderWidth: 1,
    borderRadius: 18,
    padding: 18,
    marginBottom: 16,
    shadowColor: '#0F172A',
    shadowOffset: { width: 0, height: 3 },
    shadowOpacity: 0.06,
    shadowRadius: 8,
    elevation: 2,
  },
  headerRow: {
    flexDirection: 'row',
    justifyContent: 'space-between',
    alignItems: 'center',
    marginBottom: 10,
  },
  nameBlock: {
    flex: 1,
  },
  candidateName: {
    fontSize: 20,
    fontWeight: '700',
    color: colors.ink,
  },
  candidateLocation: {
    fontSize: 13,
    color: colors.muted,
    marginTop: 2,
  },
  compatBadge: {
    backgroundColor: colors.accent,
    borderWidth: 1,
    borderColor: colors.accentBorder,
    borderRadius: 14,
    paddingHorizontal: 12,
    paddingVertical: 6,
    alignItems: 'center',
    minWidth: 64,
  },
  compatNumber: {
    fontSize: 18,
    fontWeight: '800',
    color: colors.primary,
  },
  compatLabel: {
    fontSize: 10,
    fontWeight: '700',
    color: colors.primary,
    textTransform: 'uppercase',
  },
  statusRow: {
    marginBottom: 12,
  },
  criteriaBadgeMet: {
    backgroundColor: colors.successBg,
    borderWidth: 1,
    borderColor: colors.successBorder,
    alignSelf: 'flex-start',
    borderRadius: 6,
    paddingHorizontal: 8,
    paddingVertical: 3,
  },
  criteriaTextMet: {
    color: colors.success,
    fontSize: 12,
    fontWeight: '600',
  },
  criteriaBadgeWarning: {
    backgroundColor: colors.goldBg,
    borderWidth: 1,
    borderColor: colors.goldBorder,
    alignSelf: 'flex-start',
    borderRadius: 6,
    paddingHorizontal: 8,
    paddingVertical: 3,
  },
  criteriaTextWarning: {
    color: colors.gold,
    fontSize: 12,
    fontWeight: '600',
  },
  twoWayContainer: {
    backgroundColor: colors.surfaceSubtle,
    borderColor: colors.line,
    borderWidth: 1,
    borderRadius: 12,
    padding: 12,
    marginBottom: 12,
  },
  sectionTitle: {
    fontSize: 11,
    fontWeight: '700',
    color: colors.muted,
    textTransform: 'uppercase',
    letterSpacing: 0.6,
    marginBottom: 8,
  },
  twoWayScores: {
    gap: 4,
  },
  twoWayItem: {
    flexDirection: 'row',
    justifyContent: 'space-between',
    alignItems: 'center',
  },
  twoWayLabel: {
    fontSize: 12,
    color: colors.inkSecondary,
    fontWeight: '500',
  },
  twoWayValue: {
    fontSize: 13,
    fontWeight: '700',
    color: colors.primary,
  },
  progressBarBg: {
    height: 6,
    backgroundColor: colors.line,
    borderRadius: 3,
    overflow: 'hidden',
    marginTop: 2,
  },
  progressBarFill: {
    height: '100%',
    backgroundColor: colors.primary,
    borderRadius: 3,
  },
  toggleRow: {
    paddingVertical: 6,
    alignItems: 'center',
  },
  toggleText: {
    fontSize: 12,
    fontWeight: '600',
    color: colors.primary,
  },
  aspectsList: {
    marginTop: 8,
    borderTopWidth: 1,
    borderTopColor: colors.line,
    paddingTop: 10,
    gap: 10,
  },
  aspectItem: {
    backgroundColor: colors.surfaceSubtle,
    padding: 10,
    borderRadius: 10,
    borderColor: colors.line,
    borderWidth: 1,
  },
  aspectHeader: {
    flexDirection: 'row',
    justifyContent: 'space-between',
    alignItems: 'center',
    marginBottom: 4,
  },
  aspectTitle: {
    fontSize: 13,
    fontWeight: '700',
    color: colors.ink,
  },
  aspectScore: {
    fontSize: 12,
    fontWeight: '700',
    color: colors.primary,
  },
  snippetText: {
    fontSize: 12,
    color: colors.muted,
    lineHeight: 17,
    fontStyle: 'italic',
  },
  tagWrap: {
    flexDirection: 'row',
    flexWrap: 'wrap',
    gap: 6,
    marginTop: 6,
  },
  tagPill: {
    backgroundColor: colors.accent,
    borderRadius: 12,
    paddingHorizontal: 8,
    paddingVertical: 2,
  },
  tagText: {
    fontSize: 11,
    color: colors.primary,
    fontWeight: '600',
  },
  viewProfileBtn: {
    backgroundColor: colors.primary,
    paddingVertical: 12,
    borderRadius: 10,
    alignItems: 'center',
    marginTop: 14,
  },
  viewProfileBtnText: {
    color: colors.white,
    fontSize: 14,
    fontWeight: '600',
  },
});

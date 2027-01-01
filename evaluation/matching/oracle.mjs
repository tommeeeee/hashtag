function languageGroup(languages) {
  if (!languages) return null;
  const sorted = [...languages].sort();
  if (sorted.length === 1 && sorted[0] === 'th') return 'th';
  if (sorted.length === 1 && sorted[0] === 'en') return 'en';
  if (sorted.length === 2 && sorted[0] === 'en' && sorted[1] === 'th') return 'th-en';
  return 'other';
}

function includesAny(left, right) {
  return Array.isArray(left) && Array.isArray(right) && left.some((value) => right.includes(value));
}

function preferenceFailure(preferences, person) {
  if (preferences.ageRange && (person.age < preferences.ageRange[0] || person.age > preferences.ageRange[1])) {
    return 'reciprocal_age_preference';
  }
  if (preferences.languages && !includesAny(preferences.languages, person.languages)) {
    return 'reciprocal_language_preference';
  }
  if (preferences.region && preferences.region !== person.region) {
    return 'reciprocal_region_preference';
  }
  if (preferences.mustInterest && !person.interests?.includes(preferences.mustInterest)) {
    return 'reciprocal_interest_preference';
  }
  if (preferences.mustBeNonSmoker === true && person.smoking !== 'non_smoker') {
    return 'reciprocal_smoking_preference';
  }
  return null;
}

export function checkEligibility(user, candidate, query) {
  if (!user || !candidate || !query) throw new TypeError('Oracle requires user, candidate, and query');
  if (user.id === candidate.id) return { eligible: false, reason: 'self_match' };
  if (!Number.isInteger(candidate.age) || candidate.age < 18) {
    return { eligible: false, reason: 'adult_only' };
  }

  const filter = query.constraints;
  if (filter.ageRange && (candidate.age < filter.ageRange[0] || candidate.age > filter.ageRange[1])) {
    return { eligible: false, reason: 'query_age_range' };
  }
  if (filter.languageGroup && languageGroup(candidate.languages) !== filter.languageGroup) {
    return { eligible: false, reason: 'query_language' };
  }
  if (filter.region && candidate.region !== filter.region) {
    return { eligible: false, reason: 'query_region' };
  }
  if (filter.smoking && candidate.smoking !== filter.smoking) {
    return { eligible: false, reason: 'query_smoking' };
  }
  if (filter.interest && !candidate.interests?.includes(filter.interest)) {
    return { eligible: false, reason: 'query_interest' };
  }
  if (filter.intent && candidate.relationshipIntent !== filter.intent) {
    return { eligible: false, reason: 'query_intent' };
  }

  const reciprocalFailure = preferenceFailure(candidate.partnerPreferences, user);
  if (reciprocalFailure) return { eligible: false, reason: reciprocalFailure };
  return { eligible: true, reason: null };
}

function setSimilarity(left, right) {
  if (!Array.isArray(left) || !Array.isArray(right)) return 0.5;
  const a = new Set(left);
  const b = new Set(right);
  const union = new Set([...a, ...b]);
  if (union.size === 0) return 0.5;
  let intersection = 0;
  for (const value of a) if (b.has(value)) intersection += 1;
  return intersection / union.size;
}

function softRegionSimilarity(left, right) {
  if (!left.region || !right.region) return 0.5;
  return left.region === right.region ? 1 : 0.25;
}

function softAgeSimilarity(left, right) {
  return Math.max(0, 1 - Math.abs(left.age - right.age) / 40);
}

function softIntentSimilarity(left, right) {
  if (!left.relationshipIntent || !right.relationshipIntent) return 0.5;
  return left.relationshipIntent === right.relationshipIntent ? 1 : 0.3;
}

function preferenceUtility(viewer, candidate) {
  const preferences = viewer.partnerPreferences;
  const scores = [];
  if (preferences.ageRange) {
    scores.push(candidate.age >= preferences.ageRange[0] && candidate.age <= preferences.ageRange[1] ? 1 : 0);
  }
  if (preferences.languages) scores.push(setSimilarity(preferences.languages, candidate.languages));
  if (preferences.region) scores.push(preferences.region === candidate.region ? 1 : candidate.region ? 0 : 0.5);
  if (preferences.mustInterest) {
    scores.push(candidate.interests?.includes(preferences.mustInterest) ? 1 : candidate.interests ? 0 : 0.5);
  }
  if (preferences.mustBeNonSmoker === true) {
    scores.push(candidate.smoking === 'non_smoker' ? 1 : candidate.smoking ? 0 : 0.5);
  }
  if (scores.length) return scores.reduce((sum, score) => sum + score, 0) / scores.length;

  return (
    0.25 * softAgeSimilarity(viewer, candidate) +
    0.25 * softRegionSimilarity(viewer, candidate) +
    0.25 * setSimilarity(viewer.languages, candidate.languages) +
    0.15 * setSimilarity(viewer.interests, candidate.interests) +
    0.10 * softIntentSimilarity(viewer, candidate)
  );
}

export function labelSyntheticPair(user, candidate) {
  const userUtility = preferenceUtility(user, candidate);
  const candidateUtility = preferenceUtility(candidate, user);
  return {
    label: userUtility >= 0.45 && candidateUtility >= 0.45 ? 'synthetic_accept' : 'synthetic_reject',
    labelSchema: 'synthetic-preference-simulation-v1',
    userUtility: Number(userUtility.toFixed(6)),
    candidateUtility: Number(candidateUtility.toFixed(6)),
    realOutcome: false,
  };
}

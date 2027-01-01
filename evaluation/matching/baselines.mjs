function overlap(left, right) {
  if (!Array.isArray(left) || !Array.isArray(right)) return 0.5;
  const a = new Set(left);
  const b = new Set(right);
  if (a.size === 0 || b.size === 0) return 0;
  let matches = 0;
  for (const value of a) if (b.has(value)) matches += 1;
  return matches / Math.max(a.size, b.size);
}

function ageFit(left, right) {
  return Math.max(0, 1 - Math.abs(left.age - right.age) / 40);
}

function regionFit(left, right) {
  if (!left.region || !right.region) return 0.5;
  return left.region === right.region ? 1 : 0.25;
}

function intentFit(left, right) {
  if (!left.relationshipIntent || !right.relationshipIntent) return 0.5;
  return left.relationshipIntent === right.relationshipIntent ? 1 : 0.3;
}

function hasSharedInterests(left, right) {
  return overlap(left.interests, right.interests) > 0;
}

function preferenceFit(candidate, user) {
  const preferences = candidate.partnerPreferences;
  const checks = [];
  if (preferences.ageRange) {
    checks.push(user.age >= preferences.ageRange[0] && user.age <= preferences.ageRange[1] ? 1 : 0);
  }
  if (preferences.languages) checks.push(overlap(preferences.languages, user.languages));
  if (preferences.region) checks.push(preferences.region === user.region ? 1 : user.region ? 0 : 0.5);
  if (preferences.mustInterest) {
    checks.push(user.interests?.includes(preferences.mustInterest) ? 1 : user.interests ? 0 : 0.5);
  }
  if (preferences.mustBeNonSmoker === true) {
    checks.push(user.smoking === 'non_smoker' ? 1 : user.smoking ? 0 : 0.5);
  }
  return checks.length ? checks.reduce((sum, score) => sum + score, 0) / checks.length : 0.5;
}

function forwardAspects(user, candidate) {
  const lifestyle = 0.65 * overlap(user.interests, candidate.interests) + 0.35 * overlap(user.languages, candidate.languages);
  const values = intentFit(user, candidate);
  const persona = 0.5 * regionFit(user, candidate) + 0.5 * ageFit(user, candidate);
  return { lifestyle, values, persona };
}

function clamp(score) {
  return Math.max(0, Math.min(1, score));
}

export function scoreV1(user, candidate) {
  const sharedInterests = hasSharedInterests(user, candidate);
  const sameRegion = Boolean(user.region && candidate.region && user.region === candidate.region);
  const oneWay =
    0.4 * ageFit(user, candidate) +
    0.25 * regionFit(user, candidate) +
    0.2 * overlap(user.languages, candidate.languages) +
    0.15 * overlap(user.interests, candidate.interests);
  return clamp(oneWay + (sameRegion ? 0.08 : 0) + (sharedInterests ? 0.05 : 0));
}

export function scoreV2(user, candidate) {
  const aspects = forwardAspects(user, candidate);
  const forward = 0.5 * aspects.lifestyle + 0.3 * aspects.values + 0.2 * aspects.persona;
  const reverse = preferenceFit(candidate, user);
  const boost = Math.max(aspects.lifestyle, aspects.values, aspects.persona) > 0.6
    ? (Math.max(aspects.lifestyle, aspects.values, aspects.persona) - 0.6) * 0.25
    : 0;
  return clamp(0.5 * forward + 0.5 * reverse + boost);
}

export function rankCandidates(user, candidates, scorer) {
  return candidates
    .map((candidate) => ({ candidate, score: scorer(user, candidate) }))
    .sort((left, right) => right.score - left.score || (left.candidate.id < right.candidate.id ? -1 : 1));
}

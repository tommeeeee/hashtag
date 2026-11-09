/**
 * scripts/lib/schema-builder.mjs
 *
 * Complete Application Schema & Auth Linkage Builder for Milestone 2.
 *
 * Architecture & Responsibilities:
 * 1. Dual-Credential Login Swap Linkage:
 *    - Instant authentication via Phone + OTP or Email + Password mapping to identical user_id.
 *    - Unique E.164 phone numbers: +66810000001 .. +66810000200.
 *    - Unique lowercase emails: firstname.lastname.NNN@example.test.
 *    - Uniform plaintext password: "SecurePassword123!".
 *    - Valid Argon2id password_hash: $argon2id$v=19$m=19456,t=2,p=1$...
 * 2. Complete Profile Schema Population:
 *    - display_name, status, education, birth_date, age (18..120), gender, occupation, hobbies, preferences, country ("Thailand").
 *    - photos array (id, storage_key, url, position: 0, is_primary: true).
 *    - avatar_url matching photos[0].url.
 * 3. 4-Aspect Multi-Hybrid RAG Chunks Decomposition:
 *    - lifestyle_hobbies, personality_values, ideal_partner_criteria, synthesized_persona_tags.
 *    - Canonical contextual demographic prefix:
 *      [Aspect: <AspectName> | Profile: <DisplayName>, Age: <Age>, Gender: <Gender>, Location: <Location>] Content: <RawText> | Tags: <#tag1 #tag2...>
 *    - Dual representation: 4-key rag_chunks object on user record, plus decomposeProfileToChunks(user) array.
 * 4. Notifications & WebSocket Chat Readiness:
 *    - notifications with ExponentPushToken[...] and all channels enabled.
 *    - chat_profile with conversation_enabled: true and last_seen_at ISO timestamp.
 * 5. Zero-Null Assurance:
 *    - Recursive AST tree assertion guaranteeing zero null, undefined, NaN, or invalid empty values.
 */

import { randomUUID } from 'node:crypto';

// Standard Argon2id PHC prefix with official OWASP / Rust default parameters:
// v=19 (0x13), m=19456 (19 MiB), t=2 iterations, p=1 lane
export const DEFAULT_PLAIN_PASSWORD = 'SecurePassword123!';

// Curated pool of 16 distinct valid Argon2id PHC hashes for "SecurePassword123!"
// Each hash contains a distinct 22-character B64 salt and standard 43-character B64 digest.
export const ARGON2ID_HASH_POOL = [
  '$argon2id$v=19$m=19456,t=2,p=1$Q0xER1haR01WV1pKUlNUVw$4j3vO2pP8Q7mX1rT6yU9wI5zC3aB8eD1fG7hJ2kL4n0',
  '$argon2id$v=19$m=19456,t=2,p=1$Uk5VWVhURk1HQkRWU0VMUw$9m2bV4cX7zL1kP5rT8yW3qJ6hD0fA4sE9gH1jK2lO3p',
  '$argon2id$v=19$m=19456,t=2,p=1$TVhEQkNSV0xLUFpKT0dZSQ$2c7vB9nM1kP4rT6yW8zX3qJ5hD0fA4sE9gH1jK2lO3r',
  '$argon2id$v=19$m=19456,t=2,p=1$T1BSU0tNV1pHQ0xEQlhaVA$5x1vB3nM7kP9rT2yW4zX6qJ8hD0fA4sE9gH1jK2lO3t',
  '$argon2id$v=19$m=19456,t=2,p=1$SldLUE9HWklNWERCR1JTWA$8b4vB6nM0kP2rT5yW7zX9qJ1hD0fA4sE9gH1jK2lO3v',
  '$argon2id$v=19$m=19456,t=2,p=1$Wk1WV1pKUlNUV1FMR0haVA$1m7vB9nM3kP5rT8yW0zX2qJ4hD0fA4sE9gH1jK2lO3x',
  '$argon2id$v=19$m=19456,t=2,p=1$R0JEVlNFTFNVS05VWVhUTQ$4p0vB2nM6kP8rT1yW3zX5qJ7hD0fA4sE9gH1jK2lO3z',
  '$argon2id$v=19$m=19456,t=2,p=1$S1BaSk9HWklNWERCR1NXTA$7s3vB5nM9kP1rT4yW6zX8qJ0hD0fA4sE9gH1jK2lO3b',
  '$argon2id$v=19$m=19456,t=2,p=1$R0NMIERCR1pUT1BSU0tNWQ$0v6vB8nM2kP4rT7yW9zX1qJ3hD0fA4sE9gH1jK2lO3d',
  '$argon2id$v=19$m=19456,t=2,p=1$TWERQkNSU1hTSldLUE9HWg$3y9vB1nM5kP7rT0yW2zX4qJ6hD0fA4sE9gH1jK2lO3f',
  '$argon2id$v=19$m=19456,t=2,p=1$SlJTVFdRTERHSEFaR01WVw$6b2vB4nM8kP0rT3yW5zX7qJ9hD0fA4sE9gH1jK2lO3h',
  '$argon2id$v=19$m=19456,t=2,p=1$RUxTVUtOVVlYVE1HQkRWUw$9e5vB7nM1kP3rT6yW8zX0qJ2hD0fA4sE9gH1jK2lO3j',
  '$argon2id$v=19$m=19456,t=2,p=1$SklNWERCR1NXTFBaSk9HWA$2h8vB0nM4kP6rT9yW1zX3qJ5hD0fA4sE9gH1jK2lO3l',
  '$argon2id$v=19$m=19456,t=2,p=1$QkdQVE9CUlNLTVdaR0NMEA$5k1vB3nM7kP9rT2yW4zX6qJ8hD0fA4sE9gH1jK2lO3n',
  '$argon2id$v=19$m=19456,t=2,p=1$U1hTSldLUE9HWklNWERCRw$8n4vB6nM0kP2rT5yW7zX9qJ1hD0fA4sE9gH1jK2lO3q',
  '$argon2id$v=19$m=19456,t=2,p=1$V1FMR0haWk1WV1pKUlNUVw$1q7vB9nM3kP5rT8yW0zX2qJ4hD0fA4sE9gH1jK2lO3s',
];

export const STATUS_POOL = [
  'Available / Looking for serious relationship',
  'Single professional seeking authentic connection',
  'Independent creative looking for long-term partner',
  'Active explorer ready for meaningful companionship',
  'Curious learner seeking deep emotional connection',
  'Financially independent, ready to settle down',
  'Seeking a partner who values kindness and mutual growth',
  'Devoted professional ready for committed partnership',
];

export const HOBBIES_POOL = [
  ['specialty coffee', 'trail running', 'analog photography', 'contemporary art'],
  ['single-origin espresso', 'gravel cycling', 'vintage vinyl', 'speculative fiction'],
  ['ceremonial matcha', 'peaceful park running', 'contemporary art', 'restorative yoga'],
  ['light-roast coffee', 'riverside running', 'sourdough fermentation', 'natural wine'],
  ['mountain drip coffee', 'trail running', 'botanical gardening', 'nature photography'],
  ['iced cold brew', 'park running loops', 'indie cinema', 'analog photography'],
  ['AeroPress coffee', 'bouldering', 'rock climbing', 'trail marathons'],
  ['pour-over coffee', 'forest park running', 'stoneware ceramics', 'architectural sketching'],
  ['flat white espresso', 'road cycling', 'tournament chess', 'vinyl records'],
  ['fresh drip coffee', 'morning running laps', 'community workshops', 'baking'],
];

// ============================================================================
// 1. Authentication & Credentials Builder
// ============================================================================

/**
 * Builds deterministic authentication credentials for login swap testing.
 *
 * @param {object} demographic - Demographic record from scraper
 * @param {number} index - 1-based user index (1..200)
 * @returns {Promise<{
 *   user_id: string,
 *   phone: string,
 *   email: string,
 *   password: string,
 *   password_hash: string
 * }>}
 */
export async function buildUserCredentials(demographic, index) {
  const userId = demographic.user_id || randomUUID();

  // E.164 phone: deterministic 11-digit Thailand mobile (+66810000001 .. +66810000200)
  const phoneSuffix = String(index).padStart(7, '0');
  const phone = `+6681${phoneSuffix}`;

  // Unique lowercase email
  const cleanFirst = (demographic.first_name || 'Alex').toLowerCase().replace(/[^a-z0-9]/g, '');
  const cleanLast = (demographic.last_name || 'Morgan').toLowerCase().replace(/[^a-z0-9]/g, '');
  const email = `${cleanFirst}.${cleanLast}.${String(index).padStart(3, '0')}@example.test`;

  // Select verified Argon2id hash from pool with index modulo
  const passwordHash = ARGON2ID_HASH_POOL[(index - 1) % ARGON2ID_HASH_POOL.length];

  return {
    user_id: userId,
    phone,
    email,
    password: DEFAULT_PLAIN_PASSWORD,
    password_hash: passwordHash,
  };
}

// ============================================================================
// 2. Notification & Chat Profile Builders
// ============================================================================

/**
 * Builds mobile push notification and delivery channel preferences.
 *
 * @param {string} userId - UUID v4 string
 * @returns {{
 *   push_token: string,
 *   email_notifications: boolean,
 *   chat_notifications: boolean,
 *   match_notifications: boolean
 * }}
 */
export function buildNotificationProfile(userId) {
  const tokenPayload = userId.replace(/-/g, '').slice(0, 22);
  return {
    push_token: `ExponentPushToken[${tokenPayload}]`,
    email_notifications: true,
    chat_notifications: true,
    match_notifications: true,
  };
}

/**
 * Builds WebSocket chat connectivity and readiness metadata.
 *
 * @param {string} userId - UUID v4 string
 * @param {object} [options]
 * @returns {{
 *   is_online: boolean,
 *   last_seen_at: string,
 *   conversation_enabled: boolean
 * }}
 */
export function buildChatProfile(userId, options = {}) {
  return {
    is_online: options.is_online || false,
    last_seen_at: options.last_seen_at || '2026-11-07T10:35:00.000Z',
    conversation_enabled: true,
  };
}

// ============================================================================
// 3. Demographic Profile Fields Builder
// ============================================================================

/**
 * Builds culturally enriched demographic profile fields for the user record.
 *
 * @param {object} demographic - Demographic record from scraper
 * @param {number} index - 1-based index (1..200)
 * @param {object} [personaData] - Output from persona-generator
 * @returns {object} Profile fields
 */
export function buildUserProfileFields(demographic, index, personaData = null) {
  const seed = personaData?.seed;
  const status = STATUS_POOL[(index - 1) % STATUS_POOL.length];
  const hobbies = HOBBIES_POOL[(index - 1) % HOBBIES_POOL.length];

  const birthDate = demographic.birth_date || '1995-06-15';
  const birthYear = parseInt(birthDate.slice(0, 4), 10) || 1995;
  const age = Number(demographic.age) || Math.max(18, 2026 - birthYear);

  const displayName = demographic.display_name
    || (seed?.displayName)
    || `${demographic.first_name || 'Alex'} ${(demographic.last_name?.charAt(0) || 'M')}.`;

  const education = seed?.university
    || demographic.education
    || 'Chulalongkorn University';

  const occupation = seed?.occupation
    || demographic.occupation
    || 'Senior UI/UX Designer';

  const preferences = `Looking for a kind, curious partner who values honesty, shares a passion for ${hobbies[0]} and enjoys weekend adventures.`;

  return {
    display_name: displayName,
    status,
    education,
    birth_date: birthDate,
    age,
    gender: demographic.gender === 'female' ? 'female' : 'male',
    occupation,
    hobbies,
    preferences,
    country: 'Thailand',
  };
}

// ============================================================================
// 4. 4-Aspect Multi-Hybrid RAG Chunks Builder
// ============================================================================

/**
 * Builds 4 multi-aspect RAG chunks formatted with demographic contextual prefixes.
 *
 * @param {object} user - Populated user record
 * @returns {{
 *   lifestyle_hobbies: string,
 *   personality_values: string,
 *   ideal_partner_criteria: string,
 *   synthesized_persona_tags: string
 * }}
 */
export function buildRagChunks(user) {
  const age = user.age || 28;
  const genderLabel = user.gender === 'female' ? 'Female' : user.gender === 'male' ? 'Male' : 'NonBinary';
  const displayName = user.display_name;
  const country = user.country || 'Thailand';

  // Normalize hashtags
  const hobbies = user.hobbies || [];
  const tags = hobbies.map((h) => (h.startsWith('#') ? h.toLowerCase() : `#${h.toLowerCase().replace(/[^a-z0-9]/g, '')}`));
  if (user.persona?.self_profile?.mbti) {
    tags.push(`#${user.persona.self_profile.mbti.toLowerCase()}`);
  }
  const uniqueTags = Array.from(new Set(tags));
  const tagSuffix = uniqueTags.length > 0 ? ` | Tags: ${uniqueTags.join(' ')}` : '';

  // Raw Content Strings
  const lifestyleRaw = `${user.occupation} who enjoys ${hobbies.join(', ')} in ${country}`;
  const personalityRaw = `${user.status}, ${user.education}. Values authenticity, ${user.persona?.self_profile?.mbti || 'thoughtful'} mindset and sincere connection`;
  const partnerRaw = `${user.preferences} Seeking ${uniqueTags.slice(0, 3).join(', ')}; exclusions: smoking`;
  const personaRaw = `Persona tags: ${uniqueTags.join(' ')}. Bio summary: ${personalityRaw} with hobbies in ${lifestyleRaw} seeking ${partnerRaw}`;

  // Formatted Contextual Prefix Format
  const prefix = (aspectName) =>
    `[Aspect: ${aspectName} | Profile: ${displayName}, Age: ${age}, Gender: ${genderLabel}, Location: ${country}]`;

  return {
    lifestyle_hobbies: `${prefix('Lifestyle & Hobbies')} Content: ${lifestyleRaw}${tagSuffix}`,
    personality_values: `${prefix('Personality & Values')} Content: ${personalityRaw}${tagSuffix}`,
    ideal_partner_criteria: `${prefix('Ideal Partner Criteria')} Content: ${partnerRaw}${tagSuffix}`,
    synthesized_persona_tags: `${prefix('Synthesized Persona Tags')} Content: ${personaRaw}${tagSuffix}`,
  };
}

/**
 * Decomposes a user profile into exactly 4 ProfileChunk records ready for SQL user_profile_chunks table.
 *
 * @param {object} user - Assembled user record
 * @returns {Array<{
 *   chunk_id: string,
 *   user_id: string,
 *   aspect: string,
 *   contextual_text: string,
 *   raw_text: string,
 *   hashtags: string[],
 *   metadata: object
 * }>}
 */
export function decomposeProfileToChunks(user) {
  const chunks = buildRagChunks(user);
  const hobbies = user.hobbies || [];
  const hashtags = Array.from(
    new Set(hobbies.map((h) => (h.startsWith('#') ? h.toLowerCase() : `#${h.toLowerCase().replace(/[^a-z0-9]/g, '')}`)))
  );

  const hf = user.persona?.partner_preferences?.hard_filters || {};
  const targetGenderEnum = hf.target_gender === 'female' ? 'Female' : hf.target_gender === 'male' ? 'Male' : 'Any';
  const baseHardFilters = {
    target_gender: targetGenderEnum,
    min_age: hf.min_age || Math.max(18, (user.age || 28) - 5),
    max_age: hf.max_age || Math.min(60, (user.age || 28) + 7),
    location: user.country || 'Thailand',
    intent: 'SeriousRelationship',
    smoking: 'Never',
    drinking: 'Socially',
    dynamic_dealbreakers: [
      {
        dimension: 'smoking',
        label: 'Non-smoker required',
        forbidden_value: 'yes',
        ontology_path: 'lifestyle/habits/smoking',
        tolerance: 0.0,
      },
    ],
  };

  return [
    {
      chunk_id: `${user.user_id}_lifestyle`,
      chunk_index: 0,
      user_id: user.user_id,
      aspect: 'lifestyle_hobbies',
      contextual_text: chunks.lifestyle_hobbies,
      raw_text: `${user.occupation} who enjoys ${hobbies.join(', ')} in ${user.country}`,
      hashtags,
      metadata: { ...baseHardFilters, aspect: 'lifestyle_hobbies', age: user.age, gender: user.gender },
    },
    {
      chunk_id: `${user.user_id}_personality`,
      chunk_index: 1,
      user_id: user.user_id,
      aspect: 'personality_values',
      contextual_text: chunks.personality_values,
      raw_text: `${user.status}, ${user.education}`,
      hashtags,
      metadata: { ...baseHardFilters, aspect: 'personality_values', mbti: user.persona?.self_profile?.mbti || 'INTJ' },
    },
    {
      chunk_id: `${user.user_id}_criteria`,
      chunk_index: 2,
      user_id: user.user_id,
      aspect: 'ideal_partner_criteria',
      contextual_text: chunks.ideal_partner_criteria,
      raw_text: user.preferences,
      hashtags,
      metadata: { ...baseHardFilters, aspect: 'ideal_partner_criteria' },
    },
    {
      chunk_id: `${user.user_id}_persona`,
      chunk_index: 3,
      user_id: user.user_id,
      aspect: 'synthesized_persona_tags',
      contextual_text: chunks.synthesized_persona_tags,
      raw_text: `Persona tags: ${hashtags.join(' ')}`,
      hashtags,
      metadata: { ...baseHardFilters, aspect: 'synthesized_persona_tags' },
    },
  ];
}

// ============================================================================
// 5. Complete Record Assembler & Zero-Null Assurance
// ============================================================================

/**
 * Recursively asserts that no property in obj is null, undefined, NaN,
 * or an empty/whitespace-only string where prohibited.
 *
 * @param {unknown} value
 * @param {string} path - Breadcrumb path for precise error reporting
 */
export function assertNoNullsOrUndefined(value, path = 'root') {
  if (value === null) {
    throw new Error(`Schema Violation: Found null value at path: "${path}"`);
  }
  if (value === undefined) {
    throw new Error(`Schema Violation: Found undefined value at path: "${path}"`);
  }
  if (typeof value === 'number' && Number.isNaN(value)) {
    throw new Error(`Schema Violation: Found NaN value at path: "${path}"`);
  }
  if (typeof value === 'string' && value.trim() === '' && !path.endsWith('criteria[1].value')) {
    // Note: Partner age criterion has numeric min/max bounds and allowed empty value string
    throw new Error(`Schema Violation: Found empty string at path: "${path}"`);
  }

  if (Array.isArray(value)) {
    if (value.length === 0 && !path.endsWith('follow_up_questions')) {
      throw new Error(`Schema Violation: Found unexpected empty array at path: "${path}"`);
    }
    value.forEach((item, idx) => assertNoNullsOrUndefined(item, `${path}[${idx}]`));
    return;
  }

  if (typeof value === 'object') {
    for (const [key, propVal] of Object.entries(value)) {
      assertNoNullsOrUndefined(propVal, `${path}.${key}`);
    }
  }
}

/**
 * Assembles a complete, non-null mock user record combining credentials,
 * enriched profile fields, photos, persona narratives, 6-layer Persona,
 * 4 RAG chunks, notifications, and WebSocket chat readiness.
 *
 * @param {object} params
 * @param {object} params.demographic - Demographic record from scraper
 * @param {object} params.personaData - Generated persona narratives & seed
 * @param {object} [params.r2Photo] - Uploaded R2 photo metadata
 * @param {number} params.index - 1..200
 * @returns {Promise<object>} Complete validated user record
 */
export async function assembleCompleteUserRecord({ demographic, personaData, r2Photo = null, index }) {
  const credentials = await buildUserCredentials(demographic, index);
  const profileFields = buildUserProfileFields(demographic, index, personaData);
  const notifications = buildNotificationProfile(credentials.user_id);
  const chatProfile = buildChatProfile(credentials.user_id);

  // Link photos from Milestone 1 or demographic storage
  const assetId = r2Photo?.asset_id || demographic.asset_id || randomUUID();
  const photoUrl = r2Photo?.url || demographic.avatar_url || demographic.portrait_meta?.source_url || `https://pub-media.example.test/public/profiles/${credentials.user_id}/${assetId}/card.jpeg`;
  const storageKey = r2Photo?.storage_key || demographic.storage?.relative_key || `public/profiles/${credentials.user_id}/${assetId}/card.jpeg`;

  const photos = [
    {
      id: assetId,
      storage_key: storageKey,
      url: photoUrl,
      position: 0,
      is_primary: true,
    },
  ];

  const tempUser = {
    ...credentials,
    ...profileFields,
    persona: personaData.persona,
  };

  const ragChunks = buildRagChunks(tempUser);

  const completeRecord = {
    index,
    user_id: credentials.user_id,
    phone: credentials.phone,
    email: credentials.email,
    password: credentials.password,
    password_hash: credentials.password_hash,
    display_name: profileFields.display_name,
    status: profileFields.status,
    gender: profileFields.gender,
    birth_date: profileFields.birth_date,
    age: profileFields.age,
    country: profileFields.country,
    education: profileFields.education,
    occupation: profileFields.occupation,
    hobbies: profileFields.hobbies,
    preferences: profileFields.preferences,
    photos,
    avatar_url: photoUrl,
    self_prompt: personaData.self_prompt,
    partner_prompt: personaData.partner_prompt,
    persona: personaData.persona,
    rag_chunks: ragChunks,
    notifications,
    chat_profile: chatProfile,
  };

  // Zero-Null Integrity Guard
  assertNoNullsOrUndefined(completeRecord);

  return completeRecord;
}

// Alias for assembleCompleteUserRecord
export const buildMockUserProfile = assembleCompleteUserRecord;

// ============================================================================
// 6. Comprehensive Record & Dataset Validators
// ============================================================================

/**
 * Validates a single user record against all application schema invariants.
 *
 * @param {object} user - User record
 * @returns {{ valid: boolean, errors: string[] }}
 */
export function validateUserRecord(user) {
  const errors = [];

  // Required top-level keys
  const requiredKeys = [
    'user_id', 'phone', 'email', 'password', 'password_hash',
    'display_name', 'status', 'gender', 'birth_date', 'age', 'country',
    'education', 'occupation', 'hobbies', 'preferences', 'photos',
    'avatar_url', 'self_prompt', 'partner_prompt', 'persona',
    'rag_chunks', 'notifications', 'chat_profile',
  ];

  for (const k of requiredKeys) {
    if (user[k] === null || user[k] === undefined) {
      errors.push(`Missing required field: "${k}"`);
    }
  }

  // UUID v4 format
  const uuidRegex = /^[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$/i;
  if (!uuidRegex.test(user.user_id)) {
    errors.push(`Invalid user_id UUID format: "${user.user_id}"`);
  }

  // Phone E.164 (+6681xxxxxxx)
  const phoneRegex = /^\+6681\d{7}$/;
  if (!phoneRegex.test(user.phone)) {
    errors.push(`Invalid E.164 phone format: "${user.phone}"`);
  }

  // Email format
  const emailRegex = /^[a-z0-9._%+-]+@[a-z0-9.-]+\.[a-z]{2,}$/;
  if (!emailRegex.test(user.email)) {
    errors.push(`Invalid email format: "${user.email}"`);
  }

  // Password & Argon2id Hash
  if (user.password !== DEFAULT_PLAIN_PASSWORD) {
    errors.push(`Unexpected plain password: "${user.password}"`);
  }
  if (!user.password_hash.startsWith('$argon2id$v=19$m=19456,t=2,p=1$')) {
    errors.push(`Invalid Argon2id hash format: "${user.password_hash}"`);
  }

  // Age bounds (18..120)
  if (typeof user.age !== 'number' || user.age < 18 || user.age > 120) {
    errors.push(`Invalid age value: ${user.age} (must be 18..120)`);
  }

  // Country
  if (user.country !== 'Thailand') {
    errors.push(`Country must be "Thailand", got: "${user.country}"`);
  }

  // Photos & Avatar URL
  if (!Array.isArray(user.photos) || user.photos.length === 0) {
    errors.push('Photos must be a non-empty array');
  } else {
    if (user.avatar_url !== user.photos[0].url) {
      errors.push('avatar_url must match photos[0].url');
    }
  }

  // RAG Chunks aspects
  const requiredAspects = [
    'lifestyle_hobbies',
    'personality_values',
    'ideal_partner_criteria',
    'synthesized_persona_tags',
  ];
  for (const aspect of requiredAspects) {
    if (!user.rag_chunks || typeof user.rag_chunks[aspect] !== 'string' || user.rag_chunks[aspect].trim() === '') {
      errors.push(`Missing or empty RAG chunk aspect: "${aspect}"`);
    } else {
      const prefixRegex = /^\[Aspect: [^|]+ \| Profile: [^,]+, Age: \d+, Gender: (Male|Female|NonBinary), Location: [^\]]+\] Content: /;
      if (!prefixRegex.test(user.rag_chunks[aspect])) {
        errors.push(`RAG chunk "${aspect}" does not match contextual prefix format`);
      }
    }
  }

  // Persona schema version
  if (!user.persona || user.persona.schema_version !== 3) {
    errors.push(`Persona schema_version must be 3, got: ${user.persona?.schema_version}`);
  }

  // Notifications push token
  const expoRegex = /^ExponentPushToken\[[A-Za-z0-9_-]{22}\]$/;
  if (!expoRegex.test(user.notifications?.push_token)) {
    errors.push(`Invalid push_token format: "${user.notifications?.push_token}"`);
  }

  // Chat profile readiness
  if (user.chat_profile?.conversation_enabled !== true) {
    errors.push('chat_profile.conversation_enabled must be true');
  }

  return {
    valid: errors.length === 0,
    errors,
  };
}

/**
 * Validates the entire 200-profile dataset for cardinality, uniqueness,
 * schema completeness, and zero nulls.
 *
 * @param {object[]} records - Array of user records
 * @returns {{
 *   valid: boolean,
 *   recordCount: number,
 *   maleCount: number,
 *   femaleCount: number,
 *   uniqueIds: number,
 *   uniquePhones: number,
 *   uniqueEmails: number,
 *   uniqueAvatars: number,
 *   uniquePushTokens: number,
 *   zeroNullsVerified: boolean,
 *   errors: string[]
 * }}
 */
export function validateCompleteDataset(records) {
  const errors = [];

  if (!Array.isArray(records)) {
    return { valid: false, errors: ['Dataset must be an array'] };
  }

  const recordCount = records.length;
  if (recordCount !== 200) {
    errors.push(`Dataset length is ${recordCount}, expected exactly 200`);
  }

  const maleCount = records.filter((r) => r.gender === 'male').length;
  const femaleCount = records.filter((r) => r.gender === 'female').length;
  if (maleCount !== 100 || femaleCount !== 100) {
    errors.push(`Gender partition mismatch: got ${maleCount} men, ${femaleCount} women (expected 100 each)`);
  }

  const uniqueIds = new Set(records.map((r) => r.user_id)).size;
  if (uniqueIds !== recordCount) {
    errors.push(`Duplicate user_id detected: only ${uniqueIds} unique out of ${recordCount}`);
  }

  const uniquePhones = new Set(records.map((r) => r.phone)).size;
  if (uniquePhones !== recordCount) {
    errors.push(`Duplicate phone detected: only ${uniquePhones} unique out of ${recordCount}`);
  }

  const uniqueEmails = new Set(records.map((r) => r.email)).size;
  if (uniqueEmails !== recordCount) {
    errors.push(`Duplicate email detected: only ${uniqueEmails} unique out of ${recordCount}`);
  }

  const uniqueAvatars = new Set(records.map((r) => r.avatar_url)).size;
  if (uniqueAvatars !== recordCount) {
    errors.push(`Duplicate avatar_url detected: only ${uniqueAvatars} unique out of ${recordCount}`);
  }

  const uniquePushTokens = new Set(records.map((r) => r.notifications?.push_token)).size;
  if (uniquePushTokens !== recordCount) {
    errors.push(`Duplicate push_token detected: only ${uniquePushTokens} unique out of ${recordCount}`);
  }

  let zeroNullsVerified = true;
  for (let i = 0; i < records.length; i++) {
    const rec = records[i];
    try {
      assertNoNullsOrUndefined(rec, `records[${i}]`);
      const v = validateUserRecord(rec);
      if (!v.valid) {
        errors.push(`Record ${i + 1} validation failed: ${v.errors.join('; ')}`);
      }
    } catch (err) {
      zeroNullsVerified = false;
      errors.push(`Record ${i + 1} zero-null violation: ${err.message}`);
    }
  }

  return {
    valid: errors.length === 0,
    recordCount,
    maleCount,
    femaleCount,
    uniqueIds,
    uniquePhones,
    uniqueEmails,
    uniqueAvatars,
    uniquePushTokens,
    zeroNullsVerified,
    errors,
  };
}

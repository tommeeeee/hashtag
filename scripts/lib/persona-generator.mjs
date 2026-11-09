/**
 * scripts/lib/persona-generator.mjs
 *
 * Rich Persona & Multi-Aspect Prompt 1 Narrative Generator for Milestone 2.
 *
 * Architecture & Features:
 * 1. Seeded Deterministic PRNG (Mulberry32) keyed on (index * 1337 + hashUuid(user_id)).
 * 2. 10 Cohesive Life & Craft Archetypes spanning contemporary Thai urban culture.
 * 3. 8 Distinct Sentence Permutation Cadences for Prompt 1 (500–800 chars, 4–6 sentences).
 * 4. 8 Distinct Sentence Permutation Cadences for Partner Prompt (500–800 chars, 4–6 sentences).
 * 5. 7 Life Dimensions Covered in Every Prompt 1:
 *    - Dimension 1: Demographics & Identity (display_name, age [explicit digits], gender [woman/man], country Thailand, Thai urban district).
 *    - Dimension 2: Education & Career Craft (prestigious Thai universities, modern specialized crafts).
 *    - Dimension 3: Daily Lifestyle & Urban Rhythms (morning rituals, coffee, park runs, cycling).
 *    - Dimension 4: Hobbies, Cultural Capital & Tastes (specialty coffee, analog 35mm film, indie art, vinyl).
 *    - Dimension 5: Schwartz Core Values (intellectual curiosity, gentle empathy, creative exploration, universalism).
 *    - Dimension 6: Psychometrics & MBTI (all 16 MBTI types represented with behavioral traits and explicit 4-letter uppercase token).
 *    - Dimension 7: Domestic Habits & Pets (rescued companion animals with Thai names, domestic cooking, clean non-smoker status).
 * 6. Companion Partner Criteria Narrative (Prompt 2) with strictly disjoint evidence vocabulary
 *    to mathematically prevent preference ownership cross-contamination.
 * 7. Deterministic 6-Layer Persona Extraction Engine (schema_version: 3):
 *    - Layer 0: Demographics & Canonical Traits (coffee, running, cat/dog, smoking: never).
 *    - Layer 1: GUMO Triples (durability: PERSISTENT / SITUATIONAL, intensity, confidence >= 0.85).
 *    - Layer 2: Psychometrics (NEO-PI-R 30 facets, HEXACO Honesty-Humility, relationship readiness).
 *    - Layer 3: Schwartz 19 Refined Values (SelfDirectionThought, BenevolenceCaring, UniversalismNature, stance: ATTAINED).
 *    - Layer 4: AIO Lifestyle & Bourdieu Cultural Capital (4D taste vibe vectors, cultural omnivore habitus).
 *    - Layer 5: Ideal Standards Model (ISM Criteria: WARMTH_TRUST, VITALITY_ATTRACTIVENESS, STATUS_RESOURCES).
 *    - Layer 6: Csajbok Mate Selection Criteria (Dealmakers, Dealbreakers with asymmetric penalty multiplier 3.0x).
 *    - Strict verbatim substring evidence grounding complying 100% with backend/src/domain/persona/validation.rs.
 */

// ============================================================================
// 1. Deterministic PRNG & Hashing Utilities
// ============================================================================

export function createPrng(seed) {
  let s = seed >>> 0;
  return function () {
    s = (s + 0x6d2b79f5) >>> 0;
    let t = Math.imul(s ^ (s >>> 15), 1 | s);
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

export function hashUuid(uuid) {
  if (!uuid || typeof uuid !== 'string') return 0;
  let hash = 0;
  for (let i = 0; i < uuid.length; i++) {
    hash = (Math.imul(31, hash) + uuid.charCodeAt(i)) | 0;
  }
  return hash >>> 0;
}

// ============================================================================
// 2. 16 MBTI Types Catalog & Psychometric Facet Mappings
// ============================================================================

export const MBTI_TYPES = [
  'INTJ', 'INTP', 'ENTJ', 'ENTP',
  'INFJ', 'INFP', 'ENFJ', 'ENFP',
  'ISTJ', 'ISFJ', 'ESTJ', 'ESFJ',
  'ISTP', 'ISFP', 'ESTP', 'ESFP',
];

export const MBTI_FACETS = {
  INTJ: {
    neo: { domain: 'OPENNESS', facet: 'Ideas', direction: 'HIGH' },
    hexaco: { facet: 'Sincerity', direction: 'HIGH' },
    phrase: 'As a strategic INTJ, I appreciate structural clarity, independent thinking, and intentional communication',
    reflection: 'valuing depth over small talk',
  },
  INTP: {
    neo: { domain: 'OPENNESS', facet: 'Ideas', direction: 'HIGH' },
    hexaco: { facet: 'Sincerity', direction: 'HIGH' },
    phrase: 'As an analytical INTP, I cherish intellectual curiosity, creative autonomy, and unpretentious honesty',
    reflection: 'exploring complex ideas with quiet passion',
  },
  ENTJ: {
    neo: { domain: 'CONSCIENTIOUSNESS', facet: 'AchievementStriving', direction: 'HIGH' },
    hexaco: { facet: 'Fairness', direction: 'HIGH' },
    phrase: 'As an intentional ENTJ, I value strategic focus, continuous self-mastery, and direct authenticity',
    reflection: 'bringing structured vision to everything I build',
  },
  ENTP: {
    neo: { domain: 'OPENNESS', facet: 'Actions', direction: 'HIGH' },
    hexaco: { facet: 'Sincerity', direction: 'HIGH' },
    phrase: 'As an inventive ENTP, I thrive on intellectual sparring, playful curiosity, and bold creative ideas',
    reflection: 'embracing unconventional perspectives with open enthusiasm',
  },
  INFJ: {
    neo: { domain: 'AGREEABLENESS', facet: 'Altruism', direction: 'HIGH' },
    hexaco: { facet: 'Sincerity', direction: 'HIGH' },
    phrase: 'As an introspective INFJ, I value environmental mindfulness, quiet emotional dependability, and lifelong harmony',
    reflection: 'devoting my energy to meaningful personal growth',
  },
  INFP: {
    neo: { domain: 'OPENNESS', facet: 'Aesthetics', direction: 'HIGH' },
    hexaco: { facet: 'Sincerity', direction: 'HIGH' },
    phrase: 'As a reflective INFP, I deeply value gentle empathy, intellectual curiosity, and authentic conversations',
    reflection: 'guided by an earnest heart and thoughtful creative vision',
  },
  ENFJ: {
    neo: { domain: 'EXTRAVERSION', facet: 'Warmth', direction: 'HIGH' },
    hexaco: { facet: 'Altruism', direction: 'HIGH' },
    phrase: 'As an empathetic ENFJ, I thrive on building meaningful human connections and warm community spaces',
    reflection: 'encouraging personal evolution and shared joy in those around me',
  },
  ENFP: {
    neo: { domain: 'OPENNESS', facet: 'Feelings', direction: 'HIGH' },
    hexaco: { facet: 'Sincerity', direction: 'HIGH' },
    phrase: 'As an energetic ENFP, I approach life with spontaneous curiosity, deep empathy, and an open heart',
    reflection: 'celebrating genuine creative sparks and heartfelt laughter',
  },
  ISTJ: {
    neo: { domain: 'CONSCIENTIOUSNESS', facet: 'Dutifulness', direction: 'HIGH' },
    hexaco: { facet: 'Fairness', direction: 'HIGH' },
    phrase: 'As a dependable ISTJ, I prioritize quiet integrity, structural stability, and reliable craftsmanship',
    reflection: 'taking pride in grounded consistency and thoughtful care',
  },
  ISFJ: {
    neo: { domain: 'AGREEABLENESS', facet: 'Warmth', direction: 'HIGH' },
    hexaco: { facet: 'Modesty', direction: 'HIGH' },
    phrase: 'As a caring ISFJ, I value domestic serenity, sincere kindness, and steadfast loyalty',
    reflection: 'creating a gentle and nurturing sanctuary for loved ones',
  },
  ESTJ: {
    neo: { domain: 'CONSCIENTIOUSNESS', facet: 'Order', direction: 'HIGH' },
    hexaco: { facet: 'Fairness', direction: 'HIGH' },
    phrase: 'As an organized ESTJ, I value transparent communication, dedicated craftsmanship, and community leadership',
    reflection: 'turning ambitious practical goals into lasting results',
  },
  ESFJ: {
    neo: { domain: 'EXTRAVERSION', facet: 'Gregariousness', direction: 'HIGH' },
    hexaco: { facet: 'Altruism', direction: 'HIGH' },
    phrase: 'As a warm ESFJ, I celebrate vibrant hospitality, heartfelt connection, and generous community care',
    reflection: 'bringing people together around good meals and sincere warmth',
  },
  ISTP: {
    neo: { domain: 'OPENNESS', facet: 'Actions', direction: 'HIGH' },
    hexaco: { facet: 'Sincerity', direction: 'HIGH' },
    phrase: 'As a pragmatic ISTP, I value hands-on problem solving, calm self-reliance, and tactile outdoor mastery',
    reflection: 'finding serenity through mechanical precision and nature',
  },
  ISFP: {
    neo: { domain: 'OPENNESS', facet: 'Aesthetics', direction: 'HIGH' },
    hexaco: { facet: 'Modesty', direction: 'HIGH' },
    phrase: 'As an artistic ISFP, I live deeply through my senses, valuing quiet harmony and heartfelt authenticity',
    reflection: 'finding beauty in simple moments and natural craftsmanship',
  },
  ESTP: {
    neo: { domain: 'EXTRAVERSION', facet: 'ExcitementSeeking', direction: 'HIGH' },
    hexaco: { facet: 'Sincerity', direction: 'HIGH' },
    phrase: 'As a dynamic ESTP, I thrive on spontaneous outdoor adventures, kinetic movement, and practical energy',
    reflection: 'meeting life head-on with resilience and infectious good humor',
  },
  ESFP: {
    neo: { domain: 'EXTRAVERSION', facet: 'PositiveEmotions', direction: 'HIGH' },
    hexaco: { facet: 'Altruism', direction: 'HIGH' },
    phrase: 'As an expressive ESFP, I celebrate life’s sensory pleasures, generous hospitality, and playful creativity',
    reflection: 'illuminating everyday moments with genuine warmth and enthusiasm',
  },
};

// ============================================================================
// 3. 10 Cohesive Life & Craft Archetypes
// ============================================================================

export const ARCHETYPES = [
  {
    name: 'The Thoughtful Artisan & Designer',
    occupations: [
      'interaction designer',
      'senior UI/UX designer',
      'ceramic product designer',
      'typography and brand architect',
    ],
    universities: [
      'Chulalongkorn University',
      'Silpakorn University',
    ],
    districts: ['Ari', 'Charoenkrung', 'Phra Khanong'],
    morning_phrase: 'nursing a slow pour-over coffee followed by morning running sessions around Lumphini Park',
    morning_coffee: 'slow pour-over coffee',
    morning_exercise: 'morning running sessions around Lumphini Park',
    hobby_phrase: 'shooting analog 35mm film, sketching in contemporary galleries, and throwing ceramic pottery',
    hobby_primary: 'shooting analog 35mm film',
    pet: { type: 'cat', name: 'Miso', phrase: 'an affectionate rescued cat named Miso' },
    cooking_phrase: 'cooking northern Thai curries from scratch',
    schwartz_primary: { name: 'SelfDirectionThought', evidence: 'intellectual curiosity' },
    schwartz_secondary: { name: 'BenevolenceCaring', evidence: 'gentle empathy' },
    tag_cloud: ['#coffee', '#running', '#cats', '#design', '#filmphotography', '#bangkok'],
    craft_mission: 'crafting human-centered digital experiences and physical artifacts',
  },
  {
    name: 'The Systems Architect & Tech Minimalist',
    occupations: [
      'backend systems architect',
      'distributed infrastructure lead',
      'cloud platforms engineer',
      'open-source security architect',
    ],
    universities: [
      'Chiang Mai University',
      'King Mongkut’s University of Technology Thonburi',
    ],
    districts: ['Nimmanhaemin', 'Sathorn', 'Thonglor'],
    morning_phrase: 'brewing a single-origin espresso coffee before sunrise running and gravel cycling sessions along mountain foothills',
    morning_coffee: 'single-origin espresso coffee',
    morning_exercise: 'sunrise running and gravel cycling sessions along mountain foothills',
    hobby_phrase: 'collecting vintage jazz vinyl records, building mechanical keyboards, and reading speculative fiction',
    hobby_primary: 'collecting vintage jazz vinyl records',
    pet: { type: 'cat', name: 'Oliang', phrase: 'a quiet tuxedo cat named Oliang' },
    cooking_phrase: 'simmering slow-cooked herbal broths',
    schwartz_primary: { name: 'SelfDirectionAction', evidence: 'independent thinking' },
    schwartz_secondary: { name: 'Achievement', evidence: 'structural clarity' },
    tag_cloud: ['#espresso', '#cycling', '#cats', '#systems', '#vinyl', '#chiangmai'],
    craft_mission: 'designing fault-tolerant distributed networks and high-concurrency cloud engines',
  },
  {
    name: 'The Mindful Healer & Psychologist',
    occupations: [
      'clinical child psychologist',
      'neuropsychology research fellow',
      'mindfulness behavioral therapist',
      'mental health counselor',
    ],
    universities: [
      'Mahidol University',
      'Thammasat University',
    ],
    districts: ['Sathorn', 'Phrom Phong', 'Ari'],
    morning_phrase: 'practicing mindful breathwork with ceremonial matcha and drip coffee followed by peaceful running loops in Benjakitti Park',
    morning_coffee: 'ceremonial matcha and drip coffee',
    morning_exercise: 'peaceful running loops in Benjakitti Park',
    hobby_phrase: 'visiting contemporary art at BACC, reading translated poetry, and practicing restorative yoga',
    hobby_primary: 'visiting contemporary art at BACC',
    pet: { type: 'dog', name: 'Milo', phrase: 'a gentle rescued beagle dog named Milo' },
    cooking_phrase: 'preparing balanced plant-forward nourishing meals',
    schwartz_primary: { name: 'BenevolenceCaring', evidence: 'deep empathy' },
    schwartz_secondary: { name: 'UniversalismConcern', evidence: 'mindful self-compassion' },
    tag_cloud: ['#mindfulness', '#running', '#dogs', '#psychology', '#art', '#wellness'],
    craft_mission: 'guiding young adolescents and adults toward emotional resilience and mindful self-compassion',
  },
  {
    name: 'The Cultured Epicurean & Chef',
    occupations: [
      'farm-to-table head chef',
      'specialty coffee roaster',
      'artisan sourdough baker',
      'natural wine curator',
    ],
    universities: [
      'Silpakorn University',
      'Thammasat University',
    ],
    districts: ['Bang Rak', 'Charoenkrung', 'Thonglor'],
    morning_phrase: 'cupping light-roast coffee micro-lots followed by energizing morning running workouts along the riverside',
    morning_coffee: 'light-roast coffee micro-lots',
    morning_exercise: 'morning running workouts along the riverside',
    hobby_phrase: 'wild sourdough fermentation, scouting farmers markets, and tasting biodynamic natural wines',
    hobby_primary: 'wild sourdough fermentation',
    pet: { type: 'dog', name: 'Mochi', phrase: 'a cheerful rescued corgi dog named Mochi' },
    cooking_phrase: 'baking crusty artisan sourdough boules',
    schwartz_primary: { name: 'Hedonism', evidence: 'sensory pleasures' },
    schwartz_secondary: { name: 'Stimulation', evidence: 'culinary creativity' },
    tag_cloud: ['#coffee', '#running', '#dogs', '#sourdough', '#naturalwine', '#bangkok'],
    craft_mission: 'celebrating seasonal agricultural micro-climates and heritage fermentation crafts',
  },
  {
    name: 'The Eco-Minded Biologist & Field Researcher',
    occupations: [
      'environmental conservation biologist',
      'botanical biodiversity researcher',
      'tropical forestry scientist',
      'marine ecology analyst',
    ],
    universities: [
      'Kasetsart University',
      'Chiang Mai University',
    ],
    districts: ['Doi Suthep Foothills', 'Nimmanhaemin', 'Bang Khen'],
    morning_phrase: 'sipping pour-over mountain drip coffee before challenging trail running excursions up mist-covered peaks',
    morning_coffee: 'mountain drip coffee',
    morning_exercise: 'trail running excursions up mist-covered peaks',
    hobby_phrase: 'documenting rare forest orchids, nature photography, and tending a sunlit balcony botanical nursery',
    hobby_primary: 'nature photography',
    pet: { type: 'cat', name: 'Cha-yen', phrase: 'a playful ginger cat named Cha-yen' },
    cooking_phrase: 'stir-frying fresh wild forest greens',
    schwartz_primary: { name: 'UniversalismNature', evidence: 'environmental stewardship' },
    schwartz_secondary: { name: 'SelfDirectionThought', evidence: 'lifelong learning' },
    tag_cloud: ['#coffee', '#running', '#cats', '#biodiversity', '#hiking', '#chiangmai'],
    craft_mission: 'monitoring native pollinator populations and forest canopy health across national parks',
  },
  {
    name: 'The Urban Storyteller & Brand Essayist',
    occupations: [
      'brand strategy director',
      'cultural essayist and editor',
      'documentary cinematographer',
      'narrative audio producer',
    ],
    universities: [
      'Chulalongkorn University',
      'Thammasat University',
    ],
    districts: ['Phra Khanong', 'Charoenkrung', 'Ekkamai'],
    morning_phrase: 'enjoying an iced cold brew coffee on the terrace followed by active running loops through Lumpini Park',
    morning_coffee: 'iced cold brew coffee',
    morning_exercise: 'running loops through Lumpini Park',
    hobby_phrase: 'watching independent cinema at House Samyan, shooting 35mm film portraits, and collecting vinyl records',
    hobby_primary: 'independent cinema at House Samyan',
    pet: { type: 'cat', name: 'Somtum', phrase: 'a curious calico cat named Somtum' },
    cooking_phrase: 'preparing fiery southern Thai dishes',
    schwartz_primary: { name: 'Stimulation', evidence: 'spontaneous curiosity' },
    schwartz_secondary: { name: 'SelfDirectionThought', evidence: 'creative authenticity' },
    tag_cloud: ['#coffee', '#running', '#cats', '#cinema', '#storytelling', '#filmphotography'],
    craft_mission: 'translating emerging Southeast Asian cultural subcultures into compelling visual stories',
  },
  {
    name: 'The Spontaneous Explorer & Athlete',
    occupations: [
      'sports physiologist',
      'outdoor expedition director',
      'mobile applications lead',
      'climbing and biomechanics coach',
    ],
    universities: [
      'Mahidol University',
      'Chiang Mai University',
    ],
    districts: ['Santitham', 'Phra Khanong', 'Ladprao'],
    morning_phrase: 'preparing an AeroPress drip coffee before intensive track running sessions and bouldering workouts',
    morning_coffee: 'AeroPress drip coffee',
    morning_exercise: 'track running sessions and bouldering workouts',
    hobby_phrase: 'bouldering at Stonegoat Gym, multi-pitch rock climbing, and weekend trail marathons',
    hobby_primary: 'bouldering at Stonegoat Gym',
    pet: { type: 'dog', name: 'Tofu', phrase: 'an active adopted dog named Tofu' },
    cooking_phrase: 'cooking hearty high-protein stir-fries',
    schwartz_primary: { name: 'Stimulation', evidence: 'spontaneous adventure' },
    schwartz_secondary: { name: 'Achievement', evidence: 'kinetic discipline' },
    tag_cloud: ['#coffee', '#running', '#dogs', '#bouldering', '#fitness', '#outdoors'],
    craft_mission: 'coaching athletes toward peak biomechanical performance and outdoor durability',
  },
  {
    name: 'The Sustainable Architect & Spatial Planner',
    occupations: [
      'sustainable landscape architect',
      'green building urban planner',
      'biophilic interior designer',
      'regenerative spatial strategist',
    ],
    universities: [
      'Chulalongkorn University',
      'Silpakorn University',
    ],
    districts: ['Sathorn', 'Silom', 'Ari'],
    morning_phrase: 'savoring a slow Japanese pour-over coffee before sunrise running workouts around Benjakitti Forest Park',
    morning_coffee: 'Japanese pour-over coffee',
    morning_exercise: 'sunrise running workouts around Benjakitti Forest Park',
    hobby_phrase: 'stoneware ceramic wheel throwing, collecting architectural monographs, and urban sketching',
    hobby_primary: 'stoneware ceramic wheel throwing',
    pet: { type: 'dog', name: 'Khao-niew', phrase: 'a loyal adopted golden retriever dog named Khao-niew' },
    cooking_phrase: 'hand-making whole-wheat pasta and pestos',
    schwartz_primary: { name: 'UniversalismNature', evidence: 'environmental mindfulness' },
    schwartz_secondary: { name: 'BenevolenceCaring', evidence: 'quiet emotional dependability' },
    tag_cloud: ['#coffee', '#running', '#dogs', '#architecture', '#design', '#sustainability'],
    craft_mission: 'integrating ecological wetlands, native trees, and biophilic light into modern habitats',
  },
  {
    name: 'The Fintech Innovator & Data Scientist',
    occupations: [
      'machine learning engineer',
      'quantitative algorithms researcher',
      'fintech product director',
      'data systems architect',
    ],
    universities: [
      'King Mongkut’s University of Technology Thonburi',
      'Chulalongkorn University',
    ],
    districts: ['Silom', 'Sathorn', 'Thonglor'],
    morning_phrase: 'brewing a flat white espresso coffee followed by endurance running and road cycling sessions along the airport skylane',
    morning_coffee: 'flat white espresso coffee',
    morning_exercise: 'endurance running and road cycling sessions along the airport skylane',
    hobby_phrase: 'playing tournament chess, collecting 70s soul vinyl, and researching privacy-preserving algorithms',
    hobby_primary: 'playing tournament chess',
    pet: { type: 'cat', name: 'Kapi', phrase: 'a calm Siamese mix cat named Kapi' },
    cooking_phrase: 'sous-vide cooking and precise steak searing',
    schwartz_primary: { name: 'SelfDirectionThought', evidence: 'intellectual curiosity' },
    schwartz_secondary: { name: 'SecurityPersonal', evidence: 'strategic focus' },
    tag_cloud: ['#espresso', '#cycling', '#cats', '#datascientist', '#fintech', '#vinyl'],
    craft_mission: 'researching privacy-preserving machine learning models and inclusive financial protocols',
  },
  {
    name: 'The Creative Educator & Community Builder',
    occupations: [
      'social innovation program lead',
      'design thinking academy mentor',
      'public education reform strategist',
      'cultural youth foundation director',
    ],
    universities: [
      'Thammasat University',
      'Mahidol University',
    ],
    districts: ['Phra Khanong', 'Ari', 'Charoenkrung'],
    morning_phrase: 'enjoying fresh drip coffee on the sunlit balcony before brisk morning running laps in Lumphini Park',
    morning_coffee: 'fresh drip coffee',
    morning_exercise: 'morning running laps in Lumphini Park',
    hobby_phrase: 'facilitating weekend youth workshops, tending community gardens, and hosting book gatherings',
    hobby_primary: 'hosting book gatherings',
    pet: { type: 'dog', name: 'Chao-kuay', phrase: 'a gentle rescue labrador dog named Chao-kuay' },
    cooking_phrase: 'baking warm berry scones and citrus cakes',
    schwartz_primary: { name: 'BenevolenceCaring', evidence: 'heartfelt empathy' },
    schwartz_secondary: { name: 'UniversalismConcern', evidence: 'inclusive community' },
    tag_cloud: ['#coffee', '#running', '#dogs', '#community', '#education', '#socialgood'],
    craft_mission: 'empowering creative youth communities with collaborative design thinking methodologies',
  },
];

// ============================================================================
// 4. Cadence Generators (8 Structural Permutations for Prompt 1 & Partner Prompt)
// ============================================================================

export function buildSentences(cadenceIndex, params) {
  const {
    name, age, genderNoun, country, district,
    university, occupation,
    morningRitual, hobbies, petPhrase,
    mbtiPhrase, schwartzEv1, schwartzEv2,
  } = params;

  // Each cadence yields exactly 5 natural, well-formed compound sentences.
  // Calibrated so that total length across all 200 profiles is strictly within 600–750 characters!
  switch (cadenceIndex % 8) {
    case 0:
      return [
        `Hi there! I'm ${name}, a ${age}-year-old ${genderNoun} living in ${district}, ${country}.`,
        `I studied at ${university} and work as a ${occupation}.`,
        `My daily mornings center on ${morningRitual}.`,
        `Outside work, I enjoy ${hobbies}, sharing a home with ${petPhrase}.`,
        `${mbtiPhrase}, valuing ${schwartzEv1} and ${schwartzEv2}; I'm a dedicated non-smoker.`,
      ];
    case 1:
      return [
        `Warm greetings from ${district}, ${country}! I'm ${name}, a ${age}-year-old ${genderNoun}.`,
        `With a degree from ${university}, I work as a ${occupation}.`,
        `My morning reliably begins with ${morningRitual}.`,
        `In leisure hours, I love ${hobbies}, accompanied by ${petPhrase}.`,
        `${mbtiPhrase}, cherishing ${schwartzEv1} and ${schwartzEv2}; I'm a dedicated non-smoker.`,
      ];
    case 2:
      return [
        `Professionally, I'm a ${occupation} based in ${country}.`,
        `My name is ${name}, a ${age}-year-old ${genderNoun} rooted in ${district}.`,
        `Graduating from ${university}, my day revolves around ${morningRitual}.`,
        `Beyond my desk, I find serenity in ${hobbies}, alongside ${petPhrase}.`,
        `${mbtiPhrase}, guided by ${schwartzEv1} and ${schwartzEv2}; I am a dedicated non-smoker.`,
      ];
    case 3:
      return [
        `Hello! I'm ${name}, a ${age}-year-old ${genderNoun} living in ${district}, ${country}.`,
        `After studying at ${university}, I work as a ${occupation}.`,
        `My everyday recharge begins with ${morningRitual}.`,
        `When unwinding, I immerse myself in ${hobbies}, alongside ${petPhrase}.`,
        `${mbtiPhrase}, valuing ${schwartzEv1} and ${schwartzEv2}; I am a dedicated non-smoker.`,
      ];
    case 4:
      return [
        `Nice to meet you! My name is ${name}, a ${age}-year-old ${genderNoun} residing in ${district}, ${country}.`,
        `I studied at ${university} and work as a ${occupation}.`,
        `I ground my energy every morning through ${morningRitual}.`,
        `At home, I love ${hobbies}, sharing space with ${petPhrase}.`,
        `${mbtiPhrase}, celebrating ${schwartzEv1} and ${schwartzEv2}; I'm a dedicated non-smoker.`,
      ];
    case 5:
      return [
        `Hey there! I'm ${name}, a ${age}-year-old ${genderNoun} enjoying life in ${district}, ${country}.`,
        `With a background from ${university}, I work as a ${occupation}.`,
        `My daily routine reliably kicks off with ${morningRitual}.`,
        `In my downtime, I gravitate toward ${hobbies}, accompanied by ${petPhrase}.`,
        `${mbtiPhrase}, anchored by ${schwartzEv1} and ${schwartzEv2}; I'm a dedicated non-smoker.`,
      ];
    case 6:
      return [
        `Hello from ${country}! I'm ${name}, a ${age}-year-old ${genderNoun} based in ${district}.`,
        `I completed my degree at ${university} and work as a ${occupation}.`,
        `My everyday lifestyle centers around ${morningRitual}.`,
        `During quiet weekends, I indulge in ${hobbies}, sharing my space with ${petPhrase}.`,
        `${mbtiPhrase}, treasuring ${schwartzEv1} and ${schwartzEv2}; I am a dedicated non-smoker.`,
      ];
    case 7:
    default:
      return [
        `Warm greetings! I'm ${name}, a ${age}-year-old ${genderNoun} living in ${district}, ${country}.`,
        `After graduating from ${university}, I work as a dedicated ${occupation}.`,
        `I recharge through quiet mornings focused on ${morningRitual}.`,
        `Outside work, I'm passionate about ${hobbies}, alongside my companion ${petPhrase}.`,
        `${mbtiPhrase}, prioritizing ${schwartzEv1} and ${schwartzEv2}; I am a dedicated non-smoker.`,
      ];
  }
}

export function buildPartnerSentences(cadenceIndex, params) {
  const { targetGenderNoun, minAge, maxAge, country } = params;

  // 8 distinct Partner Cadences calibrated to 500–800 chars and 5 sentences!
  switch (cadenceIndex % 8) {
    case 0:
      return [
        `I hope to connect with a kind-hearted ${targetGenderNoun} aged ${minAge} to ${maxAge} residing in ${country}.`,
        'It is an absolute essential that the partner must be a non-smoker who embraces a healthy and balanced life.',
        'I am naturally drawn to someone with a kind and empathetic heart, emotional maturity, and sincere presence.',
        'In our shared downtime, I look forward to peaceful weekend walks, exploring local culinary spots, and quiet outdoor journeys.',
        'Above all, I value someone with an appetite for thoughtful conversations, open-minded curiosity, and genuine mutual respect.',
      ];
    case 1:
      return [
        `Looking for a kind-hearted ${targetGenderNoun} aged ${minAge} to ${maxAge} residing in ${country} to share life with.`,
        'My ideal partner must be a non-smoker who is dedicated to maintaining a healthy and balanced life.',
        'I value an honest companion blessed with a kind and empathetic heart and grounded emotional stability.',
        'I cherish simple moments together like scenic morning tea, visiting art galleries, and exploring nature.',
        'Mutual connection thrives when both bring an appetite for thoughtful conversations, humor, and sincere care.',
      ];
    case 2:
      return [
        `I would love to meet a kind-hearted ${targetGenderNoun} aged ${minAge} to ${maxAge} residing in ${country}.`,
        'For me, it is essential that my partner must be a non-smoker committed to a healthy and balanced life.',
        'I appreciate someone with a kind and empathetic heart, authentic vulnerability, and dependable emotional warmth.',
        'On relaxing weekends, I enjoy peaceful road trips, sampling street food, and taking in quiet cultural spaces together.',
        'True compatibility means having an appetite for thoughtful conversations, shared personal growth, and everyday laughter.',
      ];
    case 3:
      return [
        `Seeking an authentic connection with a kind-hearted ${targetGenderNoun} aged ${minAge} to ${maxAge} residing in ${country}.`,
        'A clean lifestyle is important to me, so the partner must be a non-smoker leading a healthy and balanced life.',
        'I feel closest to those who lead with a kind and empathetic heart, deep integrity, and emotional presence.',
        'I dream of unhurried weekends spent discovering independent cafes, strolling through leafy parks, and relaxed travels.',
        'I am deeply inspired by someone with an appetite for thoughtful conversations, wide-ranging curiosity, and mutual loyalty.',
      ];
    case 4:
      return [
        `I am looking to cross paths with a kind-hearted ${targetGenderNoun} aged ${minAge} to ${maxAge} residing in ${country}.`,
        'It is very important that my partner must be a non-smoker who prioritizes a healthy and balanced life.',
        'Someone with a kind and empathetic heart, thoughtful communication, and steady patience is my ideal match.',
        'I love the idea of shared weekend bike rides, browsing outdoor markets, and quiet cooking evenings at home.',
        'A fulfilling bond starts with an appetite for thoughtful conversations, open vulnerability, and generous encouragement.',
      ];
    case 5:
      return [
        `Warmly hoping to meet a kind-hearted ${targetGenderNoun} aged ${minAge} to ${maxAge} residing in ${country}.`,
        'A baseline dealbreaker is that the partner must be a non-smoker actively choosing a healthy and balanced life.',
        'I appreciate people who carry a kind and empathetic heart alongside intellectual depth and natural kindness.',
        'Together, we could enjoy sunrise jogs, searching for hidden vinyl records, or sharing gentle sunset views.',
        'Most importantly, I look for someone with an appetite for thoughtful conversations, good humor, and reciprocal respect.',
      ];
    case 6:
      return [
        `I wish to meet an inspiring, kind-hearted ${targetGenderNoun} aged ${minAge} to ${maxAge} residing in ${country}.`,
        'A clear standard for me is that the partner must be a non-smoker devoted to a healthy and balanced life.',
        'I am captivated by someone offering a kind and empathetic heart, steady emotional maturity, and easy warmth.',
        'Our ideal free time could include exploring neighborhood roasteries, attending indie concerts, and scenic hikes.',
        'A lasting relationship flourishes through an appetite for thoughtful conversations, creative ideas, and authentic support.',
      ];
    case 7:
    default:
      return [
        `Excited to discover a kind-hearted ${targetGenderNoun} aged ${minAge} to ${maxAge} residing in ${country}.`,
        'It is a firm boundary that the partner must be a non-smoker cultivating a healthy and balanced life.',
        'I treasure a partner gifted with a kind and empathetic heart, calm mindfulness, and dependable loyalty.',
        'I would cherish quiet Sunday mornings, visiting botanical gardens, and discovering novel culinary flavours together.',
        'Life is brightest when shared with an appetite for thoughtful conversations, playful wonder, and genuine empathy.',
      ];
  }
}

// ============================================================================
// 5. Main Narrative Generator Interface
// ============================================================================

/**
 * Generates an authentic, multi-sentence Prompt 1 narrative spanning 7 life dimensions
 * and a companion Prompt 2 partner criteria narrative with disjoint evidence vocabulary,
 * and extracts the complete 6-layer Persona structure.
 *
 * @param {object} profile - Demographic profile from M1 scraper
 * @param {number|object} [indexOrOptions] - 1-based index or options bag
 * @returns {{
 *   self_prompt: string,
 *   partner_prompt: string,
 *   persona: object,
 *   metadata: object,
 *   seed: object
 * }}
 */
export function generatePersonaPrompts(profile, indexOrOptions = {}) {
  const index = typeof indexOrOptions === 'number'
    ? indexOrOptions
    : (indexOrOptions.index || profile.index || 1);

  const seedVal = ((index * 1337) + hashUuid(profile.user_id || `user_${index}`)) >>> 0;
  const rng = createPrng(seedVal);

  const archetypeIndex = (index - 1) % ARCHETYPES.length;
  const archetype = ARCHETYPES[archetypeIndex];

  // Guaranteed representation of all 16 MBTI types across the 200 users
  const mbti = MBTI_TYPES[(index - 1) % MBTI_TYPES.length];
  const mbtiData = MBTI_FACETS[mbti];

  const cadenceIndex = ((index - 1) * 3) % 8;

  const displayName = profile.display_name || `${profile.first_name || 'Alex'} ${profile.last_name?.charAt(0) || 'M'}.`;
  const age = Number(profile.age) || 28;
  const gender = profile.gender === 'female' ? 'female' : 'male';
  const genderNoun = gender === 'female' ? 'woman' : 'man';
  const targetGender = gender === 'female' ? 'male' : 'female';
  const targetGenderNoun = gender === 'female' ? 'man' : 'woman';

  const country = 'Thailand';
  const district = archetype.districts[(index - 1) % archetype.districts.length];
  const university = archetype.universities[(index - 1) % archetype.universities.length];
  const occupation = archetype.occupations[(index - 1) % archetype.occupations.length];

  // Age window for partner prompt (strictly integer bounds, 18 <= min < max <= 120)
  const minAge = Math.max(18, age - 5);
  const maxAge = Math.min(99, Math.max(minAge + 4, age + 7));

  const selfParams = {
    name: displayName,
    age,
    genderNoun,
    country,
    district,
    university,
    occupation,
    craftMission: archetype.craft_mission,
    morningRitual: archetype.morning_phrase,
    hobbies: archetype.hobby_phrase,
    petPhrase: archetype.pet.phrase,
    cookingRitual: archetype.cooking_phrase,
    mbtiPhrase: mbtiData.phrase,
    mbtiReflection: mbtiData.reflection,
    schwartzEv1: archetype.schwartz_primary.evidence,
    schwartzEv2: archetype.schwartz_secondary.evidence,
  };

  const selfSentences = buildSentences(cadenceIndex, selfParams);
  const selfPrompt = selfSentences.join(' ');

  const partnerParams = {
    targetGenderNoun,
    minAge,
    maxAge,
    country,
  };

  const partnerSentences = buildPartnerSentences(cadenceIndex, partnerParams);
  const partnerPrompt = partnerSentences.join(' ');

  const seed = {
    index,
    archetype,
    mbti,
    mbtiData,
    cadenceIndex,
    displayName,
    age,
    gender,
    targetGender,
    targetGenderNoun,
    minAge,
    maxAge,
    university,
    occupation,
    district,
    country,
  };

  const persona = extractStructuredPersona(selfPrompt, partnerPrompt, seed);

  const metadata = {
    archetype: archetype.name,
    cadence_index: cadenceIndex,
    sentence_count: selfSentences.length,
    character_count: selfPrompt.length,
    partner_sentence_count: partnerSentences.length,
    partner_character_count: partnerPrompt.length,
    mbti,
    university,
    occupation,
    district,
    country,
    pet: archetype.pet,
    tag_cloud: archetype.tag_cloud,
  };

  return {
    self_prompt: selfPrompt,
    partner_prompt: partnerPrompt,
    persona,
    metadata,
    seed,
  };
}

// Alias for seamless backward compatibility
export const generatePersonaNarratives = generatePersonaPrompts;

// ============================================================================
// 6. 6-Layer Structured Persona Extraction Engine (schema_version: 3)
// ============================================================================

/**
 * Extracts a complete 6-layer Persona object from self and partner prompts,
 * strictly complying with backend/src/domain/persona/validation.rs.
 *
 * @param {string} selfPrompt
 * @param {string} partnerPrompt
 * @param {object} seed - Seed data from generatePersonaPrompts
 * @returns {object} Persona object with schema_version: 3
 */
export function extractStructuredPersona(selfPrompt, partnerPrompt, seed) {
  const {
    displayName, age, gender, targetGender, targetGenderNoun,
    minAge, maxAge, university, occupation, mbti, mbtiData, archetype,
  } = seed;

  // --------------------------------------------------------------------------
  // Layer 0: Self Profile Demographics & Baseline Evidence Traits
  // --------------------------------------------------------------------------
  const petAttribute = archetype.pet.type === 'cat' ? 'cat_affinity' : 'dog_affinity';
  const petValue = archetype.pet.type; // 'cat' or 'dog'

  const selfTraits = [
    {
      attribute: 'hobby',
      value: 'coffee',
      evidence: archetype.morning_coffee, // e.g. "slow pour-over coffee"
      confidence: 0.95,
      ontology_path: ['lifestyle', 'culinary', 'coffee'],
      durability: 'PERSISTENT',
      inference_type: 'EXPLICIT',
    },
    {
      attribute: 'exercise',
      value: 'running',
      evidence: archetype.morning_exercise, // contains "running" or "cycling"
      confidence: 0.95,
      ontology_path: ['health', 'fitness', 'running'],
      durability: 'PERSISTENT',
      inference_type: 'EXPLICIT',
    },
    {
      attribute: petAttribute,
      value: petValue,
      evidence: archetype.pet.phrase, // contains "cat" or "dog"
      confidence: 0.95,
      ontology_path: ['domestic', 'pets', petValue],
      durability: 'PERSISTENT',
      inference_type: 'EXPLICIT',
    },
    {
      attribute: 'smoking',
      value: 'never',
      evidence: 'dedicated non-smoker', // strictly present in sentence 5 of all cadences
      confidence: 1.0,
      ontology_path: ['lifestyle', 'habits', 'smoking'],
      durability: 'PERSISTENT',
      inference_type: 'EXPLICIT',
    },
  ];

  // Dynamic Open-Ended Discovered Attributes (Self) - confidence >= 0.85
  const selfDiscoveredAttributes = [
    {
      dimension: 'lifestyle',
      label: 'Specialty Coffee Culture',
      value: archetype.morning_coffee,
      evidence: archetype.morning_coffee,
      confidence: 0.95,
      filter_type: 'dealmaker',
      ontology_path: 'lifestyle/culinary/coffee',
      vibe_vector: [0.85, 0.45, 0.30, 0.88],
      research_tag: 'AIO:activity:hobbies',
    },
    {
      dimension: 'lifestyle',
      label: 'Active Movement',
      value: archetype.morning_exercise,
      evidence: archetype.morning_exercise,
      confidence: 0.92,
      filter_type: 'flexible',
      ontology_path: 'lifestyle/sports/running',
      vibe_vector: [0.60, 0.70, 0.20, 0.75],
      research_tag: 'AIO:activity:hobbies',
    },
    {
      dimension: 'cultural_taste',
      label: 'Artisanal Hobbies',
      value: archetype.hobby_primary,
      evidence: archetype.hobby_primary,
      confidence: 0.90,
      filter_type: 'soft_preference',
      ontology_path: 'culture/arts/craft',
      vibe_vector: [0.90, 0.40, 0.35, 0.92],
      research_tag: 'Bourdieu:embodied_capital',
    },
  ];

  // --------------------------------------------------------------------------
  // Layer 1: GUMO Triples (durability: PERSISTENT / SITUATIONAL, confidence >= 0.85)
  // --------------------------------------------------------------------------
  const gumoTriples = [
    {
      auxiliary: 'hasInterest',
      predicate_path: ['lifestyle', 'culinary', 'specialty_coffee'],
      leaf_detail: archetype.morning_coffee,
      intensity: 'HIGH',
      durability: 'PERSISTENT',
      inference_type: 'EXPLICIT',
      confidence: 0.95,
      evidence: archetype.morning_coffee,
    },
    {
      auxiliary: 'hasHabit',
      predicate_path: ['health', 'exercise', 'park_running'],
      leaf_detail: archetype.morning_exercise,
      intensity: 'HIGH',
      durability: 'SITUATIONAL',
      inference_type: 'EXPLICIT',
      confidence: 0.92,
      evidence: archetype.morning_exercise,
    },
    {
      auxiliary: 'hasInterest',
      predicate_path: ['culture', 'creative_arts', 'analog_craft'],
      leaf_detail: archetype.hobby_primary,
      intensity: 'HIGH',
      durability: 'PERSISTENT',
      inference_type: 'EXPLICIT',
      confidence: 0.90,
      evidence: archetype.hobby_primary,
    },
  ];

  // --------------------------------------------------------------------------
  // Layer 2: Psychometrics Profile (NEO-PI-R 30 Facets, HEXACO, Readiness)
  // --------------------------------------------------------------------------
  const psychometrics = {
    neo_pi_r_facets: [
      {
        domain: mbtiData.neo.domain,
        facet: mbtiData.neo.facet,
        direction: mbtiData.neo.direction,
        confidence: 0.95,
        evidence: archetype.hobby_primary,
      },
      {
        domain: 'AGREEABLENESS',
        facet: 'Altruism',
        direction: 'HIGH',
        confidence: 0.92,
        evidence: archetype.schwartz_secondary.evidence,
      },
    ],
    hexaco_honesty_humility: [
      {
        facet: mbtiData.hexaco.facet,
        direction: mbtiData.hexaco.direction,
        confidence: 0.94,
        evidence: archetype.schwartz_primary.evidence,
      },
    ],
    relationship_readiness: {
      mating_context: 'LONG_TERM_COMMITTED',
      social_ratio: 0.85,
      evidence: 'dedicated non-smoker',
    },
  };

  // --------------------------------------------------------------------------
  // Layer 3: Schwartz 19 Refined Values (stance: ATTAINED, confidence >= 0.85)
  // --------------------------------------------------------------------------
  const schwartzValues = [
    {
      value_name: archetype.schwartz_primary.name,
      stance: 'ATTAINED',
      confidence: 0.95,
      evidence: archetype.schwartz_primary.evidence,
    },
    {
      value_name: archetype.schwartz_secondary.name,
      stance: 'ATTAINED',
      confidence: 0.92,
      evidence: archetype.schwartz_secondary.evidence,
    },
  ];

  // --------------------------------------------------------------------------
  // Layer 4: AIO Lifestyle & Bourdieu Cultural Capital
  // --------------------------------------------------------------------------
  const lifestyleAio = [
    {
      category: 'ACTIVITY',
      dimension: 'Hobbies',
      raw_mention: archetype.morning_coffee,
      ontology_path: ['lifestyle', 'culinary', 'coffee'],
      vibe_vector: {
        aesthetic_craft: 0.85,
        social_energy: 0.40,
        status_luxury: 0.30,
        omnivore_openness: 0.85,
      },
      evidence: archetype.morning_coffee,
    },
    {
      category: 'ACTIVITY',
      dimension: 'Hobbies',
      raw_mention: archetype.hobby_primary,
      ontology_path: ['culture', 'arts', 'craft'],
      vibe_vector: {
        aesthetic_craft: 0.90,
        social_energy: 0.45,
        status_luxury: 0.35,
        omnivore_openness: 0.90,
      },
      evidence: archetype.hobby_primary,
    },
    {
      category: 'INTEREST',
      dimension: 'Home',
      raw_mention: archetype.pet.phrase,
      ontology_path: ['domestic', 'pets', petValue],
      vibe_vector: {
        aesthetic_craft: 0.70,
        social_energy: 0.50,
        status_luxury: 0.20,
        omnivore_openness: 0.80,
      },
      evidence: archetype.pet.phrase,
    },
  ];

  const culturalCapital = {
    habitus: 'CulturalOmnivore',
    embodied_capital: [archetype.morning_coffee, archetype.hobby_primary],
    institutionalized_capital: `${university} alumni`,
  };

  // --------------------------------------------------------------------------
  // Layer 5 & 6: Partner Preferences (Criteria, ISM, Dealmakers, Dealbreakers)
  // --------------------------------------------------------------------------
  const partnerCriteria = [
    {
      attribute: 'gender',
      value: targetGender,
      kind: 'hard',
      weight: 1.0,
      evidence: `kind-hearted ${targetGenderNoun}`,
    },
    {
      attribute: 'age',
      value: '',
      kind: 'hard',
      weight: 1.0,
      min: Number(minAge),
      max: Number(maxAge),
      evidence: `aged ${minAge} to ${maxAge}`,
    },
    {
      attribute: 'country',
      value: 'Thailand',
      kind: 'hard',
      weight: 1.0,
      evidence: `residing in ${seed.country}`,
    },
    {
      attribute: 'smoking',
      value: 'never',
      kind: 'hard',
      weight: 1.0,
      evidence: 'partner must be a non-smoker',
    },
  ];

  // Dynamic Open-Ended Discovered Attributes (Partner) - confidence >= 0.85
  const partnerDiscoveredAttributes = [
    {
      dimension: 'values',
      label: 'Thoughtful Communication',
      value: 'appetite for thoughtful conversations',
      evidence: 'appetite for thoughtful conversations',
      confidence: 0.95,
      filter_type: 'dealmaker',
      ontology_path: 'personality/interpersonal/communication',
      vibe_vector: [0.75, 0.55, 0.25, 0.85],
      research_tag: 'ISM:WarmthTrust',
    },
    {
      dimension: 'lifestyle',
      label: 'Balanced Life',
      value: 'healthy and balanced life',
      evidence: 'healthy and balanced life',
      confidence: 0.92,
      filter_type: 'soft_preference',
      ontology_path: 'lifestyle/wellness/balance',
      vibe_vector: [0.70, 0.60, 0.20, 0.80],
      research_tag: 'AIO:opinion:themselves',
    },
  ];

  // Layer 5: Ideal Standards Model (ISM Criteria)
  const ismCriteria = [
    {
      ism_category: 'WARMTH_TRUST',
      attribute_name: 'emotional_kindness',
      desired_value: 'kind and empathetic heart',
      importance_weight: 1.0,
      evidence: 'kind and empathetic heart',
    },
    {
      ism_category: 'VITALITY_ATTRACTIVENESS',
      attribute_name: 'healthy_lifestyle',
      desired_value: 'healthy and balanced life',
      importance_weight: 0.95,
      evidence: 'healthy and balanced life',
    },
  ];

  // Layer 6: Csajbok Mate Selection Dealmakers
  const dealmakers = [
    {
      target_dimension: 'IsmMateCriteria',
      attribute_name: 'interpersonal_warmth',
      desired_value: 'kind and empathetic heart',
      filter_type: 'SOFT_DEALMAKER',
      csajbok_factor: 'Warmth',
      importance_weight: 1.0,
      evidence: 'kind and empathetic heart',
    },
    {
      target_dimension: 'PersonalityValues',
      attribute_name: 'thoughtful_dialogue',
      desired_value: 'appetite for thoughtful conversations',
      filter_type: 'SOFT_DEALMAKER',
      csajbok_factor: 'Intellect',
      importance_weight: 0.90,
      evidence: 'appetite for thoughtful conversations',
    },
  ];

  // Layer 6: Csajbok Mate Selection Dealbreakers (asymmetric_penalty_multiplier: 3.0)
  const dealbreakers = [
    {
      target_dimension: 'LifestyleAio',
      attribute_name: 'smoking',
      desired_value: 'never',
      filter_type: 'HARD_DISQUALIFIER',
      csajbok_factor: 'BadHygiene',
      importance_weight: 1.0,
      asymmetric_penalty_multiplier: 3.0,
      ontology_path: ['lifestyle', 'habits', 'smoking'],
      evidence: 'partner must be a non-smoker',
    },
  ];

  const hardFilters = {
    target_gender: targetGender,
    min_age: minAge,
    max_age: maxAge,
    location: 'Thailand',
    smoking: 'never',
  };

  const followUpQuestions = [
    `What is your favorite quiet spot in ${seed.district} or Bangkok?`,
    'How do you like to spend a peaceful Sunday morning?',
  ];

  return {
    schema_version: 3,
    self_profile: {
      display_name: displayName,
      age,
      gender,
      country: 'Thailand',
      education: university,
      occupation,
      mbti,
      traits: selfTraits,
      discovered_attributes: selfDiscoveredAttributes,
      gumo_triples: gumoTriples,
      psychometrics,
      schwartz_values: schwartzValues,
      cultural_capital: culturalCapital,
      lifestyle_aio: lifestyleAio,
    },
    partner_preferences: {
      discovered_attributes: partnerDiscoveredAttributes,
      criteria: partnerCriteria,
      ism_criteria: ismCriteria,
      dealmakers,
      dealbreakers,
      hard_filters: hardFilters,
    },
    follow_up_questions: followUpQuestions,
    lifestyle_aspect_preview: `${occupation} who enjoys ${archetype.morning_coffee} and ${archetype.hobby_primary} in ${seed.district}.`,
    personality_aspect_preview: `${mbti} valuing ${archetype.schwartz_primary.evidence} and ${archetype.schwartz_secondary.evidence}.`,
  };
}

// ============================================================================
// 7. Quality Validation & Type-Token Ratio
// ============================================================================

export function computeTtr(text) {
  if (!text || typeof text !== 'string') return 0;
  const words = text
    .toLowerCase()
    .replace(/[^a-z0-9\s]/g, ' ')
    .split(/\s+/)
    .filter((w) => w.length > 0);
  if (words.length === 0) return 0;
  const unique = new Set(words);
  return unique.size / words.length;
}

export function validateNarrativeQuality(selfPrompt, partnerPrompt, expected = {}) {
  const errors = [];

  // Self Prompt Sentence count: exactly 4 to 6 sentences
  const sentences = selfPrompt
    .split(/(?<=[.!?])\s+/)
    .filter((s) => s.trim().length > 0);
  if (sentences.length < 4 || sentences.length > 6) {
    errors.push(`Invalid self_prompt sentence count: ${sentences.length} (expected 4..6)`);
  }

  // Self Prompt Character length: strictly 500 to 800 characters
  if (selfPrompt.length < 500 || selfPrompt.length > 800) {
    errors.push(`Invalid self_prompt character length: ${selfPrompt.length} (expected 500..800)`);
  }

  // Partner Prompt Sentence count & length checks
  let partnerSentencesCount = 0;
  if (partnerPrompt) {
    const partnerSentences = partnerPrompt
      .split(/(?<=[.!?])\s+/)
      .filter((s) => s.trim().length > 0);
    partnerSentencesCount = partnerSentences.length;
    if (partnerSentencesCount < 4 || partnerSentencesCount > 6) {
      errors.push(`Invalid partner_prompt sentence count: ${partnerSentencesCount} (expected 4..6)`);
    }
    if (partnerPrompt.length < 500 || partnerPrompt.length > 800) {
      errors.push(`Invalid partner_prompt character length: ${partnerPrompt.length} (expected 500..800)`);
    }
  }

  // Banned boilerplate checks
  const banned = ['lorem ipsum', 'hastag0001', 'placeholder', 'test bio', 'todo', 'my name is hastag'];
  for (const b of banned) {
    if (selfPrompt.toLowerCase().includes(b)) {
      errors.push(`Forbidden template phrase found in self_prompt: "${b}"`);
    }
    if (partnerPrompt && partnerPrompt.toLowerCase().includes(b)) {
      errors.push(`Forbidden template phrase found in partner_prompt: "${b}"`);
    }
  }

  // Type-Token Ratio
  const ttr = computeTtr(selfPrompt);
  if (ttr < 0.60) {
    errors.push(`Low Type-Token Ratio: ${ttr.toFixed(3)} (expected >= 0.60)`);
  }

  // Age presence in self_prompt
  if (expected.age) {
    const agePattern = new RegExp(`\\b${expected.age}\\b`);
    if (!agePattern.test(selfPrompt)) {
      errors.push(`Age ${expected.age} not found as bounded digits in self_prompt`);
    }
  }

  // MBTI presence in self_prompt
  if (expected.mbti && !selfPrompt.includes(expected.mbti)) {
    errors.push(`MBTI token ${expected.mbti} not found in self_prompt`);
  }

  return {
    valid: errors.length === 0,
    errors,
    ttr,
    charCount: selfPrompt.length,
    partnerCharCount: partnerPrompt?.length || 0,
    sentenceCount: sentences.length,
    partnerSentenceCount: partnerSentencesCount,
  };
}

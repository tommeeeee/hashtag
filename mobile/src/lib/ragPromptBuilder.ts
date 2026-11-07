export interface AspectChip {
  id: string;
  label: string;
  category: 'Lifestyle' | 'Values' | 'Dealbreakers' | 'Ideal Vibe';
  tag: string;
  aspect: 'LifestyleHobbies' | 'PersonalityValues' | 'IdealPartnerCriteria' | 'SynthesizedPersonaTags';
}

export interface ExtractedHardFilters {
  targetGender?: 'Female' | 'Male' | 'NonBinary' | 'Any';
  minAge?: number;
  maxAge?: number;
  location?: string;
  smoking?: 'Never' | 'Socially' | 'Regularly' | 'DoesNotMatter';
  drinking?: 'Never' | 'Socially' | 'Regularly' | 'DoesNotMatter';
  intent?: 'Dating' | 'SeriousRelationship' | 'Friendship' | 'Networking' | 'Casual';
}

export interface StructuredMatchPromptPreview {
  rawText: string;
  formattedPrompt: string;
  extractedFilters: ExtractedHardFilters;
  aspectSubQueries: {
    lifestyleHobbies: string[];
    personalityValues: string[];
    idealPartnerCriteria: string[];
    personaTags: string[];
  };
  expandedTags: string[];
}

export const ASPECT_CHIP_CATALOG: AspectChip[] = [
  // Lifestyle
  { id: 'cafe', label: '☕ Cafe Hopping', category: 'Lifestyle', tag: '#cafehopping', aspect: 'LifestyleHobbies' },
  { id: 'gym', label: '🏋️ Fitness / Gym', category: 'Lifestyle', tag: '#workout', aspect: 'LifestyleHobbies' },
  { id: 'running', label: '🏃 Marathon / Running', category: 'Lifestyle', tag: '#running', aspect: 'LifestyleHobbies' },
  { id: 'gaming', label: '🎮 Gaming / Console', category: 'Lifestyle', tag: '#gaming', aspect: 'LifestyleHobbies' },
  { id: 'catlover', label: '🐱 Cat Lover', category: 'Lifestyle', tag: '#catlover', aspect: 'LifestyleHobbies' },
  { id: 'doglover', label: '🐶 Dog Lover', category: 'Lifestyle', tag: '#doglover', aspect: 'LifestyleHobbies' },
  { id: 'boardgame', label: '🎲 Board Games', category: 'Lifestyle', tag: '#boardgame', aspect: 'LifestyleHobbies' },
  { id: 'climbing', label: '🧗 Rock Climbing / Hiking', category: 'Lifestyle', tag: '#climbing', aspect: 'LifestyleHobbies' },
  { id: 'travel', label: '✈️ Travel / Backpacking', category: 'Lifestyle', tag: '#travel', aspect: 'LifestyleHobbies' },
  { id: 'reading', label: '📚 Reading / Books', category: 'Lifestyle', tag: '#reading', aspect: 'LifestyleHobbies' },
  { id: 'cooking', label: '🍳 Cooking / Baking', category: 'Lifestyle', tag: '#cooking', aspect: 'LifestyleHobbies' },
  { id: 'scuba', label: '🤿 Scuba Diving', category: 'Lifestyle', tag: '#scuba', aspect: 'LifestyleHobbies' },

  // Values
  { id: 'introvert', label: '🧘 Introverted / Calm', category: 'Values', tag: '#introvert', aspect: 'PersonalityValues' },
  { id: 'extrovert', label: '⚡ Energetic / Extrovert', category: 'Values', tag: '#extrovert', aspect: 'PersonalityValues' },
  { id: 'ambitious', label: '💼 Ambitious / Career', category: 'Values', tag: '#mindset', aspect: 'PersonalityValues' },
  { id: 'mindful', label: '🌱 Mindful / Family-oriented', category: 'Values', tag: '#mindful', aspect: 'PersonalityValues' },
  { id: 'artistic', label: '🎨 Creative / Artistic', category: 'Values', tag: '#art', aspect: 'PersonalityValues' },

  // Dealbreakers
  { id: 'nosmoke', label: '🚭 Non-Smoker', category: 'Dealbreakers', tag: '#nosmoke', aspect: 'IdealPartnerCriteria' },
  { id: 'nodrink', label: '🍷 Non-Drinker / Social Only', category: 'Dealbreakers', tag: '#socialdrink', aspect: 'IdealPartnerCriteria' },
  { id: 'serious', label: '🎯 Serious Relationship Only', category: 'Dealbreakers', tag: '#serious', aspect: 'IdealPartnerCriteria' },
  { id: 'bkk', label: '📍 Bangkok Area', category: 'Dealbreakers', tag: '#bangkok', aspect: 'IdealPartnerCriteria' },

  // Ideal Vibe
  { id: 'warm', label: '☀️ Warm & Kind', category: 'Ideal Vibe', tag: '#warm', aspect: 'PersonalityValues' },
  { id: 'humor', label: '😄 Humorous & Fun', category: 'Ideal Vibe', tag: '#humor', aspect: 'PersonalityValues' },
  { id: 'deeptalk', label: '💬 Deep Conversations', category: 'Ideal Vibe', tag: '#deeptalk', aspect: 'PersonalityValues' },
  { id: 'chill', label: '🛋️ Chill Weekend Companion', category: 'Ideal Vibe', tag: '#chill', aspect: 'PersonalityValues' },
];

/**
 * Extracts structured hard filters from free-form text and active chip selections
 */
export function extractQuickFilters(text: string, selectedChips: string[]): ExtractedHardFilters {
  const lower = text.toLowerCase();
  const filters: ExtractedHardFilters = {};

  // Gender
  if (
    lower.includes('ผู้หญิง') ||
    lower.includes('ผญ') ||
    lower.includes('สาว') ||
    lower.includes('female') ||
    lower.includes('woman')
  ) {
    filters.targetGender = 'Female';
  } else if (
    lower.includes('ผู้ชาย') ||
    lower.includes('ผช') ||
    lower.includes('หนุ่ม') ||
    lower.includes('male') ||
    lower.includes('man')
  ) {
    filters.targetGender = 'Male';
  } else if (lower.includes('non-binary') || lower.includes('lgbt')) {
    filters.targetGender = 'NonBinary';
  }

  // Age pattern: "22-26", "20-30"
  const ageMatch = text.match(/(\d{2})\s*-\s*(\d{2})/);
  if (ageMatch) {
    const min = parseInt(ageMatch[1], 10);
    const max = parseInt(ageMatch[2], 10);
    if (min >= 18 && max <= 99) {
      filters.minAge = min;
      filters.maxAge = max;
    }
  }

  // Smoking dealbreakers
  if (
    lower.includes('ไม่สูบบุหรี่') ||
    lower.includes('ไม่สูบ') ||
    lower.includes('non-smoker') ||
    lower.includes('no smoking') ||
    selectedChips.includes('nosmoke')
  ) {
    filters.smoking = 'Never';
  }

  // Drinking dealbreakers
  if (
    lower.includes('ไม่ดื่ม') ||
    lower.includes('non-drinker') ||
    lower.includes('no alcohol')
  ) {
    filters.drinking = 'Never';
  } else if (
    lower.includes('ดื่มเข้าสังคม') ||
    lower.includes('social drinker') ||
    selectedChips.includes('nodrink')
  ) {
    filters.drinking = 'Socially';
  }

  // Location
  if (
    lower.includes('กทม') ||
    lower.includes('กรุงเทพ') ||
    lower.includes('bangkok') ||
    lower.includes('bkk') ||
    selectedChips.includes('bkk')
  ) {
    filters.location = 'Bangkok';
  } else if (lower.includes('เชียงใหม่') || lower.includes('chiang mai')) {
    filters.location = 'Chiang Mai';
  } else if (lower.includes('ภูเก็ต') || lower.includes('phuket')) {
    filters.location = 'Phuket';
  }

  // Intent
  if (
    lower.includes('หาแฟน') ||
    lower.includes('serious') ||
    selectedChips.includes('serious')
  ) {
    filters.intent = 'SeriousRelationship';
  } else if (lower.includes('เพื่อน') || lower.includes('friendship')) {
    filters.intent = 'Friendship';
  }

  return filters;
}

/**
 * Builds structured matchmaking prompt with aspect decomposition and real-time preview
 */
export function buildStructuredMatchPrompt(
  rawText: string,
  selectedChipIds: string[]
): StructuredMatchPromptPreview {
  const selectedChipObjects = ASPECT_CHIP_CATALOG.filter((c) =>
    selectedChipIds.includes(c.id)
  );

  const filters = extractQuickFilters(rawText, selectedChipIds);

  const lifestyleHobbies: string[] = [];
  const personalityValues: string[] = [];
  const idealPartnerCriteria: string[] = [];
  const personaTags: string[] = [];
  const expandedTags: string[] = [];

  for (const chip of selectedChipObjects) {
    expandedTags.push(chip.tag);
    switch (chip.aspect) {
      case 'LifestyleHobbies':
        lifestyleHobbies.push(chip.label);
        break;
      case 'PersonalityValues':
        personalityValues.push(chip.label);
        break;
      case 'IdealPartnerCriteria':
        idealPartnerCriteria.push(chip.label);
        break;
      case 'SynthesizedPersonaTags':
        personaTags.push(chip.tag);
        break;
    }
  }

  // Format clean human & RAG prompt
  const parts: string[] = [];
  if (rawText.trim()) {
    parts.push(rawText.trim());
  }

  if (selectedChipObjects.length > 0) {
    const chipLabels = selectedChipObjects.map((c) => c.label).join(', ');
    parts.push(`Preferred facets: [${chipLabels}]`);
  }

  if (expandedTags.length > 0) {
    parts.push(`Tags: ${expandedTags.join(' ')}`);
  }

  const formattedPrompt = parts.join('\n');

  return {
    rawText,
    formattedPrompt,
    extractedFilters: filters,
    aspectSubQueries: {
      lifestyleHobbies,
      personalityValues,
      idealPartnerCriteria,
      personaTags,
    },
    expandedTags,
  };
}

export const colors = {
  // Brand & Primary (Hashtag Warm Charcoal & Signature Coral)
  primary: '#282623',
  primaryDark: '#191715',
  coral: '#EE806F',
  coralDark: '#D96958',
  coralText: '#A13F32',
  coralSoft: '#F6DED8',
  coralTint: '#FBEEEC',

  // Backgrounds & Surfaces (Clean Minimal Pure White & Alabaster)
  background: '#FFFFFF',
  surface: '#FFFFFF',
  surfaceSubtle: '#F5F5F7',
  surfaceWarm: '#F9F9FA',
  white: '#FFFFFF',

  // Typography & Content
  text: '#1C1C1E',
  textSecondary: '#636366',
  textMuted: '#8E8E93',

  // Borders & Lines
  border: '#E5E5EA',
  borderSoft: '#F2F2F7',
  borderStrong: '#D1D1D6',

  // Accents & Decorative (Mapped to Hashtag Coral & Clean Slate)
  accent: '#F9F9FA',
  accentBorder: '#E5E5EA',
  gold: '#EE806F', // Signature Coral Accent
  goldBg: '#FBEEEC', // Soft Blush Surface
  goldBorder: '#F2CFC8', // Blush Border
  cobalt: '#1C1C1E',
  cobaltLight: '#F5F5F7',
  mustard: '#F5F5F7',
  mustardLight: '#FAFAFC',
  pink: '#F6DED8',
  pinkLight: '#FBEEEC',
  turf: '#34C759',
  crimson: '#FF3B30',

  // Semantic Status
  error: '#FF3B30',
  errorBg: '#FFF2F2',
  errorBorder: '#FFD1CF',
  success: '#34C759',
  successBg: '#EBF9EE',
  successBorder: '#CEF2D8',

  // Backward-Compatible Aliases (for existing screens)
  bg: '#FFFFFF',
  ink: '#1C1C1E',
  inkSecondary: '#636366',
  muted: '#8E8E93',
  line: '#E5E5EA',
  lineSoft: '#F2F2F7',
  lineStrong: '#D1D1D6',
} as const;

export type ColorToken = keyof typeof colors;
export type Colors = typeof colors;

export const colors = {
  // Brand & Primary (Luma Warm Charcoal & Signature Coral)
  primary: '#282623',
  primaryDark: '#191715',
  coral: '#EE806F',
  coralDark: '#D96958',
  coralText: '#A13F32',
  coralSoft: '#F6DED8',
  coralTint: '#FBEEEC',

  // Backgrounds & Surfaces (Warm Cream & Alabaster)
  background: '#F8F6F1',
  surface: '#FFFFFF',
  surfaceSubtle: '#F2EEE7',
  surfaceWarm: '#F6F2EB',
  white: '#FFFFFF',

  // Typography & Content
  text: '#282623',
  textSecondary: '#5C5750',
  textMuted: '#8C857B',

  // Borders & Lines
  border: '#EAE4DC',
  borderSoft: '#F1ECE4',
  borderStrong: '#DDD5C9',

  // Accents & Decorative (Mapped to Luma Coral & Warm Stone)
  accent: '#F6F2EB',
  accentBorder: '#E6DFD5',
  gold: '#EE806F', // Signature Coral Accent
  goldBg: '#FBEEEC', // Soft Blush Surface
  goldBorder: '#F2CFC8', // Blush Border
  cobalt: '#3F3C38',
  cobaltLight: '#F4F2EE',
  mustard: '#F4EFE6',
  mustardLight: '#FAF7F2',
  pink: '#F6DED8',
  pinkLight: '#FBEEEC',
  turf: '#2E7D5B',
  crimson: '#B83B2B',

  // Semantic Status
  error: '#B83B2B',
  errorBg: '#FDF2F0',
  errorBorder: '#F5C6CB',
  success: '#2E7D5B',
  successBg: '#EFFAF4',
  successBorder: '#C3E6D3',

  // Backward-Compatible Aliases (for existing screens)
  bg: '#F8F6F1',
  ink: '#282623',
  inkSecondary: '#5C5750',
  muted: '#8C857B',
  line: '#EAE4DC',
  lineSoft: '#F1ECE4',
  lineStrong: '#DDD5C9',
} as const;

export type ColorToken = keyof typeof colors;
export type Colors = typeof colors;

import {Platform, StyleSheet} from 'react-native';

export const colors = {
  bg: '#FAF8F5', // Warm Alabaster / Ivory
  surface: '#FFFFFF',
  surfaceSubtle: '#F4F1EA', // Soft Warm Stone
  surfaceWarm: '#F9F6F0',
  ink: '#18181B', // Deep Obsidian Charcoal
  inkSecondary: '#52525B', // Warm Slate
  muted: '#71717A', // Muted Taupe-Gray
  primary: '#1C1917', // Luxury Obsidian Primary
  primaryDark: '#09090B',
  cobalt: '#3F3F46', // Refined Graphite
  cobaltLight: '#F4F4F5',
  mustard: '#F3EFE6', // Soft Champagne Surface
  mustardLight: '#FAF7F0',
  pink: '#F4F1EA',
  pinkLight: '#FAF8F5',
  turf: '#15803D', // Subtle Forest Green
  crimson: '#991B1B',
  accent: '#F5F2EB', // Champagne Tint
  accentBorder: '#E4DFD3',
  gold: '#9A7B3E', // Muted Champagne Gold
  goldBg: '#FAF6EC',
  goldBorder: '#E6DEC8',
  line: '#E6E2DA', // Hairline Warm Border
  lineSoft: '#EFECE6',
  lineStrong: '#D6D1C7',
  white: '#FFFFFF',
  error: '#B91C1C',
  errorBg: '#FEF2F2',
  errorBorder: '#FECACA',
  success: '#15803D',
  successBg: '#F0FDF4',
  successBorder: '#BBF7D0',
};

export const brutalShadow = Platform.select({
  web: {
    boxShadow: '0 4px 24px rgba(24, 24, 27, 0.04)',
  } as Record<string, unknown>,
  default: {
    shadowColor: '#18181B',
    shadowOffset: {width: 0, height: 4},
    shadowOpacity: 0.04,
    shadowRadius: 16,
    elevation: 1,
  },
});

export const brutalShadowSm = Platform.select({
  web: {
    boxShadow: '0 1px 4px rgba(24, 24, 27, 0.03)',
  } as Record<string, unknown>,
  default: {
    shadowColor: '#18181B',
    shadowOffset: {width: 0, height: 1},
    shadowOpacity: 0.03,
    shadowRadius: 4,
    elevation: 1,
  },
});

export const ui = StyleSheet.create({
  card: {
    backgroundColor: colors.surface,
    borderWidth: 1,
    borderColor: colors.line,
    borderRadius: 16,
    padding: 24,
    marginBottom: 18,
    ...brutalShadow,
  },
  title: {
    fontSize: 22,
    lineHeight: 29,
    fontWeight: '600',
    letterSpacing: -0.4,
    color: colors.ink,
    marginBottom: 6,
  },
  subtitle: {
    fontSize: 14,
    lineHeight: 22,
    color: colors.inkSecondary,
    marginBottom: 18,
  },
  label: {
    fontSize: 11,
    fontWeight: '600',
    letterSpacing: 0.8,
    textTransform: 'uppercase',
    color: colors.inkSecondary,
    marginBottom: 8,
    marginTop: 14,
  },
  input: {
    borderWidth: 1,
    borderColor: colors.lineStrong,
    borderRadius: 10,
    paddingVertical: 12,
    paddingHorizontal: 14,
    fontSize: 15,
    fontWeight: '400',
    color: colors.ink,
    backgroundColor: colors.bg,
  },
  button: {
    paddingVertical: 14,
    paddingHorizontal: 22,
    backgroundColor: colors.primary,
    borderRadius: 10,
    alignItems: 'center',
    justifyContent: 'center',
    marginTop: 18,
  },
  buttonText: {
    color: colors.white,
    fontSize: 14,
    fontWeight: '600',
    letterSpacing: 0.3,
  },
  error: {
    color: colors.error,
    backgroundColor: colors.errorBg,
    borderWidth: 1,
    borderColor: colors.errorBorder,
    borderRadius: 10,
    paddingVertical: 10,
    paddingHorizontal: 12,
    fontSize: 13,
    fontWeight: '500',
    marginVertical: 10,
    overflow: 'hidden',
  },
  text: {
    color: colors.ink,
    fontSize: 15,
    lineHeight: 23,
  },
  row: {
    flexDirection: 'row',
    gap: 8,
    flexWrap: 'wrap',
  },
  chip: {
    backgroundColor: colors.surfaceSubtle,
    borderWidth: 1,
    borderColor: colors.line,
    borderRadius: 999,
    paddingVertical: 6,
    paddingHorizontal: 13,
  },
  chipText: {
    color: colors.inkSecondary,
    fontSize: 12,
    fontWeight: '500',
  },
});

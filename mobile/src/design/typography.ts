import {Platform, TextStyle} from 'react-native';

export const fontFamilies = {
  serif: Platform.select({
    web: '"Playfair Display", Georgia, Cambria, "Times New Roman", serif',
    ios: 'Georgia',
    default: 'serif',
  }),
  sans: Platform.select({
    web: '"DM Sans", -apple-system, BlinkMacSystemFont, "Segoe UI", Roboto, sans-serif',
    default: undefined,
  }),
} as const;

export const fontSizes = {
  xs: 11,
  sm: 13,
  md: 15,
  lg: 18,
  xl: 24,
  xxl: 30,
  title: 36,
} as const;

export const fontWeights: Record<
  'regular' | 'medium' | 'semibold' | 'bold',
  TextStyle['fontWeight']
> = {
  regular: '400',
  medium: '500',
  semibold: '600',
  bold: '700',
} as const;

export const lineHeights = {
  xs: 16,
  sm: 19,
  md: 23,
  lg: 27,
  xl: 31,
  xxl: 38,
  title: 44,
} as const;

export const letterSpacing = {
  tight: -0.8,
  snug: -0.4,
  normal: 0,
  wide: 0.3,
  wider: 1.2,
  widest: 1.8,
} as const;

export const textStyles = {
  heading: {
    fontFamily: fontFamilies.serif,
    fontSize: fontSizes.xl,
    lineHeight: lineHeights.xl,
    fontWeight: fontWeights.medium,
    letterSpacing: letterSpacing.snug,
  },
  title: {
    fontFamily: fontFamilies.serif,
    fontSize: fontSizes.title,
    lineHeight: lineHeights.title,
    fontWeight: fontWeights.medium,
    letterSpacing: letterSpacing.tight,
  },
  body: {
    fontFamily: fontFamilies.sans,
    fontSize: fontSizes.md,
    lineHeight: lineHeights.md,
    fontWeight: fontWeights.regular,
  },
  caption: {
    fontFamily: fontFamilies.sans,
    fontSize: fontSizes.sm,
    lineHeight: lineHeights.sm,
    fontWeight: fontWeights.regular,
  },
  label: {
    fontFamily: fontFamilies.sans,
    fontSize: fontSizes.xs,
    lineHeight: lineHeights.xs,
    fontWeight: fontWeights.semibold,
    letterSpacing: letterSpacing.wider,
    textTransform: 'uppercase' as const,
  },
} as const;

export const typography = {
  families: fontFamilies,
  sizes: fontSizes,
  weights: fontWeights,
  lineHeights,
  letterSpacing,
  styles: textStyles,
} as const;

export type FontSize = keyof typeof fontSizes;
export type FontWeight = keyof typeof fontWeights;
export type LineHeight = keyof typeof lineHeights;
export type LetterSpacing = keyof typeof letterSpacing;
export type TextStyleVariant = keyof typeof textStyles;

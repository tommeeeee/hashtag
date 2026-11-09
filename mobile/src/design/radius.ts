export const radius = {
  none: 0,
  sm: 6,
  md: 14,
  lg: 24,
  full: 9999,
} as const;

export type RadiusToken = keyof typeof radius;
export type RadiusValue = (typeof radius)[RadiusToken];

import React from 'react';
import {
  StyleProp,
  StyleSheet,
  View,
  ViewProps,
  ViewStyle,
} from 'react-native';
import {
  brutalShadow,
  colors,
  radius,
  RadiusToken,
  spacing,
  SpacingToken,
} from '../design';

export type CardVariant = 'elevated' | 'outlined' | 'flat';

export interface CardProps extends ViewProps {
  variant?: CardVariant;
  padding?: SpacingToken | number;
  borderRadius?: RadiusToken | number;
  header?: React.ReactNode;
  footer?: React.ReactNode;
  style?: StyleProp<ViewStyle>;
  children?: React.ReactNode;
}

export function Card({
  variant = 'elevated',
  padding = 'lg',
  borderRadius = 'lg',
  header,
  footer,
  style,
  children,
  ...rest
}: CardProps) {
  const resolvedPadding =
    typeof padding === 'number' ? padding : spacing[padding];
  const resolvedRadius =
    typeof borderRadius === 'number' ? borderRadius : radius[borderRadius];

  return (
    <View
      style={[
        styles.base,
        variantStyles[variant],
        {padding: resolvedPadding, borderRadius: resolvedRadius},
        style,
      ]}
      {...rest}>
      {header ? <View style={styles.header}>{header}</View> : null}
      {children}
      {footer ? <View style={styles.footer}>{footer}</View> : null}
    </View>
  );
}

const styles = StyleSheet.create({
  base: {
    backgroundColor: colors.surface,
  },
  header: {
    marginBottom: spacing.md,
  },
  footer: {
    marginTop: spacing.md,
  },
});

const variantStyles = StyleSheet.create({
  elevated: {
    backgroundColor: colors.surface,
    borderWidth: 1,
    borderColor: colors.border,
    ...brutalShadow,
  },
  outlined: {
    backgroundColor: colors.surface,
    borderWidth: 1,
    borderColor: colors.borderStrong,
  },
  flat: {
    backgroundColor: colors.surfaceSubtle,
    borderWidth: 0,
  },
});

export default Card;

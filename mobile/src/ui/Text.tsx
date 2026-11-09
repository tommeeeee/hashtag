import React from 'react';
import {
  Text as RNText,
  TextProps as RNTextProps,
  StyleProp,
  StyleSheet,
  TextStyle,
} from 'react-native';
import {
  colors,
  ColorToken,
  FontWeight,
  fontWeights,
  TextStyleVariant,
  textStyles,
} from '../design';

export interface TextProps extends RNTextProps {
  variant?: TextStyleVariant;
  color?: ColorToken | string;
  weight?: FontWeight;
  align?: TextStyle['textAlign'];
  style?: StyleProp<TextStyle>;
  children?: React.ReactNode;
}

export function Text({
  variant = 'body',
  color = 'text',
  weight,
  align,
  style,
  children,
  ...rest
}: TextProps) {
  const resolvedColor =
    color in colors ? colors[color as ColorToken] : color;

  return (
    <RNText
      style={[
        styles.base,
        textStyles[variant],
        {color: resolvedColor},
        weight ? {fontWeight: fontWeights[weight]} : null,
        align ? {textAlign: align} : null,
        style,
      ]}
      {...rest}>
      {children}
    </RNText>
  );
}

const styles = StyleSheet.create({
  base: {
    color: colors.text,
  },
});

export default Text;

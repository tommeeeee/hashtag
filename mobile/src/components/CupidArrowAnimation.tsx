import React, { useEffect, useRef } from 'react';
import { Animated, Easing, StyleSheet, Text, View } from 'react-native';

interface Props {
  onComplete?: () => void;
}

interface Particle {
  id: number;
  emoji: string;
  x: Animated.Value;
  y: Animated.Value;
  scale: Animated.Value;
  opacity: Animated.Value;
}

export function CupidArrowAnimation({ onComplete }: Props) {
  const arrowY = useRef(new Animated.Value(60)).current;
  const arrowX = useRef(new Animated.Value(0)).current;
  const arrowScale = useRef(new Animated.Value(0.4)).current;
  const arrowOpacity = useRef(new Animated.Value(1)).current;
  const arrowRotate = useRef(new Animated.Value(-15)).current;

  // 6 flying heart particles
  const particles = useRef<Particle[]>([
    { id: 1, emoji: '💖', x: new Animated.Value(0), y: new Animated.Value(0), scale: new Animated.Value(0.5), opacity: new Animated.Value(1) },
    { id: 2, emoji: '💘', x: new Animated.Value(0), y: new Animated.Value(0), scale: new Animated.Value(0.5), opacity: new Animated.Value(1) },
    { id: 3, emoji: '✨', x: new Animated.Value(0), y: new Animated.Value(0), scale: new Animated.Value(0.5), opacity: new Animated.Value(1) },
    { id: 4, emoji: '💕', x: new Animated.Value(0), y: new Animated.Value(0), scale: new Animated.Value(0.5), opacity: new Animated.Value(1) },
    { id: 5, emoji: '🏹', x: new Animated.Value(0), y: new Animated.Value(0), scale: new Animated.Value(0.5), opacity: new Animated.Value(1) },
    { id: 6, emoji: '💓', x: new Animated.Value(0), y: new Animated.Value(0), scale: new Animated.Value(0.5), opacity: new Animated.Value(1) },
  ]).current;

  useEffect(() => {
    // 1. Arrow shoots upward with arc
    const arrowAnim = Animated.parallel([
      Animated.timing(arrowY, {
        toValue: -140,
        duration: 750,
        easing: Easing.out(Easing.cubic),
        useNativeDriver: true,
      }),
      Animated.sequence([
        Animated.timing(arrowX, {
          toValue: -15,
          duration: 350,
          easing: Easing.sin,
          useNativeDriver: true,
        }),
        Animated.timing(arrowX, {
          toValue: 10,
          duration: 400,
          easing: Easing.sin,
          useNativeDriver: true,
        }),
      ]),
      Animated.sequence([
        Animated.timing(arrowScale, {
          toValue: 1.4,
          duration: 300,
          useNativeDriver: true,
        }),
        Animated.timing(arrowScale, {
          toValue: 0.9,
          duration: 450,
          useNativeDriver: true,
        }),
      ]),
      Animated.sequence([
        Animated.delay(500),
        Animated.timing(arrowOpacity, {
          toValue: 0,
          duration: 250,
          useNativeDriver: true,
        }),
      ]),
      Animated.timing(arrowRotate, {
        toValue: 15,
        duration: 750,
        useNativeDriver: true,
      }),
    ]);

    // 2. Heart burst explosion when arrow hits
    const particleAnims = particles.map((p, index) => {
      const angle = (index * (360 / particles.length)) * (Math.PI / 180);
      const distance = 45 + Math.random() * 35;
      const targetX = Math.cos(angle) * distance;
      const targetY = -120 + Math.sin(angle) * distance;

      return Animated.sequence([
        Animated.delay(350),
        Animated.parallel([
          Animated.timing(p.x, {
            toValue: targetX,
            duration: 550,
            easing: Easing.out(Easing.quad),
            useNativeDriver: true,
          }),
          Animated.timing(p.y, {
            toValue: targetY,
            duration: 550,
            easing: Easing.out(Easing.quad),
            useNativeDriver: true,
          }),
          Animated.sequence([
            Animated.timing(p.scale, {
              toValue: 1.3,
              duration: 250,
              useNativeDriver: true,
            }),
            Animated.timing(p.scale, {
              toValue: 0.6,
              duration: 300,
              useNativeDriver: true,
            }),
          ]),
          Animated.sequence([
            Animated.delay(250),
            Animated.timing(p.opacity, {
              toValue: 0,
              duration: 300,
              useNativeDriver: true,
            }),
          ]),
        ]),
      ]);
    });

    Animated.parallel([arrowAnim, ...particleAnims]).start(() => {
      onComplete?.();
    });
  }, [arrowX, arrowY, arrowScale, arrowOpacity, arrowRotate, particles, onComplete]);

  const spin = arrowRotate.interpolate({
    inputRange: [-15, 15],
    outputRange: ['-15deg', '15deg'],
  });

  return (
    <View pointerEvents="none" style={styles.container}>
      {/* Cupid's Arrow */}
      <Animated.View
        style={[
          styles.arrowWrap,
          {
            opacity: arrowOpacity,
            transform: [
              { translateX: arrowX },
              { translateY: arrowY },
              { scale: arrowScale },
              { rotate: spin },
            ],
          },
        ]}
      >
        <Text style={styles.arrowEmoji}>🏹💘</Text>
      </Animated.View>

      {/* Bursting Heart Particles */}
      {particles.map((p) => (
        <Animated.View
          key={p.id}
          style={[
            styles.particleWrap,
            {
              opacity: p.opacity,
              transform: [
                { translateX: p.x },
                { translateY: p.y },
                { scale: p.scale },
              ],
            },
          ]}
        >
          <Text style={styles.particleEmoji}>{p.emoji}</Text>
        </Animated.View>
      ))}
    </View>
  );
}

const styles = StyleSheet.create({
  container: {
    position: 'absolute',
    top: 0,
    left: 0,
    right: 0,
    bottom: 0,
    justifyContent: 'center',
    alignItems: 'center',
    zIndex: 9999,
  },
  arrowWrap: {
    position: 'absolute',
    alignItems: 'center',
    justifyContent: 'center',
  },
  arrowEmoji: {
    fontSize: 48,
    textShadowColor: 'rgba(238, 128, 111, 0.7)',
    textShadowOffset: { width: 0, height: 2 },
    textShadowRadius: 8,
  },
  particleWrap: {
    position: 'absolute',
    alignItems: 'center',
    justifyContent: 'center',
  },
  particleEmoji: {
    fontSize: 22,
  },
});


import React, {useState} from 'react';
import {
  Image,
  ImageSourcePropType,
  Pressable,
  SafeAreaView,
  StyleSheet,
  Text,
  View,
} from 'react-native';
import {colors, fontFamilies, useBreakpoint} from '../lib/theme';

type Props = {
  onComplete: () => void;
};

type Slide = {
  count: string;
  eyebrow: string;
  title: string;
  description: string;
  image: ImageSourcePropType;
  imageLabel: string;
  cta?: string;
};

const SLIDES: Slide[] = [
  {
    count: '01 / 03',
    eyebrow: 'MATCH BY THE STARS',
    title: 'Your birth chart\nknows a few things.',
    description:
      "Upload your birth chart or share your birth details. We'll look beyond sun signs to find the energies that naturally fit yours.",
    image: require('../../assets/intro-astrology.webp'),
    imageLabel: 'A woman holding a birth chart beside a dachshund with a balloon',
  },
  {
    count: '02 / 03',
    eyebrow: 'MATCH BY REAL LIFE',
    title: 'Chemistry lives in\nthe little things.',
    description:
      'From MBTI and weekend rituals to the music you replay, we match the patterns that make everyday life feel effortless.',
    image: require('../../assets/intro-personality.webp'),
    imageLabel: 'Two people meeting in a park while walking a dachshund',
  },
  {
    count: '03 / 03',
    eyebrow: 'YOUR PERSONAL CUPID',
    title: "Describe your person.\nWe'll do the searching.",
    description:
      'Tell Hashtag what your heart is looking for in your own words. Your personal cupid brings one thoughtful introduction at a time.',
    image: require('../../assets/intro-cupid.webp'),
    imageLabel: 'A cupid dachshund bringing two people together with a heart ribbon',
    cta: 'Create my profile',
  },
];

export default function IntroScreen({onComplete}: Props) {
  const {isMobile, isTablet} = useBreakpoint();
  const [index, setIndex] = useState(0);
  const slide = SLIDES[index];
  const stacked = isMobile || isTablet;

  function next() {
    if (index < SLIDES.length - 1) {
      setIndex(current => current + 1);
    } else {
      onComplete();
    }
  }

  const ctaText = slide.cta || 'Continue';

  return (
    <SafeAreaView style={s.root} testID="intro-screen">
      <View pointerEvents="none" style={s.glowTopRight} />
      <View pointerEvents="none" style={s.glowBottomLeft} />

      <View style={[s.shell, stacked && s.shellStacked]}>
        {/* Header */}
        <View style={s.header}>
          <View style={s.brand} accessibilityLabel="hashtag# home">
            <View style={s.brandMark}>
              <Text style={s.brandHeart}>♥</Text>
            </View>
            <Text style={s.brandName}>hashtag#</Text>
          </View>
          <Pressable
            accessibilityRole="button"
            accessibilityLabel="Skip introduction"
            testID="intro-skip"
            hitSlop={12}
            onPress={onComplete}
          >
            <Text style={s.skip}>Skip intro</Text>
          </Pressable>
        </View>

        {/* Main Stage */}
        <View style={[s.stage, stacked && s.stageStacked]}>
          <View style={[s.copy, stacked && s.copyStacked]} key={`copy-${index}`}>
            <Text style={s.count}>{slide.count}</Text>
            <Text style={s.eyebrow}>✦  {slide.eyebrow}</Text>
            <Text style={[s.title, stacked && s.titleStacked]}>{slide.title}</Text>
            <Text style={[s.description, stacked && s.descriptionStacked]}>
              {slide.description}
            </Text>

            {!stacked && (
              <View style={s.controlsDesktop}>
                <View style={s.dots} accessibilityLabel={`Introduction page ${index + 1} of 3`}>
                  {SLIDES.map((item, dot) => (
                    <Pressable
                      key={item.eyebrow}
                      accessibilityRole="button"
                      accessibilityLabel={`Go to introduction page ${dot + 1}`}
                      onPress={() => setIndex(dot)}
                      style={[s.dot, dot === index && s.dotActive]}
                    />
                  ))}
                </View>
                <Pressable
                  accessibilityRole="button"
                  accessibilityLabel={ctaText}
                  testID="intro-next"
                  onPress={next}
                  style={({pressed}) => [s.next, pressed && s.nextPressed]}
                >
                  <Text style={s.nextText}>{ctaText}</Text>
                  <Text style={s.nextArrow}>›</Text>
                </Pressable>
              </View>
            )}
          </View>

          {/* Vignette Illustration Frame */}
          <View style={[s.artWrap, stacked && s.artWrapStacked]} key={`art-${index}`}>
            <View style={[s.artAura, stacked && s.artAuraStacked]} />
            <View style={[s.artFrame, stacked && s.artFrameStacked]}>
              <Image
                accessibilityLabel={slide.imageLabel}
                source={slide.image}
                resizeMode="cover"
                style={s.artImage}
              />
            </View>
          </View>
        </View>

        {/* Mobile / Stacked Controls */}
        {stacked && (
          <View style={s.controlsMobile}>
            <View style={s.dots} accessibilityLabel={`Introduction page ${index + 1} of 3`}>
              {SLIDES.map((item, dot) => (
                <Pressable
                  key={item.eyebrow}
                  accessibilityRole="button"
                  accessibilityLabel={`Go to introduction page ${dot + 1}`}
                  onPress={() => setIndex(dot)}
                  style={[s.dot, dot === index && s.dotActive]}
                />
              ))}
            </View>
            <Pressable
              accessibilityRole="button"
              accessibilityLabel={ctaText}
              testID="intro-next"
              onPress={next}
              style={({pressed}) => [s.next, pressed && s.nextPressed]}
            >
              <Text style={s.nextText}>{ctaText}</Text>
              <Text style={s.nextArrow}>›</Text>
            </Pressable>
          </View>
        )}
      </View>
    </SafeAreaView>
  );
}

const s = StyleSheet.create({
  root: {
    flex: 1,
    minHeight: 560,
    backgroundColor: '#FAF7F2',
    overflow: 'hidden',
  },
  glowTopRight: {
    position: 'absolute',
    width: 480,
    height: 480,
    borderRadius: 240,
    right: -100,
    top: -60,
    backgroundColor: '#F7DDD4',
    opacity: 0.45,
  },
  glowBottomLeft: {
    position: 'absolute',
    width: 420,
    height: 420,
    borderRadius: 210,
    left: -120,
    bottom: -80,
    backgroundColor: '#EFE7DB',
    opacity: 0.5,
  },
  shell: {
    flex: 1,
    width: '100%',
    maxWidth: 1200,
    alignSelf: 'center',
    paddingHorizontal: 40,
    paddingVertical: 24,
    justifyContent: 'space-between',
  },
  shellStacked: {
    paddingHorizontal: 22,
    paddingTop: 16,
    paddingBottom: 22,
  },
  header: {
    zIndex: 10,
    flexDirection: 'row',
    alignItems: 'center',
    justifyContent: 'space-between',
    minHeight: 44,
  },
  brand: {
    flexDirection: 'row',
    alignItems: 'center',
    gap: 8,
  },
  brandMark: {
    width: 32,
    height: 32,
    borderRadius: 16,
    alignItems: 'center',
    justifyContent: 'center',
    backgroundColor: colors.coral,
  },
  brandHeart: {
    color: colors.white,
    fontSize: 16,
    lineHeight: 18,
  },
  brandName: {
    fontFamily: fontFamilies.sans,
    fontSize: 22,
    fontWeight: '700',
    letterSpacing: -0.5,
    color: colors.ink,
  },
  skip: {
    fontFamily: fontFamilies.sans,
    fontSize: 12,
    fontWeight: '500',
    color: '#8E877F',
    paddingVertical: 6,
    paddingHorizontal: 8,
  },
  stage: {
    flex: 1,
    flexDirection: 'row',
    alignItems: 'center',
    justifyContent: 'space-between',
    gap: 48,
    paddingVertical: 12,
  },
  stageStacked: {
    flex: 1,
    flexDirection: 'column',
    alignItems: 'center',
    justifyContent: 'space-between',
    paddingVertical: 10,
    gap: 12,
  },
  copy: {
    flex: 1,
    maxWidth: 520,
    zIndex: 2,
  },
  copyStacked: {
    width: '100%',
    maxWidth: 360,
    alignItems: 'center',
    paddingTop: 8,
  },
  count: {
    marginBottom: 14,
    color: '#AEA69C',
    fontSize: 10,
    fontWeight: '600',
    letterSpacing: 2.2,
    textAlign: 'left',
  },
  eyebrow: {
    color: colors.coral,
    fontSize: 11,
    lineHeight: 16,
    fontWeight: '700',
    letterSpacing: 2,
    marginBottom: 10,
  },
  title: {
    fontFamily: fontFamilies.serif,
    fontSize: 52,
    lineHeight: 56,
    fontWeight: '600',
    letterSpacing: -1.8,
    color: colors.ink,
  },
  titleStacked: {
    fontSize: 30,
    lineHeight: 34,
    letterSpacing: -1.2,
    textAlign: 'center',
    marginTop: 6,
  },
  description: {
    maxWidth: 460,
    marginTop: 14,
    fontSize: 13,
    lineHeight: 21,
    color: '#766F66',
  },
  descriptionStacked: {
    maxWidth: 320,
    fontSize: 12,
    lineHeight: 18,
    textAlign: 'center',
    marginTop: 8,
  },
  artWrap: {
    position: 'relative',
    flex: 1,
    maxWidth: 540,
    height: 400,
    alignItems: 'center',
    justifyContent: 'center',
  },
  artWrapStacked: {
    width: '100%',
    height: 240,
    alignItems: 'center',
    justifyContent: 'center',
    marginVertical: 4,
  },
  artAura: {
    position: 'absolute',
    width: '92%',
    height: '92%',
    borderRadius: 200,
    backgroundColor: '#F5ECE3',
    opacity: 0.65,
    transform: [{scale: 1.04}],
  },
  artAuraStacked: {
    width: 310,
    height: 220,
    borderRadius: 110,
  },
  artFrame: {
    width: '100%',
    maxWidth: 460,
    height: 340,
    borderRadius: 170,
    overflow: 'hidden',
    borderWidth: 1,
    borderColor: '#ECE3D8',
    backgroundColor: '#FAF5EE',
  },
  artFrameStacked: {
    width: 310,
    height: 220,
    borderRadius: 110,
  },
  artImage: {
    width: '100%',
    height: '100%',
  },
  controlsDesktop: {
    flexDirection: 'row',
    alignItems: 'center',
    justifyContent: 'space-between',
    marginTop: 36,
    maxWidth: 420,
  },
  controlsMobile: {
    flexDirection: 'row',
    alignItems: 'center',
    justifyContent: 'space-between',
    paddingTop: 8,
    minHeight: 52,
  },
  dots: {
    flexDirection: 'row',
    alignItems: 'center',
    gap: 8,
  },
  dot: {
    width: 7,
    height: 7,
    borderRadius: 4,
    backgroundColor: '#DCD4CB',
  },
  dotActive: {
    width: 26,
    backgroundColor: colors.coral,
  },
  next: {
    minWidth: 120,
    height: 46,
    paddingLeft: 20,
    paddingRight: 16,
    borderRadius: 23,
    flexDirection: 'row',
    alignItems: 'center',
    justifyContent: 'center',
    gap: 12,
    backgroundColor: '#262422',
  },
  nextPressed: {
    opacity: 0.85,
    transform: [{translateY: 1}],
  },
  nextText: {
    fontSize: 12,
    fontWeight: '600',
    color: colors.white,
    letterSpacing: -0.2,
  },
  nextArrow: {
    fontSize: 18,
    lineHeight: 18,
    color: colors.white,
    fontWeight: '300',
  },
});

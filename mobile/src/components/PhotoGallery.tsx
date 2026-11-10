import React, {useEffect, useState} from 'react';
import {Image, Platform, Pressable, StyleSheet, View, ViewStyle} from 'react-native';
import {api, mediaUrl} from '../lib/api';
import {Photo} from '../lib/media';

export default function PhotoGallery({
  profileId,
  name,
  initialPhotos,
  overlay,
  topOverlay,
  bottomOverlay,
  height = 500,
  borderRadius = 24,
  style,
}: {
  profileId: string;
  name: string;
  initialPhotos?: Photo[];
  overlay?: React.ReactNode;
  topOverlay?: React.ReactNode;
  bottomOverlay?: React.ReactNode;
  height?: number;
  borderRadius?: number;
  style?: ViewStyle;
}) {
  const [photos, setPhotos] = useState<Photo[]>(initialPhotos ?? []);
  const [index, setIndex] = useState(0);

  useEffect(() => {
    setIndex(0);
    if (initialPhotos !== undefined) {
      setPhotos(initialPhotos);
      return;
    }
    let active = true;
    setPhotos([]);
    void api<{photos: Photo[]}>(`/v1/profiles/${encodeURIComponent(profileId)}/photos`)
      .then(r => {
        if (active) setPhotos(r.photos);
      })
      .catch(() => {});
    return () => {
      active = false;
    };
  }, [profileId, initialPhotos]);

  const photo = photos[index];
  const url = photo?.urls.card || photo?.urls.hero || photo?.urls.thumb;
  if (!url) return null;

  const prev = () => setIndex(i => (i - 1 + photos.length) % photos.length);
  const next = () => setIndex(i => (i + 1) % photos.length);

  return (
    <View style={[s.gallery, {borderRadius}, style]} testID={`photos-${profileId}`}>
      <View style={[s.heroWrap, {height, borderRadius}]}>
        <Image
          accessibilityLabel={`${name}, photo ${index + 1} of ${photos.length}`}
          source={{uri: mediaUrl(url)}}
          style={[s.image, {height, borderRadius}]}
          resizeMode="cover"
        />

        {/* Tinder / Instagram Story Progress Bars */}
        {photos.length > 1 && (
          <View style={s.storyBars}>
            {photos.map((_, i) => (
              <View
                key={i}
                style={[s.storyBar, i === index && s.storyBarActive]}
              />
            ))}
          </View>
        )}

        {/* Top Overlay (Badges, match score, etc.) */}
        {topOverlay && (
          <View pointerEvents="box-none" style={s.topOverlayWrap}>
            {topOverlay}
          </View>
        )}

        {/* Left / Right Tap Zones for Tinder-style Navigation */}
        {photos.length > 1 && (
          <>
            <Pressable
              accessibilityRole="button"
              accessibilityLabel="Previous photo"
              style={s.tapLeft}
              onPress={prev}
            />
            <Pressable
              accessibilityRole="button"
              accessibilityLabel="Next photo"
              style={s.tapRight}
              onPress={next}
            />
          </>
        )}

        {/* Gradient Scrim for readable bottom text */}
        {bottomOverlay && (
          <View
            pointerEvents="none"
            style={[
              s.bottomScrim,
              Platform.OS === 'web' && ({
                backgroundImage: 'linear-gradient(to top, rgba(0,0,0,0.88) 0%, rgba(0,0,0,0.55) 45%, rgba(0,0,0,0.15) 80%, transparent 100%)',
              } as ViewStyle),
            ]}
          />
        )}

        {/* Bottom Overlay (Name, age, archetype, quick tags) */}
        {bottomOverlay && (
          <View pointerEvents="box-none" style={s.bottomOverlayWrap}>
            {bottomOverlay}
          </View>
        )}

        {overlay}
      </View>
    </View>
  );
}

const s = StyleSheet.create({
  gallery: {
    overflow: 'hidden',
    backgroundColor: '#1C1C1E',
    width: '100%',
  },
  heroWrap: {
    position: 'relative',
    width: '100%',
    backgroundColor: '#1C1C1E',
    overflow: 'hidden',
  },
  image: {
    width: '100%',
  },
  storyBars: {
    position: 'absolute',
    top: 12,
    left: 14,
    right: 14,
    flexDirection: 'row',
    gap: 6,
    zIndex: 15,
  },
  storyBar: {
    flex: 1,
    height: 3.5,
    borderRadius: 2,
    backgroundColor: 'rgba(255, 255, 255, 0.45)',
  },
  storyBarActive: {
    backgroundColor: '#FFFFFF',
  },
  topOverlayWrap: {
    position: 'absolute',
    top: 24,
    left: 14,
    right: 14,
    zIndex: 12,
  },
  bottomScrim: {
    position: 'absolute',
    left: 0,
    right: 0,
    bottom: 0,
    height: 260,
    backgroundColor: Platform.OS !== 'web' ? 'rgba(0, 0, 0, 0.55)' : undefined,
    zIndex: 6,
  },
  bottomOverlayWrap: {
    position: 'absolute',
    left: 16,
    right: 16,
    bottom: 16,
    zIndex: 10,
  },
  tapLeft: {
    position: 'absolute',
    top: 0,
    left: 0,
    bottom: 0,
    width: '35%',
    zIndex: 5,
  },
  tapRight: {
    position: 'absolute',
    top: 0,
    right: 0,
    bottom: 0,
    width: '65%',
    zIndex: 5,
  },
});

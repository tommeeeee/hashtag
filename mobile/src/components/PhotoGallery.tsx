import React, {useEffect, useState} from 'react';
import {Image, Pressable, StyleSheet, Text, View} from 'react-native';
import {api, mediaUrl} from '../lib/api';
import {Photo} from '../lib/media';
import {colors} from '../lib/theme';
export default function PhotoGallery({
  profileId,
  name,
  initialPhotos,
  overlay,
  height = 360,
}: {
  profileId: string;
  name: string;
  initialPhotos?: Photo[];
  overlay?: React.ReactNode;
  height?: number;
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
  const url = photo?.urls.card || photo?.urls.hero;
  if (!url) return null;
  return <View style={s.gallery} testID={`photos-${profileId}`}>
    <View style={s.heroWrap}>
      <Image accessibilityLabel={`${name}, photo ${index + 1} of ${photos.length}`} source={{uri: mediaUrl(url)}} style={[s.image, {height}]} resizeMode="cover" />
      {overlay}
    </View>
    {photos.length > 1 && <View style={s.navigation}>
      <Pressable accessibilityRole="button" accessibilityLabel={`Previous photo of ${name}`} onPress={() => setIndex(i => (i - 1 + photos.length) % photos.length)}><Text style={s.button}>←</Text></Pressable>
      <Text style={s.count}>{index + 1} / {photos.length}</Text>
      <Pressable accessibilityRole="button" accessibilityLabel={`Next photo of ${name}`} onPress={() => setIndex(i => (i + 1) % photos.length)}><Text style={s.button}>→</Text></Pressable>
    </View>}
  </View>;
}
const s = StyleSheet.create({gallery: {marginBottom: 16, borderRadius: 18, overflow: 'hidden', backgroundColor: colors.surfaceSubtle}, heroWrap: {position: 'relative'}, image: {width: '100%', height: 360}, navigation: {flexDirection: 'row', alignItems: 'center', justifyContent: 'space-between', paddingHorizontal: 16}, button: {fontSize: 24, padding: 10, color: colors.primary}, count: {color: colors.ink}});

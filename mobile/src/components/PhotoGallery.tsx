import React, {useEffect, useState} from 'react';
import {Image, Pressable, StyleSheet, Text, View} from 'react-native';
import {api, mediaUrl} from '../lib/api';
import {Photo} from '../lib/media';
import {colors} from '../lib/theme';
export default function PhotoGallery({profileId, name}: {profileId: string; name: string}) {
  const [photos, setPhotos] = useState<Photo[]>([]);
  const [index, setIndex] = useState(0);
  useEffect(() => {
    let active = true;
    setPhotos([]); setIndex(0);
    void api<{photos: Photo[]}>(`/v1/profiles/${encodeURIComponent(profileId)}/photos`).then(r => {if (active) setPhotos(r.photos);}).catch(() => {});
    return () => {active = false;};
  }, [profileId]);
  const photo = photos[index];
  const url = photo?.urls.card || photo?.urls.hero;
  if (!url) return null;
  return <View style={s.gallery} testID={`photos-${profileId}`}>
    <Image accessibilityLabel={`${name}, photo ${index + 1} of ${photos.length}`} source={{uri: mediaUrl(url)}} style={s.image} resizeMode="cover" />
    {photos.length > 1 && <View style={s.navigation}>
      <Pressable accessibilityRole="button" accessibilityLabel={`Previous photo of ${name}`} onPress={() => setIndex(i => (i - 1 + photos.length) % photos.length)}><Text style={s.button}>←</Text></Pressable>
      <Text style={s.count}>{index + 1} / {photos.length}</Text>
      <Pressable accessibilityRole="button" accessibilityLabel={`Next photo of ${name}`} onPress={() => setIndex(i => (i + 1) % photos.length)}><Text style={s.button}>→</Text></Pressable>
    </View>}
  </View>;
}
const s = StyleSheet.create({gallery: {marginBottom: 16, borderRadius: 12, overflow: 'hidden', backgroundColor: colors.surfaceSubtle}, image: {width: '100%', height: 360}, navigation: {flexDirection: 'row', alignItems: 'center', justifyContent: 'space-between', paddingHorizontal: 16}, button: {fontSize: 24, padding: 10, color: colors.primary}, count: {color: colors.ink}});

import React, {useEffect, useRef, useState} from 'react';
import {ActivityIndicator, Image, Platform, Pressable, StyleSheet, Text, View} from 'react-native';
import * as ImagePicker from 'expo-image-picker';
import {api, mediaUrl} from '../lib/api';
import {listPhotos, Photo, Upload, uploadBytes} from '../lib/media';
import {colors, ui} from '../lib/theme';

export default function ProfilePhotos() {
  const [photos, setPhotos] = useState<Photo[]>([]);
  const [loading, setLoading] = useState(true);
  const [busy, setBusy] = useState(false);
  const [progress, setProgress] = useState('');
  const [error, setError] = useState('');
  const [retry, setRetry] = useState<{asset: ImagePicker.ImagePickerAsset; upload: Upload} | null>(null);
  const locked = useRef(false);
  const mounted = useRef(true);
  async function refresh() {
    const data = await listPhotos();
    if (mounted.current) setPhotos(data.assets);
  }
  useEffect(() => {
    mounted.current = true;
    void refresh().catch(e => setError(e.message)).finally(() => setLoading(false));
    const timer = setInterval(() => { if (!locked.current) void refresh().catch(() => {}); }, 4000);
    return () => { mounted.current = false; clearInterval(timer); };
  }, []);

  async function run(action: () => Promise<void>) {
    if (locked.current) return;
    locked.current = true; setBusy(true); setError('');
    try { await action(); } catch (e) { setError((e as Error).message); }
    finally { await refresh().catch(() => {}); locked.current = false; setBusy(false); setProgress(''); }
  }
  async function send(asset: ImagePicker.ImagePickerAsset, upload: Upload) {
    setRetry({asset, upload});
    // After a lost finalize response, the asset may already be processing: do not PUT again.
    const existing = (await listPhotos()).assets.find(p => p.id === upload.asset_id);
    if (existing?.status === 'pending') {
      const body = Platform.OS === 'web'
        ? (asset.file || await (await fetch(asset.uri)).blob())
        : {uri: asset.uri, type: asset.mimeType || 'image/jpeg', name: asset.fileName || 'photo.jpg'};
      await uploadBytes(upload, body, p => setProgress(`Uploading ${p}%`));
    } else if (!existing) { setRetry(null); throw new Error('This upload expired. Please choose your photo again.'); }
    setProgress('Preparing your photo…');
    await api(`/v1/profile/photos/${upload.asset_id}/finalize`, 'POST');
    setRetry(null);
  }
  async function pick() {
    // Keep the web picker directly inside the user gesture.
    const result = await ImagePicker.launchImageLibraryAsync({mediaTypes: ['images'], allowsEditing: false, quality: 0.85, exif: false});
    if (result.canceled) return;
    await run(async () => {
      const asset = result.assets[0];
      const bytes = asset.fileSize ?? (await (await fetch(asset.uri)).blob()).size;
      const type = asset.mimeType || 'image/jpeg';
      if (!['image/jpeg', 'image/png', 'image/webp'].includes(type)) throw new Error('Choose a JPEG, PNG or WebP photo. Convert HEIC to JPEG first.');
      if (!bytes || bytes > 12 * 1024 * 1024) throw new Error('Choose a photo smaller than 12 MB.');
      const intent = await api<{uploads: Upload[]}>('/v1/profile/photos', 'POST', {files: [{content_type: type, bytes}]});
      await send(asset, intent.uploads[0]);
    });
  }
  async function move(index: number, target: number) {
    const ids = photos.map(p => p.id);
    [ids[index], ids[target]] = [ids[target], ids[index]];
    await api('/v1/profile/photos/order', 'PUT', {ids});
  }
  return <View style={s.section} testID="profile-photos">
    <Text style={ui.label}>Your photos · {photos.length}/5</Text>
    <Text style={ui.subtitle}>Add up to 5 photos. Your first photo is your main photo. JPEG, PNG or WebP, up to 12 MB each.</Text>
    {loading ? <ActivityIndicator /> : <View style={s.grid}>
      {Array.from({length: 5}, (_, index) => {
        const photo = photos[index];
        return <View key={photo?.id || `empty-${index}`} style={s.slot}>
          {photo ? <>
            {photo.urls.thumb ? <Image accessibilityLabel={`Your photo ${index + 1}`} source={{uri: mediaUrl(photo.urls.thumb)}} style={s.image} /> : <View style={s.image}><ActivityIndicator /><Text style={ui.text}>{photo.status === 'pending' ? 'Waiting for upload' : 'Processing…'}</Text></View>}
            <Text style={s.caption}>{index === 0 ? 'Main photo' : `Photo ${index + 1}`}</Text>
            <View style={s.controls}>
              {index > 0 && <Pressable disabled={busy} accessibilityLabel={`Move photo ${index + 1} left`} onPress={() => void run(() => move(index, index - 1))}><Text style={s.action}>←</Text></Pressable>}
              {index < photos.length - 1 && <Pressable disabled={busy} accessibilityLabel={`Move photo ${index + 1} right`} onPress={() => void run(() => move(index, index + 1))}><Text style={s.action}>→</Text></Pressable>}
              <Pressable disabled={busy} accessibilityLabel={`Delete photo ${index + 1}`} onPress={() => void run(async () => {await api(`/v1/profile/photos/${photo.id}`, 'DELETE'); if (retry?.upload.asset_id === photo.id) setRetry(null);})}><Text style={s.action}>Delete</Text></Pressable>
            </View>
          </> : <Pressable accessibilityRole="button" accessibilityLabel={`Add photo ${index + 1}`} disabled={busy || !!retry} style={s.empty} onPress={() => void pick().catch(e => setError(e.message))}><Text style={s.plus}>＋</Text><Text style={s.caption}>Add photo</Text></Pressable>}
        </View>;
      })}
    </View>}
    {busy && <Text accessibilityLiveRegion="polite" style={ui.text}>{progress || 'Updating photos…'}</Text>}
    {!!error && <Text accessibilityRole="alert" style={ui.error}>{error}</Text>}
    {!busy && retry && <Pressable accessibilityRole="button" onPress={() => void run(() => send(retry.asset, retry.upload))}><Text style={s.action}>Retry upload</Text></Pressable>}
    {!busy && !!error && !retry && <Pressable accessibilityRole="button" onPress={() => void run(refresh)}><Text style={s.action}>Refresh photos</Text></Pressable>}
  </View>;
}
const s = StyleSheet.create({
  section: {marginVertical: 20, gap: 10}, grid: {flexDirection: 'row', flexWrap: 'wrap', gap: 12},
  slot: {width: 140, borderWidth: 1, borderColor: colors.line, borderRadius: 12, overflow: 'hidden', backgroundColor: colors.surfaceSubtle},
  image: {width: '100%', height: 180, alignItems: 'center', justifyContent: 'center'},
  empty: {height: 230, alignItems: 'center', justifyContent: 'center'},
  plus: {fontSize: 36, color: colors.primary}, caption: {color: colors.ink, fontSize: 12, textAlign: 'center', marginVertical: 6},
  controls: {flexDirection: 'row', justifyContent: 'space-around', padding: 8}, action: {color: colors.primary, fontWeight: '600', padding: 4},
});

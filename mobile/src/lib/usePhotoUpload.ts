import {useRef, useState} from 'react';
import {Platform} from 'react-native';
import * as ImagePicker from 'expo-image-picker';
import {api} from './api';
import {listPhotos, Upload, uploadBytes} from './media';

export type PhotoUploadRetry = {
  asset: ImagePicker.ImagePickerAsset;
  upload: Upload;
};

export function usePhotoUpload(onSettled?: () => void) {
  const [busy, setBusy] = useState(false);
  const [progress, setProgress] = useState('');
  const [error, setError] = useState('');
  const [retry, setRetry] = useState<PhotoUploadRetry | null>(null);
  const locked = useRef(false);

  async function run(action: () => Promise<void>) {
    if (locked.current) return;
    locked.current = true;
    setBusy(true);
    setError('');
    try {
      await action();
    } catch (e) {
      setError((e as Error).message);
    } finally {
      onSettled?.();
      locked.current = false;
      setBusy(false);
      setProgress('');
    }
  }

  async function send(asset: ImagePicker.ImagePickerAsset, upload: Upload) {
    setRetry({asset, upload});
    // After a lost finalize response, the asset may already be processing: do not PUT again.
    const existing = (await listPhotos()).assets.find(p => p.id === upload.asset_id);
    if (existing?.status === 'pending') {
      const body =
        Platform.OS === 'web'
          ? asset.file || (await (await fetch(asset.uri)).blob())
          : {
              uri: asset.uri,
              type: asset.mimeType || 'image/jpeg',
              name: asset.fileName || 'photo.jpg',
            };
      await uploadBytes(upload, body, p => setProgress(`Uploading ${p}%`));
    } else if (!existing) {
      setRetry(null);
      throw new Error('This upload expired. Please choose your photo again.');
    }
    setProgress('Preparing your photo…');
    await api(`/v1/profile/photos/${upload.asset_id}/finalize`, 'POST');
    setRetry(null);
  }

  async function pick() {
    // Keep the web picker directly inside the user gesture.
    const result = await ImagePicker.launchImageLibraryAsync({
      mediaTypes: ['images'],
      allowsEditing: false,
      quality: 0.85,
      exif: false,
    });
    if (result.canceled) return;
    await run(async () => {
      const asset = result.assets[0];
      const bytes = asset.fileSize ?? (await (await fetch(asset.uri)).blob()).size;
      const type = asset.mimeType || 'image/jpeg';
      if (!['image/jpeg', 'image/png', 'image/webp'].includes(type)) {
        throw new Error('Choose a JPEG, PNG or WebP photo. Convert HEIC to JPEG first.');
      }
      if (!bytes || bytes > 12 * 1024 * 1024) {
        throw new Error('Choose a photo smaller than 12 MB.');
      }
      const intent = await api<{uploads: Upload[]}>('/v1/profile/photos', 'POST', {
        files: [{content_type: type, bytes}],
      });
      await send(asset, intent.uploads[0]);
    });
  }

  return {busy, progress, error, retry, run, send, pick, setError, setRetry};
}
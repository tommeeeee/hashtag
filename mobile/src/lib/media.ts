import {api, getToken, mediaUrl} from './api';
export type Photo = {id: string; position: number; status?: 'pending' | 'processing' | 'ready'; urls: {thumb?: string; card?: string; hero?: string}};

export const photoCardUrl = (photo?: Photo | null): string | undefined =>
  photo?.urls?.card || photo?.urls?.hero || photo?.urls?.thumb || undefined;

export const FALLBACK_PHOTO =
  'https://images.unsplash.com/photo-1534528741775-53994a69daeb?auto=format&fit=crop&w=800&q=80';
export type VisualProfileSummary = {
  dominant_archetype: string;
  archetypes: string[];
  vibes: string[];
  primary_race: string;
  average_confidence: number;
  photo_count: number;
  aesthetic_style: string;
  summary_th: string;
};

export type PhotoList = {
  assets: Photo[];
  used_slots: number;
  max_photos: number;
  visual_profile?: VisualProfileSummary;
};
export type Upload = {asset_id: string; url: string; method: string; headers: Record<string, string>};

export function uploadBytes(upload: Upload, body: Blob | {uri: string; type: string; name: string}, progress: (value: number) => void): Promise<void> {
  return new Promise((resolve, reject) => {
    const xhr = new XMLHttpRequest();
    xhr.open(upload.method, mediaUrl(upload.url));
    xhr.timeout = 120000;
    Object.entries(upload.headers).forEach(([key, value]) => {
      if (key.toLowerCase() !== 'content-length') xhr.setRequestHeader(key, value);
    });
    // R2 receives only its presigned query credentials, never our bearer token.
    if (upload.url.includes('/v1/media-sandbox/')) xhr.setRequestHeader('Authorization', `Bearer ${getToken()}`);
    xhr.upload.onprogress = e => { if (e.lengthComputable) progress(Math.round(e.loaded / e.total * 100)); };
    xhr.onload = () => xhr.status >= 200 && xhr.status < 300 ? resolve() : reject(new Error(`Photo upload failed (${xhr.status}). Please retry.`));
    xhr.onerror = () => reject(new Error('Photo upload failed. Check your connection and retry.'));
    xhr.ontimeout = () => reject(new Error('Photo upload timed out. Please retry.'));
    xhr.send(body as XMLHttpRequestBodyInit);
  });
}
export const listPhotos = () => api<PhotoList>('/v1/profile/photos');
export const listPublicPhotos = (userId: string) =>
  api<PhotoList>(`/v1/profiles/${encodeURIComponent(userId)}/photos`);

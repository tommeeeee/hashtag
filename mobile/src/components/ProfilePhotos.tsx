import React, {useEffect, useRef, useState} from 'react';
import {ActivityIndicator, Image, Pressable, StyleSheet, Text, View} from 'react-native';
import {api, mediaUrl} from '../lib/api';
import {listPhotos, Photo, VisualProfileSummary} from '../lib/media';
import {usePhotoUpload} from '../lib/usePhotoUpload';
import {colors, fontFamilies, ui} from '../lib/theme';

export default function ProfilePhotos() {
  const [photos, setPhotos] = useState<Photo[]>([]);
  const [visualSummary, setVisualSummary] = useState<VisualProfileSummary | null>(null);
  const [loading, setLoading] = useState(true);
  const mounted = useRef(true);
  async function refresh() {
    const data = await listPhotos();
    if (mounted.current) {
      setPhotos(data.assets);
      if (data.visual_profile) {
        setVisualSummary(data.visual_profile);
      }
    }
  }
  const {busy, progress, error, retry, run, send, pick, setError, setRetry} = usePhotoUpload(() => {
    void refresh().catch(() => {});
  });
  useEffect(() => {
    mounted.current = true;
    void refresh().catch(e => setError(e.message)).finally(() => setLoading(false));
    const timer = setInterval(() => { void refresh().catch(() => {}); }, 4000);
    return () => { mounted.current = false; clearInterval(timer); };
  }, []);

  async function move(index: number, target: number) {
    const ids = photos.map(p => p.id);
    [ids[index], ids[target]] = [ids[target], ids[index]];
    await api('/v1/profile/photos/order', 'PUT', {ids});
  }
  return (
    <View style={s.section} testID="profile-photos">
      <View style={s.headerRow}>
        <View>
          <Text style={s.eyebrow}>✦ VISUAL INTRODUCTION</Text>
          <Text style={ui.label}>Your photos · {photos.length}/5</Text>
        </View>
      </View>
      <Text style={ui.subtitle}>
        Add up to 5 photos. Your first photo is your main photo. JPEG, PNG or WebP, up to 12 MB each.
      </Text>
      {loading ? (
        <ActivityIndicator color={colors.coral} />
      ) : (
        <View style={s.grid}>
          {Array.from({length: 5}, (_, index) => {
            const photo = photos[index];
            return (
              <View key={photo?.id || `empty-${index}`} style={[s.slot, !photo && s.slotEmpty]}>
                {photo ? (
                  <>
                    {photo.urls.thumb ? (
                      <Image
                        accessibilityLabel={`Your photo ${index + 1}`}
                        source={{uri: mediaUrl(photo.urls.thumb)}}
                        style={s.image}
                      />
                    ) : (
                      <View style={s.image}>
                        <ActivityIndicator color={colors.coral} />
                        <Text style={ui.text}>
                          {photo.status === 'pending' ? 'Waiting for upload' : 'Processing…'}
                        </Text>
                      </View>
                    )}
                    <Text style={s.caption}>{index === 0 ? 'Main photo' : `Photo ${index + 1}`}</Text>
                    <View style={s.controls}>
                      {index > 0 && (
                        <Pressable
                          disabled={busy}
                          accessibilityLabel={`Move photo ${index + 1} left`}
                          onPress={() => void run(() => move(index, index - 1))}
                        >
                          <Text style={s.action}>←</Text>
                        </Pressable>
                      )}
                      {index < photos.length - 1 && (
                        <Pressable
                          disabled={busy}
                          accessibilityLabel={`Move photo ${index + 1} right`}
                          onPress={() => void run(() => move(index, index + 1))}
                        >
                          <Text style={s.action}>→</Text>
                        </Pressable>
                      )}
                      <Pressable
                        disabled={busy}
                        accessibilityLabel={`Delete photo ${index + 1}`}
                        onPress={() =>
                          void run(async () => {
                            await api(`/v1/profile/photos/${photo.id}`, 'DELETE');
                            if (retry?.upload.asset_id === photo.id) setRetry(null);
                          })
                        }
                      >
                        <Text style={s.actionDelete}>Delete</Text>
                      </Pressable>
                    </View>
                  </>
                ) : (
                  <Pressable
                    accessibilityRole="button"
                    accessibilityLabel={`Add photo ${index + 1}`}
                    disabled={busy || !!retry}
                    style={s.empty}
                    onPress={() => void pick().catch(e => setError(e.message))}
                  >
                    <View style={s.cameraBadge}>
                      <Text style={s.plus}>＋</Text>
                    </View>
                    <Text style={s.addPhotoLabel}>ADD PHOTO</Text>
                    <Text style={s.caption}>{index === 0 ? 'Main portrait' : `Slot ${index + 1}`}</Text>
                  </Pressable>
                )}
              </View>
            );
          })}
        </View>
      )}
      {busy && (
        <Text accessibilityLiveRegion="polite" style={ui.text}>
          {progress || 'Updating photos…'}
        </Text>
      )}
      {!!error && (
        <Text accessibilityRole="alert" style={ui.error}>
          {error}
        </Text>
      )}
      {!busy && retry && (
        <Pressable
          accessibilityRole="button"
          onPress={() => void run(() => send(retry.asset, retry.upload))}
        >
          <Text style={s.action}>Retry upload</Text>
        </Pressable>
      )}
      {!busy && !!error && !retry && (
        <Pressable accessibilityRole="button" onPress={() => void run(refresh)}>
          <Text style={s.action}>Refresh photos</Text>
        </Pressable>
      )}

      {photos.length > 0 && visualSummary && (
        <View style={s.archetypeCard} testID="visual-archetype-card">
          <View style={s.archetypeHeader}>
            <Text style={s.archetypeEyebrow}>✦ AI VISUAL ARCHETYPE</Text>
            <View style={s.archetypeBadge}>
              <Text style={s.archetypeBadgeText}>เฉลี่ยจาก {photos.length}/5 รูป</Text>
            </View>
          </View>
          <Text style={s.archetypeTitle}>
            {visualSummary.dominant_archetype}
            {visualSummary.vibes.length > 0 ? ` · ${visualSummary.vibes[0]}` : ''}
          </Text>
          <Text style={s.archetypeDesc}>
            AI วิเคราะห์สไตล์และลุคของคุณโดยเฉลี่ยจากรูปถ่ายทั้งหมด ช่วยให้คนที่ค้นหาตามสเปก (เช่น หนุ่มตี๋, สาวหมวย, สาวแซ่บ, สาวหน้าอินเตอร์) แมตช์เจอคุณได้อย่างแม่นยำ
          </Text>
          {visualSummary.vibes.length > 0 && (
            <View style={s.archetypeChips}>
              {visualSummary.archetypes.slice(0, 3).map((a, i) => (
                <View key={`arch-${i}`} style={s.archetypeChip}>
                  <Text style={s.archetypeChipText}>✦ {a}</Text>
                </View>
              ))}
              {visualSummary.vibes.map((v, i) => (
                <View key={`vibe-${i}`} style={s.vibeChip}>
                  <Text style={s.vibeChipText}>#{v}</Text>
                </View>
              ))}
            </View>
          )}
        </View>
      )}
    </View>
  );
}

const s = StyleSheet.create({
  section: {marginVertical: 6, gap: 10},
  headerRow: {flexDirection: 'row', justifyContent: 'space-between', alignItems: 'center'},
  eyebrow: {
    fontFamily: fontFamilies.sans,
    fontSize: 10,
    fontWeight: '600',
    letterSpacing: 1.5,
    color: colors.coralText,
  },
  grid: {flexDirection: 'row', flexWrap: 'wrap', gap: 12},
  slot: {
    width: 136,
    borderWidth: 1,
    borderColor: colors.line,
    borderRadius: 18,
    overflow: 'hidden',
    backgroundColor: colors.surfaceWarm,
  },
  slotEmpty: {
    borderStyle: 'dashed',
    borderColor: colors.lineStrong,
    backgroundColor: colors.bg,
  },
  image: {width: '100%', height: 156, alignItems: 'center', justifyContent: 'center'},
  empty: {height: 186, alignItems: 'center', justifyContent: 'center', padding: 10, gap: 6},
  cameraBadge: {
    width: 38,
    height: 38,
    borderRadius: 19,
    backgroundColor: colors.goldBg,
    borderWidth: 1,
    borderColor: colors.goldBorder,
    alignItems: 'center',
    justifyContent: 'center',
  },
  plus: {fontSize: 20, color: colors.coralText, fontWeight: '500'},
  addPhotoLabel: {
    fontSize: 10,
    fontWeight: '600',
    letterSpacing: 1.1,
    color: colors.coralText,
    marginTop: 2,
  },
  caption: {color: colors.muted, fontSize: 11, textAlign: 'center', marginVertical: 4},
  controls: {
    flexDirection: 'row',
    justifyContent: 'space-around',
    paddingVertical: 6,
    paddingHorizontal: 8,
    borderTopWidth: 1,
    borderTopColor: colors.lineSoft,
  },
  action: {color: colors.ink, fontWeight: '600', fontSize: 12, padding: 4},
  actionDelete: {color: colors.coralText, fontWeight: '600', fontSize: 12, padding: 4},
  archetypeCard: {
    backgroundColor: colors.surfaceWarm,
    borderRadius: 18,
    padding: 16,
    borderWidth: 1,
    borderColor: colors.goldBorder,
    marginTop: 12,
  },
  archetypeHeader: {
    flexDirection: 'row',
    justifyContent: 'space-between',
    alignItems: 'center',
    marginBottom: 6,
  },
  archetypeEyebrow: {
    fontSize: 10,
    fontWeight: '700',
    letterSpacing: 1.2,
    color: colors.coralText,
  },
  archetypeBadge: {
    backgroundColor: colors.surfaceSubtle,
    paddingHorizontal: 8,
    paddingVertical: 3,
    borderRadius: 10,
    borderWidth: 1,
    borderColor: colors.line,
  },
  archetypeBadgeText: {
    fontSize: 10,
    fontWeight: '600',
    color: colors.inkSecondary,
  },
  archetypeTitle: {
    fontSize: 16,
    fontWeight: '700',
    color: colors.ink,
    marginBottom: 4,
  },
  archetypeDesc: {
    fontSize: 12,
    lineHeight: 18,
    color: colors.inkSecondary,
    marginBottom: 10,
  },
  archetypeChips: {
    flexDirection: 'row',
    flexWrap: 'wrap',
    gap: 6,
  },
  archetypeChip: {
    backgroundColor: colors.coralTint,
    paddingHorizontal: 10,
    paddingVertical: 4,
    borderRadius: 12,
  },
  archetypeChipText: {
    fontSize: 11,
    fontWeight: '700',
    color: colors.coralText,
  },
  vibeChip: {
    backgroundColor: colors.surfaceSubtle,
    paddingHorizontal: 8,
    paddingVertical: 4,
    borderRadius: 12,
  },
  vibeChipText: {
    fontSize: 11,
    color: colors.inkSecondary,
  },
});

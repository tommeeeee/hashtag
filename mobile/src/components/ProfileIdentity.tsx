import React, {useEffect, useRef, useState} from 'react';
import {ActivityIndicator, Image, Pressable, StyleSheet, Text, TextInput, View} from 'react-native';
import {mediaUrl} from '../lib/api';
import {listPhotos, Photo} from '../lib/media';
import {usePhotoUpload} from '../lib/usePhotoUpload';
import {colors, fontFamilies} from '../lib/theme';
import type {IdentityFields} from '../lib/personaStory';

type Props = {
  value: IdentityFields;
  onChange: (field: keyof IdentityFields, text: string) => void;
  locked?: {name: boolean; lastName: boolean; age: boolean};
};

export default function ProfileIdentity({value, onChange, locked}: Props) {
  const [photos, setPhotos] = useState<Photo[]>([]);
  const mounted = useRef(true);

  async function refresh() {
    const data = await listPhotos();
    if (mounted.current) setPhotos(data.assets);
  }

  const {busy, progress, error, pick, setError} = usePhotoUpload(() => {
    void refresh().catch(() => {});
  });

  useEffect(() => {
    mounted.current = true;
    void refresh().catch(() => {});
    return () => {
      mounted.current = false;
    };
  }, []);

  useEffect(() => {
    if (!busy && !photos.some(p => p.status === 'pending' || p.status === 'processing')) return;
    const timer = setInterval(() => {
      void refresh().catch(() => {});
    }, 3000);
    return () => clearInterval(timer);
  }, [busy, photos]);

  const mainPhoto = photos.find(p => p.urls.card || p.urls.thumb);

  return (
    <View style={s.wrap}>
      <View style={s.topRow}>
        {mainPhoto ? (
          <Pressable
            accessibilityRole="button"
            accessibilityLabel="Change main photo"
            disabled={busy}
            onPress={() => void pick().catch(e => setError(e.message))}
            style={s.photoTile}
          >
            <Image
              accessibilityLabel="Your main photo"
              source={{uri: mediaUrl(mainPhoto.urls.card || mainPhoto.urls.thumb || '')}}
              style={s.photoImage}
            />
            <View style={s.photoOverlay}>
              <Text style={s.photoOverlayText}>{busy ? progress || 'Uploading…' : 'Change photo'}</Text>
            </View>
          </Pressable>
        ) : (
          <Pressable
            accessibilityRole="button"
            accessibilityLabel="Add main photo"
            disabled={busy}
            onPress={() => void pick().catch(e => setError(e.message))}
            style={[s.photoTile, s.photoTileEmpty]}
          >
            {busy ? (
              <ActivityIndicator color={colors.coral} />
            ) : (
              <View style={s.cameraBadge}>
                <Text style={s.cameraIcon}>＋</Text>
              </View>
            )}
            <Text style={s.addPhotoLabel}>{busy ? progress || 'UPLOADING…' : 'ADD PHOTO'}</Text>
          </Pressable>
        )}

        <View style={s.fieldsCol}>
          <IdentityField label="FIRST NAME" value={value.name} onChangeText={t => onChange('name', t)} placeholder="Alex" locked={locked?.name} />
          <IdentityField label="LAST NAME" value={value.lastName || ''} onChangeText={t => onChange('lastName', t)} placeholder="Last name" locked={locked?.lastName} />
          <View style={s.fieldPair}>
            <IdentityField
              label="AGE"
              value={value.age}
              onChangeText={t => onChange('age', t.replace(/[^\d]/g, '').slice(0, 3))}
              placeholder="29"
              keyboardType="number-pad"
              flex
              locked={locked?.age}
            />
            <IdentityField label="LOCATION" value={value.location} onChangeText={t => onChange('location', t)} placeholder="Bangkok" flex />
          </View>
          <IdentityField
            label="WHAT ARE YOU DOING NOW?"
            value={value.occupation}
            onChangeText={t => onChange('occupation', t)}
            placeholder="Product designer"
          />
        </View>
      </View>
      {!!error && (
        <Text accessibilityRole="alert" style={s.error}>
          {error}
        </Text>
      )}
    </View>
  );
}

function IdentityField({
  label,
  value,
  onChangeText,
  placeholder,
  keyboardType,
  flex,
  locked = false,
}: {
  label: string;
  value: string;
  onChangeText: (text: string) => void;
  placeholder: string;
  keyboardType?: 'number-pad';
  flex?: boolean;
  locked?: boolean;
}) {
  return (
    <View style={[s.field, flex && {flex: 1}]}>
      <Text style={s.fieldLabel}>{label}</Text>
      <TextInput
        accessibilityLabel={label}
        value={value}
        onChangeText={onChangeText}
        placeholder={placeholder}
        placeholderTextColor={colors.muted}
        keyboardType={keyboardType}
        style={s.fieldInput}
        editable={!locked}
      />
      {locked && <Text style={s.fieldLabel}>Saved · locked</Text>}
    </View>
  );
}

const s = StyleSheet.create({
  wrap: {marginBottom: 22, gap: 8},
  topRow: {flexDirection: 'row', gap: 18, flexWrap: 'wrap', alignItems: 'flex-start'},
  photoTile: {
    width: 128,
    height: 150,
    borderRadius: 18,
    overflow: 'hidden',
    backgroundColor: colors.surfaceWarm,
    borderWidth: 1,
    borderColor: colors.line,
    alignItems: 'center',
    justifyContent: 'center',
  },
  photoTileEmpty: {
    borderStyle: 'dashed',
    borderColor: colors.lineStrong,
    backgroundColor: colors.bg,
    gap: 8,
  },
  photoImage: {width: '100%', height: '100%'},
  photoOverlay: {
    position: 'absolute',
    bottom: 0,
    left: 0,
    right: 0,
    paddingVertical: 5,
    backgroundColor: 'rgba(40,38,35,0.55)',
    alignItems: 'center',
  },
  photoOverlayText: {fontSize: 10, color: colors.white, fontWeight: '600', letterSpacing: 0.6},
  cameraBadge: {
    width: 38,
    height: 38,
    borderRadius: 19,
    backgroundColor: colors.coralTint,
    borderWidth: 1,
    borderColor: colors.coralSoft,
    alignItems: 'center',
    justifyContent: 'center',
  },
  cameraIcon: {fontSize: 20, color: colors.coralText, fontWeight: '500'},
  addPhotoLabel: {fontSize: 10, fontWeight: '600', letterSpacing: 1.1, color: colors.coralText},
  fieldsCol: {flex: 1, minWidth: 220, gap: 14},
  fieldPair: {flexDirection: 'row', gap: 16},
  field: {gap: 2},
  fieldLabel: {
    fontSize: 10,
    fontWeight: '600',
    letterSpacing: 1.3,
    color: colors.coralText,
  },
  fieldInput: {
    fontFamily: fontFamilies.serif,
    fontSize: 17,
    color: colors.ink,
    paddingVertical: 6,
    paddingHorizontal: 0,
    borderBottomWidth: 1,
    borderBottomColor: colors.lineStrong,
    backgroundColor: 'transparent',
  },
  error: {fontSize: 12, color: colors.coralText},
});

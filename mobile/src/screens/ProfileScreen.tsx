import ProfilePhotos from '../components/ProfilePhotos';
import React, {useEffect, useState} from 'react';
import {ActivityIndicator, Pressable, StyleSheet, Text, TextInput, View} from 'react-native';
import {
  api,
  clearAuth,
  getCurrentUser,
  interpretNatalChartImage,
  NatalChartInterpretation,
  Profile,
} from '../lib/api';
import {brutalShadowSm, colors, ui} from '../lib/theme';

const SAMPLE_NATAL_CHART_PNG_BASE64 =
  'data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==';

type Form = Omit<Profile, 'hobbies'> & {hobbies: string};
const empty: Form = {
  display_name: '',
  status: '',
  education: '',
  birth_date: '',
  gender: '',
  occupation: '',
  hobbies: '',
  preferences: '',
  country: '',
  birth_chart: '',
};

type Field = {
  key: keyof Form;
  label: string;
  hint?: string;
  placeholder?: string;
  multiline?: boolean;
};

const fields: Field[] = [
  {key: 'display_name', label: 'Display name', placeholder: 'What should we call you?'},
  {key: 'country', label: 'Country', placeholder: 'Thailand'},
  {
    key: 'birth_date',
    label: 'Birth date',
    placeholder: 'YYYY-MM-DD',
    hint: 'Adults 18+ only. Use the YYYY-MM-DD format.',
  },
  {key: 'gender', label: 'Gender', placeholder: 'Describe your gender'},
  {
    key: 'status',
    label: 'Status',
    placeholder: 'Describe your socioeconomic status',
    hint: 'Socioeconomic status — not shown on public candidate cards.',
  },
  {key: 'education', label: 'Education', placeholder: 'Your education'},
  {key: 'occupation', label: 'Occupation', placeholder: 'What do you do?'},
  {
    key: 'hobbies',
    label: 'Hobbies',
    placeholder: 'Hiking, coffee, photography',
    hint: 'Separate hobbies with commas.',
  },
  {
    key: 'preferences',
    label: 'Preferences',
    placeholder: 'The kind of connection you are looking for…',
    multiline: true,
  },
  {
    key: 'birth_chart',
    label: 'Birth chart (optional)',
    placeholder: 'Add birth chart notes if you wish',
    hint: 'Text notes are optional. They are not shown on candidate cards.',
    multiline: true,
  },
];

type ProfileScreenProps = {
  onSaved: () => void;
  userPhone?: string;
  onLogout?: () => void;
};

export default function ProfileScreen({onSaved, userPhone, onLogout}: ProfileScreenProps) {
  const [form, setForm] = useState<Form>(empty);
  const [loading, setLoading] = useState(true);
  const [saving, setSaving] = useState(false);
  const [interpretingChart, setInterpretingChart] = useState(false);
  const [chartReading, setChartReading] = useState<NatalChartInterpretation | null>(null);
  const [chartFileName, setChartFileName] = useState('');
  const [error, setError] = useState('');
  const [loadFailed, setLoadFailed] = useState(false);

  const phone = userPhone || getCurrentUser()?.phone || 'Not available';

  async function handleNatalChartImageUpload(base64Data: string, fileName = 'natal_chart.png') {
    setError('');
    setInterpretingChart(true);
    setChartFileName(fileName);
    try {
      const res = await interpretNatalChartImage(
        base64Data,
        form.birth_date || undefined,
        fileName
      );
      setChartReading(res.interpretation);
      setForm(current => ({
        ...current,
        birth_chart: res.birth_chart || res.interpretation.summary_text,
      }));
    } catch (e) {
      setError((e as Error).message);
    } finally {
      setInterpretingChart(false);
    }
  }

  function openWebFilePicker() {
    if (typeof document !== 'undefined') {
      const input = document.createElement('input');
      input.type = 'file';
      input.accept = 'image/*';
      input.onchange = () => {
        const file = input.files?.[0];
        if (!file) return;
        const reader = new FileReader();
        reader.onload = () => {
          if (typeof reader.result === 'string') {
            void handleNatalChartImageUpload(reader.result, file.name);
          }
        };
        reader.readAsDataURL(file);
      };
      input.click();
      return;
    }
    void handleNatalChartImageUpload(SAMPLE_NATAL_CHART_PNG_BASE64, 'natal_chart_wheel.png');
  }

  async function load() {
    setLoading(true);
    setError('');
    setLoadFailed(false);
    try {
      const p = await api<Profile>('/v1/profile');
      setForm({
        ...p,
        hobbies: p.hobbies.join(', '),
        birth_chart: p.birth_chart || '',
      });
    } catch (e) {
      const message = (e as Error).message;
      if (message !== 'Not found') {
        setError(message);
        setLoadFailed(true);
      }
    } finally {
      setLoading(false);
    }
  }

  useEffect(() => {
    void load();
  }, []);

  async function save() {
    setError('');
    const hobbies = form.hobbies
      .split(',')
      .map(s => s.trim())
      .filter(Boolean);
    for (const field of fields) {
      if (field.key !== 'birth_chart' && !String(form[field.key] ?? '').trim()) {
        setError(`${field.label} is required.`);
        return;
      }
    }
    if (!/^\d{4}-\d{2}-\d{2}$/.test(form.birth_date)) {
      setError('Birth date must be YYYY-MM-DD.');
      return;
    }
    if (hobbies.length === 0) {
      setError('Please add at least one hobby.');
      return;
    }
    setSaving(true);
    try {
      await api<Profile>('/v1/profile', 'PUT', {
        ...form,
        display_name: form.display_name.trim(),
        country: form.country.trim(),
        hobbies,
        birth_chart: form.birth_chart?.trim() || undefined,
      });
      onSaved();
    } catch (e) {
      setError((e as Error).message);
    } finally {
      setSaving(false);
    }
  }

  function handleLogout() {
    clearAuth();
    if (onLogout) {
      onLogout();
    }
  }

  return (
    <View style={ui.card}>
      <View>
        <View style={s.accountHeader}>
          <View style={s.accountInfo}>
            <Text style={s.accountTitle}>Account Overview</Text>
            <View style={s.accountRow}>
              <Text style={s.accountLabel}>Phone:</Text>
              <Text
                accessibilityLabel="Phone number"
                testID="profile-phone"
                style={s.accountValue}
              >
                {phone}
              </Text>
            </View>
            <View style={s.accountRow}>
              <Text style={s.accountLabel}>Status:</Text>
              <Text
                accessibilityLabel="Profile status"
                testID="profile-status"
                style={s.statusValue}
              >
                {form.status ? form.status : 'Active member'}
              </Text>
            </View>
          </View>
          <Pressable
            accessibilityRole="button"
            accessibilityLabel="Log out"
            testID="logout-button"
            style={s.logoutButton}
            onPress={handleLogout}
          >
            <Text style={s.logoutButtonText}>Log out</Text>
          </Pressable>
        </View>

        <View style={[ui.chip, {alignSelf: 'flex-start'}]}>
          <Text style={ui.chipText}>01 / YOUR STORY</Text>
        </View>
        <Text style={[ui.title, {marginTop: 14}]}>Start with who you are.</Text>
        <Text style={ui.subtitle}>
          A few thoughtful details help your agent find people with something in common.
          Required fields help us understand you; birth chart notes are optional.
        </Text>
        {loading ? (
          <View style={s.loading}>
            <ActivityIndicator color={colors.primary} />
            <Text style={ui.text}>Loading your profile…</Text>
          </View>
        ) : (
          <>
            <ProfilePhotos />
            <View style={s.grid}>
              {fields.map(field => (
                <View key={field.key} style={[s.field, field.multiline && s.wide]}>
                  <Text style={ui.label}>
                    {field.label}
                    {field.key !== 'birth_chart' ? ' *' : ''}
                  </Text>
                  {field.key === 'birth_chart' && (
                    <View style={s.chartUploadBox}>
                      <View style={s.chartBtnRow}>
                        <Pressable
                          accessibilityRole="button"
                          accessibilityLabel="Upload Natal Chart Image"
                          testID="upload-natal-chart-image"
                          style={[s.chartUploadBtn, interpretingChart && {opacity: 0.65}]}
                          disabled={interpretingChart || saving}
                          onPress={openWebFilePicker}
                        >
                          {interpretingChart ? (
                            <ActivityIndicator size="small" color={colors.white} />
                          ) : (
                            <Text style={s.chartUploadBtnText}>
                              📸 Upload Natal Chart Image (AI Vision Translate)
                            </Text>
                          )}
                        </Pressable>
                        <Pressable
                          accessibilityRole="button"
                          accessibilityLabel="Use Sample Natal Chart Image"
                          testID="sample-natal-chart-image"
                          style={[s.chartSampleBtn, interpretingChart && {opacity: 0.65}]}
                          disabled={interpretingChart || saving}
                          onPress={() =>
                            void handleNatalChartImageUpload(
                              SAMPLE_NATAL_CHART_PNG_BASE64,
                              'natal_chart_sample.png'
                            )
                          }
                        >
                          <Text style={s.chartSampleBtnText}>✨ Try Sample Chart Image</Text>
                        </Pressable>
                      </View>
                      {!!chartFileName && (
                        <Text style={s.chartMetaText}>
                          Translated from image: {chartFileName}
                        </Text>
                      )}
                      {chartReading && (
                        <View style={s.chartResultCard} testID="natal-chart-reading-card">
                          <Text style={s.chartResultTitle}>
                            🔮 AI Natal Chart Reading ({chartReading.dominant_element})
                          </Text>
                          <Text style={s.chartResultRow}>
                            ☀️ Sun: {chartReading.sun_sign} • 🌙 Moon: {chartReading.moon_sign} • ⬆️ Rising: {chartReading.rising_sign}
                          </Text>
                          <Text style={s.chartResultRow}>
                            💖 Venus: {chartReading.venus_sign} • 🔥 Mars: {chartReading.mars_sign}
                          </Text>
                          <Text style={s.chartResultRow}>
                            💫 Best Match Signs: {chartReading.compatible_signs.join(', ')}
                          </Text>
                        </View>
                      )}
                    </View>
                  )}
                  <TextInput
                    accessibilityLabel={field.label}
                    testID={`profile-${field.key}`}
                    value={String(form[field.key] ?? '')}
                    onChangeText={value =>
                      setForm(current => ({...current, [field.key]: value}))
                    }
                    editable={!saving && !loadFailed}
                    placeholder={field.placeholder}
                    placeholderTextColor={colors.muted}
                    style={[ui.input, field.multiline && s.multiline]}
                    multiline={field.multiline}
                    autoCapitalize={field.key === 'birth_date' ? 'none' : 'sentences'}
                  />
                  {!!field.hint && <Text style={s.hint}>{field.hint}</Text>}
                </View>
              ))}
            </View>
            <View style={s.notice}>
              <Text style={s.noticeTitle}>You decide when a conversation begins.</Text>
              <Text style={s.hint}>
                Your agent suggests people. Sending interest does not open chat — the other
                person must accept first. Profile details are processed for matching; share
                only what you are comfortable providing.
              </Text>
            </View>
            {!!error && (
              <Text accessibilityRole="alert" style={ui.error}>
                {error}
              </Text>
            )}
            {loadFailed ? (
              <Pressable
                accessibilityRole="button"
                accessibilityLabel="Retry loading profile"
                style={ui.button}
                onPress={() => void load()}
              >
                <Text style={ui.buttonText}>Retry loading profile</Text>
              </Pressable>
            ) : (
              <Pressable
                accessibilityRole="button"
                accessibilityLabel="Save profile"
                testID="save-profile"
                style={[ui.button, saving && {opacity: 0.65}]}
                disabled={saving}
                onPress={() => void save()}
              >
                {saving ? (
                  <ActivityIndicator color="white" />
                ) : (
                  <Text style={ui.buttonText}>Save profile</Text>
                )}
              </Pressable>
            )}
          </>
        )}
      </View>
    </View>
  );
}

const s = StyleSheet.create({
  accountHeader: {
    flexDirection: 'row',
    justifyContent: 'space-between',
    alignItems: 'center',
    backgroundColor: colors.surfaceSubtle,
    borderWidth: 1,
    borderColor: colors.line,
    borderRadius: 12,
    padding: 16,
    marginBottom: 20,
    flexWrap: 'wrap',
    gap: 12,
  },
  accountInfo: {
    flex: 1,
    minWidth: 200,
  },
  accountTitle: {
    fontSize: 10,
    fontWeight: '600',
    color: colors.gold,
    marginBottom: 6,
    textTransform: 'uppercase',
    letterSpacing: 1.2,
  },
  accountRow: {
    flexDirection: 'row',
    alignItems: 'center',
    gap: 8,
    marginTop: 4,
  },
  accountLabel: {
    fontSize: 13,
    fontWeight: '400',
    color: colors.inkSecondary,
  },
  accountValue: {
    fontSize: 14,
    fontWeight: '600',
    color: colors.ink,
  },
  statusValue: {
    fontSize: 14,
    fontWeight: '500',
    color: colors.ink,
  },
  logoutButton: {
    backgroundColor: colors.surface,
    borderWidth: 1,
    borderColor: colors.line,
    paddingVertical: 8,
    paddingHorizontal: 14,
    borderRadius: 999,
    alignItems: 'center',
  },
  logoutButtonText: {
    color: colors.inkSecondary,
    fontSize: 13,
    fontWeight: '500',
  },
  grid: {
    flexDirection: 'row',
    flexWrap: 'wrap',
    columnGap: 20,
  },
  field: {
    flexGrow: 1,
    flexBasis: 280,
    minWidth: 0,
    marginBottom: 8,
  },
  wide: {
    flexBasis: '100%',
  },
  multiline: {
    minHeight: 100,
    textAlignVertical: 'top',
  },
  hint: {
    color: colors.muted,
    fontSize: 12,
    fontWeight: '400',
    lineHeight: 19,
    marginTop: 6,
  },
  notice: {
    backgroundColor: colors.surfaceSubtle,
    borderWidth: 1,
    borderColor: colors.line,
    padding: 16,
    borderRadius: 12,
    marginTop: 20,
  },
  noticeTitle: {
    color: colors.ink,
    fontWeight: '600',
    fontSize: 14,
  },
  loading: {
    paddingVertical: 30,
    gap: 14,
    alignItems: 'center',
  },
  chartUploadBox: {
    marginBottom: 10,
    gap: 8,
  },
  chartBtnRow: {
    flexDirection: 'row',
    flexWrap: 'wrap',
    gap: 8,
  },
  chartUploadBtn: {
    backgroundColor: colors.primary,
    paddingVertical: 9,
    paddingHorizontal: 14,
    borderRadius: 10,
    alignItems: 'center',
    justifyContent: 'center',
  },
  chartUploadBtnText: {
    color: colors.white,
    fontSize: 13,
    fontWeight: '600',
  },
  chartSampleBtn: {
    backgroundColor: colors.surfaceSubtle,
    borderWidth: 1,
    borderColor: colors.line,
    paddingVertical: 9,
    paddingHorizontal: 14,
    borderRadius: 10,
    alignItems: 'center',
    justifyContent: 'center',
  },
  chartSampleBtnText: {
    color: colors.ink,
    fontSize: 13,
    fontWeight: '600',
  },
  chartMetaText: {
    color: colors.muted,
    fontSize: 12,
  },
  chartResultCard: {
    backgroundColor: colors.surfaceSubtle,
    borderWidth: 1,
    borderColor: colors.goldBorder,
    borderRadius: 10,
    padding: 12,
    gap: 4,
  },
  chartResultTitle: {
    color: colors.ink,
    fontSize: 13,
    fontWeight: '700',
  },
  chartResultRow: {
    color: colors.inkSecondary,
    fontSize: 12,
    lineHeight: 18,
  },
});

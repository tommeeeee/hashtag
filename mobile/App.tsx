import ProfilePhotos from './src/components/ProfilePhotos';
import React, {useEffect, useState} from 'react';
import {
  SafeAreaView,
  ScrollView,
  View,
  Text,
  TextInput,
  Pressable,
  StyleSheet,
  ActivityIndicator,
} from 'react-native';
import {
  clearAuth,
  getCurrentUser,
  getToken,
  requestPhoneOtp,
  verifyPhoneOtp,
} from './src/lib/api';
import {colors, ui} from './src/lib/theme';
import PersonaScreen from './src/screens/PersonaScreen';
import PersonaMatchesScreen from './src/screens/PersonaMatchesScreen';
import SocialScreen from './src/screens/SocialScreen';
import MatchHistoryScreen from './src/screens/MatchHistoryScreen';

function getStoredUserId() {
  const user = getCurrentUser();
  return getToken() && user ? user.id || user.user_id || 'user' : '';
}

export default function App() {
  const [userId, setUserId] = useState(getStoredUserId);
  const [page, setPage] = useState<'Discover' | 'History' | 'Connections' | 'Profile'>('Discover');
  const [phone, setPhone] = useState('');
  const [otpCode, setOtpCode] = useState('');
  const [step, setStep] = useState<'phone' | 'otp'>('phone');
  const [resendAt, setResendAt] = useState(0);
  const [now, setNow] = useState(() => Date.now());
  const [demoCode, setDemoCode] = useState('');
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState('');
  const cooldown = Math.max(0, Math.ceil((resendAt - now) / 1000));

  useEffect(() => {
    if (!resendAt) return;
    const interval = setInterval(() => {
      const time = Date.now();
      setNow(time);
      if (time >= resendAt) clearInterval(interval);
    }, 1000);
    return () => clearInterval(interval);
  }, [resendAt]);

  async function handleRequestOtp() {
    const trimmed = phone.trim();
    if (!trimmed) {
      setError('Please enter your phone number.');
      return;
    }
    setBusy(true);
    setError('');
    try {
      const result = await requestPhoneOtp(trimmed);
      setStep('otp');
      const time = Date.now();
      setNow(time);
      setResendAt(time + (result.cooldown_sec || 60) * 1000);
      if (result.demo_code) {
        setDemoCode(result.demo_code);
        setOtpCode(result.demo_code);
      }
    } catch (e) {
      setError((e as Error).message);
    } finally {
      setBusy(false);
    }
  }

  async function handleVerifyOtp() {
    const trimmedPhone = phone.trim();
    const trimmedCode = otpCode.trim();
    if (trimmedCode.length !== 6) {
      setError('Please enter the 6-digit OTP code.');
      return;
    }
    setBusy(true);
    setError('');
    try {
      const result = await verifyPhoneOtp(trimmedPhone, trimmedCode);
      const uid = result.user?.id || result.user?.user_id || 'user';
      setUserId(uid);
      setStep('phone');
      setOtpCode('');
      setPage('Profile');
    } catch (e) {
      setError((e as Error).message);
    } finally {
      setBusy(false);
    }
  }

  function handleLogout() {
    clearAuth();
    setUserId('');
    setStep('phone');
    setPhone('');
    setOtpCode('');
    setResendAt(0);
    setDemoCode('');
    setError('');
    setPage('Discover');
  }

  return (
    <SafeAreaView style={s.root}>
      {/* Minimal Single-Row Header */}
      <View style={s.topBarWrap}>
        <View style={s.topBar}>
          <View style={s.logoGroup}>
            <Text style={s.logo}>
              hastag<Text style={s.logoMark}>#</Text>
            </Text>
          </View>
          {!userId ? (
            <View style={s.pillBadge}>
              <Text style={s.pillBadgeText}>Adults 18+</Text>
            </View>
          ) : (
            <Pressable
              accessibilityRole="button"
              accessibilityLabel="Log out"
              testID="tab-logout"
              onPress={handleLogout}
              style={s.logoutTopBtn}
            >
              <Text style={s.logoutTopBtnText}>Log out</Text>
            </Pressable>
          )}
        </View>
      </View>

      <ScrollView contentContainerStyle={s.page} keyboardShouldPersistTaps="handled">
        {!userId ? (
          <>
            {/* Editorial Headline (Shown only on Welcome / Sign-In) */}
            <View style={s.hero}>
              <Text style={s.eyebrow}>A LITTLE INTENTION GOES A LONG WAY</Text>
              <Text style={s.headline}>
                Your kind of person.{'\n'}In your own words.
              </Text>
              <Text style={s.description}>
                Tell us who you are hoping to meet, let your agent look for thoughtful overlap, and start talking only when you both say yes.
              </Text>
            </View>

            <View style={[ui.card, s.authCard]}>
              {step === 'phone' ? (
                <>
                  <Text style={s.sectionStep}>PRIVATE ACCESS</Text>
                  <Text style={ui.title}>Sign in with Phone</Text>
                  <Text style={ui.subtitle}>
                    For adults 18+. We will send a 6-digit verification code to your phone.
                  </Text>
                  <Text style={ui.label}>Phone number</Text>
                  <TextInput
                    accessibilityLabel="Phone number"
                    testID="phone-input"
                    style={ui.input}
                    value={phone}
                    onChangeText={setPhone}
                    autoCapitalize="none"
                    keyboardType="phone-pad"
                    placeholder="+66812345678"
                    placeholderTextColor={colors.muted}
                    editable={!busy}
                  />
                  {!!error && (
                    <Text accessibilityRole="alert" style={ui.error}>
                      {error}
                    </Text>
                  )}
                  <Pressable
                    accessibilityRole="button"
                    accessibilityLabel="Request OTP"
                    testID="request-otp"
                    disabled={busy || !phone.trim()}
                    style={[ui.button, (!phone.trim() || busy) && s.disabledButton]}
                    onPress={handleRequestOtp}
                  >
                    {busy ? (
                      <ActivityIndicator color="white" />
                    ) : (
                      <Text style={ui.buttonText}>Request OTP</Text>
                    )}
                  </Pressable>
                </>
              ) : (
                <>
                  <Text style={s.sectionStep}>VERIFICATION</Text>
                  <Text style={ui.title}>Enter verification code</Text>
                  <Text style={ui.subtitle}>
                    Enter the 6-digit OTP sent to {phone}.
                  </Text>
                  {!!demoCode && (
                    <View style={[ui.chip, {alignSelf: 'flex-start', marginBottom: 12}]}>
                      <Text style={ui.chipText}>Demo Code: {demoCode}</Text>
                    </View>
                  )}
                  <Text style={ui.label}>6-digit OTP</Text>
                  <TextInput
                    accessibilityLabel="6-digit OTP"
                    testID="otp-input"
                    style={ui.input}
                    value={otpCode}
                    onChangeText={setOtpCode}
                    keyboardType="number-pad"
                    maxLength={6}
                    placeholder="123456"
                    placeholderTextColor={colors.muted}
                    editable={!busy}
                  />
                  {!!error && (
                    <Text accessibilityRole="alert" style={ui.error}>
                      {error}
                    </Text>
                  )}
                  <Pressable
                    accessibilityRole="button"
                    accessibilityLabel="Verify OTP"
                    testID="verify-otp"
                    disabled={busy || otpCode.trim().length !== 6}
                    style={[
                      ui.button,
                      (otpCode.trim().length !== 6 || busy) && s.disabledButton,
                    ]}
                    onPress={handleVerifyOtp}
                  >
                    {busy ? (
                      <ActivityIndicator color="white" />
                    ) : (
                      <Text style={ui.buttonText}>Verify OTP</Text>
                    )}
                  </Pressable>

                  <View style={s.otpActions}>
                    {cooldown > 0 ? (
                      <View style={[ui.chip, s.timerChip]}>
                        <Text style={ui.chipText}>Resend code in {cooldown}s</Text>
                      </View>
                    ) : (
                      <Pressable
                        accessibilityRole="button"
                        accessibilityLabel="Resend OTP"
                        testID="resend-otp"
                        disabled={busy}
                        style={ui.chip}
                        onPress={handleRequestOtp}
                      >
                        <Text style={ui.chipText}>Resend OTP</Text>
                      </Pressable>
                    )}

                    <Pressable
                      accessibilityRole="button"
                      accessibilityLabel="Change phone number"
                      testID="change-phone"
                      onPress={() => {
                        setStep('phone');
                        setOtpCode('');
                        setError('');
                      }}
                      style={s.changePhoneBtn}
                    >
                      <Text style={s.changePhoneText}>Change phone number</Text>
                    </Pressable>
                  </View>
                </>
              )}
            </View>
          </>
        ) : (
          <>
            {/* Clean 4-Column Segmented Navigation Bar */}
            <View style={s.segmentedNav}>
              {(['Discover', 'History', 'Connections', 'Profile'] as const).map(p => {
                const active = page === p;
                return (
                  <Pressable
                    key={p}
                    accessibilityRole="button"
                    accessibilityLabel={p}
                    testID={`tab-${p.toLowerCase()}`}
                    onPress={() => setPage(p)}
                    style={[s.segmentTab, active && s.segmentTabActive]}
                  >
                    <Text style={[s.segmentTabText, active && s.segmentTabTextActive]}>
                      {p}
                    </Text>
                  </Pressable>
                );
              })}
            </View>

            {page === 'Profile' ? (
              <>
                <View style={ui.card}><ProfilePhotos /></View>
                <PersonaScreen onSaved={() => setPage('Discover')} />
              </>
            ) : page === 'Discover' ? (
              <PersonaMatchesScreen userId={userId} onEdit={() => setPage('Profile')} />
            ) : page === 'History' ? (
              <MatchHistoryScreen userId={userId} onDiscover={() => setPage('Discover')} />
            ) : (
              <SocialScreen userId={userId} />
            )}
          </>
        )}

        <Text style={s.footer}>
          hastag# · Made for mutual interest. Share only what feels right.
        </Text>
      </ScrollView>
    </SafeAreaView>
  );
}

const s = StyleSheet.create({
  root: {
    flex: 1,
    backgroundColor: colors.bg,
  },
  topBarWrap: {
    backgroundColor: colors.surface,
    borderBottomWidth: 1,
    borderBottomColor: colors.line,
    width: '100%',
  },
  topBar: {
    maxWidth: 720,
    width: '100%',
    alignSelf: 'center',
    paddingHorizontal: 20,
    paddingVertical: 14,
    flexDirection: 'row',
    justifyContent: 'space-between',
    alignItems: 'center',
  },
  logoGroup: {
    flexDirection: 'row',
    alignItems: 'center',
  },
  logo: {
    fontSize: 21,
    fontWeight: '600',
    letterSpacing: -0.5,
    color: colors.ink,
  },
  logoMark: {
    color: colors.gold,
    fontWeight: '400',
  },
  pillBadge: {
    backgroundColor: colors.surfaceSubtle,
    borderWidth: 1,
    borderColor: colors.line,
    borderRadius: 999,
    paddingVertical: 5,
    paddingHorizontal: 12,
  },
  pillBadgeText: {
    fontSize: 11,
    fontWeight: '500',
    color: colors.inkSecondary,
    letterSpacing: 0.2,
  },
  logoutTopBtn: {
    borderRadius: 999,
    paddingVertical: 6,
    paddingHorizontal: 14,
    backgroundColor: colors.surfaceSubtle,
    borderWidth: 1,
    borderColor: colors.line,
  },
  logoutTopBtnText: {
    color: colors.inkSecondary,
    fontWeight: '500',
    fontSize: 12,
  },
  page: {
    paddingHorizontal: 20,
    paddingTop: 24,
    paddingBottom: 44,
    maxWidth: 720,
    width: '100%',
    alignSelf: 'center',
  },
  hero: {
    paddingTop: 8,
    paddingBottom: 28,
  },
  eyebrow: {
    fontSize: 11,
    letterSpacing: 1.8,
    color: colors.gold,
    fontWeight: '600',
    marginBottom: 12,
  },
  headline: {
    fontSize: 32,
    lineHeight: 40,
    letterSpacing: -0.8,
    fontWeight: '600',
    color: colors.ink,
  },
  description: {
    fontSize: 15,
    lineHeight: 24,
    color: colors.inkSecondary,
    fontWeight: '400',
    marginTop: 12,
    maxWidth: 560,
  },
  authCard: {
    maxWidth: 480,
    width: '100%',
    padding: 26,
  },
  sectionStep: {
    fontSize: 10,
    fontWeight: '600',
    letterSpacing: 1.6,
    color: colors.gold,
    marginBottom: 8,
  },
  segmentedNav: {
    flexDirection: 'row',
    backgroundColor: colors.surfaceSubtle,
    borderRadius: 12,
    padding: 4,
    borderWidth: 1,
    borderColor: colors.line,
    marginBottom: 22,
  },
  segmentTab: {
    flex: 1,
    borderRadius: 9,
    paddingVertical: 10,
    alignItems: 'center',
    justifyContent: 'center',
  },
  segmentTabActive: {
    backgroundColor: colors.surface,
    borderWidth: 1,
    borderColor: colors.line,
  },
  segmentTabText: {
    color: colors.inkSecondary,
    fontWeight: '500',
    fontSize: 13,
  },
  segmentTabTextActive: {
    color: colors.ink,
    fontWeight: '600',
  },
  footer: {
    fontSize: 12,
    fontWeight: '400',
    color: colors.muted,
    marginTop: 28,
    marginBottom: 16,
    textAlign: 'center',
    letterSpacing: 0.2,
  },
  disabledButton: {
    opacity: 0.45,
  },
  otpActions: {
    flexDirection: 'row',
    justifyContent: 'space-between',
    alignItems: 'center',
    marginTop: 18,
    flexWrap: 'wrap',
    gap: 10,
  },
  timerChip: {
    opacity: 0.75,
  },
  changePhoneBtn: {
    paddingVertical: 6,
    paddingHorizontal: 8,
  },
  changePhoneText: {
    color: colors.inkSecondary,
    fontSize: 13,
    fontWeight: '500',
  },
});

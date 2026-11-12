import ProfilePhotos from './src/components/ProfilePhotos';
import React, { useEffect, useState } from 'react';
import {
  SafeAreaView,
  ScrollView,
  View,
  Text,
  TextInput,
  Pressable,
  StyleSheet,
  ActivityIndicator,
  Platform,
} from 'react-native';
import {
  clearAuth,
  getCurrentUser,
  getToken,
  requestPhoneOtp,
  verifyPhoneOtp,
} from './src/lib/api';
import { colors, fontFamilies, ui, useBreakpoint } from './src/lib/theme';
import PersonaScreen from './src/screens/PersonaScreen';
import ProfileScreen from './src/screens/ProfileScreen';
import AgentMatchmakerScreen, { type ChatMessage } from './src/screens/AgentMatchmakerScreen';
import MatchResultsScreen, { MatchBatch } from './src/screens/MatchResultsScreen';
import SocialScreen from './src/screens/SocialScreen';
import ChatScreen from './src/screens/ChatScreen';
import IntroScreen from './src/screens/IntroScreen';
import NotificationBell from './src/components/NotificationBell';
import { storage } from './src/platform/storage';
import { personaApi } from './src/lib/persona';
import {
  bindRealtimeUser,
  RealtimeDestination,
  setRealtimeNavigator,
  useRealtime,
  wsStatusLabel,
} from './src/lib/realtime';

function getStoredUserId() {
  const user = getCurrentUser();
  return getToken() && user ? user.id || user.user_id || 'user' : '';
}

type PageKey = 'Discover' | 'Results' | 'Chat' | 'Connections' | 'Profile';
const INTRO_SEEN_KEY = 'hastag_intro_seen_v1';

const MOBILE_NAV_ITEMS: Array<{ key: PageKey; icon: string }> = [
  { key: 'Discover', icon: '♥' },
  { key: 'Chat', icon: '✉' },
  { key: 'Connections', icon: '✦' },
  { key: 'Profile', icon: '' },
];

const DESKTOP_NAV_ITEMS: Array<{ key: PageKey; icon: string }> = [
  { key: 'Discover', icon: '♥' },
  { key: 'Connections', icon: '✦' },
  { key: 'Chat', icon: '✉' },
  { key: 'Results', icon: '★' },
  { key: 'Profile', icon: '' },
];

function initials(name: string) {
  const parts = name.trim().split(/\s+/).filter(Boolean);
  if (!parts.length) return 'AE';
  return (parts[0][0] + (parts[1]?.[0] || '')).toUpperCase();
}

export default function App() {
  const { isMobile, isDesktop } = useBreakpoint();
  const [userId, setUserId] = useState(getStoredUserId);
  const [showIntro, setShowIntro] = useState(
    () => !getStoredUserId() && storage.getItemSync(INTRO_SEEN_KEY) !== 'true',
  );
  const [page, setPage] = useState<PageKey>('Discover');
  // Newest batch first: an updated Prompt 2 pushes a fresh five on top of the stack.
  const [matchBatches, setMatchBatches] = useState<MatchBatch[]>([]);
  // Kept at app level so the Hashtag conversation survives trips to the results page.
  const [agentMessages, setAgentMessages] = useState<ChatMessage[]>([]);
  // One-shot request consumed by the results page: a "show me more" turn must pull a
  // fresh batch even though Prompt 2 did not change.
  const [resultsRequest, setResultsRequest] = useState<{ id: number; fresh: boolean } | null>(null);
  const [displayName, setDisplayName] = useState('');
  const [phone, setPhone] = useState('');
  const [otpCode, setOtpCode] = useState('');
  const [step, setStep] = useState<'phone' | 'otp'>('phone');
  const [resendAt, setResendAt] = useState(0);
  const [now, setNow] = useState(() => Date.now());
  const [demoCode, setDemoCode] = useState('');
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState('');
  const cooldown = Math.max(0, Math.ceil((resendAt - now) / 1000));

  // Inject Google Fonts (DM Sans + Playfair Display) & focus ring on Web
  useEffect(() => {
    if (Platform.OS !== 'web' || typeof document === 'undefined') return;
    const id = 'hashtag-editorial-fonts';
    if (document.getElementById(id)) return;
    const style = document.createElement('style');
    style.id = id;
    style.textContent = `
      @import url("https://fonts.googleapis.com/css2?family=DM+Sans:wght@400;500;600;700&family=Playfair+Display:ital,wght@0,500;0,600;1,500&display=swap");
      body {
        background-color: #FFFFFF;
        color: #1C1C1E;
        font-family: "DM Sans", -apple-system, BlinkMacSystemFont, sans-serif;
      }
      input:focus-visible, textarea:focus-visible, button:focus-visible {
        outline: 2px solid #EE806F;
        outline-offset: 2px;
      }
    `;
    document.head.appendChild(style);
  }, []);

  useEffect(() => {
    if (!resendAt) return;
    const interval = setInterval(() => {
      const time = Date.now();
      setNow(time);
      if (time >= resendAt) clearInterval(interval);
    }, 1000);
    return () => clearInterval(interval);
  }, [resendAt]);

  useEffect(() => {
    if (!userId) {
      setDisplayName('');
      return;
    }
    let active = true;
    personaApi.get()
      .then(saved => {
        if (!active) return;
        const name = saved?.persona?.self_profile?.display_name;
        if (name) {
          setDisplayName(name);
        } else {
          // If new or incomplete profile -> route to onboarding flow
          setPage('Profile');
        }
      })
      .catch(() => {
        if (active) {
          // Missing persona -> route to onboarding flow
          setPage('Profile');
        }
      });
    return () => {
      active = false;
    };
  }, [userId]);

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

      // Check if user already has a persona or needs to enter onboarding
      try {
        const saved = await personaApi.get();
        if (saved?.persona?.self_profile?.display_name) {
          setDisplayName(saved.persona.self_profile.display_name);
          setPage('Discover');
        } else {
          setPage('Profile');
        }
      } catch {
        // New user without persona -> route to onboarding flow
        setPage('Profile');
      }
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
    setDisplayName('');
    setMatchBatches([]);
    setAgentMessages([]);
    bindRealtimeUser('');
    setRealtimeNavigator(null);
    setPage('Discover');
  }

  function completeIntro() {
    storage.setItemSync(INTRO_SEEN_KEY, 'true');
    setShowIntro(false);
  }

  if (!userId && showIntro) {
    return <IntroScreen onComplete={completeIntro} />;
  }

  // The agent chat, the match list and (on phones) the messenger own the whole screen
  // above the tab bar; the bar with the center Search button stays reachable everywhere.
  const isFullscreenPage =
    !!userId && (page === 'Discover' || page === 'Results' || (page === 'Chat' && isMobile));

  return (
    <SafeAreaView style={s.root}>
      {/* Editorial Single-Row Header */}
      {!isFullscreenPage && (
      <View style={s.topBarWrap}>
        <View style={s.topBar}>
          <View style={s.logoGroup} accessibilityLabel="hashtag# home">
            <View style={s.brandHeartCircle}>
              <Text style={s.brandHeartIcon}>♥</Text>
            </View>
            <Text style={s.logo}>hashtag#</Text>
          </View>
          {!userId ? (
            <View style={s.stepHeaderRight}>
              <View style={s.stepDashes}>
                <View style={[s.stepDash, step === 'phone' && s.stepDashActive]} />
                <View style={[s.stepDash, step === 'otp' && s.stepDashActive]} />
              </View>
              <View style={s.pillBadge}>
                <Text style={s.pillBadgeText}>Adults 18+</Text>
              </View>
            </View>
          ) : (
            <SignedInHeaderActions />
          )}
        </View>
      </View>
      )}

      {!!userId && (
        <SessionBinder
          userId={userId}
          onNavigate={destination => setPage(destination === 'chat' ? 'Chat' : 'Connections')}
        />
      )}

      {userId && page === 'Chat' ? (
        <View style={[s.chatPage, isMobile && s.fullscreenPage, isDesktop && s.chatPageDesktop]}>
          <ChatScreen onBack={() => setPage('Discover')} />
        </View>
      ) : userId && page === 'Discover' ? (
        <View style={[s.chatPage, s.fullscreenPage, isMobile && s.chatPageMobile, isDesktop && s.chatPageDesktop]}>
          <AgentMatchmakerScreen
            onBack={() => setPage('Profile')}
            initialMessages={agentMessages}
            onMessagesChange={setAgentMessages}
          />
        </View>
      ) : userId && page === 'Results' ? (
        <View style={[s.chatPage, s.fullscreenPage, isMobile && s.chatPageMobile, isDesktop && s.chatPageDesktop]}>
          <MatchResultsScreen
            batches={matchBatches}
            onBatchesChange={setMatchBatches}
            onBack={() => setPage('Discover')}
            request={resultsRequest}
            onRequestHandled={() => setResultsRequest(null)}
          />
        </View>
      ) : (
        <ScrollView
          style={s.scroll}
          contentContainerStyle={[
            s.page,
            isMobile && s.pageMobile,
            !!userId && isDesktop && s.pageDesktopSignedIn,
          ]}
          keyboardShouldPersistTaps="handled"
        >
          {!userId ? (
            <>
              {/* Editorial Centered Hero */}
              <View style={s.hero}>
                <View style={s.eyebrowRow}>
                  <Text style={s.eyebrowSpark}>✦</Text>
                  <Text style={s.eyebrow}>A LITTLE INTENTION GOES A LONG WAY</Text>
                </View>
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
                    <Text style={s.sectionStep}>✦ ONBOARDING & SIGN IN</Text>
                    <Text style={ui.title}>เริ่มต้นใช้งาน / เข้าสู่ระบบ</Text>
                    <Text style={ui.subtitle}>
                      กรอกเบอร์โทรศัพท์เพื่อเข้าสู่ขั้นตอน Onboarding สร้างโปรไฟล์ และค้นหาคนที่ใช่สำหรับคุณ
                    </Text>
                    <Text style={ui.label}>เบอร์โทรศัพท์ (Phone number)</Text>
                    <TextInput
                      accessibilityLabel="Phone number"
                      testID="phone-input"
                      style={[ui.input, s.editorialInput]}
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
                    <View style={s.authCardFooter}>
                      <Text style={s.authCardHint}>Private & encrypted verification</Text>
                      <Pressable
                        accessibilityRole="button"
                        accessibilityLabel="Request OTP"
                        testID="request-otp"
                        disabled={busy || !phone.trim()}
                        style={[
                          ui.button,
                          s.authActionBtn,
                          (!phone.trim() || busy) && s.disabledButton,
                        ]}
                        onPress={handleRequestOtp}
                      >
                        {busy ? (
                          <ActivityIndicator color="white" />
                        ) : (
                          <View style={s.btnRow}>
                            <Text style={ui.buttonText}>Request OTP</Text>
                            <Text style={s.btnArrow}>→</Text>
                          </View>
                        )}
                      </Pressable>
                    </View>
                  </>
                ) : (
                  <>
                    <Text style={s.sectionStep}>✦ VERIFICATION</Text>
                    <Text style={ui.title}>Enter verification code</Text>
                    <Text style={ui.subtitle}>
                      Enter the 6-digit OTP sent to {phone}.
                    </Text>
                    {!!demoCode && (
                      <View style={[ui.chip, s.demoChip]}>
                        <Text style={ui.chipText}>Demo Code: {demoCode}</Text>
                      </View>
                    )}
                    <Text style={ui.label}>6-digit OTP</Text>
                    <TextInput
                      accessibilityLabel="6-digit OTP"
                      testID="otp-input"
                      style={[ui.input, s.editorialInput]}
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
                        <View style={s.btnRow}>
                          <Text style={ui.buttonText}>Verify OTP</Text>
                          <Text style={s.btnArrow}>→</Text>
                        </View>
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
              {page === 'Profile' ? (
                <ProfileScreen
                  userId={userId}
                  displayName={displayName}
                  onOpenDiscover={() => setPage('Discover')}
                  onOpenConnections={() => setPage('Connections')}
                  onOpenChat={() => setPage('Chat')}
                  onLogout={handleLogout}
                  onSaved={name => {
                    if (name) setDisplayName(name);
                  }}
                />
              ) : page === 'Chat' ? null : (
                <SocialScreen userId={userId} />
              )}
            </>
          )}

          <View style={s.footerWrap}>
            <Text style={s.footerSpark}>✦</Text>
            <Text style={s.footer}>
              hastag# · Made for mutual interest. Share only what feels right.
            </Text>
          </View>
        </ScrollView>
      )}

      {!!userId && (
        <SignedInNav
          page={page}
          displayName={displayName}
          onChangePage={setPage}
          onSearch={() => {
            setResultsRequest({ id: Date.now(), fresh: true });
            setPage('Results');
          }}
        />
      )}
    </SafeAreaView>
  );
}

function SessionBinder({
  userId,
  onNavigate,
}: {
  userId: string;
  onNavigate: (destination: RealtimeDestination) => void;
}) {
  useEffect(() => { bindRealtimeUser(userId); return () => bindRealtimeUser(''); }, [userId]);
  useEffect(() => { setRealtimeNavigator(onNavigate); return () => setRealtimeNavigator(null); }, [onNavigate]);
  useRealtime();
  return null;
}

function SignedInHeaderActions() {
  const { isMobile } = useBreakpoint();
  const { wsStatus } = useRealtime();
  return (
    <View style={s.signedHeader}>
      <View accessibilityLabel={wsStatusLabel(wsStatus)} style={s.headerWsBadge}>
        <View style={[s.headerWsDot, wsStatus === 'connected' ? s.headerWsDotOn : s.headerWsDotOff]} />
        {!isMobile && <Text style={s.headerWsText}>{wsStatusLabel(wsStatus)}</Text>}
      </View>
      <NotificationBell />
    </View>
  );
}

function SignedInNav({
  page,
  displayName,
  onChangePage,
  onSearch,
}: {
  page: PageKey;
  displayName: string;
  onChangePage: (page: PageKey) => void;
  onSearch: () => void;
}) {
  const { isDesktop } = useBreakpoint();
  const { pendingIncoming, unreadMessageCount } = useRealtime();
  const navItems = isDesktop ? DESKTOP_NAV_ITEMS : MOBILE_NAV_ITEMS;

  const renderTab = (p: PageKey, icon: string) => {
    const active = page === p;
    if (p === 'Discover') {
      return (
        <Pressable
          accessibilityRole="button"
          accessibilityLabel={p}
          accessibilityState={{ selected: active }}
          testID="tab-discover"
          onPress={() => onChangePage(p)}
          style={[s.heartTabWrap, isDesktop && s.sideNavItem, active && isDesktop && s.sideNavItemActive]}
        >
          <View style={[s.heartTabCircle, active && s.heartTabCircleActive]}>
            <Text style={s.heartTabIcon}>♥</Text>
          </View>
          {isDesktop && <Text style={[s.sideNavText, active && s.sideNavTextActive]}>Discover</Text>}
        </Pressable>
      );
    }
    if (p === 'Profile') {
      const abbr = initials(displayName);
      return (
        <Pressable
          accessibilityRole="button"
          accessibilityLabel={p}
          accessibilityState={{ selected: active }}
          testID="tab-profile"
          onPress={() => onChangePage(p)}
          style={[s.heartTabWrap, isDesktop && s.sideNavItem, active && isDesktop && s.sideNavItemActive]}
        >
          <View style={[s.avatarTabCircle, active && s.avatarTabCircleActive]}>
            <Text style={s.avatarTabText}>{abbr}</Text>
          </View>
          {isDesktop && <Text style={[s.sideNavText, active && s.sideNavTextActive]}>Profile</Text>}
        </Pressable>
      );
    }
    return (
      <Pressable
        accessibilityRole="button"
        accessibilityLabel={p}
        accessibilityState={{ selected: active }}
        testID={`tab-${p.toLowerCase()}`}
        onPress={() => onChangePage(p)}
        style={[s.iconTabWrap, isDesktop && s.sideNavItem, active && isDesktop && s.sideNavItemActive]}
      >
        <View style={[s.iconTabBox, active && s.iconTabBoxActive]}>
          <Text style={[s.iconTabGlyph, active && s.iconTabGlyphActive]}>
            {icon}
          </Text>
          {p === 'Connections' && pendingIncoming > 0 && (
            <View style={s.tabCountBadge}>
              <Text style={s.tabCountText}>
                {pendingIncoming > 9 ? '9+' : pendingIncoming}
              </Text>
            </View>
          )}
          {p === 'Chat' && unreadMessageCount > 0 && (
            <View style={s.tabCountBadge}>
              <Text style={s.tabCountText}>
                {unreadMessageCount > 9 ? '9+' : unreadMessageCount}
              </Text>
            </View>
          )}
        </View>
        {isDesktop && <Text style={[s.sideNavText, active && s.sideNavTextActive]}>{p}</Text>}
      </Pressable>
    );
  };

  return (
    <View style={[s.bottomBarWrap, isDesktop && s.sideBarWrap]}>
      {isDesktop && (
        <View style={s.sideBrand} accessibilityLabel="hashtag# navigation">
          <View style={s.sideBrandMark}><Text style={s.sideBrandHeart}>♥</Text></View>
          <Text style={s.sideBrandName}>hashtag#</Text>
        </View>
      )}
      <View style={[s.bottomBar, isDesktop && s.sideBar]}>
        {navItems.map(({ key: p, icon }, idx) => (
          <React.Fragment key={p}>
            {!isDesktop && idx === 2 && (
              <Pressable
                accessibilityRole="button"
                accessibilityLabel="Search"
                accessibilityState={{ selected: page === 'Results' }}
                testID="tab-search"
                onPress={onSearch}
                style={s.searchTabWrap}
              >
                <View style={[s.searchTabBox, page === 'Results' && s.searchTabBoxActive]}>
                  <Text style={s.searchTabGlyph}>🔍</Text>
                </View>
              </Pressable>
            )}
            {renderTab(p, icon)}
          </React.Fragment>
        ))}
      </View>
    </View>
  );
}

const s = StyleSheet.create({
  root: {
    flex: 1,
    backgroundColor: colors.bg,
  },
  ambientWrap: {
    position: 'absolute',
    top: 0,
    left: 0,
    right: 0,
    bottom: 0,
    overflow: 'hidden',
  },
  ambientCoralOrb: {
    position: 'absolute',
    top: 40,
    right: -80,
    width: 300,
    height: 300,
    borderRadius: 150,
    backgroundColor: colors.coralSoft,
    opacity: 0.45,
  },
  ambientStoneOrb: {
    position: 'absolute',
    bottom: 60,
    left: -100,
    width: 280,
    height: 280,
    borderRadius: 140,
    backgroundColor: colors.surfaceSubtle,
    opacity: 0.7,
  },
  topBarWrap: {
    backgroundColor: '#FFFFFF',
    borderBottomWidth: 1,
    borderBottomColor: colors.lineSoft,
    width: '100%',
  },
  topBar: {
    maxWidth: 860,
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
    gap: 10,
  },
  brandHeartCircle: {
    width: 32,
    height: 32,
    borderRadius: 16,
    backgroundColor: colors.coral,
    alignItems: 'center',
    justifyContent: 'center',
  },
  brandHeartIcon: {
    color: colors.white,
    fontSize: 15,
    lineHeight: 18,
  },
  logo: {
    fontFamily: fontFamilies.sans,
    fontSize: 22,
    fontWeight: '600',
    letterSpacing: -0.5,
    color: colors.ink,
  },
  logoMark: {
    color: colors.coralText,
    fontWeight: '500',
  },
  stepHeaderRight: {
    flexDirection: 'row',
    alignItems: 'center',
    gap: 12,
  },
  stepDashes: {
    flexDirection: 'row',
    alignItems: 'center',
    gap: 6,
  },
  stepDash: {
    width: 18,
    height: 2,
    borderRadius: 2,
    backgroundColor: colors.lineStrong,
  },
  stepDashActive: {
    backgroundColor: colors.coral,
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
    fontWeight: '600',
    color: colors.inkSecondary,
    letterSpacing: 0.4,
  },
  page: {
    paddingHorizontal: 20,
    paddingTop: 28,
    paddingBottom: 56,
    maxWidth: 860,
    width: '100%',
    alignSelf: 'center',
  },
  pageMobile: {
    paddingHorizontal: 16,
    paddingTop: 20,
  },
  pageDesktopSignedIn: {
    maxWidth: 1180,
    paddingLeft: 235,
    paddingRight: 30,
  },
  hero: {
    paddingTop: 12,
    paddingBottom: 28,
    alignItems: 'center',
  },
  eyebrowRow: {
    flexDirection: 'row',
    alignItems: 'center',
    gap: 6,
    marginBottom: 12,
  },
  eyebrowSpark: {
    fontSize: 11,
    color: colors.coralText,
  },
  eyebrow: {
    fontSize: 11,
    letterSpacing: 1.8,
    color: colors.coralText,
    fontWeight: '600',
    textAlign: 'center',
  },
  headline: {
    fontFamily: fontFamilies.serif,
    fontSize: 38,
    lineHeight: 46,
    letterSpacing: -0.8,
    fontWeight: '500',
    color: colors.ink,
    textAlign: 'center',
  },
  description: {
    fontSize: 15,
    lineHeight: 24,
    color: colors.inkSecondary,
    fontWeight: '400',
    marginTop: 12,
    maxWidth: 460,
    textAlign: 'center',
  },
  authCard: {
    maxWidth: 480,
    width: '100%',
    alignSelf: 'center',
    padding: 28,
    borderRadius: 24,
  },
  sectionStep: {
    fontSize: 11,
    fontWeight: '600',
    letterSpacing: 1.6,
    color: colors.coralText,
    marginBottom: 8,
  },
  editorialInput: {
    backgroundColor: colors.surfaceWarm,
    borderColor: colors.line,
    borderRadius: 14,
    fontSize: 16,
  },
  authCardFooter: {
    marginTop: 20,
    flexDirection: 'row',
    alignItems: 'center',
    justifyContent: 'space-between',
    flexWrap: 'wrap',
    gap: 12,
  },
  authCardHint: {
    fontSize: 12,
    color: colors.muted,
  },
  authActionBtn: {
    marginTop: 0,
    paddingHorizontal: 22,
    paddingVertical: 13,
    borderRadius: 999,
  },
  btnRow: {
    flexDirection: 'row',
    alignItems: 'center',
    gap: 8,
  },
  btnArrow: {
    color: colors.white,
    fontSize: 16,
    fontWeight: '600',
  },
  demoChip: {
    alignSelf: 'flex-start',
    marginBottom: 12,
    backgroundColor: colors.goldBg,
    borderColor: colors.goldBorder,
  },
  scroll: {
    flex: 1,
  },
  chatPage: {
    flex: 1,
    width: '100%',
    maxWidth: 1100,
    alignSelf: 'center',
    paddingHorizontal: 16,
    paddingTop: 12,
    paddingBottom: 8,
  },
  fullscreenPage: {
    paddingHorizontal: 0,
    paddingTop: 0,
    paddingBottom: 0,
    backgroundColor: '#FFFFFF',
  },
  chatPageMobile: {
    paddingHorizontal: 8,
    paddingTop: 8,
  },
  chatPageDesktop: {
    paddingLeft: 221,
    paddingRight: 16,
  },
  signedHeader: {
    flexDirection: 'row',
    alignItems: 'center',
    gap: 10,
  },
  headerWsBadge: {
    flexDirection: 'row',
    alignItems: 'center',
    backgroundColor: colors.surfaceSubtle,
    borderWidth: 1,
    borderColor: colors.line,
    borderRadius: 999,
    paddingVertical: 5,
    paddingHorizontal: 10,
  },
  headerWsDot: {
    width: 7,
    height: 7,
    borderRadius: 4,
    marginRight: 6,
  },
  headerWsDotOn: {
    backgroundColor: colors.turf,
  },
  headerWsDotOff: {
    backgroundColor: colors.gold,
  },
  headerWsText: {
    fontSize: 11,
    color: colors.muted,
  },
  bottomBarWrap: {
    borderTopWidth: 1,
    borderTopColor: colors.lineSoft,
    backgroundColor: '#FFFFFF',
  },
  sideBarWrap: {
    position: 'absolute',
    zIndex: 20,
    top: 0,
    bottom: 0,
    left: 0,
    width: 205,
    paddingTop: 24,
    paddingHorizontal: 18,
    borderTopWidth: 0,
    borderRightWidth: 1,
    borderRightColor: colors.lineSoft,
    backgroundColor: '#FFFFFF',
  },
  sideBrand: { flexDirection: 'row', alignItems: 'center', gap: 9, paddingHorizontal: 9 },
  sideBrandMark: { width: 31, height: 31, borderRadius: 16, backgroundColor: colors.coral, alignItems: 'center', justifyContent: 'center' },
  sideBrandHeart: { fontSize: 15, color: colors.white },
  sideBrandName: { fontSize: 21, fontWeight: '600', letterSpacing: -0.7, color: colors.ink },
  bottomBar: {
    maxWidth: 860,
    width: '100%',
    alignSelf: 'center',
    flexDirection: 'row',
    alignItems: 'center',
    justifyContent: 'space-between',
    paddingHorizontal: 22,
    paddingVertical: 10,
  },
  sideBar: {
    width: '100%',
    maxWidth: 205,
    marginTop: 56,
    paddingHorizontal: 0,
    paddingVertical: 0,
    alignSelf: 'stretch',
    flexDirection: 'column',
    alignItems: 'stretch',
    justifyContent: 'flex-start',
    gap: 7,
  },
  sideNavItem: {
    width: '100%',
    minHeight: 48,
    paddingVertical: 4,
    paddingHorizontal: 8,
    borderRadius: 13,
    flexDirection: 'row',
    alignItems: 'center',
    gap: 10,
  },
  sideNavItemActive: { backgroundColor: colors.surfaceSubtle },
  sideNavText: { fontSize: 12, fontWeight: '500', color: colors.muted },
  sideNavTextActive: { color: colors.ink },
  heartTabWrap: {
    padding: 4,
  },
  searchTabWrap: {
    padding: 4,
  },
  searchTabBox: {
    width: 54,
    height: 38,
    borderRadius: 12,
    backgroundColor: colors.coral,
    borderWidth: 2,
    borderColor: colors.coralDark,
    alignItems: 'center',
    justifyContent: 'center',
  },
  searchTabBoxActive: {
    backgroundColor: colors.coralDark,
  },
  searchTabGlyph: {
    fontSize: 16,
    lineHeight: 20,
  },
  heartTabCircle: {
    width: 40,
    height: 40,
    borderRadius: 20,
    backgroundColor: colors.coral,
    alignItems: 'center',
    justifyContent: 'center',
  },
  heartTabCircleActive: {
    backgroundColor: colors.coralDark,
  },
  heartTabIcon: {
    color: colors.white,
    fontSize: 17,
    lineHeight: 20,
  },
  avatarTabCircle: {
    width: 40,
    height: 40,
    borderRadius: 20,
    backgroundColor: '#C59B8C',
    alignItems: 'center',
    justifyContent: 'center',
    borderWidth: 2,
    borderColor: 'transparent',
  },
  avatarTabCircleActive: {
    borderColor: colors.coral,
  },
  avatarTabText: {
    color: colors.white,
    fontSize: 13,
    fontWeight: '600',
    letterSpacing: 0.4,
  },
  iconTabWrap: {
    padding: 4,
  },
  iconTabBox: {
    minWidth: 48,
    height: 40,
    borderRadius: 14,
    alignItems: 'center',
    justifyContent: 'center',
    flexDirection: 'row',
    gap: 4,
    paddingHorizontal: 8,
  },
  iconTabBoxActive: {
    backgroundColor: colors.surfaceSubtle,
    borderWidth: 1,
    borderColor: colors.line,
  },
  iconTabGlyph: {
    fontSize: 18,
    color: colors.inkSecondary,
  },
  iconTabGlyphActive: {
    color: colors.ink,
  },
  tabCountBadge: {
    minWidth: 18,
    height: 18,
    borderRadius: 9,
    backgroundColor: colors.coralSoft,
    alignItems: 'center',
    justifyContent: 'center',
    paddingHorizontal: 4,
  },
  tabCountText: {
    fontSize: 10,
    fontWeight: '700',
    color: colors.coralText,
  },
  coralStatusDot: {
    width: 6,
    height: 6,
    borderRadius: 3,
    backgroundColor: colors.coral,
  },
  photosCard: {
    borderRadius: 24,
  },
  footerWrap: {
    flexDirection: 'row',
    alignItems: 'center',
    justifyContent: 'center',
    gap: 6,
    marginTop: 32,
    marginBottom: 18,
  },
  footerSpark: {
    fontSize: 11,
    color: colors.coralText,
  },
  footer: {
    fontSize: 12,
    fontWeight: '400',
    color: colors.muted,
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

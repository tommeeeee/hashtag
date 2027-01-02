import React, {useCallback, useEffect, useRef, useState} from 'react';
import {
  ActivityIndicator,
  Image,
  Modal,
  Pressable,
  SafeAreaView,
  ScrollView,
  StyleSheet,
  Text,
  TextInput,
  View,
} from 'react-native';
import * as ImagePicker from 'expo-image-picker';
import ProfilePhotos from '../components/ProfilePhotos';
import StoriesScreen from './StoriesScreen';
import PersonaScreen from './PersonaScreen';
import DashboardScreen from './DashboardScreen';
import MatchHistoryScreen from './MatchHistoryScreen';
import {api, clearGeneratedCharts, interpretNatalChartImage, mediaUrl} from '../lib/api';
import {listPhotos, Photo} from '../lib/media';
import {
  errorText,
  isMissingPersona,
  personaApi,
  SavedPersona,
} from '../lib/persona';
import {colors, fontFamilies, ui} from '../lib/theme';

type Props = {
  userId: string;
  displayName?: string;
  onOpenDiscover: () => void;
  onOpenConnections: () => void;
  onOpenChat?: () => void;
  onSaved?: (displayName: string) => void;
  onLogout?: () => void;
};

type ProfileTab = 'profile' | 'stats' | 'history';

const PROFILE_TABS: {key: ProfileTab; label: string}[] = [
  {key: 'profile', label: 'โปรไฟล์'},
  {key: 'stats', label: 'สถิติ'},
  {key: 'history', label: 'ประวัติแมตช์'},
];

type UserProfileData = {
  id?: string;
  display_name?: string;
  birth_date?: string;
  gender?: string;
  occupation?: string;
  country?: string;
  hobbies?: string[];
  birth_chart?: string;
  avatar_url?: string;
};

function initials(name: string) {
  const parts = name.trim().split(/\s+/).filter(Boolean);
  if (!parts.length) return '✦';
  return (parts[0][0] + (parts[1]?.[0] || '')).toUpperCase();
}

export default function ProfileScreen({
  userId,
  displayName,
  onOpenDiscover,
  onOpenConnections,
  onOpenChat,
  onSaved,
  onLogout,
}: Props) {
  const [loadedFor, setLoadedFor] = useState<string | null>(null);
  const [tab, setTab] = useState<ProfileTab>('profile');
  const [error, setError] = useState('');
  const [isNewUser, setIsNewUser] = useState(false);
  const [isEditModalOpen, setIsEditModalOpen] = useState(false);
  const [savedPersona, setSavedPersona] = useState<SavedPersona | null>(null);
  const [profileData, setProfileData] = useState<UserProfileData | null>(null);
  const [photos, setPhotos] = useState<Photo[]>([]);
  const [reload, setReload] = useState(0);
  const [showStories, setShowStories] = useState(false);
  const [matchFactsOffset, setMatchFactsOffset] = useState(0);
  const profileScrollRef = useRef<React.ComponentRef<typeof ScrollView>>(null);

  // Birth chart upload / interpretation state
  const [salary, setSalary] = useState('');
  const [school, setSchool] = useState('');
  const [look, setLook] = useState('');
  const [interests, setInterests] = useState<string[]>([]);
  const [savingFacts, setSavingFacts] = useState(false);
  const [factsMessage, setFactsMessage] = useState('');
  const [signs, setSigns] = useState(['', '', '', '', '']);
  const [suggesting, setSuggesting] = useState(false);
  const [chartInterpreting, setChartInterpreting] = useState(false);
  const [chartSuccessMsg, setChartSuccessMsg] = useState('');
  const [chartError, setChartError] = useState('');

  const refresh = useCallback(() => {
    setLoadedFor(null);
    setError('');
    setReload(r => r + 1);
  }, []);

  useEffect(() => {
    let active = true;

    Promise.all([
      personaApi.get().catch(e => {
        if (isMissingPersona(e)) return null;
        throw e;
      }),
      api<UserProfileData>('/v1/profile', 'GET').catch(() => null),
      listPhotos().catch(() => ({assets: []})),
    ])
      .then(([saved, profile, photoList]) => {
        if (!active) return;
        if (!saved || !saved.persona) {
          setIsNewUser(true);
        } else {
          setIsNewUser(false);
          setSavedPersona(saved);
          setSalary(saved.match_facts?.monthly_thb?.toString() ?? '');
          setSchool(saved.match_facts?.university ?? '');
          setLook(saved.match_facts?.look ?? '');
          setInterests(saved.match_facts?.interests ?? []);
        }
        if (profile) setProfileData(profile);
        if (photoList?.assets) setPhotos(photoList.assets);
      })
      .catch(e => {
        if (active) setError(errorText(e));
      })
      .finally(() => {
        if (active) setLoadedFor(userId);
      });

    return () => {
      active = false;
    };
  }, [userId, reload]);

  async function saveFacts() {
    const amount = salary.trim().replace(/,/g, '');
    if (amount && (!/^[0-9]+$/.test(amount) || Number(amount) < 1 || Number(amount) > 100000000)) {
      setFactsMessage('กรุณากรอกเงินเดือนเป็นตัวเลขจำนวนเต็ม');
      return;
    }
    setSavingFacts(true);
    setFactsMessage('');
    try {
      await api('/v2/persona/facts', 'POST', {
        monthly_thb: amount ? Number(amount) : null, university: school.trim(), look, interests,
      });
      setFactsMessage('บันทึกแล้ว');
    } catch (e) {
      setFactsMessage(errorText(e));
    } finally {
      setSavingFacts(false);
    }
  }

  async function suggestLook() {
    setSuggesting(true);
    setFactsMessage('');
    try {
      const result = await api<{suggestion: string | null}>('/v2/persona/look-suggestion', 'POST');
      if (result.suggestion) setLook(result.suggestion);
      setFactsMessage(result.suggestion
        ? `ระบบแนะนำลุค “${result.suggestion}” ตรวจสอบก่อนกดบันทึก`
        : 'ยังประเมินลุคไม่ได้ เลือกลุคเองได้เลย');
    } catch (error) {
      setFactsMessage(errorText(error));
    } finally {
      setSuggesting(false);
    }
  }

  async function saveChart(clear = false) {
    setChartInterpreting(true);
    setChartError('');
    setChartSuccessMsg('');
    try {
      if (clear) await clearGeneratedCharts();
      const result = await api<{birth_chart?: string}>('/v2/persona/chart', clear ? 'DELETE' : 'POST', clear ? undefined : {signs});
      setSavedPersona(prev => prev && ({...prev, birth_chart_summary: result.birth_chart ?? ''}));
      if (clear) {
        setProfileData(prev => prev && ({...prev, birth_chart: undefined}));
      }
      setSigns(['', '', '', '', '']);
      setChartSuccessMsg(clear ? 'นำดวงออกจากการจับคู่แล้ว' : 'บันทึกตำแหน่งดาวแล้ว');
    } catch (error) {
      setChartError(errorText(error));
    } finally {
      setChartInterpreting(false);
    }
  }

  async function handleInterpretChart() {
    setChartInterpreting(true);
    setChartError('');
    setChartSuccessMsg('');
    try {
      const picked = await ImagePicker.launchImageLibraryAsync({
        mediaTypes: ['images'], quality: 1, base64: true, exif: false,
      });
      if (picked.canceled) return;
      const bytes = picked.assets[0]?.base64 ?? '';
      const mime = bytes.startsWith('/9j/') ? 'image/jpeg'
        : bytes.startsWith('iVBOR') ? 'image/png'
        : bytes.startsWith('UklGR') ? 'image/webp' : null;
      if (!mime || bytes.length > 6000000) {
        throw new Error('เลือกรูป JPEG, PNG หรือ WebP ไม่เกิน 4.5 MB');
      }
      const result = await interpretNatalChartImage(`data:${mime};base64,${bytes}`);
      if (result.status === 'preview') {
        const chart = result.interpretation;
        setSigns([chart.sun_sign, chart.moon_sign, chart.rising_sign, chart.venus_sign, chart.mars_sign]);
        setChartSuccessMsg('ตรวจสอบผลอ่านทั้ง 5 ช่องก่อนบันทึก');
        return;
      }
      setSavedPersona(prev => prev && ({...prev, birth_chart_summary: result.birth_chart}));
      setProfileData(prev => ({
        ...prev,
        birth_chart: result.birth_chart || result.interpretation?.summary_text,
      }));
      setChartSuccessMsg('วิเคราะห์ดวงความรักสำเร็จแล้ว (บันทึกเฉพาะคุณ)');
    } catch (e: any) {
      setChartError(e?.message || 'ไม่สามารถวิเคราะห์ดวงชะตาได้ในขณะนี้');
    } finally {
      setChartInterpreting(false);
    }
  }

  if (loadedFor !== userId) {
    return (
      <View style={s.center}>
        <ActivityIndicator size="large" color={colors.coral} />
        <Text style={s.loadingText}>กำลังโหลดโปรไฟล์…</Text>
      </View>
    );
  }

  // If new user with no persona, show onboarding directly
  if (isNewUser) {
    return (
      <ScrollView contentContainerStyle={s.container}>
        <View style={s.onboardingHeader}>
          <Text style={s.onboardingEyebrow}>WELCOME TO HASTAG</Text>
          <Text style={s.onboardingTitle}>สร้างเรื่องราวและสเปกของคุณ</Text>
          <Text style={s.onboardingSubtitle}>
            ตอบคำถามสั้นๆ เพื่อให้ AI ช่วยค้นหาคู่ที่ตรงใจและมีคุณค่าร่วมกัน
          </Text>
        </View>
        <PersonaScreen
          onSaved={p => {
            if (p?.self_profile?.display_name) {
              onSaved?.(p.self_profile.display_name);
            }
            refresh();
          }}
        />
        <View style={[ui.card, {marginTop: 20}]}>
          <ProfilePhotos />
        </View>
      </ScrollView>
    );
  }

  const persona = savedPersona?.persona;
  const self = persona?.self_profile;
  const name = profileData?.display_name || self?.display_name || 'Your Profile';
  const age = self?.age ? `, ${self.age}` : '';
  const metadata = [self?.occupation, self?.country || profileData?.country]
    .filter(Boolean)
    .join(' · ');
  const primaryPhoto =
    photos[0]?.urls?.card ||
    photos[0]?.urls?.hero ||
    photos[0]?.urls?.thumb ||
    (photos[0]?.urls as any)?.medium ||
    profileData?.avatar_url;
  const selfAttributesCount = self?.discovered_attributes?.length || 0;
  const partnerAttributesCount =
    persona?.partner_preferences?.discovered_attributes?.length || 0;
  const totalCriteria = selfAttributesCount + partnerAttributesCount;
  const localMode = savedPersona?.mode === 'local';
  const birthChart = savedPersona?.birth_chart_summary || undefined;

  return (
    <>
    <ScrollView ref={profileScrollRef} contentContainerStyle={s.container}>
      {!!error && <Text style={[ui.error, {marginBottom: 16}]}>{error}</Text>}

      {/* Instagram-style Profile Card */}
      <View style={s.igCard}>
        {/* Top Header: Avatar + Stats */}
        <View style={s.igHeaderRow}>
          <View style={s.avatarContainer}>
            {primaryPhoto ? (
              <Image source={{uri: mediaUrl(primaryPhoto)}} style={s.avatarImage} />
            ) : (
              <View style={s.avatarFallback}>
                <Text style={s.avatarInitials}>{initials(name)}</Text>
              </View>
            )}
            <View style={s.statusDot} />
          </View>

          <View style={s.statsRow}>
            <View style={s.statCol}>
              <Text style={s.statNumber}>{totalCriteria || '-'}</Text>
              <Text style={s.statLabel}>สเปก & อัตลักษณ์</Text>
            </View>
            <View style={s.statCol}>
              <Text style={s.statNumber}>{photos.length}</Text>
              <Text style={s.statLabel}>รูปภาพ</Text>
            </View>
            <View style={s.statCol}>
              <Text style={[s.statNumber, {color: colors.success}]}>✓</Text>
              <Text style={s.statLabel}>พร้อมแมตช์</Text>
            </View>
          </View>
        </View>

        {/* Bio & Information */}
        <View style={s.bioSection}>
          <Text style={s.nameText}>
            {name}
            {age}
          </Text>
          {!!metadata && <Text style={s.metaText}>{metadata}</Text>}

          {!!persona?.analysis?.self_summary && (
            <Text style={s.bioText}>{persona.analysis.self_summary}</Text>
          )}

          {!!persona?.analysis?.partner_summary && (
            <View style={s.partnerBox}>
              <Text style={s.partnerBoxLabel}>🤍 มองหาคนแบบไหน</Text>
              <Text style={s.partnerBoxText}>{persona.analysis.partner_summary}</Text>
            </View>
          )}
        </View>

        {/* Action Buttons Row */}
        <View style={s.actionsRow}>
          <Pressable
            testID="edit-profile-btn"
            accessibilityRole="button"
            accessibilityLabel="แก้ไขโปรไฟล์และรูปภาพ"
            style={s.editBtn}
            onPress={() => setIsEditModalOpen(true)}
          >
            <Text style={s.editBtnText} numberOfLines={1}>✎ แก้ไขโปรไฟล์</Text>
          </Pressable>
          <Pressable
            testID="go-discover-btn"
            accessibilityRole="button"
            accessibilityLabel="ค้นหาคู่แมตช์"
            style={s.discoverBtn}
            onPress={onOpenDiscover}
          >
            <Text style={s.discoverBtnText} numberOfLines={1}>♥ ค้นหาคู่แมตช์</Text>
          </Pressable>
        </View>
      </View>
      <Pressable
        testID="open-stories"
        accessibilityRole="button"
        accessibilityLabel="เปิดเรื่องราวจาก chart revisions ของฉัน"
        style={s.storiesEntry}
        onPress={() => setShowStories(true)}
      >
        <Text style={s.storiesEntryEyebrow}>YOUR CHART STORIES</Text>
        <Text style={s.storiesEntryTitle}>เปิดเรื่องราวของฉัน →</Text>
        <Text style={s.storiesEntryNote}>อ่านผลจาก revision ที่คำนวณไว้ พร้อมที่มาและขอบเขตของข้อมูล</Text>
      </Pressable>

      <View style={s.tabBar}>
        {PROFILE_TABS.map(item => {
          const active = tab === item.key;
          return (
            <Pressable
              key={item.key}
              testID={`profile-tab-${item.key}`}
              accessibilityRole="tab"
              accessibilityState={{selected: active}}
              onPress={() => setTab(item.key)}
              style={[s.tab, active && s.tabActive]}
            >
              <Text style={[s.tabText, active && s.tabTextActive]} numberOfLines={1}>{item.label}</Text>
            </Pressable>
          );
        })}
      </View>

      {tab === 'stats' ? (
        <DashboardScreen
          userId={userId}
          displayName={displayName || name}
          onOpenHistory={() => setTab('history')}
          onOpenDiscover={onOpenDiscover}
          onOpenConnections={onOpenConnections}
          onOpenChat={onOpenChat}
        />
      ) : tab === 'history' ? (
        <MatchHistoryScreen userId={userId} onDiscover={onOpenDiscover} />
      ) : (
        <>
      <View
        style={s.birthChartCard}
        testID="match-facts"
        onLayout={event => setMatchFactsOffset(event.nativeEvent.layout.y)}
      >
        <Text style={s.birthChartTitle}>ข้อมูลสำหรับจับคู่ · เลือกกรอกได้</Text>
        <Text style={s.birthChartNotice}>
          คนอื่นค้นหาตามข้อมูลนี้ได้ ระบบไม่แสดงยอดเงินเดือนบนการ์ด แต่ผู้ค้นหาอาจประมาณรายได้จากผลลัพธ์ได้ ลบข้อมูลหรือแตะซ้ำเพื่อยกเลิก แล้วกดบันทึก
        </Text>
        <Text style={s.uploadTitle}>มหาวิทยาลัยที่จบ</Text>
        <TextInput style={s.dateInput} maxLength={150} placeholder="เช่น จุฬาลงกรณ์มหาวิทยาลัย"
          accessibilityLabel="มหาวิทยาลัยที่จบ" value={school} onChangeText={setSchool} />
        <Text style={s.uploadTitle}>เงินเดือน (บาท)</Text>
        <TextInput style={s.dateInput} keyboardType="number-pad" placeholder="เว้นว่างได้"
          accessibilityLabel="เงินเดือน" value={salary} onChangeText={setSalary} />
        {[
          {title: 'ลุคที่ฉันนิยามเอง', choices: ['ตี๋', 'หมวย', 'ฝรั่ง', 'ลุคจีน'], single: true},
          {title: 'สิ่งที่ชอบ', choices: ['หมา', 'แมว', 'คาเฟ่'], single: false},
        ].map(({title, choices, single}) => (
          <View key={title}>
            <Text style={s.uploadTitle}>{title}</Text>
            {single && (
              <Pressable style={s.reanalyzeBtn} accessibilityRole="button" onPress={suggestLook} disabled={suggesting}>
                <Text style={s.reanalyzeText}>{suggesting ? 'กำลังดูรูป…' : 'ให้ ML แนะนำลุคจากรูปแรก'}</Text>
              </Pressable>
            )}
            <View style={s.factRow}>
              {choices.map(choice => {
                const selected = single ? look === choice : interests.includes(choice);
                return (
                  <Pressable key={choice} accessibilityRole="checkbox" accessibilityState={{checked: selected}}
                    style={[s.factChip, selected && {backgroundColor: colors.primary}]}
                    onPress={() => single ? setLook(selected ? '' : choice)
                      : setInterests(selected ? interests.filter(x => x !== choice) : [...interests, choice])}>
                    <Text style={{color: selected ? colors.white : colors.ink}}>{choice}</Text>
                  </Pressable>
                );
              })}
            </View>
          </View>
        ))}
        <Pressable accessibilityRole="button" style={s.interpretBtn} disabled={savingFacts || suggesting} onPress={saveFacts}>
          <Text style={s.interpretBtnText}>{savingFacts ? 'กำลังบันทึก…' : 'บันทึกข้อมูลจับคู่'}</Text>
        </Pressable>
        {!!factsMessage && <Text accessibilityLiveRegion="polite" style={s.readingText}>{factsMessage}</Text>}
      </View>
      <View style={s.birthChartCard} testID="private-birth-chart-section">
        <Text style={s.birthChartTitle}>ดวงความรัก · เลือกเพิ่มได้</Text>
        <Text style={s.birthChartNotice}>
          {localMode
            ? 'กรอกราศีจาก Birth Chart หรือเลือกรูปตารางภาษาอังกฤษที่มี Sun, Moon, Ascendant, Venus และ Mars ระบบอ่านในเซิร์ฟเวอร์ของแอป ตรวจผลก่อนบันทึก'
            : 'เลือกรูป Birth Chart ที่เห็นตำแหน่งดาวชัดเจน รูปจะถูกส่งให้ AI อ่านและบันทึกผล'}
          {' '}ผู้ค้นหาอาจทราบราศีจากผลค้นหา คำอ่านส่วนตัวจะแสดงเฉพาะคุณ ใช้เพื่อความบันเทิง
        </Text>
        {!!chartError && <Text style={ui.error}>{chartError}</Text>}
        {!!chartSuccessMsg && <Text style={s.chartSuccess}>{chartSuccessMsg}</Text>}
        {localMode && (
          <View>
            {['อาทิตย์', 'จันทร์', 'ลัคนา', 'ศุกร์', 'อังคาร'].map((name, i) => (
              <View key={name}>
                <Text style={s.uploadTitle}>{name}</Text>
                <TextInput style={s.dateInput} placeholder="เช่น เมษ หรือ Aries" maxLength={36}
                  accessibilityLabel={name} value={signs[i]} onChangeText={v => setSigns(prev => prev.map((old, j) => i === j ? v : old))} />
              </View>
            ))}
            <Pressable style={[s.interpretBtn, !signs.every(v => v.trim()) && {opacity: 0.45}]}
              accessibilityRole="button" onPress={() => saveChart()} disabled={chartInterpreting || !signs.every(v => v.trim())}>
              <Text style={s.interpretBtnText}>ยืนยันและใช้ดวงจับคู่</Text>
            </Pressable>
          </View>
        )}
        {birthChart ? (
          <View style={s.chartReadingBox}>
            <Text style={s.readingHeading}>✨ สรุปพื้นดวงความรักของคุณ</Text>
            <Text style={s.readingText}>{birthChart}</Text>
            <Pressable accessibilityRole="button" disabled={chartInterpreting} onPress={() => saveChart(true)} style={s.reanalyzeBtn}>
              <Text style={s.reanalyzeText}>นำดวงออกจากการจับคู่</Text>
            </Pressable>
            <Pressable
              accessibilityRole="button"
              accessibilityLabel="อัปเดตดวงชะตาใหม่"
              style={s.reanalyzeBtn}
              disabled={chartInterpreting}
              onPress={() => handleInterpretChart()}
            >
              <Text style={s.reanalyzeText}>
                {chartInterpreting ? 'กำลังวิเคราะห์…' : 'เลือกรูปใหม่'}
              </Text>
            </Pressable>
          </View>
        ) : (
          <View style={s.uploadChartBox}>
            <Pressable
              accessibilityRole="button"
              accessibilityLabel="วิเคราะห์ดวงความรัก"
              style={s.interpretBtn}
              disabled={chartInterpreting}
              onPress={() => handleInterpretChart()}
            >
              {chartInterpreting ? (
                <ActivityIndicator color={colors.white} />
              ) : (
                <Text style={s.interpretBtnText}>เลือกรูป Birth Chart เพื่อวิเคราะห์</Text>
              )}
            </Pressable>
          </View>
        )}
      </View>
        </>
      )}

      {!!onLogout && (
        <View style={s.settingsSection}>
          <Pressable
            accessibilityRole="button"
            accessibilityLabel="ออกจากระบบ"
            testID="profile-logout"
            onPress={onLogout}
            style={s.logoutRow}
          >
            <Text style={s.logoutRowText}>ออกจากระบบ (Log out)</Text>
            <Text style={s.logoutRowArrow}>→</Text>
          </Pressable>
        </View>
      )}

      {/* On-Demand Edit Modal */}
      <Modal
        visible={isEditModalOpen}
        animationType="slide"
        onRequestClose={() => setIsEditModalOpen(false)}
      >
        <SafeAreaView style={s.modalContainer}>
          <View style={s.modalHeader}>
            <Text style={s.modalHeaderTitle}>แก้ไขโปรไฟล์ & รูปภาพ</Text>
            <Pressable
              accessibilityRole="button"
              accessibilityLabel="ปิดหน้าต่างแก้ไข"
              style={s.modalCloseBtn}
              onPress={() => {
                setIsEditModalOpen(false);
                refresh();
              }}
            >
              <Text style={s.modalCloseText}>✕ ปิด</Text>
            </Pressable>
          </View>
          <ScrollView contentContainerStyle={s.modalBody}>
            <View style={[ui.card, {marginBottom: 20}]}>
              <ProfilePhotos />
            </View>
            <PersonaScreen
              onSaved={p => {
                if (p?.self_profile?.display_name) {
                  onSaved?.(p.self_profile.display_name);
                }
                setIsEditModalOpen(false);
                refresh();
              }}
            />
          </ScrollView>
        </SafeAreaView>
      </Modal>
    </ScrollView>
    {showStories ? (
      <StoriesScreen
        key={userId}
        userId={userId}
        onClose={() => setShowStories(false)}
        onOpenDiscover={() => {
          setShowStories(false);
          onOpenDiscover();
        }}
        onAddSpecs={() => {
          setShowStories(false);
          setTab('profile');
          setTimeout(() => profileScrollRef.current?.scrollTo({y: matchFactsOffset, animated: true}), 120);
        }}
        onOpenBirthSettings={() => {
          setShowStories(false);
          setIsEditModalOpen(true);
        }}
      />
    ) : null}
    </>
  );
}

const s = StyleSheet.create({
  tabBar: {
    flexDirection: 'row',
    gap: 6,
    marginVertical: 12,
  },
  tab: {
    flex: 1,
    paddingVertical: 7,
    borderRadius: 10,
    borderWidth: 1,
    borderColor: colors.border,
    backgroundColor: colors.surface,
    alignItems: 'center',
  },
  tabActive: {
    backgroundColor: colors.primary,
    borderColor: colors.primary,
  },
  tabText: {
    fontSize: 12,
    fontWeight: '600',
    color: colors.inkSecondary,
  },
  tabTextActive: {
    color: colors.white,
  },
  container: {
    padding: 16,
    paddingBottom: 48,
    maxWidth: 720,
    width: '100%',
    alignSelf: 'center',
  },
  center: {
    flex: 1,
    minHeight: 300,
    alignItems: 'center',
    justifyContent: 'center',
  },
  loadingText: {
    marginTop: 12,
    fontSize: 14,
    color: colors.inkSecondary,
  },
  onboardingHeader: {
    marginBottom: 20,
    alignItems: 'center',
  },
  onboardingEyebrow: {
    fontSize: 10,
    letterSpacing: 2,
    fontWeight: '700',
    color: colors.coralText,
    marginBottom: 6,
  },
  onboardingTitle: {
    fontFamily: fontFamilies.serif,
    fontSize: 26,
    fontWeight: '700',
    color: colors.ink,
    textAlign: 'center',
    marginBottom: 8,
  },
  onboardingSubtitle: {
    fontSize: 14,
    lineHeight: 20,
    color: colors.inkSecondary,
    textAlign: 'center',
    maxWidth: 420,
  },
  storiesEntry: {
    padding: 18,
    borderWidth: 1,
    borderColor: colors.line,
    borderRadius: 18,
    backgroundColor: colors.surfaceWarm,
    marginBottom: 16,
    gap: 5,
  },
  storiesEntryEyebrow: {
    fontSize: 10,
    fontWeight: '700',
    letterSpacing: 1.4,
    color: colors.coralText,
  },
  storiesEntryTitle: {
    fontFamily: fontFamilies.serif,
    fontSize: 21,
    lineHeight: 29,
    color: colors.ink,
  },
  storiesEntryNote: {
    fontSize: 13,
    lineHeight: 20,
    color: colors.inkSecondary,
  },
  igCard: {
    backgroundColor: colors.surface,
    borderRadius: 24,
    padding: 20,
    borderWidth: 1,
    borderColor: colors.line,
    marginBottom: 16,
  },
  igHeaderRow: {
    flexDirection: 'row',
    alignItems: 'center',
    gap: 20,
  },
  avatarContainer: {
    position: 'relative',
  },
  avatarImage: {
    width: 84,
    height: 84,
    borderRadius: 42,
    borderWidth: 3,
    borderColor: colors.coralTint,
  },
  avatarFallback: {
    width: 84,
    height: 84,
    borderRadius: 42,
    backgroundColor: colors.coralTint,
    alignItems: 'center',
    justifyContent: 'center',
    borderWidth: 3,
    borderColor: colors.line,
  },
  avatarInitials: {
    fontSize: 28,
    fontWeight: '700',
    color: colors.coralText,
  },
  statusDot: {
    position: 'absolute',
    bottom: 2,
    right: 2,
    width: 16,
    height: 16,
    borderRadius: 8,
    backgroundColor: colors.success,
    borderWidth: 2,
    borderColor: colors.surface,
  },
  statsRow: {
    flex: 1,
    flexDirection: 'row',
    justifyContent: 'space-around',
    alignItems: 'center',
  },
  statCol: {
    alignItems: 'center',
  },
  statNumber: {
    fontSize: 18,
    fontWeight: '700',
    color: colors.ink,
  },
  statLabel: {
    fontSize: 11,
    color: colors.inkSecondary,
    marginTop: 3,
  },
  bioSection: {
    marginTop: 16,
    borderTopWidth: 1,
    borderColor: colors.line,
    paddingTop: 14,
  },
  nameText: {
    fontSize: 20,
    fontWeight: '700',
    color: colors.ink,
  },
  metaText: {
    fontSize: 13,
    color: colors.inkSecondary,
    marginTop: 3,
  },
  bioText: {
    fontSize: 14,
    lineHeight: 22,
    color: colors.ink,
    marginTop: 10,
  },
  partnerBox: {
    marginTop: 12,
    padding: 12,
    borderRadius: 12,
    backgroundColor: colors.surfaceWarm,
    borderWidth: 1,
    borderColor: colors.line,
  },
  partnerBoxLabel: {
    fontSize: 12,
    fontWeight: '700',
    color: colors.coralText,
    marginBottom: 4,
  },
  partnerBoxText: {
    fontSize: 13,
    lineHeight: 20,
    color: colors.ink,
  },
  actionsRow: {
    flexDirection: 'row',
    gap: 8,
    marginTop: 14,
  },
  editBtn: {
    flex: 1,
    backgroundColor: colors.surfaceSubtle,
    borderRadius: 12,
    borderWidth: 1,
    borderColor: colors.lineStrong,
    paddingVertical: 9,
    paddingHorizontal: 8,
    alignItems: 'center',
    justifyContent: 'center',
  },
  editBtnText: {
    fontSize: 12.5,
    fontWeight: '600',
    color: colors.ink,
  },
  discoverBtn: {
    flex: 1,
    backgroundColor: colors.primary,
    borderRadius: 12,
    paddingVertical: 9,
    paddingHorizontal: 8,
    alignItems: 'center',
    justifyContent: 'center',
  },
  discoverBtnText: {
    fontSize: 12.5,
    fontWeight: '700',
    color: colors.white,
  },
  factRow: {flexDirection: 'row', flexWrap: 'wrap', gap: 8, marginBottom: 14},
  factChip: {paddingVertical: 10, paddingHorizontal: 14, borderRadius: 18, backgroundColor: colors.surfaceSubtle},
  birthChartCard: {
    backgroundColor: colors.surfaceWarm,
    borderRadius: 24,
    padding: 20,
    borderWidth: 1,
    borderColor: colors.goldBorder,
    marginBottom: 16,
  },
  birthChartHeader: {
    flexDirection: 'row',
    justifyContent: 'space-between',
    alignItems: 'flex-start',
    gap: 8,
  },
  birthChartEyebrow: {
    fontSize: 10,
    letterSpacing: 1.2,
    fontWeight: '700',
    color: colors.coralText,
    marginBottom: 4,
  },
  birthChartTitle: {
    fontFamily: fontFamilies.serif,
    fontSize: 18,
    fontWeight: '700',
    color: colors.ink,
  },
  privateBadge: {
    backgroundColor: colors.surfaceSubtle,
    paddingHorizontal: 8,
    paddingVertical: 4,
    borderRadius: 10,
    borderWidth: 1,
    borderColor: colors.line,
  },
  privateBadgeText: {
    fontSize: 10,
    color: colors.inkSecondary,
    fontWeight: '600',
  },
  birthChartNotice: {
    fontSize: 12,
    lineHeight: 18,
    color: colors.inkSecondary,
    marginTop: 8,
    marginBottom: 14,
  },
  chartReadingBox: {
    backgroundColor: colors.surface,
    padding: 14,
    borderRadius: 14,
    borderWidth: 1,
    borderColor: colors.line,
  },
  readingHeading: {
    fontSize: 13,
    fontWeight: '700',
    color: colors.coralText,
    marginBottom: 6,
  },
  readingText: {
    fontSize: 13,
    lineHeight: 21,
    color: colors.ink,
  },
  reanalyzeBtn: {
    alignSelf: 'flex-end',
    marginTop: 10,
    paddingVertical: 6,
    paddingHorizontal: 12,
    borderRadius: 12,
    backgroundColor: colors.surfaceSubtle,
  },
  reanalyzeText: {
    fontSize: 12,
    fontWeight: '600',
    color: colors.coralText,
  },
  uploadChartBox: {
    backgroundColor: colors.surface,
    padding: 16,
    borderRadius: 16,
    borderWidth: 1,
    borderColor: colors.line,
  },
  uploadTitle: {
    fontSize: 14,
    fontWeight: '700',
    color: colors.ink,
    marginBottom: 4,
  },
  uploadSubtitle: {
    fontSize: 12,
    lineHeight: 18,
    color: colors.inkSecondary,
    marginBottom: 12,
  },
  dateInput: {
    backgroundColor: colors.surfaceWarm,
    borderWidth: 1,
    borderColor: colors.line,
    borderRadius: 10,
    padding: 10,
    fontSize: 13,
    color: colors.ink,
    marginBottom: 12,
  },
  interpretBtn: {
    backgroundColor: colors.primary,
    paddingVertical: 10,
    borderRadius: 12,
    alignItems: 'center',
    justifyContent: 'center',
  },
  interpretBtnText: {
    fontSize: 13,
    fontWeight: '700',
    color: colors.white,
  },
  chartSuccess: {
    fontSize: 12,
    color: colors.success,
    marginBottom: 8,
  },
  modalContainer: {
    flex: 1,
    backgroundColor: colors.bg,
  },
  modalHeader: {
    flexDirection: 'row',
    alignItems: 'center',
    justifyContent: 'space-between',
    padding: 16,
    borderBottomWidth: 1,
    borderColor: colors.line,
    backgroundColor: colors.surface,
  },
  modalHeaderTitle: {
    fontSize: 17,
    fontWeight: '700',
    color: colors.ink,
  },
  modalCloseBtn: {
    paddingHorizontal: 12,
    paddingVertical: 6,
    borderRadius: 12,
    backgroundColor: colors.surfaceSubtle,
  },
  modalCloseText: {
    fontSize: 13,
    fontWeight: '600',
    color: colors.ink,
  },
  modalBody: {
    padding: 16,
    paddingBottom: 48,
  },
  settingsSection: {
    marginTop: 28,
    borderTopWidth: 1,
    borderTopColor: colors.line,
  },
  logoutRow: {
    flexDirection: 'row',
    alignItems: 'center',
    justifyContent: 'space-between',
    paddingVertical: 12,
  },
  logoutRowText: {
    fontSize: 14,
    fontWeight: '600',
    color: colors.coralText,
  },
  logoutRowArrow: {
    fontSize: 15,
    color: colors.coralText,
  },
});


import React, {useState} from 'react';
import {ActivityIndicator, Pressable, StyleSheet, Text, View} from 'react-native';
import {Interest} from '../lib/api';
import {interestStatusLabel, outgoingInterests} from '../lib/interestHistory';
import {colors, fontFamilies, ui} from '../lib/theme';

type Props = {interests: Interest[]; userId: string; language: 'en' | 'th'; loading: boolean; error: string; onRefresh: () => void};
const PAGE_SIZE = 5;
export function interestTime(value: string | undefined, language: 'en' | 'th') {
  if (!value || Number.isNaN(Date.parse(value))) return language === 'th' ? 'ไม่มีข้อมูลเวลา' : 'Time unavailable';
  return new Date(value).toLocaleString(language === 'th' ? 'th-TH' : 'en-GB', {day: 'numeric', month: 'short', year: 'numeric', hour: '2-digit', minute: '2-digit'});
}

export default function InterestActivity({interests, userId, language, loading, error, onRefresh}: Props) {
  const [filter, setFilter] = useState('pending');
  const [page, setPage] = useState(0);
  const th = language === 'th';
  const sent = outgoingInterests(interests, userId);
  const filtered = sent.filter(item => filter === 'all' || item.status === filter);
  const lastPage = Math.max(0, Math.ceil(filtered.length / PAGE_SIZE) - 1);
  const currentPage = Math.min(page, lastPage);
  const filters = [
    {id: 'pending', label: th ? 'รอตอบรับ' : 'Awaiting reply'},
    {id: 'accepted', label: th ? 'ตอบรับแล้ว' : 'Connected'},
    {id: 'rejected', label: th ? 'ปฏิเสธแล้ว' : 'Declined'},
    {id: 'all', label: th ? 'ทั้งหมด' : 'All'},
  ];
  return <View style={s.section} testID="sent-interest-history">
    <View style={s.header}>
      <View style={{flex: 1}}>
        <Text style={s.eyebrow}>{th ? 'ความสนใจที่คุณส่งไป' : 'PEOPLE YOU NOTICED'}</Text>
        <Text style={s.title}>{th ? 'ใครกำลังรอตอบกลับ?' : 'Keep track of your invitations.'}</Text>
      </View>
      <Pressable accessibilityRole="button" accessibilityLabel={th ? 'รีเฟรชสถานะความสนใจ' : 'Refresh interest status'} onPress={onRefresh} style={s.refresh}>
        <Text style={s.link}>{th ? 'รีเฟรช ↻' : 'Refresh ↻'}</Text>
      </Pressable>
    </View>
    <Text style={s.note}>{th ? 'สถานะจริงจากระบบ แยกจากรายชื่อที่ระบบเคยแนะนำ' : 'Live interest status, separate from people who were simply recommended.'}</Text>
    <View style={s.filters}>
      {filters.map(item => <Pressable key={item.id} accessibilityRole="button" accessibilityState={{selected: filter === item.id}}
        onPress={() => {setFilter(item.id); setPage(0);}} style={[s.filter, filter === item.id && s.activeFilter]}>
        <Text style={[s.filterText, filter === item.id && s.activeText]}>{item.label} ({loading || error ? '—' : sent.filter(interest => item.id === 'all' || interest.status === item.id).length})</Text>
      </Pressable>)}
    </View>
    {loading ? <ActivityIndicator accessibilityLabel={th ? 'กำลังโหลดสถานะ' : 'Loading interest status'} color={colors.coralText} style={{padding: 20}} />
      : error ? <Text accessibilityRole="alert" style={ui.error}>{error}</Text>
      : <>
        {!filtered.length && <Text style={s.empty}>{th ? 'ไม่มีรายการในหมวดนี้' : 'No invitations in this category yet.'}</Text>}
        {filtered.slice(currentPage * PAGE_SIZE, (currentPage + 1) * PAGE_SIZE).map(interest => {
          const profile = interest.recipient_profile;
          const name = profile?.display_name || (th ? 'ไม่พบข้อมูลโปรไฟล์' : 'Profile unavailable');
          return <View key={interest.id} testID={`sent-interest-${interest.recipient_id}`} style={s.row}>
            <View style={s.avatar}><Text style={s.initial}>{Array.from(name)[0]?.toUpperCase()}</Text></View>
            <View style={{flex: 1, minWidth: 0}}>
              <Text style={s.name}>{name}</Text>
              <Text style={[s.status, interest.status === 'accepted' && s.connected]}>{interestStatusLabel(interest.status, true, language)}</Text>
              <Text style={s.time}>{th ? 'ส่งเมื่อ ' : 'Sent '}{interestTime(interest.created_at, language)}</Text>
              {interest.responded_at && <Text style={s.time}>{th ? 'ตอบเมื่อ ' : 'Answered '}{interestTime(interest.responded_at, language)}</Text>}
              {interest.status === 'pending' && <Text style={s.time}>{th ? 'ยังไม่ตอบกลับ · เริ่มแชตได้เมื่อเขาตอบรับ' : 'No reply yet. Chat unlocks after they accept.'}</Text>}
            </View>
          </View>;
        })}
        {lastPage > 0 && <View style={s.pagination}>
          <Pressable accessibilityRole="button" disabled={currentPage === 0} onPress={() => setPage(currentPage - 1)} style={s.refresh}><Text style={s.link}>← {th ? 'ก่อนหน้า' : 'Previous'}</Text></Pressable>
          <Text style={s.note}>{currentPage + 1} / {lastPage + 1}</Text>
          <Pressable accessibilityRole="button" disabled={currentPage === lastPage} onPress={() => setPage(currentPage + 1)} style={s.refresh}><Text style={s.link}>{th ? 'ถัดไป' : 'Next'} →</Text></Pressable>
        </View>}
      </>}
  </View>;
}
const s = StyleSheet.create({
  section: {backgroundColor: colors.surface, borderRadius: 22, borderWidth: 1, borderColor: colors.line, padding: 18, marginBottom: 18},
  header: {flexDirection: 'row', alignItems: 'center', gap: 10},
  eyebrow: {fontSize: 10, fontWeight: '700', letterSpacing: 1.2, color: colors.coralText},
  title: {fontSize: 24, lineHeight: 30, fontFamily: fontFamilies.serif, color: colors.ink, marginTop: 6},
  note: {fontSize: 12, lineHeight: 19, color: colors.inkSecondary, marginTop: 8},
  filters: {flexDirection: 'row', flexWrap: 'wrap', gap: 6, marginVertical: 16},
  filter: {paddingHorizontal: 12, paddingVertical: 10, borderRadius: 20, backgroundColor: colors.surfaceSubtle},
  activeFilter: {backgroundColor: colors.primary},
  filterText: {fontSize: 12, color: colors.inkSecondary},
  activeText: {color: colors.white},
  row: {flexDirection: 'row', gap: 12, paddingVertical: 14, borderTopWidth: 1, borderColor: colors.lineSoft},
  avatar: {width: 42, height: 42, borderRadius: 21, backgroundColor: colors.coralTint, alignItems: 'center', justifyContent: 'center'},
  initial: {fontSize: 20, color: colors.coralText},
  name: {fontSize: 16, fontWeight: '600', color: colors.ink},
  status: {fontSize: 12, fontWeight: '600', color: colors.coralText, marginTop: 5},
  connected: {color: colors.success},
  time: {fontSize: 11, lineHeight: 18, color: colors.inkSecondary, marginTop: 3},
  empty: {fontSize: 13, color: colors.inkSecondary, paddingVertical: 18},
  refresh: {padding: 10, minHeight: 44, justifyContent: 'center'},
  link: {fontSize: 12, color: colors.coralText},
  pagination: {flexDirection: 'row', justifyContent: 'space-between', alignItems: 'center'},
});

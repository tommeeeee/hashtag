import type {Interest} from './api';

export function interestStatusLabel(status: string, outgoing: boolean, language: 'en' | 'th') {
  if (status === 'pending') return language === 'th'
    ? (outgoing ? 'ส่งความสนใจแล้ว · รอตอบรับ' : 'เขาสนใจคุณ · รอคุณตอบรับ')
    : (outgoing ? 'Noticed · Awaiting reply' : 'Noticed you · Your reply needed');
  if (status === 'accepted') return language === 'th' ? 'ตอบรับแล้ว · เชื่อมต่อแล้ว' : 'Accepted · Connected';
  if (status === 'rejected') return language === 'th' ? 'ปฏิเสธแล้ว' : 'Declined';
  return language === 'th' ? 'ไม่ทราบสถานะ' : 'Status unavailable';
}

export function outgoingInterests(interests: Interest[], userId: string) {
  return interests.filter(item => item.sender_id === userId).sort((a, b) =>
    (Date.parse(b.created_at || '') || 0) - (Date.parse(a.created_at || '') || 0));
}

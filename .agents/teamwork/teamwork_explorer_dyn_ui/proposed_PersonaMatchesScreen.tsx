import React, {useCallback, useEffect, useState} from 'react';
import {ActivityIndicator, Pressable, StyleSheet, Text, View} from 'react-native';
import {api} from '../lib/api';
import {attributeLabel, errorText, isMissingPersona, PersonaMatch, PersonaMatchResponse, personaApi, percentage, ScoreComponent} from '../lib/persona';
import {colors, ui} from '../lib/theme';

type Props = {userId: string; onEdit: () => void};

export default function PersonaMatchesScreen({userId, onEdit}: Props) {
  const [response, setResponse] = useState<PersonaMatchResponse | null>(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState('');
  const [missing, setMissing] = useState(false);
  const [showMethod, setShowMethod] = useState(false);
  const [reload, setReload] = useState(0);

  useEffect(() => {
    let active = true;
    setLoading(true); setError(''); setMissing(false); setResponse(null);
    personaApi.matches().then(result => {if (active) setResponse(result);})
      .catch(e => {if (active) {setError(errorText(e)); setMissing(isMissingPersona(e));}})
      .finally(() => {if (active) setLoading(false);});
    return () => {active = false;};
  }, [userId, reload]);
  const refresh = useCallback(() => setReload(value => value + 1), []);

  return <View style={s.wrap}>
    <View style={s.header}><View style={s.headerText}><Text style={s.eyebrow}>SOMEONE WHO RELATES</Text><Text style={s.heading}>เรื่องราวที่อาจเข้ากับคุณ</Text><Text style={ui.subtitle}>เราดูทั้งสิ่งที่คุณมองหา และสิ่งที่อีกฝ่ายให้ความสำคัญ</Text></View><Pressable accessibilityRole="button" accessibilityLabel="Edit your stories" style={s.secondary} onPress={onEdit}><Text style={s.secondaryText}>แก้เรื่องราวของฉัน</Text></Pressable></View>
    {!!response && <View style={s.methodCard}>
      <Text style={s.methodTitle}>{response.score_label || 'คะแนนความสอดคล้องจากสิ่งที่เล่า'}</Text><Text style={s.methodText}>เปอร์เซ็นต์นี้แสดงความสอดคล้องของข้อมูลที่ทั้งคู่เล่าไว้ ไม่ใช่โอกาสสำเร็จของความสัมพันธ์</Text>
      <Pressable accessibilityRole="button" accessibilityLabel="How matching scores work" accessibilityState={{expanded: showMethod}} style={s.methodToggle} onPress={() => setShowMethod(value => !value)}><Text style={s.methodLink}>{showMethod ? 'ซ่อนวิธีอ่านคะแนน −' : 'อ่านคะแนนและเกณฑ์อย่างไร +'}</Text></Pressable>
      {showMethod && <View style={s.methodDetails}><Text style={s.methodText}>• กลุ่มที่สอดคล้องมาก: ตั้งแต่ {response.thresholds.primary}%</Text><Text style={s.methodText}>• คุณอาจชอบด้วย: ตั้งแต่ {response.thresholds.also_like}% ถึงต่ำกว่า {response.thresholds.primary}%</Text><Text style={s.methodText}>• ทุกกลุ่มต้องผ่านเงื่อนไข “ต้องตรง” ของทั้งสองฝ่าย ข้อมูลที่ยังไม่ทราบจะไม่ถูกนับว่าผ่าน</Text><Text style={s.methodText}>• คะแนนรวมคำนึงถึงทั้งสองทิศทาง ถ้าด้านหนึ่งต่ำ คะแนนรวมก็จะลดลง ความครอบคลุมบอกว่ามีข้อมูลประกอบการเทียบมากแค่ไหน</Text></View>}
    </View>}
    {loading && <View style={ui.card}><ActivityIndicator accessibilityLabel="Finding people who relate" color={colors.primary}/><Text accessibilityLiveRegion="polite" style={s.loading}>กำลังค้นหาเรื่องราวที่สอดคล้อง และเทียบความต้องการของทั้งสองฝ่าย…</Text></View>}
    {!!error && <View style={ui.card}><Text accessibilityRole="alert" style={ui.error}>{error}</Text><Pressable accessibilityRole="button" accessibilityLabel={missing ? 'Tell your stories' : 'Retry finding matches'} style={ui.button} onPress={missing ? onEdit : refresh}><Text style={ui.buttonText}>{missing ? 'เริ่มเล่าเรื่องของคุณ →' : 'ลองค้นหาอีกครั้ง'}</Text></Pressable></View>}
    {!!response && <>
      <View style={s.sectionHeading}><View><Text style={s.sectionTitle}>สอดคล้องกับคุณ</Text><Text style={s.sectionHint}>ตั้งแต่ {response.thresholds.primary}% · ผ่านเงื่อนไขจำเป็นทั้งคู่</Text></View><Text style={s.count}>{response.matches.length} คน</Text></View>
      {!response.matches.length && <View style={ui.card}><Text style={s.emptyTitle}>ยังไม่เจอคนที่ถึงเกณฑ์นี้</Text><Text style={s.methodText}>เราไม่ลดเงื่อนไขจำเป็นแทนคุณ ลองกลับมาใหม่เมื่อมีเรื่องราวเพิ่มเติม หรือปรับสิ่งที่คุณให้ความสำคัญด้วยตัวเอง</Text></View>}
      {response.matches.map(match => <MatchCard key={match.profile.id} match={match}/>)}
      <View style={[s.sectionHeading, s.alsoHeading]}><View style={s.headerText}><Text style={s.sectionTitle}>คุณอาจชอบคนนี้ด้วย</Text><Text style={s.sectionHint}>ตั้งแต่ {response.thresholds.also_like}% · มีบางอย่างที่ relate แม้คะแนนรวมจะน้อยกว่า</Text></View><Text style={s.count}>{response.also_like.length} คน</Text></View>
      <Text style={s.alsoNote}>เปิดพื้นที่ให้ความต่าง โดยยังรักษาเงื่อนไข “ต้องตรง” ของคุณและอีกฝ่าย</Text>
      {!response.also_like.length && <View style={[ui.card, s.alsoEmpty]}><Text style={s.methodText}>ยังไม่มีคนในช่วงคะแนนนี้ เราจะแสดงที่นี่เมื่อมีคนที่ผ่านเงื่อนไขและมีจุดเชื่อมโยงกับคุณ</Text></View>}
      {response.also_like.map(match => <MatchCard key={match.profile.id} match={match} alsoLike/>)}
      <View style={s.footer}><Text style={s.footnote}>{Number.isFinite(response.pool_size) ? `ค้นหาจาก ${response.pool_size} เรื่องราว · ` : ''}คะแนนเปลี่ยนได้เมื่อคุณหรืออีกฝ่ายแก้เรื่องราว</Text><Pressable accessibilityRole="button" accessibilityLabel="Refresh matches" style={s.secondary} onPress={refresh}><Text style={s.secondaryText}>ค้นหาอีกครั้ง ↻</Text></Pressable></View>
    </>}
  </View>;
}

function MatchCard({match, alsoLike = false}: {match: PersonaMatch; alsoLike?: boolean}) {
  const [expanded, setExpanded] = useState(false);
  const [sending, setSending] = useState(false);
  const [sent, setSent] = useState(false);
  const [error, setError] = useState('');
  const profile = match.profile;
  const name = profile.display_name || 'ใครสักคนที่มีเรื่องราวน่าสนใจ';
  const coverage = percentage(match.coverage * 100);
  const facts = [profile.occupation, profile.education, profile.country].filter(Boolean).join(' · ');
  async function sendInterest() {
    setSending(true); setError('');
    try {
      await api('/v1/interests', 'POST', {recipient_id: profile.id});
      setSent(true);
    } catch (e) {setError(errorText(e));}
    finally {setSending(false);}
  }
  return <View testID={`persona-match-${profile.id}`} style={[ui.card, alsoLike && s.alsoCard]}>
    <View style={s.cardHeader}><View style={s.identity}><View style={[s.avatar, alsoLike && s.alsoAvatar]}><Text style={s.avatarLetter}>{Array.from(name)[0]?.toUpperCase() || '✦'}</Text></View><View style={s.identityText}><Text style={s.name}>{name}</Text>{!!facts && <Text style={s.profileFacts}>{facts}</Text>}</View></View><View style={s.scoreBadge}><Text accessibilityLabel={`Match score ${percentage(match.match_percent)}`} style={s.score}>{percentage(match.match_percent)}</Text><Text style={s.scoreCaption}>ความสอดคล้อง</Text></View></View>
    <Text style={s.reason}>{match.reason}</Text>
    {!!profile.traits?.length && <View style={s.tags}>{profile.traits.slice(0, 8).map((trait, index) => <View key={`${trait}-${index}`} style={s.tag}><Text style={s.tagText}>{trait}</Text></View>)}</View>}
    <View style={s.directions}><View style={s.direction}><Text style={s.directionLabel}>เขาตรงกับที่คุณมองหา</Text><Text style={s.directionValue}>{percentage(match.forward_percent)}</Text></View><View style={s.direction}><Text style={s.directionLabel}>คุณตรงกับที่เขามองหา</Text><Text style={s.directionValue}>{percentage(match.reverse_percent)}</Text></View></View>
    <View style={s.coverage}><Text style={s.coverageText}>ข้อมูลประกอบการเทียบ {coverage}</Text><Pressable accessibilityRole="button" accessibilityLabel={`Why you relate to ${name}`} accessibilityState={{expanded}} style={s.detailsButton} onPress={() => setExpanded(value => !value)}><Text style={s.detailsLink}>{expanded ? 'ซ่อนรายละเอียด −' : 'ดูเหตุผลรายข้อ +'}</Text></Pressable></View>
    {expanded && <View style={s.components}>{match.components?.length ? match.components.map((component, index) => <ComponentRow key={`${component.direction}-${component.attribute}-${index}`} component={component}/>) : <Text style={s.methodText}>ยังไม่มีรายละเอียดเพิ่มเติมในเรื่องราวที่เล่า</Text>}</View>}
    {!!error && <Text accessibilityRole="alert" style={ui.error}>{error}</Text>}
    <Pressable accessibilityRole="button" accessibilityLabel={`Interested in ${name}`} disabled={sending || sent} style={[ui.button, sent && s.sentButton, sending && s.disabled]} onPress={() => void sendInterest()}>{sending ? <ActivityIndicator color={colors.white}/> : <Text style={[ui.buttonText, sent && s.sentText]}>{sent ? 'ส่งความสนใจแล้ว ✓' : 'อยากรู้จักคนนี้ →'}</Text>}</Pressable>
    {sent && <Text accessibilityLiveRegion="polite" style={s.sentNote}>อีกฝ่ายจะได้รับแจ้ง และเริ่มคุยกันได้เมื่อเขาตอบรับ</Text>}
  </View>;
}

function ComponentRow({component}: {component: ScoreComponent}) {
  const status = component.status.toLowerCase();
  const missing = /missing|unknown|insufficient|unavailable/.test(status);
  const conflicting = /conflict|mismatch|fail|not_met/.test(status);
  const isReverse = /reverse|candidate_to|their|them_to|backward/.test(component.direction.toLowerCase());
  const label = missing ? 'ยังไม่มีข้อมูล' : conflicting ? 'ต่างกัน' : /related|partial/.test(status) ? 'มีความเกี่ยวข้อง' : /match|met|pass|exact|satisfied/.test(status) ? 'สอดคล้อง' : component.status;
  return <View style={s.component}><View style={s.componentHeader}><Text style={s.componentLabel}>{attributeLabel(component.attribute)}</Text><Text style={[s.status, missing && s.missing, conflicting && s.conflict]}>{label}</Text></View><Text style={s.componentDirection}>{isReverse ? 'สิ่งที่เขามองหาในตัวคุณ' : 'สิ่งที่คุณมองหาในตัวเขา'}</Text><Text style={s.componentText}>มองหา: {component.desired}</Text><Text style={s.componentText}>ข้อมูลที่เล่า: {component.actual || 'ยังไม่ทราบ'}</Text>{!!component.evidence && <Text style={s.evidence}>“{component.evidence}”</Text>}</View>;
}

const s = StyleSheet.create({
  wrap: {width: '100%', maxWidth: 880, alignSelf: 'center'}, header: {flexDirection: 'row', justifyContent: 'space-between', gap: 14, flexWrap: 'wrap', alignItems: 'flex-start', marginBottom: 6}, headerText: {flexShrink: 1}, eyebrow: {fontSize: 10, letterSpacing: 2, color: colors.gold, fontWeight: '600', marginBottom: 12}, heading: {fontSize: 28, lineHeight: 39, color: colors.ink, fontWeight: '600', letterSpacing: -0.5, marginBottom: 10}, secondary: {paddingHorizontal: 15, paddingVertical: 11, borderWidth: 1, borderColor: colors.lineStrong, borderRadius: 9, alignItems: 'center'}, secondaryText: {fontSize: 12, fontWeight: '500', color: colors.inkSecondary},
  methodCard: {backgroundColor: colors.surfaceWarm, borderWidth: 1, borderColor: colors.line, borderRadius: 13, padding: 18, marginBottom: 25}, methodTitle: {fontSize: 13, lineHeight: 21, fontWeight: '600', color: colors.ink, marginBottom: 5}, methodText: {fontSize: 12, lineHeight: 22, color: colors.inkSecondary}, methodToggle: {paddingVertical: 9, alignSelf: 'flex-start'}, methodLink: {fontSize: 12, color: colors.gold, textDecorationLine: 'underline'}, methodDetails: {paddingTop: 7, gap: 7, borderTopWidth: 1, borderColor: colors.line}, loading: {fontSize: 13, lineHeight: 23, textAlign: 'center', color: colors.muted, marginTop: 16},
  sectionHeading: {flexDirection: 'row', gap: 12, alignItems: 'center', justifyContent: 'space-between', marginBottom: 15}, sectionTitle: {fontSize: 19, lineHeight: 28, fontWeight: '600', color: colors.ink}, sectionHint: {fontSize: 11, lineHeight: 19, color: colors.muted, marginTop: 4, flexShrink: 1}, count: {fontSize: 12, color: colors.muted}, emptyTitle: {fontSize: 15, fontWeight: '500', color: colors.ink, marginBottom: 8}, alsoHeading: {marginTop: 20, marginBottom: 6}, alsoNote: {fontSize: 12, color: colors.muted, lineHeight: 21, marginBottom: 17}, alsoEmpty: {backgroundColor: colors.surfaceWarm}, alsoCard: {borderColor: colors.goldBorder},
  cardHeader: {flexDirection: 'row', gap: 14, justifyContent: 'space-between', alignItems: 'flex-start', flexWrap: 'wrap', marginBottom: 15}, identity: {flexDirection: 'row', gap: 12, alignItems: 'center', flex: 1, minWidth: 160}, identityText: {flex: 1}, avatar: {width: 49, height: 49, borderRadius: 25, backgroundColor: colors.surfaceSubtle, alignItems: 'center', justifyContent: 'center', borderWidth: 1, borderColor: colors.line}, alsoAvatar: {backgroundColor: colors.goldBg, borderColor: colors.goldBorder}, avatarLetter: {fontSize: 21, fontWeight: '500', color: colors.gold}, name: {fontSize: 19, fontWeight: '600', color: colors.ink, lineHeight: 27}, profileFacts: {fontSize: 11, lineHeight: 19, color: colors.muted, marginTop: 3}, scoreBadge: {alignItems: 'flex-end'}, score: {fontSize: 31, fontWeight: '500', color: colors.gold, letterSpacing: -1}, scoreCaption: {fontSize: 9, color: colors.muted, marginTop: 2}, reason: {fontSize: 14, lineHeight: 24, color: colors.inkSecondary, marginBottom: 14}, tags: {flexDirection: 'row', flexWrap: 'wrap', gap: 6, marginBottom: 18}, tag: {borderRadius: 20, paddingHorizontal: 11, paddingVertical: 6, backgroundColor: colors.surfaceSubtle}, tagText: {fontSize: 11, color: colors.inkSecondary},
  directions: {flexDirection: 'row', gap: 12, borderTopWidth: 1, borderColor: colors.lineSoft, paddingTop: 15}, direction: {flex: 1, gap: 5}, directionLabel: {fontSize: 10, lineHeight: 18, color: colors.muted}, directionValue: {fontSize: 16, fontWeight: '500', color: colors.ink}, coverage: {marginTop: 11, flexDirection: 'row', gap: 8, justifyContent: 'space-between', alignItems: 'center', flexWrap: 'wrap'}, coverageText: {fontSize: 10, color: colors.muted}, detailsButton: {paddingVertical: 9}, detailsLink: {fontSize: 11, color: colors.gold, textDecorationLine: 'underline'}, components: {marginTop: 9, borderTopWidth: 1, borderColor: colors.line}, component: {paddingVertical: 13, borderBottomWidth: 1, borderColor: colors.lineSoft}, componentHeader: {flexDirection: 'row', gap: 9, justifyContent: 'space-between'}, componentLabel: {fontSize: 12, fontWeight: '600', color: colors.ink}, status: {fontSize: 10, color: colors.success, flexShrink: 1}, missing: {color: colors.muted}, conflict: {color: colors.gold}, componentDirection: {fontSize: 10, color: colors.muted, marginTop: 3, marginBottom: 5}, componentText: {fontSize: 12, lineHeight: 21, color: colors.inkSecondary}, evidence: {fontSize: 11, lineHeight: 19, color: colors.muted, fontStyle: 'italic', marginTop: 5}, sentButton: {backgroundColor: colors.surfaceSubtle, borderWidth: 1, borderColor: colors.line}, sentText: {color: colors.inkSecondary}, sentNote: {fontSize: 11, color: colors.muted, textAlign: 'center', marginTop: 9, lineHeight: 19}, disabled: {opacity: 0.55},
  footer: {paddingVertical: 10, gap: 15, alignItems: 'center'}, footnote: {fontSize: 10, lineHeight: 18, color: colors.muted, textAlign: 'center'},
});

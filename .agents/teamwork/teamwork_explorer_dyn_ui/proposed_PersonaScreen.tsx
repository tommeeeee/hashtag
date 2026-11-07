import React, {useEffect, useState} from 'react';
import {ActivityIndicator, Pressable, StyleSheet, Text, TextInput, View} from 'react-native';
import {colors, ui} from '../lib/theme';
import {
  DiscoveredAttribute,
  errorText,
  extractPartnerAttributes,
  extractSelfAttributes,
  getFilterBadgeConfig,
  groupAttributesByDimension,
  isMissingPersona,
  Persona,
  PersonaDraft,
  personaApi,
} from '../lib/persona';

type Props = {onSaved: () => void};
const MAX_LENGTH = 6000;

export default function PersonaScreen({onSaved}: Props) {
  const [selfPrompt, setSelfPrompt] = useState('');
  const [partnerPrompt, setPartnerPrompt] = useState('');
  const [step, setStep] = useState(0);
  const [adult, setAdult] = useState(false);
  const [draft, setDraft] = useState<PersonaDraft | null>(null);
  const [savedPersona, setSavedPersona] = useState<Persona | null>(null);
  const [loading, setLoading] = useState(true);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState('');
  const [loadError, setLoadError] = useState(false);
  const [reload, setReload] = useState(0);

  useEffect(() => {
    let active = true;
    setLoading(true); setLoadError(false);
    personaApi.get().then(result => {
      if (!active) return;
      setSelfPrompt(result.self_prompt || '');
      setPartnerPrompt(result.partner_prompt || '');
      setSavedPersona(result.persona); setAdult(true); setStep(2);
    }).catch(e => {
      if (active && !isMissingPersona(e)) {setError(errorText(e)); setLoadError(true);}
    }).finally(() => {if (active) setLoading(false);});
    return () => {active = false;};
  }, [reload]);

  function edit(next: number) {setDraft(null); setSavedPersona(null); setError(''); setStep(next);}
  function next() {
    setError('');
    if (!selfPrompt.trim()) {setError('เล่าเกี่ยวกับตัวคุณสักนิดก่อนนะ'); return;}
    setStep(1);
  }
  async function extract() {
    setError('');
    if (!selfPrompt.trim() || !partnerPrompt.trim()) {setError('เล่าทั้งตัวคุณและคนที่อยากเจอก่อนนะ'); return;}
    if (!adult) {setError('โปรดยืนยันว่าคุณมีอายุ 18 ปีขึ้นไป'); return;}
    setBusy(true);
    try {
      const result = await personaApi.extract(selfPrompt.trim(), partnerPrompt.trim());
      setDraft(result); setSavedPersona(null); setStep(2);
    } catch (e) {setError(errorText(e));}
    finally {setBusy(false);}
  }
  async function confirm() {
    if (!draft) {if (savedPersona) onSaved(); return;}
    setBusy(true); setError('');
    try {await personaApi.confirm(draft.draft_id); onSaved();}
    catch (e) {setError(errorText(e));}
    finally {setBusy(false);}
  }

  if (loading) return <View style={ui.card}><ActivityIndicator accessibilityLabel="Loading your story" color={colors.primary}/><Text style={s.loading}>กำลังเปิดเรื่องราวของคุณ…</Text></View>;
  if (loadError) return <View style={ui.card}><Text accessibilityRole="alert" style={ui.error}>{error}</Text><Pressable accessibilityRole="button" accessibilityLabel="Retry loading persona" style={ui.button} onPress={() => {setError(''); setReload(value => value + 1);}}><Text style={ui.buttonText}>ลองอีกครั้ง</Text></Pressable></View>;
  const persona = draft?.persona || savedPersona;

  return <View style={s.wrap}>
    <View style={s.intro}><Text style={s.eyebrow}>YOUR STORY, IN YOUR WORDS</Text><Text style={s.heading}>ไม่ต้องกรอกเป็นข้อ ๆ{ '\n' }แค่เล่าให้เราฟัง</Text><Text style={ui.subtitle}>สองเรื่องสั้น ๆ ก็เริ่มได้: คุณเป็นคนแบบไหน และอยากเจอคนแบบไหน</Text></View>
    <View style={s.steps} accessibilityLabel={`Step ${step + 1} of 3`}>
      {['เรื่องของคุณ', 'คนที่อยากเจอ', 'เช็กความเข้าใจ'].map((title, index) => <View key={title} style={[s.step, step === index && s.stepActive]}><Text style={[s.stepNumber, step === index && s.stepNumberActive]}>{String(index + 1).padStart(2, '0')}</Text><Text style={[s.stepText, step === index && s.stepTextActive]}>{title}</Text></View>)}
    </View>
    {!!error && <Text accessibilityRole="alert" style={ui.error}>{error}</Text>}
    {step === 0 && <View style={ui.card}>
      <Text style={s.cardEyebrow}>01 / ABOUT YOU</Text><Text style={ui.title}>โลกของคุณเป็นแบบไหน?</Text><Text style={ui.subtitle}>เล่าได้หมดเลย ตั้งแต่ชีวิตประจำวัน สิ่งที่เรียน งานที่ทำ แมวที่เลี้ยง ไปจนถึง MBTI ที่คุณรู้จักตัวเอง ไม่ต้องตอบให้ครบทุกเรื่อง</Text>
      <TextInput accessibilityLabel="About you" testID="self-prompt" multiline textAlignVertical="top" maxLength={MAX_LENGTH} placeholder="เช่น เราชื่อมะลิ อายุ 28 อยู่ไทย จบสถาปัตย์ เป็นคนเงียบ ๆ เลี้ยงแมวสองตัว ชอบวาดรูป เดินป่า แล้วก็ทำกาแฟให้เพื่อน ๆ…" placeholderTextColor={colors.muted} value={selfPrompt} onChangeText={value => {setSelfPrompt(value); setDraft(null);}} style={[ui.input, s.textarea]}/>
      <Text style={s.counter}>{selfPrompt.length.toLocaleString()} / {MAX_LENGTH.toLocaleString()}</Text>
      <Pressable accessibilityRole="button" accessibilityLabel="Continue to ideal person" style={ui.button} onPress={next}><Text style={ui.buttonText}>ต่อไป: คนที่อยากเจอ →</Text></Pressable>
    </View>}
    {step === 1 && <View style={ui.card}>
      <Text style={s.cardEyebrow}>02 / YOUR IDEAL PERSON</Text><Text style={ui.title}>ใครสักคนที่อยากมีในชีวิต</Text><Text style={ui.subtitle}>อะไรที่คุณชอบ อะไรสำคัญจริง ๆ และอะไรที่รับไม่ได้ บอกเป็นภาษาของคุณได้เลย ถ้าเป็นเงื่อนไขที่ต้องมี ลองบอกให้ชัดว่า “ต้อง” หรือ “ไม่เอา”</Text>
      <TextInput accessibilityLabel="Your ideal person" testID="partner-prompt" editable={!busy} multiline textAlignVertical="top" maxLength={MAX_LENGTH} placeholder="อยากเจอผู้ชายอายุ 27–35 ในไทย ใจเย็น รักสัตว์ ชอบทำกิจกรรมนอกบ้านเหมือนกัน ไม่จำเป็นต้องวาดรูปเป็น แต่ต้องไม่สูบบุหรี่…" placeholderTextColor={colors.muted} value={partnerPrompt} onChangeText={value => {setPartnerPrompt(value); setDraft(null);}} style={[ui.input, s.textarea]}/>
      <Text style={s.counter}>{partnerPrompt.length.toLocaleString()} / {MAX_LENGTH.toLocaleString()}</Text>
      <Pressable accessibilityRole="checkbox" accessibilityLabel="I am 18 or older" accessibilityState={{checked: adult}} disabled={busy} onPress={() => setAdult(value => !value)} style={s.consent}><View style={[s.checkbox, adult && s.checked]}><Text style={s.tick}>{adult ? '✓' : ''}</Text></View><Text style={s.consentText}>ฉันมีอายุ 18 ปีขึ้นไป และต้องการใช้เรื่องราวนี้เพื่อค้นหาคนที่ใช่</Text></Pressable>
      <Text style={s.note}>เราจะแยกสิ่งที่คุณบอกเกี่ยวกับตัวเองออกจากสเปกที่มองหา แล้วให้คุณตรวจความเข้าใจก่อนบันทึก</Text>
      <Pressable accessibilityRole="button" accessibilityLabel="Understand me" disabled={busy} style={[ui.button, busy && s.disabled]} onPress={() => void extract()}>{busy ? <ActivityIndicator color={colors.white}/> : <Text style={ui.buttonText}>ทำความเข้าใจเรื่องราวของฉัน ✦</Text>}</Pressable>
      {busy && <Text accessibilityLiveRegion="polite" style={s.loading}>กำลังอ่านทั้งสองเรื่อง และแยกสิ่งที่คุณบอกไว้…</Text>}
      <Pressable accessibilityRole="button" accessibilityLabel="Back to about you" disabled={busy} style={s.linkButton} onPress={() => setStep(0)}><Text style={s.link}>← กลับไปเรื่องของคุณ</Text></Pressable>
    </View>}
    {step === 2 && persona && <View>
      <View style={s.reviewHeader}>
        <Text style={ui.title}>เราเข้าใจคุณแบบนี้</Text>
        <Text style={ui.subtitle}>สิ่งที่เราสกัดได้จากเรื่องราวของคุณ ตรวจสอบว่าความหมายตรงกับที่ตั้งใจไหม ถ้ายังไม่ใช่ กลับไปแก้เรื่องราวแล้วให้เราอ่านใหม่ได้</Text>
      </View>
      <View style={ui.card}>
        <Text style={s.cardEyebrow}>ตัวคุณ · สิ่งที่เล่าไว้</Text>
        <DiscoveredAttributesSection
          attributes={extractSelfAttributes(persona.self_profile)}
          showFilterBadge={false}
          emptyText="ยังไม่พบรายละเอียดที่สกัดได้จากเรื่องราวของคุณ ลองเล่าเพิ่มเติมเกี่ยวกับตัวคุณ เช่น สิ่งที่เรียน งานที่ทำ หรือไลฟ์สไตล์"
        />
        <Pressable accessibilityRole="button" accessibilityLabel="Edit about you" style={s.linkButton} onPress={() => edit(0)}><Text style={s.link}>แก้เรื่องของคุณ</Text></Pressable>
      </View>
      <View style={ui.card}>
        <Text style={s.cardEyebrow}>คนที่อยากเจอ · สิ่งที่ให้ความสำคัญ</Text>
        <DiscoveredAttributesSection
          attributes={extractPartnerAttributes(persona.partner_preferences)}
          showFilterBadge={true}
          emptyText="ยังไม่มีเงื่อนไขที่ยืนยันได้จากเรื่องราวนี้ คุณเพิ่มรายละเอียดเกี่ยวกับคนที่อยากเจอได้"
        />
        <Pressable accessibilityRole="button" accessibilityLabel="Edit ideal person" style={s.linkButton} onPress={() => edit(1)}><Text style={s.link}>แก้เรื่องคนที่อยากเจอ</Text></Pressable>
      </View>
      {!!persona.follow_up_questions?.length && <View style={[ui.card, s.followup]}><Text style={s.itemTitle}>ถ้าอยากให้รู้จักคุณอีกนิด</Text><Text style={s.note}>ไม่จำเป็นต้องตอบตอนนี้ เพิ่มคำตอบลงในเรื่องราวเมื่อพร้อมได้เลย</Text>{persona.follow_up_questions.slice(0, 2).map((question, index) => <Text key={index} style={s.question}>↳ {question}</Text>)}</View>}
      <Text style={s.note}>เราแสดงเฉพาะสิ่งที่คุณเล่าไว้ในเรื่องราว และไม่คาดเดาข้อมูลที่คุณไม่ได้บอก</Text>
      <Pressable accessibilityRole="button" accessibilityLabel="Confirm and find matches" disabled={busy} style={[ui.button, busy && s.disabled]} onPress={() => void confirm()}>{busy ? <ActivityIndicator color={colors.white}/> : <Text style={ui.buttonText}>{draft ? 'ยืนยันความเข้าใจ แล้วค้นหาคนที่ใช่ →' : 'ค้นหาจากเรื่องราวนี้ →'}</Text>}</Pressable>
    </View>}
  </View>;
}

function DiscoveredAttributesSection({
  attributes,
  showFilterBadge = false,
  emptyText,
}: {
  attributes: DiscoveredAttribute[];
  showFilterBadge?: boolean;
  emptyText: string;
}) {
  if (!attributes || attributes.length === 0) {
    return <View style={s.emptyBox}><Text style={s.emptyNote}>{emptyText}</Text></View>;
  }

  const groups = groupAttributesByDimension(attributes);

  return (
    <View style={s.attributeGroups}>
      {groups.map(group => (
        <View key={group.dimension} style={s.dimGroup}>
          <View style={s.dimHeader}>
            <Text style={s.dimIcon}>{group.icon}</Text>
            <Text style={s.dimTitle}>{group.label}</Text>
            <View style={s.dimCountBadge}>
              <Text style={s.dimCountText}>{group.items.length}</Text>
            </View>
          </View>
          <View style={s.dimCardsList}>
            {group.items.map((attr, idx) => (
              <DiscoveredCard
                key={`${attr.dimension}-${attr.label}-${idx}`}
                attribute={attr}
                showFilterBadge={showFilterBadge}
              />
            ))}
          </View>
        </View>
      ))}
    </View>
  );
}

function DiscoveredCard({
  attribute,
  showFilterBadge = false,
}: {
  attribute: DiscoveredAttribute;
  showFilterBadge?: boolean;
}) {
  const filterCfg = getFilterBadgeConfig(attribute.filter_type);
  const confidencePercent = Math.round(
    Math.max(0, Math.min(1, attribute.confidence || 0.9)) * 100
  );

  return (
    <View style={s.attrCard}>
      <View style={s.attrTopRow}>
        <View style={s.attrLabelCol}>
          <Text style={s.attrLabel}>{attribute.label}</Text>
          <Text style={s.attrValue}>{attribute.value}</Text>
        </View>
        <View style={s.attrBadges}>
          {showFilterBadge && (
            <View
              style={[
                s.filterBadge,
                {backgroundColor: filterCfg.bgColor, borderColor: filterCfg.borderColor},
              ]}
            >
              <Text style={[s.filterBadgeText, {color: filterCfg.textColor}]}>
                {filterCfg.shortLabel}
              </Text>
            </View>
          )}
          {confidencePercent > 0 && (
            <View style={s.confidencePill}>
              <Text style={s.confidenceText}>มั่นใจ {confidencePercent}%</Text>
            </View>
          )}
        </View>
      </View>

      {!!attribute.evidence && (
        <View style={s.evidenceRow}>
          <Text style={s.evidenceQuote}>“{attribute.evidence}”</Text>
        </View>
      )}

      {!!attribute.ontology_path && (
        <View style={s.metaRow}>
          <Text style={s.ontologyText}>🏷 {attribute.ontology_path}</Text>
        </View>
      )}
    </View>
  );
}

const s = StyleSheet.create({
  wrap: {width: '100%', maxWidth: 820, alignSelf: 'center'}, intro: {marginBottom: 12},
  eyebrow: {fontSize: 10, fontWeight: '600', color: colors.gold, letterSpacing: 2, marginBottom: 12},
  heading: {fontSize: 32, lineHeight: 43, color: colors.ink, fontWeight: '600', letterSpacing: -0.8, marginBottom: 12},
  steps: {flexDirection: 'row', gap: 8, marginBottom: 22, flexWrap: 'wrap'},
  step: {flexDirection: 'row', alignItems: 'center', gap: 7, borderBottomWidth: 2, borderColor: colors.line, paddingVertical: 10, paddingRight: 10},
  stepActive: {borderColor: colors.gold}, stepNumber: {fontSize: 10, color: colors.muted}, stepNumberActive: {color: colors.gold}, stepText: {fontSize: 11, color: colors.muted}, stepTextActive: {color: colors.ink, fontWeight: '600'},
  cardEyebrow: {fontSize: 10, letterSpacing: 1.3, fontWeight: '600', color: colors.gold, marginBottom: 14},
  textarea: {minHeight: 210, fontSize: 16, lineHeight: 27, padding: 16}, counter: {fontSize: 10, color: colors.muted, textAlign: 'right', marginTop: 8},
  consent: {flexDirection: 'row', gap: 12, alignItems: 'flex-start', marginTop: 22}, checkbox: {width: 23, height: 23, borderWidth: 1, borderColor: colors.lineStrong, borderRadius: 5, alignItems: 'center', justifyContent: 'center'}, checked: {backgroundColor: colors.primary, borderColor: colors.primary}, tick: {fontSize: 15, color: colors.white}, consentText: {flex: 1, fontSize: 13, lineHeight: 22, color: colors.inkSecondary},
  note: {fontSize: 12, lineHeight: 21, color: colors.muted, marginTop: 12}, linkButton: {paddingVertical: 14, alignItems: 'center'}, link: {fontSize: 13, color: colors.inkSecondary, textDecorationLine: 'underline'}, disabled: {opacity: 0.55}, loading: {fontSize: 12, color: colors.muted, textAlign: 'center', marginTop: 12},
  reviewHeader: {marginBottom: 16},
  emptyBox: {paddingVertical: 18, paddingHorizontal: 12, backgroundColor: colors.surfaceWarm, borderRadius: 10, marginVertical: 8},
  emptyNote: {fontSize: 13, lineHeight: 22, color: colors.muted, textAlign: 'center'},
  attributeGroups: {marginTop: 6, gap: 16},
  dimGroup: {gap: 8},
  dimHeader: {flexDirection: 'row', alignItems: 'center', gap: 7, paddingBottom: 6, borderBottomWidth: 1, borderColor: colors.lineSoft},
  dimIcon: {fontSize: 14},
  dimTitle: {fontSize: 13, fontWeight: '600', color: colors.ink, flex: 1},
  dimCountBadge: {backgroundColor: colors.surfaceSubtle, borderRadius: 12, paddingHorizontal: 7, paddingVertical: 2},
  dimCountText: {fontSize: 10, fontWeight: '600', color: colors.muted},
  dimCardsList: {gap: 8, marginTop: 4},
  attrCard: {backgroundColor: colors.surfaceWarm, borderRadius: 11, borderWidth: 1, borderColor: colors.lineSoft, padding: 13},
  attrTopRow: {flexDirection: 'row', justifyContent: 'space-between', alignItems: 'flex-start', gap: 10, flexWrap: 'wrap'},
  attrLabelCol: {flex: 1, minWidth: 140},
  attrLabel: {fontSize: 11, color: colors.muted, fontWeight: '500', marginBottom: 2},
  attrValue: {fontSize: 15, fontWeight: '600', color: colors.ink, lineHeight: 22},
  attrBadges: {flexDirection: 'row', gap: 6, alignItems: 'center', flexWrap: 'wrap'},
  filterBadge: {paddingVertical: 3, paddingHorizontal: 8, borderRadius: 16, borderWidth: 1},
  filterBadgeText: {fontSize: 10, fontWeight: '600'},
  confidencePill: {paddingVertical: 3, paddingHorizontal: 7, borderRadius: 16, backgroundColor: colors.surfaceSubtle, borderWidth: 1, borderColor: colors.line},
  confidenceText: {fontSize: 10, color: colors.muted, fontWeight: '500'},
  evidenceRow: {marginTop: 8, paddingLeft: 8, borderLeftWidth: 2, borderColor: colors.goldBorder},
  evidenceQuote: {fontSize: 12, lineHeight: 19, color: colors.inkSecondary, fontStyle: 'italic'},
  metaRow: {marginTop: 6, flexDirection: 'row', flexWrap: 'wrap'},
  ontologyText: {fontSize: 10, color: colors.muted},
  itemTitle: {fontSize: 13, fontWeight: '600', color: colors.ink, flexShrink: 1, lineHeight: 21},
  followup: {backgroundColor: colors.surfaceWarm}, question: {fontSize: 14, color: colors.ink, lineHeight: 23, marginTop: 13},
});

import React, {useEffect, useRef, useState} from 'react';
import {Pressable, StyleSheet, Text, TextInput, View} from 'react-native';
import {
  api,
  clearGeneratedCharts,
  generateCharts,
  getGeneratedCharts,
  interpretGeneratedCharts,
  BirthCalendar,
  GeneratedChartInterpretation,
  GeneratedChartRevision,
  GeneratedCharts,
  BirthPlace,
  DatePrecision,
  DstOccurrence,
  MBTI_TYPES,
  MbtiType,
  ProfileDetails,
  ProfileDetailsResponse,
} from '../lib/api';
import {colors, ui} from '../lib/theme';

type Props = {
  onAgeEligibilityChange?: (eligible: boolean) => void;
};

const EMPTY: ProfileDetails = {
  mbti_type: null,
  mbti_display_consent: false,
  mbti_matching_consent: false,
  birth_date: null,
  birth_date_entered: null,
  birth_date_precision: 'unknown',
  birth_calendar: 'gregorian',
  birth_time_local: null,
  birth_time_precision: 'unknown',
  birth_place: null,
  dst_occurrence: null,
  birth_utc_offset_seconds: null,
  birth_instant_utc: null,
  astrology_consent: false,
  birth_chart_matching_consent: false,
};

const PRECISIONS: DatePrecision[] = ['exact', 'approximate', 'unknown'];

export default function ProfileDetailsCard({onAgeEligibilityChange}: Props) {
  const [mbti, setMbti] = useState<MbtiType | null>(null);
  const [displayConsent, setDisplayConsent] = useState(false);
  const [matchingConsent, setMatchingConsent] = useState(false);
  const [birthDate, setBirthDate] = useState('');
  const [datePrecision, setDatePrecision] = useState<DatePrecision>('unknown');
  const [calendar, setCalendar] = useState<BirthCalendar>('gregorian');
  const [birthTime, setBirthTime] = useState('');
  const [timePrecision, setTimePrecision] = useState<DatePrecision>('unknown');
  const [placeQuery, setPlaceQuery] = useState('');
  const [place, setPlace] = useState<BirthPlace | null>(null);
  const [places, setPlaces] = useState<BirthPlace[]>([]);
  const [astrologyConsent, setAstrologyConsent] = useState(false);
  const [dstOccurrence, setDstOccurrence] = useState<DstOccurrence | null>(null);
  const [loading, setLoading] = useState(true);
  const [saving, setSaving] = useState(false);
  const [ageEligible, setAgeEligible] = useState(false);
  const [canonicalBirthDate, setCanonicalBirthDate] = useState('');
  const [charts, setCharts] = useState<GeneratedCharts>({western: null, bazi: null});
  const [chartsLoading, setChartsLoading] = useState(false);
  const [chartsBusy, setChartsBusy] = useState(false);
  const [useChartsForMatching, setUseChartsForMatching] = useState(false);
  const [confirmDeleteCharts, setConfirmDeleteCharts] = useState(false);
  const [chartMessage, setChartMessage] = useState('');
  const [chartError, setChartError] = useState('');
  const [providerConsent, setProviderConsent] = useState(false);
  const [interpretation, setInterpretation] = useState<{
    westernChartId: string;
    baziChartId: string;
    value: GeneratedChartInterpretation;
  } | null>(null);
  const [interpretationLoading, setInterpretationLoading] = useState(false);
  const [interpretationError, setInterpretationError] = useState('');
  const interpretationRequest = useRef(0);
  const [showDstChoice, setShowDstChoice] = useState(false);
  const [error, setError] = useState('');
  const [saved, setSaved] = useState('');
  const [detailsDirty, setDetailsDirty] = useState(false);
  const westernChartId = charts.western?.chart_id ?? '';
  const baziChartId = charts.bazi?.chart_id ?? '';

  useEffect(() => {
    interpretationRequest.current += 1;
    setInterpretation(null);
    setInterpretationLoading(false);
    setInterpretationError('');
  }, [westernChartId, baziChartId, providerConsent]);

  useEffect(() => {
    let active = true;
    api<ProfileDetailsResponse>('/v1/profile/details')
      .then(result => {
        if (!active) return;
        const details = {...EMPTY, ...result.details};
        setMbti(details.mbti_type);
        setDisplayConsent(details.mbti_display_consent);
        setMatchingConsent(details.mbti_matching_consent);
        setBirthDate(details.birth_date_entered ?? details.birth_date ?? '');
        setCanonicalBirthDate(details.birth_date ?? '');
        setDatePrecision(details.birth_date_precision);
        setCalendar(details.birth_calendar);
        setBirthTime(details.birth_time_local ?? '');
        setTimePrecision(details.birth_time_precision);
        setPlace(details.birth_place);
        setPlaceQuery(details.birth_place ? `${details.birth_place.city}, ${details.birth_place.country}` : '');
        setAstrologyConsent(details.astrology_consent);
        setChartsLoading(details.astrology_consent);
        setUseChartsForMatching(details.birth_chart_matching_consent);
        setDstOccurrence(details.dst_occurrence);
        setAgeEligible(result.age_eligible);
        setDetailsDirty(false);
        onAgeEligibilityChange?.(result.age_eligible);
      })
      .catch(reason => {
        if (active) setError(reason instanceof Error ? reason.message : 'Could not load profile details');
      })
      .finally(() => {
        if (active) setLoading(false);
      });
    return () => {
      active = false;
    };
  }, [onAgeEligibilityChange]);

  useEffect(() => {
    if (!astrologyConsent) return;
    let active = true;
    getGeneratedCharts()
      .then(result => {
        if (!active) return;
        const next = {
          western: result.western ?? null,
          bazi: result.bazi ?? null,
        };
        setCharts(next);
      })
      .catch(reason => {
        if (active) {
          setChartError(reason instanceof Error ? reason.message : 'Could not load generated charts');
        }
      })
      .finally(() => {
        if (active) setChartsLoading(false);
      });
    return () => {
      active = false;
    };
  }, [astrologyConsent]);

  useEffect(() => {
    if (!astrologyConsent || placeQuery.trim().length < 2 || place) {
      return;
    }
    let active = true;
    const timer = setTimeout(() => {
      api<BirthPlace[]>(`/v1/profile/birth-places?q=${encodeURIComponent(placeQuery.trim())}`)
        .then(result => {
          if (active) setPlaces(result);
        })
        .catch(reason => {
          if (active) setError(reason instanceof Error ? reason.message : 'Birth city lookup failed');
        });
    }, 250);
    return () => {
      active = false;
      clearTimeout(timer);
    };
  }, [astrologyConsent, place, placeQuery]);

  function resetDstChoice() {
    setDstOccurrence(null);
    setShowDstChoice(false);
  }

  function clearInterpretation() {
    interpretationRequest.current += 1;
    setInterpretation(null);
    setInterpretationLoading(false);
    setInterpretationError('');
  }

  async function requestChartInterpretation() {
    if (!providerConsent) {
      setInterpretationError('ให้ความยินยอมแยกต่างหากก่อนส่งข้อเท็จจริงของดวงให้ AI');
      return;
    }
    if (!westernChartId || !baziChartId) {
      setInterpretationError('ต้องมีทั้งดวงกำเนิดตะวันตกและดวงโป๊ยหยี่สี่เถียวก่อน');
      return;
    }
    const requestId = ++interpretationRequest.current;
    setInterpretation(null);
    setInterpretationError('');
    setInterpretationLoading(true);
    try {
      const value = await interpretGeneratedCharts(westernChartId, baziChartId);
      if (requestId === interpretationRequest.current) {
        setInterpretation({westernChartId, baziChartId, value});
      }
    } catch (reason) {
      if (requestId === interpretationRequest.current) {
        const detail = reason instanceof Error ? reason.message : 'เกิดข้อผิดพลาดที่ไม่ทราบสาเหตุ';
        setInterpretationError(`ขอคำอธิบายไม่สำเร็จ: ${detail} กรุณาลองอีกครั้ง`);
      }
    } finally {
      if (requestId === interpretationRequest.current) setInterpretationLoading(false);
    }
  }

  function markDetailsDirty() {
    setDetailsDirty(true);
  }

  async function save() {
    setSaving(true);
    setError('');
    setSaved('');
    try {
      if (!astrologyConsent) await clearGeneratedCharts();
      const result = await api<ProfileDetailsResponse>('/v1/profile/details', 'PUT', {
        mbti_type: mbti,
        mbti_display_consent: displayConsent,
        mbti_matching_consent: matchingConsent,
        birth_date: datePrecision === 'unknown' ? null : birthDate.trim() || null,
        birth_date_precision: datePrecision,
        birth_calendar: calendar,
        birth_time_local: timePrecision === 'unknown' ? null : birthTime.trim() || null,
        birth_time_precision: timePrecision,
        birth_place_id: astrologyConsent ? place?.id ?? null : null,
        dst_occurrence: dstOccurrence,
        astrology_consent: astrologyConsent,
        birth_chart_matching_consent: astrologyConsent && useChartsForMatching,
      });
      setAgeEligible(result.age_eligible);
      setCanonicalBirthDate(result.details.birth_date ?? '');
      setUseChartsForMatching(result.details.birth_chart_matching_consent);
      setDetailsDirty(false);
      if (result.charts_invalidated) {
        setCharts({western: null, bazi: null});
        setChartMessage(result.astrology_data_cleared
          ? 'Birth-chart revisions and cached search results were deleted.'
          : 'Birth details changed. Previous chart revisions and cached search results were deleted.');
      }
      onAgeEligibilityChange?.(result.age_eligible);
      setSaved('Saved. Your age eligibility is checked independently of astrology consent.');
      setShowDstChoice(false);
    } catch (reason) {
      const message = reason instanceof Error ? reason.message : 'Could not save profile details';
      setError(message);
      setShowDstChoice(message.toLowerCase().includes('occurs twice'));
    } finally {
      setSaving(false);
    }
  }

  async function createCharts() {
    if (detailsDirty) {
      setChartError('Save your birth details before creating charts.');
      return;
    }
    if (!canonicalBirthDate || datePrecision !== 'exact' || !place || !ageEligible) {
      setChartError('Save an exact date, choose the confirmed birth city, and verify 18+ before creating charts.');
      return;
    }
    if (!astrologyConsent) {
      setChartError('Opt in to astrology before creating charts.');
      return;
    }
    setChartsBusy(true);
    clearInterpretation();
    setChartError('');
    setChartMessage('');
    try {
      const result = await generateCharts();
      setCharts({western: result.western, bazi: result.bazi});
      setChartMessage('Western natal and BaZi charts were calculated from the confirmed details above.');
    } catch (reason) {
      setChartError(reason instanceof Error ? reason.message : 'Could not create birth charts');
    } finally {
      setChartsBusy(false);
    }
  }

  async function deleteCharts() {
    setChartsBusy(true);
    clearInterpretation();
    setChartError('');
    setChartMessage('');
    try {
      await clearGeneratedCharts();
      setCharts({western: null, bazi: null});
      setUseChartsForMatching(false);
      setConfirmDeleteCharts(false);
      setChartMessage('All generated chart revisions were deleted.');
    } catch (reason) {
      setChartError(reason instanceof Error ? reason.message : 'Could not delete generated charts');
    } finally {
      setChartsBusy(false);
    }
  }

  function precisionOptions(
    label: string,
    value: DatePrecision,
    onChange: (precision: DatePrecision) => void,
  ) {
    return (
      <View>
        <Text style={s.label}>{label}</Text>
        <View style={s.row}>
          {PRECISIONS.map(item => (
            <Pressable
              key={item}
              accessibilityRole="button"
              accessibilityState={{selected: value === item}}
              onPress={() => {
                onChange(item);
                markDetailsDirty();
                resetDstChoice();
                if (item === 'unknown' && label === 'Birth time precision') setBirthTime('');
                if (item === 'unknown' && label === 'Birth date precision') setBirthDate('');
              }}
              style={[s.choice, value === item && s.choiceSelected]}
            >
              <Text style={[s.choiceText, value === item && s.choiceTextSelected]}>
                {item[0].toUpperCase() + item.slice(1)}
              </Text>
            </Pressable>
          ))}
        </View>
      </View>
    );
  }

  function consentToggle(
    label: string,
    value: boolean,
    onChange: (checked: boolean) => void,
  ) {
    return (
      <Pressable
        accessibilityRole="checkbox"
        accessibilityLabel={label}
        accessibilityState={{checked: value}}
        onPress={() => onChange(!value)}
        style={s.consent}
      >
        <View style={[s.checkbox, value && s.checkboxSelected]}>
          <Text style={s.checkmark}>{value ? '✓' : ''}</Text>
        </View>
        <Text style={s.consentText}>{label}</Text>
      </Pressable>
    );
  }

  return (
    <View style={[ui.card, s.card]}>
      <Text style={s.heading}>Profile details and privacy</Text>
      <Text style={s.note}>
        These details are owner-controlled. Unknown means unknown; no birth fact is inferred.
      </Text>

      <Text style={s.label}>MBTI type</Text>
      <View style={s.mbtiGrid}>
        {MBTI_TYPES.map(type => (
          <Pressable
            key={type}
            accessibilityRole="button"
            accessibilityState={{selected: mbti === type}}
            onPress={() => {
              setMbti(type);
              markDetailsDirty();
            }}
            style={[s.choice, s.mbtiChoice, mbti === type && s.choiceSelected]}
          >
            <Text style={[s.choiceText, mbti === type && s.choiceTextSelected]}>{type}</Text>
          </Pressable>
        ))}
        <Pressable
          accessibilityRole="button"
          accessibilityLabel="Unknown or skip MBTI"
          accessibilityState={{selected: mbti === null}}
          onPress={() => {
            setMbti(null);
            markDetailsDirty();
          }}
          style={[s.choice, mbti === null && s.choiceSelected]}
        >
          <Text style={[s.choiceText, mbti === null && s.choiceTextSelected]}>Unknown / skip</Text>
        </Pressable>
      </View>
      {consentToggle('Allow my MBTI to appear on my public profile', displayConsent, value => {
        setDisplayConsent(value);
        markDetailsDirty();
      })}
      {consentToggle('Allow my MBTI to be used in matching', matchingConsent, value => {
        setMatchingConsent(value);
        markDetailsDirty();
      })}

      <Text style={s.label}>Birth date</Text>
      {precisionOptions('Birth date precision', datePrecision, setDatePrecision)}
      {datePrecision !== 'unknown' && (
        <>
          <TextInput
            accessibilityLabel="Birth date"
            value={birthDate}
            onChangeText={value => {
              setBirthDate(value);
              markDetailsDirty();
              resetDstChoice();
            }}
            placeholder="YYYY-MM-DD"
            style={s.input}
            autoCapitalize="none"
          />
          <Text style={s.label}>Year calendar</Text>
          <View style={s.row}>
            {([
              ['gregorian', 'Gregorian'],
              ['thai_buddhist', 'Thai Buddhist'],
            ] as const).map(([item, title]) => (
              <Pressable
                key={item}
                accessibilityRole="button"
                accessibilityState={{selected: calendar === item}}
                onPress={() => {
                  setCalendar(item);
                  markDetailsDirty();
                  resetDstChoice();
                }}
                style={[s.choice, calendar === item && s.choiceSelected]}
              >
                <Text style={[s.choiceText, calendar === item && s.choiceTextSelected]}>{title}</Text>
              </Pressable>
            ))}
          </View>
        </>
      )}

      {consentToggle('I separately consent to storing and using my birth details for astrology', astrologyConsent, value => {
        setAstrologyConsent(value);
        markDetailsDirty();
        setProviderConsent(false);
        clearInterpretation();
        setChartsLoading(value);
        if (!value) {
          setCharts({western: null, bazi: null});
          setUseChartsForMatching(false);
          setChartsLoading(false);
          setBirthTime('');
          setTimePrecision('unknown');
          setPlace(null);
          setPlaceQuery('');
          setPlaces([]);
        }
        resetDstChoice();
      })}
      {astrologyConsent && (
        <>
          {precisionOptions('Birth time precision', timePrecision, setTimePrecision)}
          {timePrecision !== 'unknown' && (
            <TextInput
              accessibilityLabel="Local birth time"
              value={birthTime}
              onChangeText={value => {
                setBirthTime(value);
                markDetailsDirty();
                resetDstChoice();
              }}
              placeholder="Local HH:mm"
              style={s.input}
              autoCapitalize="none"
            />
          )}
          <Text style={s.label}>Birth city and country</Text>
          <TextInput
            accessibilityLabel="Search birth city"
            value={placeQuery}
            onChangeText={value => {
              setPlaceQuery(value);
              setPlaces([]);
              setPlace(null);
              markDetailsDirty();
              resetDstChoice();
            }}
            placeholder="Search a city"
            style={s.input}
          />
          {places.map(item => (
            <Pressable
              key={item.id}
              accessibilityRole="button"
              onPress={() => {
                setPlace(item);
                markDetailsDirty();
                setPlaceQuery(`${item.city}, ${item.country}`);
                setPlaces([]);
              }}
              style={s.placeResult}
            >
              <Text style={s.placeTitle}>{item.city}, {item.country}</Text>
              <Text style={s.note}>
                {item.latitude}, {item.longitude} · {item.time_zone}
              </Text>
            </Pressable>
          ))}
          {!!place && (
            <Text style={s.note}>
              Confirmed: {place.city}, {place.country} · {place.time_zone}
            </Text>
          )}
          {consentToggle(
            'Allow confirmed chart facts to be used in matching',
            useChartsForMatching,
            value => {
              setUseChartsForMatching(value);
              markDetailsDirty();
            },
          )}
          <Text style={s.note}>
            Both charts use only the saved birth date, exact local time, and the confirmed IANA time zone. Approximate or unknown time is omitted; no ascendant or houses are invented.
          </Text>
          <Pressable
            accessibilityRole="button"
            accessibilityLabel="Create both birth charts"
            disabled={chartsBusy || chartsLoading || detailsDirty || !astrologyConsent || !ageEligible || datePrecision !== 'exact' || !place}
            onPress={() => void createCharts()}
            style={[s.saveButton, (chartsBusy || chartsLoading || detailsDirty || !astrologyConsent || !ageEligible || datePrecision !== 'exact' || !place) && s.disabled]}
          >
            <Text style={s.saveText}>{chartsBusy ? 'Calculating…' : 'Create both charts'}</Text>
          </Pressable>
          {chartsLoading && <Text style={s.note}>Loading saved chart revisions…</Text>}
          {[
            ['western', 'Western natal chart', charts.western],
            ['bazi', 'BaZi four pillars', charts.bazi],
          ].map(([key, title, revision]) => (
            <ChartRevisionView key={key as string} title={title as string} revision={revision as GeneratedChartRevision | null} />
          ))}
          {charts.western && charts.bazi && (
            <>
              {consentToggle(
                'ฉันยินยอมแยกต่างหากให้ส่งข้อเท็จจริงจากดวงกำเนิดทั้งสองไปยังผู้ให้บริการ AI ภายนอก เพื่อสร้างคำอธิบายภาษาไทย',
                providerConsent,
                value => {
                  setProviderConsent(value);
                  clearInterpretation();
                },
              )}
              <Text style={s.note}>
                การให้ความยินยอมนี้แยกจากการจัดเก็บข้อมูลเพื่อโหราศาสตร์ และจะไม่มีการส่งข้อมูลจนกว่าคุณจะกดปุ่มขอคำอธิบาย
              </Text>
              <Pressable
                accessibilityRole="button"
                disabled={!providerConsent || interpretationLoading || chartsBusy || chartsLoading || detailsDirty}
                onPress={() => void requestChartInterpretation()}
                style={[s.saveButton, (!providerConsent || interpretationLoading || chartsBusy || chartsLoading || detailsDirty) && s.disabled]}
              >
                <Text style={s.saveText}>
                  {interpretationLoading ? 'กำลังขอคำอธิบาย…' : interpretationError ? 'ลองขอคำอธิบายอีกครั้ง' : 'ขอคำอธิบายดวงภาษาไทย'}
                </Text>
              </Pressable>
              {!!interpretationError && (
                <Text accessibilityRole="alert" style={ui.error}>{interpretationError}</Text>
              )}
              {interpretation &&
                interpretation.westernChartId === westernChartId &&
                interpretation.baziChartId === baziChartId &&
                providerConsent && (
                  <>
                    <ChartInterpretationView title="ดวงกำเนิดตะวันตก" reading={interpretation.value.western} />
                    <ChartInterpretationView title="ดวงโป๊ยหยี่สี่เถียว (BaZi)" reading={interpretation.value.bazi} />
                    <Text style={s.note}>
                      คำอธิบายสร้างโดย AI จากข้อเท็จจริงของดวง เป็นการตีความตามศาสตร์ความเชื่อ ไม่ใช่ข้อเท็จจริงที่พิสูจน์ได้หรือคำแนะนำทางการแพทย์ การเงิน หรือความสัมพันธ์ ผลอาจคลาดเคลื่อนหรือไม่แน่นอน โปรดใช้วิจารณญาณ
                    </Text>
                  </>
                )}
            </>
          )}
          {(charts.western || charts.bazi) && (
            <>
              {confirmDeleteCharts ? (
                <View style={s.row}>
                  <Text style={s.note}>Delete all generated chart revisions for your account?</Text>
                  <Pressable accessibilityRole="button" onPress={() => void deleteCharts()} disabled={chartsBusy} style={s.deleteButton}>
                    <Text style={s.deleteText}>{chartsBusy ? 'Deleting…' : 'Confirm delete'}</Text>
                  </Pressable>
                  <Pressable accessibilityRole="button" onPress={() => setConfirmDeleteCharts(false)} style={s.choice}>
                    <Text style={s.choiceText}>Keep charts</Text>
                  </Pressable>
                </View>
              ) : (
                <Pressable accessibilityRole="button" onPress={() => setConfirmDeleteCharts(true)} style={s.deleteButton}>
                  <Text style={s.deleteText}>Delete all generated charts</Text>
                </Pressable>
              )}
            </>
          )}
        </>
      )}
      {!astrologyConsent && (
        <Text style={s.note}>
          Revoking astrology consent clears saved chart, birth time, and location data. The date used for age eligibility remains separate.
        </Text>
      )}

      {showDstChoice && (
        <View>
          <Text style={s.note}>This local time happened twice. Choose the occurrence that matches your birth record.</Text>
          <View style={s.row}>
            {(['earlier', 'later'] as const).map(value => (
              <Pressable
                key={value}
                accessibilityRole="button"
                accessibilityState={{selected: dstOccurrence === value}}
                onPress={() => {
                  setDstOccurrence(value);
                  markDetailsDirty();
                }}
                style={[s.choice, dstOccurrence === value && s.choiceSelected]}
              >
                <Text style={[s.choiceText, dstOccurrence === value && s.choiceTextSelected]}>
                  {value === 'earlier' ? 'Earlier occurrence' : 'Later occurrence'}
                </Text>
              </Pressable>
            ))}
          </View>
        </View>
      )}

      {!loading && (
        <Text style={[s.note, ageEligible ? s.eligible : s.ineligible]}>
          {ageEligible
            ? '18+ eligibility confirmed from your exact birth date.'
            : '18+ eligibility requires an exact birth date; approximate or unknown dates cannot verify it.'}
        </Text>
      )}
      {!!error && <Text accessibilityRole="alert" style={ui.error}>{error}</Text>}
      {!!saved && <Text accessibilityLiveRegion="polite" style={s.saved}>{saved}</Text>}
      {!!chartError && <Text accessibilityRole="alert" style={ui.error}>{chartError}</Text>}
      {!!chartMessage && <Text accessibilityLiveRegion="polite" style={s.saved}>{chartMessage}</Text>}
      <Pressable
        accessibilityRole="button"
        accessibilityLabel="Save profile details"
        disabled={saving || loading}
        onPress={() => void save()}
        style={[s.saveButton, (saving || loading) && s.disabled]}
      >
        <Text style={s.saveText}>{saving ? 'Saving…' : 'Save profile details'}</Text>
      </Pressable>
    </View>
  );
}

function ChartRevisionView({title, revision}: {title: string; revision: GeneratedChartRevision | null}) {
  if (!revision) return null;
  const formatValue = (value: unknown) =>
    typeof value === 'string' ? value : JSON.stringify(value);
  return (
    <View style={s.chartCard} testID={`chart-revision-${revision.system}`}>
      <Text style={s.chartHeading}>{title} · revision {revision.revision}</Text>
      <Text style={s.note}>{revision.school} · rules {revision.calculation_version}</Text>
      {revision.facts.map(fact => (
        <View key={fact.id} style={s.factRow}>
          <Text style={s.factText}>
            {fact.key}: {fact.value === null ? `Unknown${fact.reason ? ` (${fact.reason})` : ''}` : formatValue(fact.value)}
            {fact.unit ? ` ${fact.unit}` : ''} · {fact.status}
          </Text>
        </View>
      ))}
      {revision.derived.map(fact => (
        <View key={fact.id} style={s.factRow}>
          <Text style={s.factText}>
            {fact.key}: {fact.value === null ? `Unknown${fact.reason ? ` (${fact.reason})` : ''}` : formatValue(fact.value)}
            {' · '}{fact.status} · {fact.rule_id}
          </Text>
        </View>
      ))}
      {!!revision.uncertainties.length && (
        <Text style={s.note}>
          Uncertainties: {revision.uncertainties.map(formatValue).join(' · ')}
        </Text>
      )}
      <Text style={s.note}>
        Interpretation: unavailable. This view contains calculated chart facts only.
      </Text>
    </View>
  );
}

function ChartInterpretationView({
  title,
  reading,
}: {
  title: string;
  reading: GeneratedChartInterpretation['western'];
}) {
  return (
    <View style={s.chartCard} accessibilityLabel={title}>
      <Text style={s.chartHeading}>{title} · คำอธิบายภาษาไทย</Text>
      <Text style={s.interpretationText}>{reading.summary}</Text>
      {reading.insights.map((insight, index) => (
        <View key={`${index}-${insight.fact_keys.join('-')}`} style={s.factRow}>
          <Text style={s.interpretationText}>{insight.text}</Text>
          {!!insight.fact_keys.length && (
            <Text style={s.note}>อ้างอิงข้อเท็จจริง: {insight.fact_keys.join(', ')}</Text>
          )}
        </View>
      ))}
    </View>
  );
}

const s = StyleSheet.create({
  card: {marginBottom: 20},
  heading: {fontSize: 18, fontWeight: '700', color: colors.ink, marginBottom: 6},
  label: {fontSize: 13, fontWeight: '700', color: colors.ink, marginTop: 14, marginBottom: 7},
  note: {fontSize: 12, lineHeight: 18, color: colors.muted, marginTop: 5},
  row: {flexDirection: 'row', flexWrap: 'wrap', gap: 7, marginTop: 4},
  choice: {borderColor: colors.border, borderWidth: 1, borderRadius: 16, paddingHorizontal: 10, paddingVertical: 7},
  choiceSelected: {backgroundColor: colors.primary, borderColor: colors.primary},
  choiceText: {fontSize: 12, color: colors.ink},
  choiceTextSelected: {color: colors.white, fontWeight: '700'},
  mbtiGrid: {flexDirection: 'row', flexWrap: 'wrap', gap: 7},
  mbtiChoice: {minWidth: 58, alignItems: 'center'},
  consent: {flexDirection: 'row', alignItems: 'center', gap: 10, marginTop: 12},
  checkbox: {width: 20, height: 20, borderRadius: 5, borderColor: colors.border, borderWidth: 1, alignItems: 'center', justifyContent: 'center'},
  checkboxSelected: {backgroundColor: colors.primary, borderColor: colors.primary},
  checkmark: {fontSize: 13, color: colors.white, fontWeight: '700'},
  consentText: {flex: 1, fontSize: 13, lineHeight: 19, color: colors.ink},
  input: {borderColor: colors.border, borderWidth: 1, borderRadius: 10, paddingHorizontal: 12, paddingVertical: 10, color: colors.ink, marginTop: 6},
  placeResult: {borderBottomColor: colors.border, borderBottomWidth: 1, paddingVertical: 9},
  placeTitle: {fontSize: 14, color: colors.ink, fontWeight: '600'},
  eligible: {color: colors.success},
  ineligible: {color: colors.coralText},
  saved: {fontSize: 12, color: colors.success, marginTop: 8},
  saveButton: {backgroundColor: colors.primary, borderRadius: 10, padding: 12, alignItems: 'center', marginTop: 14},
  saveText: {color: colors.white, fontSize: 14, fontWeight: '700'},
  disabled: {opacity: 0.55},
  chartCard: {backgroundColor: colors.surfaceSubtle, borderRadius: 10, padding: 10, marginTop: 12},
  chartHeading: {fontSize: 14, fontWeight: '700', color: colors.ink},
  factRow: {borderTopColor: colors.border, borderTopWidth: StyleSheet.hairlineWidth, paddingVertical: 6},
  factText: {fontSize: 12, lineHeight: 18, color: colors.ink},
  interpretationText: {fontSize: 13, lineHeight: 20, color: colors.ink, marginTop: 7},
  deleteButton: {borderWidth: 1, borderColor: colors.error, borderRadius: 9, padding: 10, alignItems: 'center', marginTop: 10},
  deleteText: {color: colors.error, fontSize: 13, fontWeight: '700'},
});

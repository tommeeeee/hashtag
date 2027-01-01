//! Explicit, opt-in facts stay outside the public profile and embedding pipeline.
use super::{birth_chart::NatalChartInterpretation, persona::SelfProfile};
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::sync::LazyLock;

#[derive(Default, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct MatchFacts {
    pub monthly_thb: Option<u32>,
    pub university: String,
    pub look: String,
    pub interests: Vec<String>,
}

const LOOKS: [&str; 4] = ["ตี๋", "หมวย", "ฝรั่ง", "ลุคจีน"];
const INTERESTS: [&str; 3] = ["หมา", "แมว", "คาเฟ่"];

impl MatchFacts {
    pub fn valid(&self) -> bool {
        self.monthly_thb
            .is_none_or(|v| (1..=100_000_000).contains(&v))
            && self.university.chars().count() <= 150
            && (self.look.is_empty() || LOOKS.contains(&self.look.as_str()))
            && self.interests.len() <= INTERESTS.len()
            && self
                .interests
                .iter()
                .all(|s| INTERESTS.contains(&s.as_str()))
    }
}

#[derive(Default, Debug, Serialize)]
pub struct MatchSpec {
    pub compatibility: bool,
    pub mbti: Option<String>,
    pub gender: Option<&'static str>,
    pub age: Option<(u8, u8)>,
    pub sun: Option<u8>,
    pub chula: bool,
    pub look: Option<&'static str>,
    pub interests: Vec<&'static str>,
    pub monthly_thb: Option<(u32, u32)>,
    #[serde(skip)]
    pub remaining: String,
}

static SALARY: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
    r"เงินเดือน\s*(อย่างน้อย|ขั้นต่ำ|ไม่ต่ำกว่า|ตั้งแต่|มากกว่า|เกิน|ไม่เกิน|ต่ำกว่า|เท่ากับ)?\s*([0-9][0-9,]*[0-9]|[0-9])\s*([kK]|หมื่น|แสน)?\s*(?:บาท)?\s*(?:([-–]|ถึง)\s*([0-9][0-9,]*[0-9]|[0-9])\s*([kK]|หมื่น|แสน)?\s*(?:บาท)?)?\s*(ขึ้นไป|\+)?"
).expect("static salary grammar")
});
static MBTI: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?i)(?:\bmbti\s*(?:is|=|:)?\s*|\bpersonality\s+type\s*(?:is|=|:)?\s*|บุคลิกภาพ\s*(?:แบบ)?\s*|ชอบ\s+mbti\s+)(INTJ|INTP|ENTJ|ENTP|INFJ|INFP|ENFJ|ENFP|ISTJ|ISFJ|ESTJ|ESFJ|ISTP|ISFP|ESTP|ESFP)\b",
    )
    .expect("static MBTI prompt grammar")
});
static GENDER: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)\b(male|man|men|female|woman|women)\b").expect("static gender prompt grammar")
});
static AGE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?i)(?:\bage(?:d)?\s*|อายุ\s*)([0-9]{1,3})(?:\s*(?:-|–|to|ถึง)\s*([0-9]{1,3})|\s*(\+|plus))?",
    )
    .expect("static age prompt grammar")
});
const BAD_PAY: &str = "ระบุเงินเดือนต่อเดือน เช่น เงินเดือน 50,000 ขึ้นไป หรือ เงินเดือน 50000-80000";

fn money(number: &str, unit: Option<&str>) -> Result<u32, &'static str> {
    if number.contains(',')
        && (number.split(',').next().unwrap_or("").len() > 3
            || number.split(',').skip(1).any(|s| s.len() != 3))
    {
        return Err(BAD_PAY);
    }
    let factor = match unit {
        Some("หมื่น") => 10000,
        Some("แสน") => 100000,
        Some(_) => 1000,
        None => 1,
    };
    number
        .replace(',', "")
        .parse::<u32>()
        .ok()
        .and_then(|n| n.checked_mul(factor))
        .filter(|n| (1..=100_000_000).contains(n))
        .ok_or(BAD_PAY)
}

fn remove(text: &mut String, phrase: &str) -> bool {
    if !text.contains(phrase) {
        return false;
    }
    *text = text.replace(phrase, " ");
    true
}

impl MatchSpec {
    pub fn parse(prompt: &str) -> Result<Self, &'static str> {
        let mut s = Self::default();
        let mut text = prompt.to_owned();
        if let Some(c) = SALARY.captures(&text) {
            let m = c.get(0).unwrap();
            if text[m.end()..].starts_with([
                '.', ',', '-', '–', '0', '1', '2', '3', '4', '5', '6', '7', '8', '9',
            ]) || text[m.end()..].starts_with("ถึง")
            {
                return Err(BAD_PAY);
            }
            let lo = money(&c[2], c.get(3).or(c.get(6)).map(|v| v.as_str()))?;
            s.monthly_thb = Some(match (c.get(1).map(|v| v.as_str()), c.get(5), c.get(7)) {
                (None, Some(end), None) => {
                    let hi = money(end.as_str(), c.get(6).map(|v| v.as_str()))?;
                    if hi < lo {
                        return Err(BAD_PAY);
                    }
                    (lo, hi)
                }
                (Some("ไม่เกิน"), None, None) => (0, lo),
                (Some("ต่ำกว่า"), None, None) => (0, lo - 1),
                (Some("มากกว่า" | "เกิน"), None, None) => (lo + 1, u32::MAX),
                (Some("อย่างน้อย" | "ขั้นต่ำ" | "ไม่ต่ำกว่า" | "ตั้งแต่"), None, _)
                | (None, None, Some(_)) => (lo, u32::MAX),
                (None | Some("เท่ากับ"), None, None) => (lo, lo),
                _ => return Err(BAD_PAY),
            });
            text.replace_range(m.range(), " ");
        }
        if text.contains("เงินเดือน") {
            return Err(BAD_PAY);
        }
        let mbti_matches: Vec<String> = MBTI
            .captures_iter(&text)
            .filter_map(|capture| capture.get(1).map(|value| value.as_str().to_ascii_uppercase()))
            .collect();
        if mbti_matches.len() > 1 {
            return Err("Please specify one MBTI type per search.");
        }
        if let Some(value) = mbti_matches.first() {
            s.mbti = Some(value.clone());
            if let Some(found) = MBTI.find(&text) {
                text.replace_range(found.range(), " ");
            }
        }
        text = text
            .replace("ราศรี", "ราศี")
            .replace("ราศี ", "ราศี")
            .replace("ดวงชะตา match กัน", "ดวงชะตาเข้ากัน")
            .replace("ราศีดวงชะตา เข้ากัน", "ราศีดวงชะตาเข้ากัน");
        for phrase in [
            "ราศีดวงชะตาเข้ากัน",
            "ดวงชะตาเข้ากัน",
            "ดวงเข้ากัน",
            "ราศีเข้ากัน",
            "ราศีคู่กัน",
            "ดวงสมพงษ์",
            "สมพงศ์กัน",
            "สมพงษ์กัน",
            "ดวงตรงกัน",
            "ดวงเข้ากับฉัน",
            "ดวงสมพงศ์",
            "ดวงสมพงษ",
            "ดวงสมพงศ",
            "เข้ากันตามดวง",
            "birth chart compatibility",
            "natal compatibility",
            "natal chart compatibility",
            "western natal compatibility",
            "astrological compatibility",
            "bazi compatibility",
            "ba zi compatibility",
            "compatibility by bazi",
            "four pillars compatibility",
            "four pillars match",
            "ปาจื้อเข้ากัน",
            "ปาจื่อเข้ากัน",
            "ดวงจีนเข้ากัน",
            "เข้ากันตามปาจื้อ",
            "เข้ากันตามปาจื่อ",
            "ดูดวงคู่",
            "synastry",
        ] {
            s.compatibility |= if phrase.is_ascii() {
                remove_ascii_case_insensitive(&mut text, phrase)
            } else {
                remove(&mut text, phrase)
            };
        }
        for (phrase, gender) in [
            ("ผู้ชาย", "male"),
            ("หนุ่ม", "male"),
            ("ผู้หญิง", "female"),
            ("สาว", "female"),
        ] {
            if remove(&mut text, phrase) && s.gender.replace(gender).is_some() {
                return Err("Please specify one gender per search.");
            }
        }
        for found in GENDER.captures_iter(&text) {
            let Some(word) = found.get(1) else {
                continue;
            };
            let gender = match word.as_str().to_ascii_lowercase().as_str() {
                "male" | "man" | "men" => "male",
                "female" | "woman" | "women" => "female",
                _ => continue,
            };
            if s.gender.replace(gender).is_some() {
                return Err("Please specify one gender per search.");
            }
        }
        text = GENDER.replace_all(&text, " ").into_owned();
        if AGE.find_iter(&text).nth(1).is_some() {
            return Err("Please specify one age range per search.");
        }
        if let Some(captures) = AGE.captures(&text) {
            let start = captures[1]
                .parse::<u8>()
                .ok()
                .filter(|value| (18..=120).contains(value))
                .ok_or("Please specify an age from 18 through 120.")?;
            let end = captures
                .get(2)
                .map(|value| value.as_str().parse::<u8>())
                .transpose()
                .map_err(|_| "Please specify an age from 18 through 120.")?
                .or_else(|| captures.get(3).map(|_| 120))
                .unwrap_or(start);
            if !(18..=120).contains(&end) || start > end {
                return Err("Please specify a valid age range from 18 through 120.");
            }
            s.age = Some((start, end));
            text.replace_range(captures.get(0).unwrap().range(), " ");
        }
        for (i, (_, th)) in super::birth_chart::SIGNS.iter().enumerate() {
            if remove(&mut text, &format!("ราศี{th}")) && s.sun.replace(i as u8).is_some() {
                return Err("กรุณาเลือกหนึ่งราศีต่อการค้นหา");
            }
        }
        for phrase in [
            "จบจากจุฬาลงกรณ์มหาวิทยาลัย",
            "จบจุฬาลงกรณ์มหาวิทยาลัย",
            "จบจากจุฬาฯ",
            "จบจุฬาฯ",
            "จบจากจุฬา",
            "จบจุฬา",
        ] {
            s.chula |= remove(&mut text, phrase);
        }
        // "จาก" can denote origin or affiliation. Keep this ambiguous phrase
        // together for the appearance/education parser instead of claiming graduation.
        if !LOOKS
            .iter()
            .any(|look| text.contains(&format!("{look}จาก")))
            || s.chula
        {
            for look in LOOKS {
                if remove(&mut text, look) && s.look.replace(look).is_some() {
                    return Err("กรุณาระบุลุคเดียวต่อการค้นหา");
                }
            }
        }
        for item in INTERESTS {
            if !text.contains(&format!("ไม่ชอบ{item}"))
                && (s.active() || text.trim() == format!("ชอบ{item}"))
                && remove(&mut text, &format!("ชอบ{item}"))
            {
                s.interests.push(item)
            }
        }
        if s.active() {
            if [
                "ไม่เอา",
                "ไม่ชอบ",
                "ไม่ต้อง",
                "ไม่จำเป็น",
                "ไม่สน",
                "ไม่เน้น",
                "ยกเว้น",
                "หรือ",
                "ไม่ใช่",
                "ไม่ได้",
                "ไม่อยาก",
                "ไม่ดู",
                "ไม่ซีเรียส",
            ]
            .iter()
            .any(|p| text.contains(p))
            {
                return Err("สเปคนี้มีข้อยกเว้นหรือหลายทางเลือก กรุณาระบุเฉพาะเงื่อนไขที่ต้องการพร้อมกัน");
            }
            for filler in [
                "อยากได้",
                "ต้องการคน",
                "มาให้สักคนหน่อย",
                "กับฉัน",
                "ขอคน",
                "โปรไฟล์ดี",
                "หน่อย",
            ] {
                remove(&mut text, filler);
            }
        }
        if s.active() {
            text = text.replace("ขอหนุ่ม", "หนุ่ม").replace("ขอสาว", "สาว");
            text = text
                .split([',', '，'])
                .map(str::trim)
                .filter(|v| !v.is_empty())
                .collect::<Vec<_>>()
                .join(", ");
        }
        s.remaining = text.trim().to_owned();
        Ok(s)
    }

    pub fn active(&self) -> bool {
        self.compatibility
            || self.mbti.is_some()
            || self.gender.is_some()
            || self.age.is_some()
            || self.sun.is_some()
            || self.needs_facts()
    }
    pub fn needs_facts(&self) -> bool {
        self.chula
            || self.look.is_some()
            || self.monthly_thb.is_some()
            || !self.interests.is_empty()
    }

    pub fn accepts(&self, facts: &MatchFacts, profile: &SelfProfile) -> bool {
        if self
            .monthly_thb
            .is_some_and(|(a, b)| !facts.monthly_thb.is_some_and(|n| (a..=b).contains(&n)))
        {
            return false;
        }
        if self.look.is_some_and(|v| v != facts.look) {
            return false;
        }
        if self.chula {
            let school = if facts.university.trim().is_empty() {
                profile.education.as_deref().unwrap_or("")
            } else {
                &facts.university
            };
            if !matches!(
                school.trim().to_lowercase().as_str(),
                "จุฬา"
                    | "จุฬาฯ"
                    | "จุฬาลงกรณ์มหาวิทยาลัย"
                    | "chulalongkorn university"
                    | "chula"
            ) {
                return false;
            }
        }
        self.interests.iter().all(|item| {
            facts.interests.iter().any(|x| x == item)
                || profile.traits.iter().any(|t| {
                    matches!(t.attribute.as_str(), "hobby" | "interest" | "pet_affinity")
                        && matches!(
                            (*item, t.value.trim().to_lowercase().as_str()),
                            ("หมา", "หมา" | "สุนัข" | "dog" | "dogs")
                                | ("แมว", "แมว" | "cat" | "cats")
                                | ("คาเฟ่", "คาเฟ่" | "cafe" | "cafes")
                        )
                })
        })
    }

    pub fn chart_fit(
        &self,
        viewer: Option<&NatalChartInterpretation>,
        other: Option<&NatalChartInterpretation>,
    ) -> Option<u8> {
        if let Some(sign) = self.sun {
            if other?.placements()?[0] != sign {
                return None;
            }
        }
        if self.compatibility {
            return viewer?.alignment(other?).filter(|v| *v >= 60);
        }
        Some(0)
    }
}

fn remove_ascii_case_insensitive(text: &mut String, phrase: &str) -> bool {
    let lower = text.to_ascii_lowercase();
    let Some(start) = lower.find(phrase) else {
        return false;
    };
    text.replace_range(start..start + phrase.len(), " ");
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn salary_boundaries_require_evidence_and_reject_bad_ranges() {
        let profile = SelfProfile::default();
        let spec = MatchSpec::parse("เงินเดือน 50-80k").unwrap();
        for salary in [None, Some(49999), Some(50000), Some(80000), Some(80001)] {
            let facts = MatchFacts {
                monthly_thb: salary,
                ..Default::default()
            };
            assert_eq!(
                spec.accepts(&facts, &profile),
                matches!(salary, Some(50000 | 80000))
            );
        }
        for query in [
            "เงินเดือนเยอะ",
            "เงินเดือน 80k-50k",
            "เงินเดือน 1.5 แสน",
            "เงินเดือน 50,00",
            "เงินเดือน 50000-",
            "ไม่เอาหนุ่มตี๋",
            "หมวยหรือฝรั่ง",
        ] {
            assert!(MatchSpec::parse(query).is_err(), "{query}");
        }
    }

    #[test]
    fn chart_is_symmetric_and_rejects_unrecognized_placements() {
        let make = |sign: &str| NatalChartInterpretation {
            sun_sign: sign.into(),
            moon_sign: sign.into(),
            rising_sign: sign.into(),
            venus_sign: sign.into(),
            mars_sign: sign.into(),
            dominant_element: "fire".into(),
            compatible_signs: vec![],
            compatible_elements: vec![],
            summary_text: "Leo Aries".into(),
        };
        let a = make("Aries (ราศีเมษ)");
        let b = make("กรกฎ");
        assert_eq!(a.alignment(&b), b.alignment(&a));
        assert_eq!(a.alignment(&b), Some(20));
        assert!(make("Aries or Leo").validate().is_err());
        let spec = MatchSpec::parse("ดวงเข้ากัน").unwrap();
        assert_eq!(spec.chart_fit(Some(&a), Some(&b)), None);
        assert_eq!(spec.chart_fit(Some(&a), Some(&make("Leo"))), Some(100));
    }

    #[test]
    fn explicit_chart_and_mbti_prompts_are_parsed_in_thai_and_english() {
        for prompt in [
            "ดวงจีนเข้ากัน",
            "ปาจื้อเข้ากัน",
            "BaZi compatibility",
            "Four Pillars compatibility",
            "synastry",
        ] {
            assert!(MatchSpec::parse(prompt).unwrap().compatibility, "{prompt}");
        }
        for prompt in ["MBTI INTJ", "personality type: infj", "บุคลิกภาพแบบ ENFP"] {
            let spec = MatchSpec::parse(prompt).unwrap();
            assert!(spec.remaining.is_empty(), "{prompt}: {}", spec.remaining);
            assert!(spec.mbti.is_some(), "{prompt}");
        }
        let english = MatchSpec::parse("BaZi compatibility with a male, age 25-35").unwrap();
        assert_eq!(english.gender, Some("male"));
        assert_eq!(english.age, Some((25, 35)));
        let thai = MatchSpec::parse("ดวงจีนเข้ากัน ผู้ชาย อายุ 25-35").unwrap();
        assert_eq!(thai.gender, Some("male"));
        assert_eq!(thai.age, Some((25, 35)));
    }
}

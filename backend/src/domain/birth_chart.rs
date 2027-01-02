//! Structured birth-chart reading returned by an interpretation provider.
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct NatalChartInterpretation {
    pub sun_sign: String,
    pub moon_sign: String,
    pub rising_sign: String,
    pub venus_sign: String,
    pub mars_sign: String,
    pub dominant_element: String,
    pub compatible_signs: Vec<String>,
    pub compatible_elements: Vec<String>,
    pub summary_text: String,
}

impl NatalChartInterpretation {
    pub fn validate(&self) -> Result<(), String> {
        let required = [
            &self.sun_sign,
            &self.moon_sign,
            &self.rising_sign,
            &self.venus_sign,
            &self.mars_sign,
            &self.dominant_element,
            &self.summary_text,
        ];
        if required.iter().any(|value| value.trim().is_empty()) {
            return Err("Vision LLM returned an incomplete natal chart reading".into());
        }
        if self.placements().is_none() {
            return Err("Cannot verify all five chart signs".into());
        }
        if self.summary_text.len() > 8000 {
            return Err("Natal chart love reading is too long".into());
        }
        Ok(())
    }
}

pub const SIGNS: [(&str, &str); 12] = [
    ("Aries", "เมษ"),
    ("Taurus", "พฤษภ"),
    ("Gemini", "เมถุน"),
    ("Cancer", "กรกฎ"),
    ("Leo", "สิงห์"),
    ("Virgo", "กันย์"),
    ("Libra", "ตุลย์"),
    ("Scorpio", "พิจิก"),
    ("Sagittarius", "ธนู"),
    ("Capricorn", "มังกร"),
    ("Aquarius", "กุมภ์"),
    ("Pisces", "มีน"),
];

fn sign(value: &str) -> Option<u8> {
    let v = value.trim();
    SIGNS
        .iter()
        .position(|(en, th)| {
            v.eq_ignore_ascii_case(en)
                || v.strip_prefix("ราศี").unwrap_or(v) == *th
                || v == format!("{en} (ราศี{th})")
        })
        .map(|i| i as u8)
}

impl NatalChartInterpretation {
    pub fn placements(&self) -> Option<[u8; 5]> {
        Some([
            sign(&self.sun_sign)?,
            sign(&self.moon_sign)?,
            sign(&self.rising_sign)?,
            sign(&self.venus_sign)?,
            sign(&self.mars_sign)?,
        ])
    }

    /// Symmetric whole-sign heuristic for entertainment. No degrees or house cusps
    /// are available. Compare Sun, Moon, rising and both Venus/Mars directions.
    pub fn alignment(&self, other: &Self) -> Option<u8> {
        let a = self.placements()?;
        let b = other.placements()?;
        let mut total = 0u16;
        for (i, j, w) in [(0, 0, 20), (1, 1, 30), (2, 2, 10), (3, 4, 20), (4, 3, 20)] {
            let gap = a[i].abs_diff(b[j]);
            let points = match gap.min(12 - gap) {
                0 | 4 => 100,
                2 => 80,
                6 => 50,
                1 | 5 => 35,
                _ => 20,
            };
            total += points * w;
        }
        Some((total / 100) as u8)
    }
}

impl NatalChartInterpretation {
    pub fn from_signs(values: [String; 5]) -> Result<Self, String> {
        let mut ids = [0usize; 5];
        for (i, value) in values.iter().enumerate() {
            ids[i] = usize::from(sign(value).ok_or("กรอกราศีทั้ง 5 ตำแหน่งเป็นชื่อไทยหรืออังกฤษ")?);
        }
        let [sun, moon, rising, venus, mars] = ids.map(|i| SIGNS[i].1);
        let summary_text = format!(
            "ตำแหน่งที่กรอก: อาทิตย์ {sun} · จันทร์ {moon} · ลัคนา {rising} · ศุกร์ {venus} · อังคาร {mars}. ยังไม่มีการแปลความหมายหรือคำนวณความเข้ากันได้"
        );
        Ok(Self {
            sun_sign: sun.into(),
            moon_sign: moon.into(),
            rising_sign: rising.into(),
            venus_sign: venus.into(),
            mars_sign: mars.into(),
            dominant_element: "unknown".into(),
            compatible_signs: vec![],
            compatible_elements: vec![],
            summary_text,
        })
    }

    /// Accept only unambiguous labelled rows, never guess positions from a wheel.
    pub fn from_table(text: &str) -> Result<Self, String> {
        let mut values: [String; 5] = Default::default();
        for line in text.lines() {
            let mut parts = line
                .split(|c: char| !c.is_ascii_alphabetic())
                .filter(|s| !s.is_empty());
            let index = match parts.next().unwrap_or("").to_ascii_lowercase().as_str() {
                "sun" => 0,
                "moon" => 1,
                "asc" | "ascendant" | "rising" => 2,
                "venus" => 3,
                "mars" => 4,
                _ => continue,
            };
            let mut signs = parts.filter(|s| sign(s).is_some());
            if let Some(v) = signs.next() {
                if !values[index].is_empty() || signs.next().is_some() {
                    return Err("ตรวจพบตำแหน่งดาวซ้ำ กรุณากรอกเอง".into());
                }
                values[index] = v.into();
            }
        }
        Self::from_signs(values)
    }
}

#[test]
fn table_requires_all_labels() {
    let text = "Sun Leo\nMoon Taurus\nASC: Aries\nVenus in Pisces\nMars 15 Libra";
    let chart = NatalChartInterpretation::from_table(text).unwrap();
    assert_eq!(chart.placements(), Some([4, 1, 0, 11, 6]));
    assert!(NatalChartInterpretation::from_table(&format!("{text}\nSun Gemini")).is_err());
    assert!(NatalChartInterpretation::from_table("Sun Leo").is_err());
}

#[test]
fn entered_signs_do_not_create_dominant_element_or_compatibility_claims() {
    let reading = NatalChartInterpretation::from_signs(
        ["Aries", "Leo", "Taurus", "Gemini", "Pisces"].map(str::to_owned),
    )
    .unwrap();
    assert_eq!(reading.dominant_element, "unknown");
    assert!(reading.compatible_signs.is_empty());
    assert!(reading.compatible_elements.is_empty());
    assert!(!reading.summary_text.contains("สมพงศ์"));
}

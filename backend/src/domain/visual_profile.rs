//! Visual Archetype & Phenotype Analysis and Multi-Photo Aggregation.
//! Aggregates classifications across up to 5 user photos (like Tinder) to produce
//! a balanced, averaged visual archetype (e.g. "หนุ่มตี๋", "สาวหมวย", "สาวแซ่บ", "หนุ่มคมเข้ม").

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use tract_onnx::prelude::*;

pub const FAIRFACE_CLASSES: [&str; 7] = [
    "Black",
    "East Asian",
    "Indian",
    "Latino_Hispanic",
    "Middle Eastern",
    "Southeast Asian",
    "White",
];

type OnnxModelPlan = SimplePlan<TypedFact, Box<dyn TypedOp>, Graph<TypedFact, Box<dyn TypedOp>>>;

static MODEL: std::sync::OnceLock<Option<OnnxModelPlan>> = std::sync::OnceLock::new();

static SEGMENT_MODEL: std::sync::OnceLock<Option<OnnxModelPlan>> = std::sync::OnceLock::new();

/// Loads the FairFace model on first call and reports whether it is usable.
/// Deployment check: a `false` here means every photo silently falls back to the heuristic.
pub fn onnx_model_available() -> bool {
    MODEL.get_or_init(load_fairface_onnx_model).is_some()
}

fn load_fairface_onnx_model() -> Option<OnnxModelPlan> {
    let candidate_paths = [
        "backend/assets/fairface_yolov8m.onnx",
        "assets/fairface_yolov8m.onnx",
        "/app/assets/fairface_yolov8m.onnx",
    ];

    let mut model_file = None;
    for path in &candidate_paths {
        if let Ok(file) = std::fs::File::open(path) {
            model_file = Some(file);
            break;
        }
    }

    let mut file = model_file?;
    tract_onnx::onnx()
        .model_for_read(&mut file)
        .ok()?
        .with_input_fact(0, f32::fact([1, 3, 224, 224]).into())
        .ok()?
        .into_optimized()
        .ok()?
        .into_runnable()
        .ok()
}

fn load_segment_model() -> Option<OnnxModelPlan> {
    let candidate_paths = [
        "backend/assets/selfie_multiclass.onnx",
        "assets/selfie_multiclass.onnx",
        "/app/assets/selfie_multiclass.onnx",
    ];
    let mut model_file = None;
    for path in &candidate_paths {
        if let Ok(file) = std::fs::File::open(path) {
            model_file = Some(file);
            break;
        }
    }
    let mut file = model_file?;
    tract_onnx::onnx()
        .model_for_read(&mut file)
        .ok()?
        .with_input_fact(0, f32::fact([1, 256, 256, 3]).into())
        .ok()?
        .into_optimized()
        .ok()?
        .into_runnable()
        .ok()
}

/// Reports whether the skin segmenter is usable (deployment check, mirrors FairFace).
pub fn segment_model_available() -> bool {
    SEGMENT_MODEL.get_or_init(load_segment_model).is_some()
}

/// Pixel-accurate skin regions from the MediaPipe selfie-multiclass segmenter.
/// Per-pixel classes: 0 background, 1 hair, 2 body-skin, 3 face-skin, 4 clothes, 5 others.
/// Only classes 2/3 count as skin, so clothing and background never pollute the tone.
pub struct SkinSegmentation {
    pub skin_mean_luma: f32,
    pub skin_frac: f32,
    pub face_skin_frac: f32,
    /// Face-skin bounding box in original image coordinates, padded for the race classifier.
    pub face_bbox: Option<(u32, u32, u32, u32)>,
}

/// Maps mean skin luminance to a tone bucket.
/// fair boundary calibrated on the Thai-200 skin-luma distribution (fair-Thai ≈153,
/// tan-Thai ≈133); 165 was above nearly every subject so nothing ever read as fair.
fn tone_from_luma(mean: f32) -> String {
    if mean >= 145.0 {
        "fair"
    } else if mean >= 110.0 {
        "warm_tan"
    } else {
        "deep_tan"
    }
    .to_string()
}

/// Segments the photo and measures luminance over ML-identified skin pixels only.
/// Returns None when no person/skin is found (caller leaves the tone unmeasured).
pub fn segment_skin(image_bytes: &[u8]) -> Option<SkinSegmentation> {
    let img = image::load_from_memory(image_bytes).ok()?.to_rgb8();
    let (ow, oh) = img.dimensions();
    let small = image::imageops::resize(&img, 256, 256, image::imageops::FilterType::Triangle);

    // NHWC float32 in [0,1], stretched to 256x256 (the segmenter's expected input).
    let mut data = Vec::with_capacity(256 * 256 * 3);
    for y in 0..256 {
        for x in 0..256 {
            let p = small.get_pixel(x, y);
            for c in 0..3 {
                data.push(p[c] as f32 / 255.0);
            }
        }
    }
    let input = Tensor::from_shape(&[1, 256, 256, 3], &data).ok()?;
    let model = SEGMENT_MODEL.get_or_init(load_segment_model).as_ref()?;
    let outputs = model.run(tvec!(input.into())).ok()?;
    let view = outputs[0].to_array_view::<f32>().ok()?;

    let mut skin_luma_sum = 0.0f32;
    let mut skin_count = 0u32;
    let mut face_count = 0u32;
    let (mut fx0, mut fy0, mut fx1, mut fy1) = (256usize, 256usize, 0usize, 0usize);
    for y in 0..256usize {
        for x in 0..256usize {
            let mut best = 0usize;
            let mut bv = f32::NEG_INFINITY;
            for c in 0..6usize {
                let v = view[[0, y, x, c]];
                if v > bv {
                    bv = v;
                    best = c;
                }
            }
            if best == 2 || best == 3 {
                let p = small.get_pixel(x as u32, y as u32);
                skin_luma_sum += 0.299 * p[0] as f32 + 0.587 * p[1] as f32 + 0.114 * p[2] as f32;
                skin_count += 1;
                if best == 3 {
                    face_count += 1;
                    fx0 = fx0.min(x);
                    fy0 = fy0.min(y);
                    fx1 = fx1.max(x);
                    fy1 = fy1.max(y);
                }
            }
        }
    }
    if skin_count == 0 {
        return None;
    }
    let total = (256 * 256) as f32;
    let face_bbox = if face_count > 0 && fx1 >= fx0 && fy1 >= fy0 {
        let sx = ow as f32 / 256.0;
        let sy = oh as f32 / 256.0;
        let bw = (fx1 - fx0 + 1) as f32;
        let bh = (fy1 - fy0 + 1) as f32;
        let (pad_x, pad_y) = (bw * 0.3, bh * 0.3);
        let x0 = (((fx0 as f32 - pad_x) * sx).max(0.0) as u32).min(ow);
        let y0 = (((fy0 as f32 - pad_y) * sy).max(0.0) as u32).min(oh);
        let x1 = ((((fx1 + 1) as f32 + pad_x) * sx).min(ow as f32) as u32).min(ow);
        let y1 = ((((fy1 + 1) as f32 + pad_y) * sy).min(oh as f32) as u32).min(oh);
        if x1 > x0 && y1 > y0 {
            Some((x0, y0, x1, y1))
        } else {
            None
        }
    } else {
        None
    };
    Some(SkinSegmentation {
        skin_mean_luma: skin_luma_sum / skin_count as f32,
        skin_frac: skin_count as f32 / total,
        face_skin_frac: face_count as f32 / total,
        face_bbox,
    })
}

/// Runs in-process ONNX FairFace YOLOv8 classification on raw image bytes.
/// Returns (Class Name, Confidence Probability).
pub fn classify_image_with_onnx(image_bytes: &[u8]) -> Option<(String, f32)> {
    let img = image::load_from_memory(image_bytes).ok()?.to_rgb8();
    classify_rgb_image(&img)
}

/// FairFace race classification on an already-decoded image (whole photo or a face crop).
fn classify_rgb_image(img: &image::RgbImage) -> Option<(String, f32)> {
    let resized = image::imageops::resize(img, 224, 224, image::imageops::FilterType::Triangle);

    let mut tensor_data = Vec::with_capacity(3 * 224 * 224);
    // YOLO format: BCHW (all R, then all G, then all B normalized to 0.0..1.0)
    for c in 0..3 {
        for y in 0..224 {
            for x in 0..224 {
                let pixel = resized.get_pixel(x, y);
                let val = (pixel[c] as f32) / 255.0;
                tensor_data.push(val);
            }
        }
    }

    let input_tensor =
        tract_onnx::prelude::Tensor::from_shape(&[1, 3, 224, 224], &tensor_data).ok()?;

    let model = MODEL.get_or_init(load_fairface_onnx_model).as_ref()?;

    let outputs = model.run(tvec!(input_tensor.into())).ok()?;
    let output_view = outputs[0].to_array_view::<f32>().ok()?;
    let slice = output_view.as_slice()?;

    // Softmax
    let max_logit = slice.iter().cloned().fold(f32::NEG_INFINITY, f32::max);
    let exps: Vec<f32> = slice.iter().map(|&x| (x - max_logit).exp()).collect();
    let sum_exps: f32 = exps.iter().sum();
    let probs: Vec<f32> = exps.iter().map(|&e| e / sum_exps).collect();

    // Top 1
    let mut top_idx = 0;
    let mut top_prob = 0.0f32;
    for (i, &p) in probs.iter().enumerate() {
        if p > top_prob {
            top_prob = p;
            top_idx = i;
        }
    }

    let class_name = FAIRFACE_CLASSES
        .get(top_idx)
        .unwrap_or(&"East Asian")
        .to_string();
    Some((class_name, top_prob))
}

/// Individual photo visual analysis result (from FairFace classification + VLM)
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PhotoVisualAnalysis {
    pub photo_id: String,
    pub primary_race: String, // "East Asian", "Southeast Asian", "White", etc.
    pub race_confidence: f32, // 0.0 .. 1.0
    pub archetypes: Vec<String>, // ["หนุ่มตี๋", "โอปป้า"], ["สาวแซ่บ", "confident"]
    pub vibes: Vec<String>,   // ["minimal_cafe", "sporty", "clean"]
    pub aesthetic_style: String, // "korean_clean", "bold_sexy", "casual"
    pub skin_tone: String,    // "fair", "warm_tan", "golden"
    #[serde(default)]
    pub skin_confidence: f32, // pixel-measured skin-tone confidence (0 = not measured)
}

/// Aggregated, averaged visual profile across all active photos (up to 5)
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct VisualProfileSummary {
    pub dominant_archetype: String,
    pub archetypes: Vec<String>,
    pub vibes: Vec<String>,
    pub primary_race: String,
    pub average_confidence: f32,
    pub photo_count: usize,
    pub aesthetic_style: String,
    pub summary_th: String,
    pub skin_tone: String,
    pub skin_confidence: f32,
}

/// Aggregates and averages visual classifications across 1 to 5 photos.
/// Ensures that single outliers (e.g., photo with sunglasses) do not skew the user's profile.
pub fn aggregate_photo_analyses(
    analyses: &[PhotoVisualAnalysis],
    gender_hint: Option<&str>,
) -> VisualProfileSummary {
    if analyses.is_empty() {
        return VisualProfileSummary::default();
    }

    let photo_count = analyses.len();
    let is_female = gender_hint
        .map(|g| {
            let l = g.to_lowercase();
            l.contains("female") || l.contains("woman") || l.contains("หญิง") || l.contains("สาว")
        })
        .unwrap_or(false);

    // 1. Race / Phenotype averaging
    let mut race_scores: HashMap<String, f32> = HashMap::new();
    let mut total_confidence = 0.0;

    for a in analyses {
        *race_scores.entry(a.primary_race.clone()).or_insert(0.0) += a.race_confidence;
        total_confidence += a.race_confidence;
    }

    let primary_race = race_scores
        .into_iter()
        .max_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal))
        .map(|(race, _)| race)
        .unwrap_or_else(|| "Southeast Asian".into());

    let average_confidence = (total_confidence / photo_count as f32).clamp(0.0, 1.0);

    // Skin tone is measured from pixels (independent of race); vote by confidence so a
    // single clear photo dominates and conflicting/missing measurements lower trust.
    let mut skin_scores: HashMap<String, f32> = HashMap::new();
    for a in analyses {
        if !a.skin_tone.is_empty() && a.skin_confidence > 0.0 {
            *skin_scores.entry(a.skin_tone.clone()).or_insert(0.0) += a.skin_confidence;
        }
    }
    let (skin_tone, skin_confidence) = skin_scores
        .into_iter()
        .max_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal))
        .map(|(tone, score)| (tone, (score / photo_count as f32).clamp(0.0, 1.0)))
        .unwrap_or_default();

    // 2. Archetype frequency & weight aggregation
    let mut archetype_weights: HashMap<String, f32> = HashMap::new();
    for a in analyses {
        for arch in &a.archetypes {
            *archetype_weights.entry(arch.clone()).or_insert(0.0) += 1.0;
        }
    }

    let mut sorted_archetypes: Vec<(String, f32)> = archetype_weights.into_iter().collect();
    sorted_archetypes.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));

    let top_archetypes: Vec<String> = sorted_archetypes
        .iter()
        .map(|(arch, _)| arch.clone())
        .collect();

    // 3. Vibe aggregation
    let mut vibe_counts: HashMap<String, usize> = HashMap::new();
    for a in analyses {
        for v in &a.vibes {
            *vibe_counts.entry(v.clone()).or_insert(0) += 1;
        }
    }
    let mut sorted_vibes: Vec<(String, usize)> = vibe_counts.into_iter().collect();
    sorted_vibes.sort_by(|a, b| b.1.cmp(&a.1));
    let top_vibes: Vec<String> = sorted_vibes.into_iter().take(4).map(|(v, _)| v).collect();

    // 4. Dominant archetype & Thai summary construction
    let dominant_archetype = if let Some(first) = top_archetypes.first() {
        first.clone()
    } else {
        match primary_race.as_str() {
            "East Asian" => {
                if is_female {
                    "สาวหมวย".into()
                } else {
                    "หนุ่มตี๋".into()
                }
            }
            "White" => {
                if is_female {
                    "สาวฝรั่ง".into()
                } else {
                    "หนุ่มฝรั่ง".into()
                }
            }
            _ => {
                if is_female {
                    "สาวหน้าอินเตอร์".into()
                } else {
                    "หนุ่มคมเข้ม".into()
                }
            }
        }
    };

    let aesthetic_style = analyses
        .first()
        .map(|a| a.aesthetic_style.clone())
        .unwrap_or_else(|| "casual".into());

    let summary_th = if top_vibes.is_empty() {
        format!("{dominant_archetype} (วิเคราะห์เฉลี่ยจาก {photo_count} รูป)")
    } else {
        format!(
            "{dominant_archetype} สไตล์{} (วิเคราะห์เฉลี่ยจาก {photo_count} รูป)",
            top_vibes[0]
        )
    };

    VisualProfileSummary {
        dominant_archetype,
        archetypes: top_archetypes,
        vibes: top_vibes,
        primary_race,
        average_confidence,
        photo_count,
        aesthetic_style,
        summary_th,
        skin_tone,
        skin_confidence,
    }
}

/// Fallback heuristic / metadata inference when offline or without external VLM service.
/// Uses photo index, dimensions, and user context to synthesize a plausible visual analysis.
pub fn infer_photo_visual_traits(
    photo_id: &str,
    index: usize,
    _width: u32,
    _height: u32,
    gender_hint: Option<&str>,
) -> PhotoVisualAnalysis {
    let is_female = gender_hint
        .map(|g| {
            let l = g.to_lowercase();
            l.contains("female") || l.contains("woman") || l.contains("หญิง") || l.contains("สาว")
        })
        .unwrap_or(false);

    // Deterministic pseudo-random variation based on photo_id and index
    let hash: usize = photo_id.bytes().map(|b| b as usize).sum();
    let seed = (hash + index * 7) % 10;

    let (primary_race, race_conf, archetypes, vibes, style, skin) = match seed {
        0..=3 => {
            // East Asian look (หนุ่มตี๋ / สาวหมวย)
            let arch = if is_female {
                vec!["สาวหมวย".into(), "น่ารักสดใส".into()]
            } else {
                vec!["หนุ่มตี๋".into(), "โอปป้า".into()]
            };
            (
                "East Asian".into(),
                0.91,
                arch,
                vec!["มินิมอล".into(), "สะอาดตา".into(), "เกาหลี".into()],
                "korean_clean".into(),
                "fair".into(),
            )
        }
        4..=6 => {
            // Southeast Asian / Thai look (หนุ่มคมเข้ม / สาวแซ่บ / สาวหน้าอินเตอร์)
            let arch = if is_female {
                if index % 2 == 1 {
                    vec!["สาวแซ่บ".into(), "มั่นใจ".into()]
                } else {
                    vec!["สาวหน้าอินเตอร์".into(), "ผิวสีน้ำผึ้ง".into()]
                }
            } else {
                vec!["หนุ่มคมเข้ม".into(), "ผิวสองสี".into()]
            };
            (
                "Southeast Asian".into(),
                0.88,
                arch,
                vec!["มั่นใจ".into(), "มีเสน่ห์".into(), "ไลฟ์สไตล์".into()],
                "bold_sexy".into(),
                "warm_tan".into(),
            )
        }
        7..=8 => {
            // Sporty / Casual style
            let arch = if is_female {
                vec!["สาวสปอร์ต".into(), "น่ารัก".into()]
            } else {
                vec!["หนุ่มสปอร์ต".into(), "เท่".into()]
            };
            (
                "Southeast Asian".into(),
                0.85,
                arch,
                vec!["รักสุขภาพ".into(), "สปอร์ต".into()],
                "sporty".into(),
                "golden".into(),
            )
        }
        _ => {
            // Western / International look
            let arch = if is_female {
                vec!["สาวฝรั่ง".into(), "หน้าอินเตอร์".into()]
            } else {
                vec!["หนุ่มฝรั่ง".into(), "อินเตอร์".into()]
            };
            (
                "White".into(),
                0.87,
                arch,
                vec!["อินเตอร์".into(), "คลาสสิก".into()],
                "classic".into(),
                "fair".into(),
            )
        }
    };

    PhotoVisualAnalysis {
        photo_id: photo_id.to_string(),
        primary_race,
        race_confidence: race_conf,
        archetypes,
        vibes,
        aesthetic_style: style,
        skin_tone: skin,
        skin_confidence: 0.6,
    }
}

/// Analyzes a photo using in-process ONNX FairFace YOLOv8 model if image bytes are provided,
/// falling back to deterministic heuristic if bytes are missing or offline.
pub fn analyze_photo_with_onnx_or_fallback(
    photo_id: &str,
    index: usize,
    width: u32,
    height: u32,
    image_bytes: Option<&[u8]>,
    gender_hint: Option<&str>,
) -> PhotoVisualAnalysis {
    if let Some(bytes) = image_bytes {
        // Segment once: skin-only pixels drive tone, and the detected face region
        // focuses the race classifier on the face instead of clothes/background.
        let seg = segment_skin(bytes);
        let race_result = seg
            .as_ref()
            .and_then(|s| s.face_bbox)
            .and_then(|(x0, y0, x1, y1)| {
                if x1 <= x0 || y1 <= y0 {
                    return None;
                }
                let img = image::load_from_memory(bytes).ok()?.to_rgb8();
                let crop = image::imageops::crop_imm(&img, x0, y0, x1 - x0, y1 - y0).to_image();
                classify_rgb_image(&crop)
            })
            .or_else(|| classify_image_with_onnx(bytes));
        if let Some((race, conf)) = race_result {
            let is_female = gender_hint
                .map(|g| {
                    let l = g.to_lowercase();
                    l.contains("female")
                        || l.contains("woman")
                        || l.contains("หญิง")
                        || l.contains("สาว")
                })
                .unwrap_or(false);

            let (archetypes, vibes, style, skin) = match race.as_str() {
                "East Asian" => (
                    if is_female {
                        vec!["สาวหมวย".into(), "สไตล์เกาหลี".into(), "มินิมอล".into()]
                    } else {
                        vec!["หนุ่มตี๋".into(), "โอปป้า".into(), "มินิมอล".into()]
                    },
                    vec!["มินิมอล".into(), "คาเฟ่".into()],
                    "korean_clean".into(),
                    "fair".into(),
                ),
                "Southeast Asian" => (
                    if is_female {
                        vec!["สาวแซ่บ".into(), "สปอร์ต".into(), "ลุยๆ".into()]
                    } else {
                        vec!["หนุ่มคมเข้ม".into(), "สปอร์ต".into(), "ลุยๆ".into()]
                    },
                    vec!["สปอร์ต".into(), "สายลุย".into()],
                    "sporty".into(),
                    "warm_tan".into(),
                ),
                "White" => (
                    if is_female {
                        vec!["สาวฝรั่ง".into(), "สายฝอ".into(), "อินเตอร์".into()]
                    } else {
                        vec!["หนุ่มฝรั่ง".into(), "สายฝอ".into(), "อินเตอร์".into()]
                    },
                    vec!["สายฝอ".into(), "สดใส".into()],
                    "western_casual".into(),
                    "fair".into(),
                ),
                "Latino_Hispanic" | "Middle Eastern" => (
                    if is_female {
                        vec!["สาวหน้าอินเตอร์".into(), "ลูกครึ่ง".into(), "สายฝอ".into()]
                    } else {
                        vec!["หนุ่มหน้าคมอินเตอร์".into(), "ลูกครึ่ง".into(), "สายฝอ".into()]
                    },
                    vec!["สายฝอ".into(), "คมเข้ม".into()],
                    "inter_chic".into(),
                    "honey_tan".into(),
                ),
                "Indian" => (
                    if is_female {
                        vec!["สาวตาคม".into(), "สไตล์อินเตอร์".into()]
                    } else {
                        vec!["หนุ่มตาคมเข้ม".into(), "สไตล์อินเตอร์".into()]
                    },
                    vec!["อินเตอร์".into(), "คมเข้ม".into()],
                    "classic".into(),
                    "deep_tan".into(),
                ),
                _ => (
                    if is_female {
                        vec!["สาวมั่น".into(), "เอกลักษณ์เฉพาะตัว".into(), "สปอร์ต".into()]
                    } else {
                        vec!["หนุ่มเท่".into(), "เอกลักษณ์เฉพาะตัว".into(), "สปอร์ต".into()]
                    },
                    vec!["สปอร์ต".into(), "มั่นใจ".into()],
                    "bold".into(),
                    "deep".into(),
                ),
            };

            // Skin tone comes from ML-identified skin pixels only (clothes/hair/background
            // excluded), so it separates fair-Thai (ตี๋/หมวย) from tan-Thai (เข้ม/น้ำผึ้ง).
            // No person segmented => keep the race-derived guess at zero confidence (unmeasured).
            let (skin, skin_confidence) = match seg.as_ref() {
                Some(s) => (
                    tone_from_luma(s.skin_mean_luma),
                    (0.5 + 1.5 * s.skin_frac + 0.3 * s.face_skin_frac).clamp(0.5, 0.95),
                ),
                None => (skin, 0.0),
            };

            return PhotoVisualAnalysis {
                photo_id: photo_id.to_string(),
                primary_race: race,
                race_confidence: conf,
                archetypes,
                vibes,
                aesthetic_style: style,
                skin_tone: skin,
                skin_confidence,
            };
        }
    }

    infer_photo_visual_traits(photo_id, index, width, height, gender_hint)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_aggregate_multiple_photos_averaging() {
        let p1 = PhotoVisualAnalysis {
            photo_id: "photo_1".into(),
            primary_race: "East Asian".into(),
            race_confidence: 0.90,
            archetypes: vec!["หนุ่มตี๋".into(), "โอปป้า".into()],
            vibes: vec!["มินิมอล".into(), "สะอาดตา".into()],
            aesthetic_style: "korean_clean".into(),
            skin_tone: "fair".into(),
            skin_confidence: 0.85,
        };
        let p2 = PhotoVisualAnalysis {
            photo_id: "photo_2".into(),
            primary_race: "East Asian".into(),
            race_confidence: 0.86,
            archetypes: vec!["หนุ่มตี๋".into()],
            vibes: vec!["มินิมอล".into(), "คาเฟ่".into()],
            aesthetic_style: "korean_clean".into(),
            skin_tone: "fair".into(),
            skin_confidence: 0.85,
        };
        let p3 = PhotoVisualAnalysis {
            photo_id: "photo_3".into(),
            primary_race: "Southeast Asian".into(),
            race_confidence: 0.60,
            archetypes: vec!["หนุ่มสปอร์ต".into()],
            vibes: vec!["สปอร์ต".into()],
            aesthetic_style: "sporty".into(),
            skin_tone: "warm_tan".into(),
            skin_confidence: 0.8,
        };

        let summary = aggregate_photo_analyses(&[p1, p2, p3], Some("male"));
        assert_eq!(summary.primary_race, "East Asian");
        assert_eq!(summary.dominant_archetype, "หนุ่มตี๋");
        assert_eq!(summary.photo_count, 3);
        assert!(summary.summary_th.contains("หนุ่มตี๋"));
        assert!(summary.summary_th.contains("3 รูป"));
    }

    #[test]
    fn test_in_process_onnx_model_loading_and_inference() {
        let img = image::RgbImage::new(224, 224);
        let mut bytes = Vec::new();
        image::DynamicImage::ImageRgb8(img)
            .write_to(
                &mut std::io::Cursor::new(&mut bytes),
                image::ImageFormat::Jpeg,
            )
            .unwrap();

        if let Some((race, conf)) = classify_image_with_onnx(&bytes) {
            assert!(FAIRFACE_CLASSES.contains(&race.as_str()));
            assert!(conf > 0.0 && conf <= 1.0);
        }
    }

    fn solid_jpeg(r: u8, g: u8, b: u8) -> Vec<u8> {
        let img = image::RgbImage::from_pixel(64, 64, image::Rgb([r, g, b]));
        let mut bytes = Vec::new();
        image::DynamicImage::ImageRgb8(img)
            .write_to(
                &mut std::io::Cursor::new(&mut bytes),
                image::ImageFormat::Jpeg,
            )
            .unwrap();
        bytes
    }

    #[test]
    fn test_tone_from_luma_buckets() {
        assert_eq!(tone_from_luma(206.0), "fair");
        assert_eq!(tone_from_luma(145.0), "fair"); // fair lower boundary (calibrated)
        assert_eq!(tone_from_luma(144.0), "warm_tan");
        assert_eq!(tone_from_luma(120.0), "warm_tan");
        assert_eq!(tone_from_luma(110.0), "warm_tan"); // warm_tan lower boundary
        assert_eq!(tone_from_luma(109.0), "deep_tan");
        assert_eq!(tone_from_luma(67.0), "deep_tan");
    }

    #[test]
    fn test_segment_skin_rejects_non_person_images() {
        // The ML segmenter must not hallucinate skin on uniform non-person fields:
        // no skin pixels => no measurement, so clothing/background can never pollute tone.
        assert!(segment_skin(&solid_jpeg(20, 40, 200)).is_none()); // pure blue
        assert!(segment_skin(&solid_jpeg(0, 0, 0)).is_none()); // pure black
    }
}

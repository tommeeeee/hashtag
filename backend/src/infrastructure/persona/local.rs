//! Network-free matching. This adapter deliberately has no HTTP client or API key.
use super::{
    ai_provider::{feature_embedding, ProviderPersonaAI},
    invalid, DIM,
};
use crate::{
    application::services::persona::PersonaAI,
    domain::{
        error::AppError,
        persona::{LexicalMatcher, Persona, SemanticMatcher},
    },
};
use async_trait::async_trait;
use serde_json::{json, Value};

pub struct LocalPersonaAI;

pub fn local_mode() -> bool {
    match super::setting("PERSONA_AI_MODE").as_deref() {
        Some("provider" | "demo") => false,
        None => super::setting("DEMO_MODE").as_deref() != Some("true"),
        _ => true,
    }
}

pub const MODEL: &str = "hashtag-th-shingles-v1-1536";

/// Strip JSON scaffolding and field names from the two retrieval documents.
/// Character shingles preserve partial Thai matches without a word segmenter.
pub fn embedding(input: &str) -> Vec<f32> {
    fn strings(v: &Value, out: &mut String) {
        match v {
            Value::String(s) => {
                out.push(' ');
                out.push_str(s)
            }
            Value::Array(xs) => {
                for x in xs {
                    strings(x, out)
                }
            }
            Value::Object(map) => {
                for (key, x) in map {
                    if !matches!(
                        key.as_str(),
                        "kind"
                            | "attribute"
                            | "dimension"
                            | "label"
                            | "ontology_path"
                            | "filter_type"
                    ) {
                        strings(x, out)
                    }
                }
            }
            _ => (),
        }
    }
    let mut text = String::new();
    if let Some((_, document)) = input.split_once(": ").filter(|(_, v)| v.starts_with('{')) {
        if let Some(Ok(v)) = serde_json::Deserializer::from_str(document)
            .into_iter::<Value>()
            .next()
        {
            strings(&v, &mut text)
        }
    } else {
        text.push_str(input)
    }
    let mut text = text.to_lowercase();
    for (alias, key) in [
        ("chulalongkorn university", "จุฬา"),
        ("จุฬาลงกรณ์มหาวิทยาลัย", "จุฬา"),
        ("coffee", "กาแฟ"),
        ("café", "คาเฟ่"),
        ("cafe", "คาเฟ่"),
        ("cats", "แมว"),
        ("dogs", "หมา"),
        ("สุนัข", "หมา"),
        ("running", "วิ่ง"),
        ("hiking", "เดินป่า"),
    ] {
        text = text.replace(alias, key);
    }
    feature_embedding(&text, DIM)
}

#[async_trait]
impl PersonaAI for LocalPersonaAI {
    fn mode(&self) -> &str {
        "local"
    }
    fn embedding_model(&self) -> &str {
        MODEL
    }
    async fn extract(&self, about: &str, want: &str) -> Result<Persona, AppError> {
        let mut p = ProviderPersonaAI::extract_rules(about, want)?;
        let prefs = &mut p.partner_preferences;
        if !want.trim().is_empty()
            && prefs.criteria.is_empty()
            && prefs.discovered_attributes.is_empty()
        {
            return Err(invalid(
                "ยังแยกสเปคนี้ไม่ได้ ลองระบุลุค มหาวิทยาลัย เงินเดือน งานอดิเรก หรือราศีให้ชัดเจน",
            ));
        }
        for c in &mut prefs.criteria {
            if c.attribute == "gender" {
                c.kind = "hard".into()
            }
        }
        Ok(p)
    }
    async fn embeddings(&self, texts: &[String]) -> Result<Vec<Vec<f32>>, AppError> {
        Ok(texts.iter().map(|s| embedding(s)).collect())
    }
    async fn judge_pairs(
        &self,
        _: &[(String, String)],
    ) -> Result<Box<dyn SemanticMatcher>, AppError> {
        Ok(Box::new(LexicalMatcher))
    }
    async fn chat_complete(
        &self,
        system: &str,
        message: &str,
        _: &[Value],
    ) -> Result<String, AppError> {
        let current = system
            .split_once("(Prompt 2): \"")
            .and_then(|(_, s)| s.split_once("\"\n"))
            .map(|(s, _)| s)
            .unwrap_or("");
        let text = message.trim();
        let repeat = ["หาเลย", "ขออีก", "ขอดูคน", "เริ่มหา"]
            .iter()
            .any(|m| text.starts_with(m))
            || text == "สเปคครบแล้ว หาเลย";
        let next = if repeat {
            None
        } else if let Some(add) = text.strip_prefix("เพิ่ม").filter(|_| !current.is_empty())
        {
            Some(format!("{current} {}", add.trim()))
        } else {
            Some(text.to_owned())
        };
        Ok(json!({"reply":if repeat{"ค้นหาตามสเปคที่บันทึกไว้"}else{"ลองค้นหาตามข้อความนี้ให้แล้ว"},"updated_partner_prompt":next,"show_people":true}).to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[tokio::test]
    async fn local_vectors_are_normalized_and_bilingual() {
        let ai = LocalPersonaAI;
        let vectors = ai
            .embeddings(&["coffee".into(), "กาแฟ".into(), "วิ่ง".into()])
            .await
            .unwrap();
        assert_eq!(vectors[0], vectors[1]);
        assert_ne!(vectors[1], vectors[2]);
        for v in vectors {
            super::super::validate_vector(&v, DIM).unwrap();
        }
        assert!(ai.extract("ชื่อ Mali ผู้หญิง", "ชอบกาแฟ").await.is_ok());
        assert!(ai.extract("ชื่อ Mali ผู้หญิง", "xyzunrecognized").await.is_err());
    }
}

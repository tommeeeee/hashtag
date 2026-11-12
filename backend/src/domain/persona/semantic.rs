//! General semantic similarity for spec matching — no hardcoded synonym tables.
//!
//! Spec understanding comes from two general signals, mirroring the hybrid RAG
//! engine used elsewhere in the app:
//!   1. Dense embedding cosine — a multilingual model in production (understands
//!      Thai slang, universities, appearance and attraction across languages), or
//!      a deterministic feature-hashing vectorizer in demo mode.
//!   2. Lexical BM25 + character n-gram overlap — script-agnostic, catches Thai
//!      substrings (no whitespace) and typos without any alias list.
//!
//! The matcher is an oracle injected into scoring so the domain stays pure and
//! deterministic; the application layer builds a dense-backed matcher from batch
//! embeddings, while unit tests use the lexical default.

use std::collections::{HashMap, HashSet};

/// Computes semantic similarity between two short spec/evidence texts in [0, 1].
pub trait SemanticMatcher: Send + Sync {
    fn similarity(&self, a: &str, b: &str) -> f64;
}

/// Canonical lookup key for a text's embedding (trim/lowercase/collapse spaces).
pub fn text_key(text: &str) -> String {
    text.trim()
        .to_lowercase()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// Word tokens plus character shingles. Thai has no whitespace, so character
/// 3-grams catch substring matches generally; no domain-specific alias list.
/// Shared by lexical scoring and the demo feature-hashing vectorizer.
pub fn semantic_tokens(text: &str) -> HashSet<String> {
    let lower = text.to_lowercase();
    let mut tokens = HashSet::new();
    for word in lower.split(|c: char| !c.is_alphanumeric()) {
        let chars: Vec<char> = word.chars().collect();
        if chars.len() < 2 {
            continue;
        }
        tokens.insert(word.to_string());
        let is_thai = chars.iter().any(|c| ('\u{0e00}'..='\u{0e7f}').contains(c));
        let width = if is_thai { 3 } else { 4 };
        if chars.len() >= width {
            for window in chars.windows(width) {
                tokens.insert(window.iter().collect::<String>());
            }
        }
    }
    tokens
}

/// Split a leading grammatical negator from its core, returning (negated, core).
/// These are function words (Thai ไม่/มิได้/ห้าม, English non-/no/not/avoid/never),
/// not a domain vocabulary list — negation polarity is general grammar.
fn negation_split(text: &str) -> (bool, &str) {
    for prefix in ["ไม่", "มิได้", "ห้าม", "non-", "non ", "no ", "not ", "avoid ", "never "] {
        if let Some(rest) = text.strip_prefix(prefix) {
            return (true, rest.trim_start());
        }
    }
    (false, text)
}

/// BM25-style lexical overlap normalized to [0, 1], with a substring fast path.
/// General and script-agnostic; carries no hardcoded vocabulary.
pub fn lexical_similarity(a: &str, b: &str) -> f64 {
    let x = text_key(a);
    let y = text_key(b);
    if x.is_empty() || y.is_empty() {
        return 0.0;
    }
    if x == y {
        return 1.0;
    }
    // Opposite polarity with the same core is a contradiction, not a substring
    // match: "ไม่สูบบุหรี่" (non-smoker) must NOT match "สูบบุหรี่" (smoker).
    let (neg_x, core_x) = negation_split(&x);
    let (neg_y, core_y) = negation_split(&y);
    if neg_x != neg_y
        && core_x.chars().count() >= 2
        && core_y.chars().count() >= 2
        && (core_x == core_y || core_x.contains(core_y) || core_y.contains(core_x))
    {
        return 0.0;
    }
    if x.chars().count() >= 2 && y.chars().count() >= 2 && (x.contains(&y) || y.contains(&x)) {
        return 0.95;
    }
    let q = semantic_tokens(&x);
    let d = semantic_tokens(&y);
    if q.is_empty() || d.is_empty() {
        return 0.0;
    }
    let doc_len = d.len() as f64;
    let avg_len = 25.0;
    let k1 = 1.2;
    let b = 0.75;
    let mut score = 0.0;
    for term in &q {
        if d.contains(term) {
            let tf = 1.0;
            score += (tf * (k1 + 1.0)) / (tf + k1 * (1.0 - b + b * (doc_len / avg_len)));
        }
    }
    (score / (q.len() as f64 * 1.5)).clamp(0.0, 1.0)
}

/// Dense cosine similarity in [0, 1].
pub fn cosine(a: &[f32], b: &[f32]) -> f64 {
    if a.is_empty() || a.len() != b.len() {
        return 0.0;
    }
    let dot: f32 = a.iter().zip(b.iter()).map(|(x, y)| x * y).sum();
    let na: f32 = a.iter().map(|x| x * x).sum::<f32>().sqrt();
    let nb: f32 = b.iter().map(|y| y * y).sum::<f32>().sqrt();
    if na == 0.0 || nb == 0.0 {
        0.0
    } else {
        (dot / (na * nb)).clamp(0.0, 1.0) as f64
    }
}

/// Pure lexical matcher (no embeddings). Default for unit tests and the structural
/// fallback when no dense vectors are available.
pub struct LexicalMatcher;

impl SemanticMatcher for LexicalMatcher {
    fn similarity(&self, a: &str, b: &str) -> f64 {
        lexical_similarity(a, b)
    }
}

/// Hybrid matcher backed by precomputed text embeddings. Fuses dense cosine with
/// lexical overlap by taking the stronger signal, so dense semantics add
/// cross-language recall without diluting strong lexical matches.
pub struct HybridMatcher {
    vectors: HashMap<String, Vec<f32>>,
    dense_weight: f64,
}

impl HybridMatcher {
    pub fn new(vectors: HashMap<String, Vec<f32>>, dense_weight: f64) -> Self {
        Self {
            vectors,
            dense_weight: dense_weight.clamp(0.0, 1.0),
        }
    }
}

impl SemanticMatcher for HybridMatcher {
    fn similarity(&self, a: &str, b: &str) -> f64 {
        let lexical = lexical_similarity(a, b);
        let dense = match (
            self.vectors.get(&text_key(a)),
            self.vectors.get(&text_key(b)),
        ) {
            (Some(va), Some(vb)) => cosine(va, vb),
            _ => 0.0,
        };
        lexical.max(self.dense_weight * dense).clamp(0.0, 1.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lexical_matches_substrings_without_aliases() {
        let m = LexicalMatcher;
        assert!(m.similarity("จุฬา", "จุฬาลงกรณ์") >= 0.9);
        assert!(m.similarity("หนุ่มตี๋", "ตี๋") >= 0.9);
        assert!(m.similarity("running", "running club") >= 0.8);
        assert!(m.similarity("แมว", "รักแมว") >= 0.8);
        assert_eq!(m.similarity("กาแฟ", "วิ่ง"), 0.0);
    }

    #[test]
    fn negation_polarity_blocks_false_substring_match() {
        let m = LexicalMatcher;
        // A negated spec and its affirmative core are opposites, not substring matches.
        assert_eq!(m.similarity("ไม่สูบบุหรี่", "สูบบุหรี่"), 0.0);
        assert_eq!(m.similarity("ไม่ดื่ม", "ดื่ม"), 0.0);
        assert_eq!(m.similarity("non-smoker", "smoker"), 0.0);
        assert_eq!(m.similarity("avoid smoking", "smoking"), 0.0);
        // Same polarity still matches normally.
        assert!(m.similarity("ไม่สูบบุหรี่", "ไม่สูบบุหรี่") >= 0.99);
        assert!(m.similarity("สูบบุหรี่", "สูบบุหรี่") >= 0.99);
    }

    #[test]
    fn dense_adds_cross_language_recall() {
        // Two different scripts with aligned vectors: lexical alone is 0, dense lifts it.
        let mut vectors = HashMap::new();
        vectors.insert(text_key("จุฬา"), vec![1.0, 0.0, 0.0]);
        vectors.insert(text_key("chulalongkorn university"), vec![0.98, 0.02, 0.0]);
        let m = HybridMatcher::new(vectors, 1.0);
        assert!(m.similarity("จุฬา", "Chulalongkorn University") >= 0.9);
        // Strong lexical matches are never diluted by dense noise.
        assert!(m.similarity("running", "running") >= 0.99);
    }

    #[test]
    fn cosine_bounds() {
        assert!((cosine(&[1.0, 0.0], &[1.0, 0.0]) - 1.0).abs() < 1e-6);
        assert_eq!(cosine(&[1.0, 0.0], &[0.0, 1.0]), 0.0);
        assert_eq!(cosine(&[], &[1.0]), 0.0);
    }
}

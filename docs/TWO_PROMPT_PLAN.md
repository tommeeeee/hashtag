# Two-prompt product — 6 November 2026

## Accepted UX
Phone OTP -> describe yourself -> describe desired partner -> review extracted evidence -> confirm -> reciprocal ranked matches and also-like recommendations -> interest/accept/chat. No required education/status/DOB/hobby form. The only explicit gate is adult attestation; an explicitly underage story is rejected. Attestation is not verified identity or age assurance.

## Architecture
- Domain: evidence-backed self facts vs partner criteria, canonical ontology, bidirectional hard eligibility, directional weighted alignment, harmonic reciprocal score and coverage.
- Application: private draft extraction, ownership/expiry, user confirmation, two embeddings, retrieval+ranking through ports.
- Infrastructure: OpenAI-compatible structured extraction/embeddings, versioned PostgreSQL persona index with two HNSW columns, atomic profile/vector publication; bounded deterministic SQLite demo.
- Presentation: versioned /v2/persona endpoints, native React Native wizard and match cards. Existing social endpoints retain consent/block behavior.

## Scoring contract
Hard criteria apply in both directions and never relax for also-like. Unknown hard facts are not assumed to match. Primary >=70; also-like >=40 and <70. Report weighted A->B, B->A, reciprocal harmonic mean, evidence coverage, matching/missing/conflicting criteria. Percentages are explainable rule alignment, not calibrated relationship success probability. Cosine similarity retrieves candidates; it is not displayed as a compatibility probability.

Ontology links related interests (wine/beer, cats/dogs, running/gym) with explicit paths and partial relatedness. Broader similarity does not satisfy a narrow hard requirement. No silent inference of illness, religion, income, clinical personality or psychological diagnoses. MBTI is self-reported only. Unprovided facts stay unknown. Research supplied by the user informs design; its empirical improvement claims have not been independently validated for this product.

## Review gates
Unit: source ownership, exact evidence, unknown vs hard, asymmetry, ontology and threshold boundaries. API: auth, drafts ownership/expiry, confirm-before-search, adult constraint, blocked/self exclusion, private source projection. Browser: OTP + two prompts + review + confirm + two-tier discovery + mutual acceptance/chat, phone viewport. Production provider failures fail closed. Real provider credentials, sustained load, native device/push delivery remain separate validation gates.

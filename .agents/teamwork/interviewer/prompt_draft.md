Build a full-stack dating matching application featuring a two-sided prompt UX where users submit free-form text describing themselves and their ideal partner, powered by an LLM-driven deep persona inference pipeline (GUMO, NEO-PI-R/HEXACO, Schwartz values, AIO/Bourdieu cultural capital, ISM mate selection) and a hybrid ontological and vector reciprocal matching engine.

Working directory: /Users/nammon/Documents/ChatGPT/New project/hastag
Integrity mode: development

## Requirements

### R1. Two-Sided Prompt Interface & Full-Stack Application
A full-stack web application providing a user interface with two distinct prompt input fields: (1) self-description (education, background, personality/lifestyle, pets, interests, etc.) and (2) desired partner criteria. The interface displays matched candidate profile cards showing mutual match percentages, detailed threshold and dimension breakdown explanations, and "You might also like" recommendations for candidates with adjacent or relaxed compatibility.

### R2. Taxonomy-Guided Two-Sided Persona Extraction
An LLM extraction pipeline using OpenAI (or compatible API) that strictly separates self-identity vectors from partner preference vectors across the 6-layer human inference taxonomy: GUMO/UserML situational triples with durability tags, psychometrics (NEO-PI-R 30 facets and HEXACO honesty-humility), Schwartz 19 Refined Values (with attained/constrained stance), AIO lifestyle & Bourdieu cultural capital (taste segmentation and habitus), and mate selection criteria (ISM dimensions, dealmakers, dealbreakers).

### R3. Hybrid Ontological & Vector Reciprocal Matching Engine
A reciprocal matching engine utilizing local vector storage (such as Chroma or in-memory vector store) for unstructured semantic embeddings combined with graph/tree-based ontological distance calculations (such as Wu & Palmer / Least Common Subsumer) for categorical lifestyle and taste structures. Mutual compatibility between candidates is calculated using RECON reciprocal scoring (harmonic mean of bidirectional satisfaction).

### R4. Match Scoring, Explainability & Alternative Recommendations
A scoring module that computes overall match percentages, exposes transparent dimension-level alignment and dealbreaker evaluation, and identifies near-threshold or complementary profiles ("You might also like") based on shared cultural capital or compatible value continuums.

## Verification Resources
The team will implement a synthetic profile generator and benchmark evaluation suite producing diverse persona test pairs across the 6 inference layers to validate extraction accuracy, reciprocal scoring correctness, and UI responsiveness.

## Acceptance Criteria

### User Interface & Prompt Flow
- [ ] Web UI accepts both self-description and partner-preference free-text inputs without mandatory structured form fields.
- [ ] Matching results display candidate cards showing mutual match percentage, dimensional breakdown rationale, and "You might also like" candidates.

### Persona Extraction & Inference
- [ ] Extraction pipeline separates self-profile attributes from partner-preference attributes without preference ownership confusion.
- [ ] Extracted profiles capture attributes across the 6 research layers (GUMO triples, psychometric facets, Schwartz values, AIO/cultural capital, and dealmakers/dealbreakers).

### Matching Engine & Recommendation
- [ ] Reciprocal matching computes bidirectional fit using harmonic mean (RECON) combining vector similarity and ontological distance.
- [ ] Dealbreaker violations definitively lower or disqualify candidate compatibility scores.
- [ ] Explanations accurately detail overlapping cultural, personality, or value dimensions for each match.

### Verification Suite
- [ ] Automated benchmark test suite runs against synthetic test profiles and verifies end-to-end extraction, reciprocal matching, and ranking.

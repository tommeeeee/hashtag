# BRIEFING — 2026-11-06T03:00:00Z

## Mission
Supervise end-to-end development of full-stack deep persona inference dating application with two-sided prompt UX and hybrid reciprocal matching engine.

## 🔒 My Identity
- Archetype: sentinel
- Working directory: /Users/nammon/Documents/ChatGPT/New project/hastag/.agents/teamwork/sentinel/
- Orchestrator: 76efe3e1-c312-4c06-8fe0-9630ff31bab6
- Victory Auditor: [to be spawned on victory claim]

## 🔒 Key Constraints
- No technical decisions — relay only
- Victory Audit is MANDATORY before reporting completion
- Must not write code, analyze problems, or make technical decisions
- Keep context ultra-light
- Two-sided prompt UX without mandatory structured forms
- Strictly separate self-identity vectors from partner-preference vectors across 6-layer taxonomy
- Hybrid ontological distance (Wu & Palmer / LCS) + semantic vector reciprocal matching (RECON harmonic mean)
- Transparent match explainability and alternative candidate recommendations
- Automated benchmark test suite with synthetic profiles
- Must integrate directly with and build upon existing hybrid RAG architecture (`HybridRagEngine`, RAG chunking, two-way breakdown, aspect sub-queries)
- STRICT BAN ON HARDCODED FILTERS & KEYWORD MAPS: All persona attributes must be dynamically extracted by LLM agent from user stories (label, value, evidence span, confidence, filter type, ontology path, vibe vector)
- UI must render dynamic extracted attribute lists grouped by category — NO fixed rows with "ยังไม่ได้ระบุ" placeholders
- Backend JSON schema & QueryPlanner must use open-ended dynamic attribute arrays and LLM ontology paths, not fixed demographic slots or hardcoded hashtag clusters
- Live LLM extraction is primary path; demo extractor is strictly offline fallback and never presented as keyword map in UI
- Gemini API Support: System must support Google Gemini (AI Studio key) via OpenAI-compatible endpoint (`generativelanguage.googleapis.com/v1beta/openai`), accepting `GEMINI_API_KEY` alias, `gemini-3.5-flash-lite` model (deprecated 2.5-flash), and `gemini-embedding-001` (dimension matched). Use recorded JSON fixtures for offline tests, update `.env.example`, and never commit API keys.
- Core Pipeline Architecture: Atomic Node-to-Node RAG matching (Self Nodes stored & embedded in RAG vector store; Preference Nodes queried against candidate Self Nodes).
- Research Taxonomy Role: Prompt guidance only (GUMO, NEO-PI-R/HEXACO, Schwartz, AIO/Bourdieu, ISM) as an interpretive lens and optional enrichment tags; STRICTLY NO fixed forms, fixed enums, or hardcoded keyword/hashtag clusters.
- Reciprocal Scoring: Aggregate node satisfaction (embeddings + dynamic Wu&Palmer on LLM paths + vibe cosine; 2.5-3.5x dealbreaker penalty) combined via RECON harmonic mean, outputting threshold bands ("strong match", "you might also like") and explainable matched node pairs.
- Defer IRIS feedback loop and budget calibrator UI.
- Separated User Flow: Prompt 1 is strictly Identity Onboarding (one-time setup, persisted in RAG store, editable on Profile screen, never merged into search queries). Prompt 2 is an independent multi-turn Conversational Search chat screen (agent probes/refines criteria, queries candidate self nodes). Monolithic 3-step combined flow is removed. Primary match score is one-way satisfaction with reciprocal harmonic-mean shown as mutual indicator when candidate has saved preferences.
- Decoupled API Contracts: Explicit separation between `/api/profile/identity` (Prompt 1 onboarding and profile edits) and `/api/matches/search` or conversational chat endpoint (Prompt 2 independent exploration turns).

## Routing Decision
- **Path**: General (`teamwork_orchestrator`)
- **Rationale**: Full-stack multi-component engineering project spanning UI, LLM extraction pipeline, vector/ontological matching engine, and evaluation benchmarks. Not document review, not pure math proof, not a single light code fix.
- **Pre-flight audit**: Not required for General path.

## User Context
- **Last user request**: Authoritative definition of core product pipeline: Self Nodes (embedded in RAG store) vs Preference Nodes (query against candidates); research taxonomy as prompt guidance only; bidirectional RECON node matching with dynamic Wu&Palmer and explainability.
- **Pending clarifications**: Orchestrator calculating milestone plan changes to report back.
- **Delivered results**: [none]

## Project Status
- **Phase**: in progress (Orchestrator aligning PROJECT.md, milestone plan, and acceptance criteria to the atomic Node-to-Node RAG pipeline)

## Victory Audit Status
- **Triggered**: no
- **Verdict**: pending
- **Retry count**: 0

## Artifact Index
- /Users/nammon/Documents/ChatGPT/New project/hastag/.agents/teamwork/ORIGINAL_REQUEST.md — Authoritative approved task prompt

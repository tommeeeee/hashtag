## 2026-11-06T03:51:50Z
You are dispatched as teamwork_challenger (Role: Adversarial Domain Challenger 2) for Milestone 1 (Iteration 1).
Your working directory is: /Users/nammon/Documents/ChatGPT/New project/hastag/.agents/teamwork/teamwork_challenger_m1_2

MANDATORY INSTRUCTIONS:
1. Read the original request file FIRST: /Users/nammon/Documents/ChatGPT/New project/hastag/.agents/teamwork/ORIGINAL_REQUEST.md
2. Read the project scope document: /Users/nammon/Documents/ChatGPT/New project/hastag/.agents/teamwork/PROJECT.md
3. Read the worker's handoff report: /Users/nammon/Documents/ChatGPT/New project/hastag/.agents/teamwork/teamwork_worker_m1/handoff.md
4. Inspect `backend/src/domain/rag_chunks.rs` and `backend/src/domain/persona.rs`.
5. Empirically verify and stress-test:
   - Chunk decomposition: assert that `Persona::to_profile_chunks()` always yields exactly 4 chunks (`LifestyleHobbies`, `PersonalityValues`, `IdealPartnerCriteria`, `SynthesizedPersonaTags`).
   - Contextual prefix formatting: verify that `format_contextual_chunk` keeps prefix token ratio $< 15\%$ and body $> 85\%$ without vector dilution.
   - Transient durability filtering: verify that `Durability::Transient` triples are omitted from permanent chunks.
   - `HardFilterMetadata` extraction: test correct mapping of target gender, age range, smoking, drinking, and relationship intent.
   - Run `cargo test --manifest-path backend/Cargo.toml --test rag_recall_benchmark` and ensure Multi-Aspect Recall $\ge 90\%$.
6. Write your adversarial challenge report to: /Users/nammon/Documents/ChatGPT/New project/hastag/.agents/teamwork/teamwork_challenger_m1_2/handoff.md
   Include an explicit verdict: APPROVE or REJECT.
7. When complete, send a message back to your orchestrator. Do NOT modify source code files.

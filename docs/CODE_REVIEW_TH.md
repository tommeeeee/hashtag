# รีวิวโค้ดและปรับโครงสร้าง Backend (hastag)

อัปเดต: 2026-11-06 · ขอบเขต: `backend/` (Rust / Axum / SeaORM)

สถานะปัจจุบัน

- `cargo check --tests` ผ่าน ไม่มี warning
- `cargo test --lib -- --test-threads=4` ผ่าน 95/95
  (เดิม 100 เคส; 5 เคสที่หายไปเป็นเทสของ `AuthService` รุ่นเก่าที่ถูกลบ เพราะไม่มี production path ใช้งานแล้ว — เส้นทาง auth จริงยังมีเทสครอบใน `application/tests.rs`)
- โครงสร้างแยก handler / service / usecase เรียบร้อย
- ไฟล์รุ่นเก่าที่ไม่ได้อยู่ใน module tree ถูกย้ายไป `backend/legacy/`

---

## 1. สรุปผู้บริหาร

โค้ดเดิมรวม HTTP handler, auth flow, business logic และการเรียก provider ไว้ในไฟล์เดียว ทำให้ทดสอบยากและแก้จุดหนึ่งกระทบหลายทาง รอบนี้แยกชั้นตาม Clean Architecture แล้ว โดยที่ `presentation` ไม่รู้จัก SeaORM/Redis/Kafka เลย และ `application` ไม่รู้จัก Axum

สิ่งที่ยังเป็นความเสี่ยงหลักไม่ใช่ภาษา Rust หรือ Axum แต่คือ **การเรียก LLM แบบ synchronous ต่อ request**, **การสกัด criteria ซ้ำสองรอบใน v1**, **ไม่มี idempotency/queue สำหรับงาน extraction** และ **ไม่มี pagination** ซึ่งทั้งหมดนี้จะชนเพดานก่อนถึงระดับล้าน concurrent

---

## 2. โครงสร้างใหม่

```text
backend/src/
├── domain/                     # entity, persona scoring, validation, error — ไม่พึ่งชั้นอื่น
│   ├── entities.rs
│   ├── persona.rs              # score_pair, validate_persona, asymmetric penalties
│   ├── rag_chunks.rs
│   └── error.rs
├── application/
│   ├── ports.rs                # dependency-inversion contracts (Repository, Matcher, OtpPort, ...)
│   ├── query_planner.rs        # deterministic fallback (ไม่ใช้ LLM)
│   ├── services/               # service layer
│   │   ├── mod.rs              # Services container + builders
│   │   ├── support.rs          # reusable primitives (normalize/hash/cache key/auth helper)
│   │   └── persona.rs          # PersonaAI / PersonaIndex contracts + PersonaServices
│   ├── usecases/               # use-case layer: 1 capability = 1 module
│   │   ├── auth.rs
│   │   ├── matching.rs
│   │   ├── profile.rs
│   │   ├── social.rs
│   │   ├── notifications.rs
│   │   └── persona.rs
│   └── tests.rs
├── infrastructure/             # adapters implementing ports
│   ├── store.rs                # SeaORM repository (SQLite / PostgreSQL + pgvector)
│   ├── adapters.rs             # Redis, Argon2, ProviderMatcher
│   ├── persona.rs              # PersonaAI provider + PersonaStore
│   ├── matching.rs             # vector/hybrid retrieval + hard filters
│   └── hybrid_rag.rs
├── presentation/
│   └── http/
│       ├── mod.rs              # router + AppState + token extraction
│       ├── middleware.rs       # load shed, per-user rate limit, bearer auth
│       ├── error.rs            # AppError/RateLimited -> HTTP status
│       └── handlers/           # handler layer แยกตาม capability
│           ├── auth.rs
│           ├── profile.rs
│           ├── matching.rs
│           ├── persona.rs
│           ├── social.rs
│           ├── notifications.rs
│           └── ws.rs
├── composition.rs              # composition root: ที่เดียวที่เลือก adapter จริง
├── lib.rs
└── main.rs
```

### บทบาทของแต่ละชั้น

| ชั้น | ไฟล์ตัวแทน | หน้าที่ | ห้ามทำ |
|---|---|---|---|
| Handler | `presentation/http/handlers/*` | parse HTTP, auth, quota, แปลง error, เรียก usecase | ห้ามมี business rule หรือ SQL |
| Middleware | `presentation/http/middleware.rs:23,68,125` | load shedding, rate limit, bearer token | ห้ามผูกกับ usecase ใดตัวหนึ่ง |
| Use case | `application/usecases/*` | orchestrate 1 capability ให้ครบตาม business flow | ห้ามรู้จัก Axum หรือ SeaORM |
| Service | `application/services/mod.rs:21` | container ของ dependency + primitive ที่ใช้ร่วมกัน | ห้าม import usecase |
| Port | `application/ports.rs` | trait ที่ application ต้องใช้ | ห้ามมี implementation |
| Adapter | `infrastructure/*` | implement port ด้วย Postgres/Redis/Kafka/LLM | ห้ามมี HTTP handler |
| Composition root | `composition.rs:497,528` | ประกอบทุกอย่างเข้าด้วยกัน + spawn outbox relay | ห้ามมี business rule |
| Domain | `domain/*` | rule ที่บริสุทธิ์และ deterministic | ห้ามมี I/O |

### กฎการพึ่งพา

```text
presentation ──► application ──► domain
      │                ▲
      └──► infrastructure ──┘        (implement ports)

composition ──► ทุกชั้น (จุดเดียวที่รู้จักของจริง)
```

ผลลัพธ์ที่ได้

- ทดสอบ usecase ได้โดยไม่ต้องเปิด HTTP server
- เปลี่ยน provider/LLM/Redis ได้โดยไม่แตะ handler
- handler บางลงและอ่านง่ายขึ้น (แยกไฟล์ตาม capability)
- route ทั้งหมดคงเดิม ไม่มี breaking change ต่อ mobile/e2e

---

## 3. สิ่งที่แก้ไขในรอบนี้

| ปัญหา | ตำแหน่ง | การแก้ |
|---|---|---|
| Redis ถูกสร้างหลาย instance ทำให้ rate limit/OTP/cache/WS ไม่แชร์ state | `composition.rs:528-578`, `application/services/mod.rs:57-80` | ใช้ adapter ตัวเดียวส่งผ่าน builder ทุก port |
| WebSocket เปิด Redis subscriber ต่อ socket | `presentation/http/handlers/ws.rs:117-121` | ใช้ subscriber ระดับ process ตัวเดียว แล้ว fanout ผ่าน local broadcast |
| v2 matches ทำ N+1 (block lookup ต่อ candidate) | `application/usecases/persona.rs:134-136` | โหลด blocked peers ครั้งเดียว + `truncate(MAX_MATCH_POOL)` ก่อน scoring |
| scoring หนักบล็อก async runtime | `application/usecases/persona.rs:139` | ย้ายไป `spawn_blocking` และจำกัด pool 300 |
| notification ถูกเขียนด้วย owner ผิดหลังย้ายข้อมูล | `presentation/http/handlers/notifications.rs:132-140` | clone owner เป็น `String` ก่อน move |
| demo OTP code ไม่ถูกส่งกลับใน response | `presentation/http/handlers/auth.rs:45-60,142-149` | คืน `demo_code` จาก `last_mock_code` |
| outbox relay retry ทั้ง batch เมื่อ event เดียว fail | `composition.rs:398-495` | backoff ต่อ event + ไม่หยุด event อื่น |
| test outbox ใช้ UUID เป็น text literal แต่ SeaORM bind เป็น BLOB บน SQLite | `composition.rs` (`test_process_single_outbox_event`) | bind UUID ผ่าน parameter ให้ตรงกับ production |
| demo parser จับ `cat` ใน `cats` / `dog` ใน `dogs` ทำให้ evidence หลุด word boundary และ validation ปฏิเสธ | `infrastructure/persona.rs` (`find_word_literal`) | จับ alias อังกฤษแบบ whole-word ทั้ง GUMO, traits, criteria และ AIO |
| `non-smoker` ถูกนับเป็น `Smoking` habit พร้อมกับ `Avoid_Smoking` | `infrastructure/persona.rs` (`demo_gumo_triples`) | ข้าม leaf `Smoking` เมื่อมี `Avoid_Smoking` แล้ว |
| `demo_code` หายเป็นครั้งคราวเมื่อ seed พร้อมกัน เพราะ `last_mock_code` ใช้ `try_read` แล้วชน write lock | `application/ports.rs`, `infrastructure/adapters.rs`, `presentation/http/handlers/auth.rs` | เปลี่ยนเป็น async trait method + `read().await` |
| `mutual_constraints` เขียนเป็น `!x.is_empty() \|\| true` อ่านแล้วเหมือน bug | `infrastructure/matching.rs:65` | ระบุชัดว่า v1 บังคับ reciprocity เสมอ |
| ไฟล์รุ่นเก่าค้างใน `src/` และมี `#[path]` include ที่ไม่มีใครใช้ | `infrastructure/adapters.rs` | ลบ include แล้วย้ายไฟล์ไป `backend/legacy/` |

---

## 4. ปัญหาที่ยังเหลือ (เรียงตามความสำคัญ)

### P1 — กระทบตรงต่อ scaling

1. **Extraction เรียก LLM แบบ synchronous ใน request**
   `application/usecases/persona.rs:52-66` เรียก `ai.extract` แล้วรอผลก่อนตอบ และสร้าง `draft_id` หลังเรียกเสร็จ (`:61`) ทำให้ retry จาก client สร้างงานซ้ำและกิน token ซ้ำ
   → ต้องเปลี่ยนเป็น job API (`202 Accepted` + `job_id`) และมี idempotency key

2. **v1 สกัด criteria ซ้ำสองรอบ**
   `application/usecases/matching.rs` สกัด criteria แล้วส่งเข้า `Matcher::search_with_criteria` แต่ `infrastructure/adapters.rs:267` ส่งต่อให้ `matching::search_store(prompt, user_id, store)` ซึ่ง **ไม่รับ criteria** และไปเรียก LLM สกัดใหม่เองที่ `infrastructure/matching.rs:1962`
   → criteria ที่ส่งมาถูกใช้แค่ทำ cache key; ต้อง thread criteria เข้า `search_store` หรือรวมเป็นรอบเดียว

3. **ไม่มี pagination**
   v1 จำกัด `LIMIT 50` แบบคงที่ (`infrastructure/matching.rs:1981`) และ v2 ตัด pool ที่ 300 (`application/usecases/persona.rs:136`) ไม่มี cursor/offset
   → user ที่มี candidate เยอะจะเห็นชุดเดิม ไม่สามารถไล่ต่อได้

4. **มี embedding cache แต่ไม่ได้ใช้ในเส้นทางจริง**
   port มี `get_query_embedding` / `set_query_embedding` (`application/ports.rs:46-47`) และ adapter implement แล้ว (`infrastructure/adapters.rs:644` เป็นต้น) แต่ `search_store` เรียก `provider.embeddings` ตรง ๆ
   → prompt ซ้ำต้องจ่ายค่า embedding ซ้ำทุกครั้ง

5. **โหมด SQLite/demo โหลด profile ทั้งหมดเข้า memory**
   `infrastructure/matching.rs:1943-1954` วน `store.list("profile", None)` แล้วค่อยกรอง
   → ใช้ได้เฉพาะ demo; production ต้องเป็น Postgres path เท่านั้น

### P2 — คุณภาพและความถูกต้อง

6. **notification fallback เป็น N+1**
   `presentation/http/handlers/notifications.rs:41-42` ตรวจ block ทีละรายการเมื่อ store ไม่รองรับ batch
   → ควร batch block lookup หรือใช้ query เดียว

7. **ISM criteria และ dealmakers ถูก validate แต่ไม่ถูกใช้คิดคะแนน**
   validate ที่ `domain/persona.rs:2217,2233` แต่ `score_pair` (`domain/persona.rs:2517`) ใช้เฉพาะ `criteria` + `dealbreakers`
   → 6-layer signal บางส่วนยังไม่ส่งผลต่ออันดับ

8. **v1 ตรวจ mutual constraints ด้วยการ match string แบบ hand-rolled**
   `infrastructure/matching.rs:1649-1702` ตรวจคำว่า "looking for a man", "over 25" ฯลฯ
   → เปราะกับภาษาไทย/รูปประโยคใหม่ ควรใช้ structured criteria จาก parser

9. **DB pool 16 ต่อ process และไม่มี PgBouncer**
   `infrastructure/store.rs:168`
   → ที่ replicas เยอะจะชน `max_connections` ของ Postgres

10. **ไม่มี global LLM concurrency budget**
    ไม่มี semaphore กลางหรือ distributed token bucket สำหรับ provider
    → provider จะถูกยิงพร้อมกันจน rate limit/ค่าใช้จ่ายพุ่ง

11. **outbox ที่ process แล้วไม่ถูก archive**
    `composition.rs:290-338` อัปเดต `processed_at` แต่แถวยังอยู่ตลอด
    → table โตเรื่อย ๆ ต้อง partition/archive ตามเวลา

12. **load shed เป็น per-process**
    `presentation/http/middleware.rs:23-57` ใช้ semaphore 1024 (ทั่วไป) / 128 (auth) และ timeout 45 วินาที
    → ปรับได้ แต่ไม่ใช่ admission control ระดับ cluster

---

## 5. ออกแบบรองรับ 1,000,000 concurrent prompts

### 5.1 แยก "concurrent" กับ "throughput" ให้ชัด

ตาม Little's law: `throughput ≈ concurrency / latency`

| สถานการณ์ | in-flight | p95 latency | throughput ที่ต้องรับ |
|---|---:|---:|---:|
| peak ระดับล้านคนกดพร้อมกัน แต่รอผลแบบ async | 1,000,000 | 60 s | ~16,700 req/s |
| ต้องการผลเร็วแบบ sync | 1,000,000 | 10 s | ~100,000 req/s |
| ต้องการผลเร็วมาก | 1,000,000 | 2 s | ~500,000 req/s |

ข้อสรุปที่สำคัญ: **ถ้าให้ LLM ทำงานใน request แบบ sync จะรองรับ 1M in-flight ไม่ได้ในทางเศรษฐศาสตร์** ต้องทำให้ extraction เป็นงาน async, cache ผลลัพธ์ และมี deterministic fallback

### 5.2 คอขวดจริง (เรียงตามขนาด)

1. **LLM output tokens** — แพงและช้าที่สุด, scale ด้วย GPU/continuous batching ไม่ใช่ด้วย CPU
2. **pgvector HNSW + filtered ANN** — filtered search ทำให้ index เลือกผิดแผนได้ง่าย
3. **Postgres connections / IO** — pool 16 ต่อ process ไม่พอเมื่อ replicas เยอะ
4. **Redis ops** — cache/rate limit/pubsub ต้องเป็น cluster
5. **WebSocket fanout** — 1M sockets ต้องกระจาย gateway และไม่ broadcast ข้ามทั้ง fleet
6. **CPU scoring** — ถูกที่สุด แต่ต้องจำกัด blocking thread pool

### 5.3 สถาปัตยกรรมเป้าหมาย

```text
1M clients
   │
   ▼
CDN / WAF ──► Global LB
   │
   ▼
API gateway (auth, quota, idempotency, request-id)
   │
   ▼
axum API replicas (stateless, autoscale)
   ├── read path: POST /v2/matches
   │      ├─ Redis result cache hit ──► 200 (p95 < 50 ms)
   │      └─ miss ──► retrieval + scoring workers ──► 200/202
   │
   └── write path: POST /v2/persona/extract
          └─ 202 Accepted {job_id} ──► Kafka  (partition by user_id)
                                          │
                                          ▼
                              Extraction worker pool (bounded)
                                          │
                              ┌───────────┴────────────┐
                              ▼                        ▼
                     LLM serving (vLLM)          deterministic
                     continuous batching         query_planner
                     JSON-schema decode          (fallback)
                              │
                              ▼
                     validate_persona ──► Postgres draft
                              │
                              ▼
                     persona.ready event ──► WS / push

Embedding service (batch 64–256) ──► pgvector
Retrieval service ──► Postgres read replicas (HNSW)
Scoring workers (CPU, spawn_blocking) ──► Redis result cache

Outbox ──► Kafka ──► Notification workers
                  └─► WS gateway fleet (Redis pub/sub ต่อ user shard)

Data: Postgres (partition/shard by user_id) + Redis Cluster + Kafka + object storage
Obs: OpenTelemetry, queue depth/age, tokens/s, cache hit ratio, pgvector latency
```

### 5.4 Sizing เบื้องต้น

| Component | เป้าหมาย | หมายเหตุ |
|---|---|---|
| API replicas | 8–16 ตัวสำหรับ ~17k rps ของ endpoint เบา | endpoint ที่ต้องรอ LLM ต้องตอบ 202 |
| Kafka | 64–128 partitions | partition key = `user_id` เพื่อรักษาลำดับงานของผู้ใช้คนเดียวกัน |
| Extraction workers | autoscale ตาม queue depth/age | จำกัด concurrency ต่อ provider |
| LLM | continuous batching + prefix cache + JSON schema | ใช้โมเดลเล็กสำหรับ extraction, โมเดลใหญ่เฉพาะรายที่กำกวม |
| Embedding | batch 64–256 | cache ตาม hash ของข้อความ |
| pgvector | read replica หลายตัว + PgBouncer | HNSW `m=16`, `ef_construction=64`, tune `ef_search` ตาม recall |
| Redis | cluster หลาย shard | result cache TTL ~900 s, embedding cache ~1800 s |
| WS gateway | 10–20 nodes (50k–100k conns/node) | ไม่ fanout ทั้ง fleet; ใช้ user shard |

### 5.5 หลักที่ต้องทำจริง 8 ข้อ

1. **Async job API**
   `POST /v2/persona/extract` → `202 + job_id`; ผลลัพธ์ส่งกลับทาง `GET /v2/persona/jobs/{id}` หรือ WebSocket
   ลด in-flight ที่ผูกกับ LLM และทำให้ retry ปลอดภัย

2. **Idempotency**
   key = `hash(user_id + self_prompt + partner_prompt + schema_version)` เก็บใน Redis/Postgres พร้อม TTL
   request ที่ซ้ำต้องได้ `job_id` เดิม ไม่สร้างงานใหม่

3. **Cache 3 ชั้น**
   - result cache: `(user_id, normalized_prompt, criteria_version)` → TTL 900 s (`application/usecases/matching.rs:62` มีอยู่แล้ว)
   - embedding cache: ใช้ `QueryCachePort` ที่มีอยู่ (`application/ports.rs:46`) แต่ยังไม่ถูกเรียกในเส้นทางจริง
   - persona record cache: หลีกเลี่ยงการอ่าน/parse persona ซ้ำในทุก request

4. **Global concurrency budget + fairness**
   distributed token bucket ต่อผู้ใช้ (มี Lua อยู่ที่ `infrastructure/adapters.rs:933`) + semaphore กลางต่อ provider
   เพื่อไม่ให้ผู้ใช้คนเดียวหรือ retry storm กิน quota ทั้งระบบ

5. **Backpressure ที่ถูกต้อง**
   เมื่อ queue ลึกเกิน SLO ให้ตอบ `429` พร้อม `Retry-After` (มี `HttpError::RateLimited` ใน `presentation/http/error.rs` แล้ว)
   และมี priority queue สำหรับ interactive vs batch

6. **Graceful degradation**
   ถ้า LLM ล่ม/ช้า ให้ใช้ `application/query_planner.rs` (deterministic) แทน และคืนผลจาก cache แบบ stale ได้
   ห้ามให้ทั้งระบบล้มเพราะ provider เดียว

7. **Data partitioning**
   partition/shard ด้วย `user_id`; outbox แยก partition ตามเวลาและ archive; index ให้ตรงกับ query จริง
   หลีกเลี่ยง filtered ANN ที่ต้องสแกนทั้งตาราง

8. **Observability + SLO**
   วัด p50/p95/p99 แยก stage (auth, extract, embed, retrieve, score), queue depth/age, tokens/s, GPU util, cache hit ratio, DB pool saturation
   SLO ตัวอย่าง: API availability 99.9%, cached matches p95 < 300 ms, uncached p95 < 4 s, extraction p95 < 8 s

### 5.6 ตารางข้อมูลที่ควรเพิ่ม

| ตาราง/โครงสร้าง | จุดประสงค์ |
|---|---|
| `match_jobs(id, user_id, prompt_hash, status, attempts, created_at, updated_at)` | ติดตามงาน async และ idempotency |
| unique index บน `(user_id, prompt_hash, schema_version)` | กันงานซ้ำ |
| `outbox_events` partition by month + archive table | คุมขนาดและต้นทุน index |
| Redis key `match:{user}:{prompt_hash}:{criteria_version}` | cache ผลลัพธ์ |
| Redis key `embed:{sha256}` | cache embedding |
| `match_pairs` (ถ้าต้องการอธิบายผลย้อนหลัง) | audit/explain โดยไม่เก็บ prompt ดิบ |

---

## 6. แผนดำเนินการ

| Phase | งาน | ผลลัพธ์ |
|---|---|---|
| 0 (ปัจจุบัน) | แยกชั้น, แก้ bug ที่ระบุใน §3, test ผ่าน 95/95 | โค้ดอ่านง่าย ทดสอบได้ |
| 1 | เพิ่ม job API + idempotency + queue; ใช้ embedding cache; เพิ่ม pagination | รับ traffic กระโดดได้โดยไม่กิน token ซ้ำ |
| 2 | แยก retrieval/scoring เป็น service; tune HNSW; เพิ่ม read replicas + PgBouncer | latency นิ่งที่หลักหมื่น rps |
| 3 | sharding ตาม `user_id`, WS gateway fleet, multi-region | รองรับ 1M in-flight ตาม SLO |

---

## 7. วิธีตรวจสอบ

```sh
cd backend
cargo check --tests
cargo test --lib -- --test-threads=4
```

ผลล่าสุด: check ผ่าน, test ผ่าน 95/95 (ดูหมายเหตุเรื่องเทสของ `AuthService` รุ่นเก่าด้านบน)

หมายเหตุ: ไฟล์รุ่นเก่าที่ไม่ถูก compile แล้วอยู่ใน `backend/legacy/` (`application_auth.rs`, `infrastructure_adapters_2.rs`, `presentation_http_2.rs`) เก็บไว้เพื่ออ้างอิงประวัติ ลบได้เมื่อไม่ต้องการแล้ว

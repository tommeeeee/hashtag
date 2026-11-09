# แผนแก้ Frontend–Backend ทุก flow ของ hastag

วันที่: 7 พฤศจิกายน 2026

สถานะ: Implement ส่วนหลักของ P0 แล้ว ได้แก่ LLM summaries/personality observations ผ่าน backend, strict structured output, review UI และ migration ผู้ใช้ synthetic 200/200 คนพร้อม semantic embeddings จริง ส่วน Home/social/session/media ที่ระบุในแผนใหญ่ยังต้องดำเนินงานตามลำดับ

ข้อกำหนดเพิ่มเติมที่ implement แล้ว: ชื่อ นามสกุล และอายุล็อกเมื่อบันทึกค่าครั้งแรก (ไม่มีรอบแก้เพิ่ม); เมืองและกิจกรรมปัจจุบันแก้ได้ต่อเนื่อง; ค้นหาแสดงหน้า Loading เต็มจอตาม reference และค่าเริ่มต้นแสดงการ์ดหลักทีละคนพร้อมปุ่มเปิดคำแนะนำเพิ่ม

## เป้าหมาย

ทุกปุ่มและหน้าจอต้องเรียก API ที่มี contract ชัดเจน และให้ผลที่ตรวจสอบย้อนกลับได้ตั้งแต่ request, authorization, use case, database/provider, response จนถึงสิ่งที่ UI แสดง การได้ HTTP 200 อย่างเดียวไม่ถือว่า flow ถูกต้อง

ขอบเขตหลักคือ App shell, OTP/session, Profile/persona, extraction/review/confirm, photos, Discover/refinement/deck, interest/accept/reject, chat/read receipts, notification/reconnect, History/insights, Home และ block/logout ทั้ง web และ native ต้องระบุผลทดสอบแยกกัน

## P0: LLM summaries และ personality analysis จริงสำหรับทั้ง 200 ผู้ใช้

ข้อกำหนดเพิ่มเติมจากผู้ใช้: การ feed ผู้ใช้ 200 คนต้องผ่าน API backend ไปเรียก LLM จริง เพื่อสรุปตัวตน วิเคราะห์แนวโน้มนิสัย/พฤติกรรม และแยก partner preferences ก่อนบันทึก confirmed persona และสร้าง embeddings จริง การลง raw fixture หรือใช้ demo parser/hash vectors ไม่นับว่างานนี้เสร็จ

### Input และการแยกความหมาย

- รับ structured identity, self story และ partner preferences เป็นข้อมูลคนละส่วน พร้อม source version
- วิเคราะห์ตัวตนจากสิ่งที่บุคคลนั้นเล่าเกี่ยวกับตนเอง; ความต้องการว่าอยากเจอคนแบบไหนเป็นข้อมูล preferences ไม่ใช่หลักฐานว่าตนเองมีนิสัยแบบนั้น
- Preferences อาจมี summary เรื่องรูปแบบความสัมพันธ์หรือปฏิสัมพันธ์ที่ต้องการ แต่ต้องระบุแหล่งข้อความและไม่ปะปนกับข้อสรุปเกี่ยวกับตัวบุคคล
- เก็บ raw inputs เสมอ; summary ไม่แทนที่ข้อความต้นฉบับหรือหลักฐานที่ใช้ตรวจ matching

### Output contract ที่ต้องเพิ่ม

- `self_summary`: สรุปตัวตนเป็นภาษาธรรมชาติที่อ่านรู้เรื่อง ครอบคลุมวิถีชีวิต ความสนใจ ค่านิยม และรูปแบบปฏิสัมพันธ์เท่าที่มีหลักฐาน
- `partner_summary`: สรุปสิ่งที่ต้องการในอีกฝ่าย พร้อมแยก likes, soft preferences และ explicit dealbreakers
- `explicit_traits`: facts/traits ที่ผู้ใช้กล่าวไว้ตรง ๆ พร้อม evidence และ source
- `personality_observations`: ข้อสังเกตจาก LLM เช่น sociability, self-presentation, authenticity หรือ performative tendencies เมื่อมีหลักฐานรองรับ
- แต่ละ observation มี `trait_key`, `interpretation`, `basis=explicit|inferred`, evidence quotes + source/offset, qualitative uncertainty, plausible alternative explanations และ review status; uncertainty เป็นการประเมินของโมเดล ไม่ใช่ความน่าจะเป็นที่ผ่านการสอบเทียบ
- `unknowns` และ `follow_up_questions`: เมื่อไม่มีหลักฐานพอให้ระบุว่าไม่ทราบและถามเพิ่ม แทนการสร้าง trait ให้ครบทุกหมวด
- `analysis_provenance`: provider/model, prompt/schema version, input hash, provider request reference ที่มีจริงหรือ backend request_id, processed_at และ processing mode

### กติกาสำหรับคำอย่าง performative

- เป้าหมายคือวิเคราะห์แนวโน้มการนำเสนอตัวเองและพฤติกรรม ไม่ประทับตราว่าคนคนหนึ่งเป็น performative โดยแน่นอน
- CEO, ความมั่งคั่งที่กล่าวอ้าง, ชอบ matcha, วิ่ง หรือทำ content เพียงอย่างเดียวไม่ใช่หลักฐานเพียงพอว่า performative; ต้องอธิบายความเชื่อมโยงกับข้อความและทางเลือกในการตีความ
- ถ้าข้อความระบุแรงจูงใจชัด เช่นทำกิจกรรมเพื่อภาพลักษณ์หรือการยอมรับ ให้เก็บเป็นข้อสังเกตที่มี evidence และขอบเขตตามบริบท
- ผู้ใช้จริงต้องเห็น แก้ไข หรือปฏิเสธ inferred observations ก่อนนำเป็น verified profile; ไม่แสดงข้อสังเกตที่ยังไม่รับรองต่อผู้อื่นในลักษณะข้อเท็จจริง
- Matching ใช้ explicit facts/preferences เป็นหลัก; inferred personality เป็น soft signal แบบจำกัดน้ำหนักและอธิบายได้ ไม่ใช้เป็น hard exclusion โดยอัตโนมัติ
- ไม่อนุมาน diagnosis หรือข้อมูลอ่อนไหวที่ไม่มีหลักฐานจากการวิเคราะห์นิสัย

### Backend pipeline ที่ต้องใช้เหมือนกันทั้ง UI และ seeder

1. Authenticate account และ validate structured identity + self story + partner preferences
2. POST `/v2/persona/extract` ผ่าน application use case ไป provider จริง สร้าง summaries, traits, observations และ preference criteria ใน structured output
3. Validate schema, source evidence/offsets, self-vs-partner separation, uncertainty และข้อขัดแย้ง; คืน draft ให้ review และไม่เขียนทับ confirmed persona เมื่อไม่ผ่าน
4. POST `/v2/persona/confirm` บันทึก version ที่ผ่าน review พร้อม raw inputs, summaries, observations และ provenance
5. สร้าง self/preference semantic embeddings ด้วย provider จริงจาก facts และ summaries ที่ได้รับอนุญาต; เก็บ field inclusion policy และ model version เพื่อไม่ให้ private/unsupported observations รั่วเข้า public matching
6. Publish confirmed persona และ vectors ให้สอดคล้องกัน; failure ต้องเป็น retryable job/draft state ไม่ใช่ profile ที่ดูพร้อมแต่ไม่มี vectors
7. GET persona, Discover และ Home ต้องอ่าน persona version เดียวกันและแสดง processing mode ตามจริง

### การย้ายชุดทดสอบ 200 คนจาก demo ไป provider

- อัปเดตผู้ใช้ seed ชุดเดิมทั้ง 200 IDs ผ่าน backend pipeline; รักษา IDs/relationships และข้อมูลผู้ใช้ที่เพิ่มเอง ไม่ reset DB รอบใหม่
- เพิ่ม self stories ที่มีความหลากหลายของพฤติกรรม/แรงจูงใจ/ค่านิยม ไม่ใช่สลับ keywords อย่างเดียว พร้อมกรณีที่ควรและไม่ควรอนุมาน performative
- Fixture ground truth ใช้ประเมินผลภายนอกเท่านั้น ห้ามส่งคำตอบเฉลยหรือ trait labels ที่ต้องการให้ LLM เพื่อทำให้ผลดูถูกต้อง
- Seeder ทำหน้าที่ orchestrate API calls เท่านั้น ห้ามเรียก LLM ข้าม backend หรือ INSERT persona/summary/vector เข้าฐานข้อมูลโดยตรง
- ทดลอง 3–5 synthetic profiles ผ่าน provider ให้ schema/evidence ผ่านก่อน แล้วค่อยประมวลผลครบ 200 ด้วย bounded concurrency, timeout, backoff, idempotency และ resume
- แยก extraction/validation/confirmation/embedding/publication statuses ราย user; รายงาน failed users โดยไม่ปลอมสถานะเป็น success
- หลัง reindex ให้ retrieve เฉพาะ model/schema version ที่เข้ากันได้; ไม่ผสม deterministic hash vectors กับ semantic embeddings
- Confirm แบบอัตโนมัติอนุญาตเฉพาะ synthetic seed workflow; real user inferred traits ยังต้องผ่าน review

### Acceptance tests สำหรับ P0

- ทั้ง 200 คนมี valid LLM summaries และ provenance จาก backend provider pipeline; ไม่มี `deterministic_demo` / `deterministic-persona-demo-v1` ในชุดที่ประกาศว่า migration เสร็จ
- ทั้ง 200 คนมี self/preference semantic embeddings จริงและ published state ครบ; รายงานจำนวน 200/200 พร้อม failures/validation warnings ที่ตรวจสอบได้
- ตัวอย่าง Alex ต้องเก็บชื่อ/อายุ/สถานที่/อาชีพจาก structured fields และ matcha/running/content creation/cat จาก story; performative ต้องเป็น insufficient evidence หากไม่มีหลักฐานด้านแรงจูงใจเพิ่ม
- ทดสอบ explicit self-statement, self-vs-partner preference inversion, ambiguous evidence, counterexample, input injection, malformed provider output, provider outage และ resume โดยไม่สร้าง profile/event ซ้ำ
- ตรวจคุณภาพด้วย rubric และชุดตัวอย่างที่ review แล้ว: factual coverage, evidence validity, invented-trait rate, preference separation, summaries และ matching explanation; การมี provider request ครบไม่ใช่หลักฐานว่าข้อสรุปบุคลิกถูกต้องทั้งหมด
- ทดสอบจาก browser จริงตั้งแต่ feed → draft summaries/observations → review → confirm → reload → matching; frontend ไม่มี keyword/parser fallback ที่สวมรอยเป็น LLM

## ข้อเท็จจริงที่ตรวจพบ

- Local backend ใช้ `DEMO_MODE=true`: persona extraction และ embeddings เป็น deterministic demo ไม่ใช่ LLM/semantic embeddings จริง
- Frontend ส่ง `I am 21 years old` แต่ demo parser อ่านเฉพาะรูปแบบ `age`, `aged`, `อายุ`; อาชีพและสถานที่จำนวนมากไม่ได้ถูก extract
- Frontend type ของ confirm ใช้ SavedPersona แต่ response confirm ปัจจุบันไม่ได้คืน self_prompt/partner_prompt ครบเหมือน GET persona
- ชื่อใน app shell ถูกแก้ให้ใช้ persona แล้ว แต่ social acceptance บางข้อความยังอ่าน legacy profile
- `/api/auth/otp/*` และ `/v1/auth/otp/*` เป็น alias ไป handler เดียวกัน จึงไม่ใช่ข้อผิดพลาดเพียงเพราะ prefix ต่างกัน
- Notification มีทั้ง records, notification_item และ relational notifications; initial load/reconnect ของ UI อ่านต่างเส้น และ payload metadata ไม่เท่ากัน
- Interest transition และการบันทึก relational notification/outbox อยู่คนละ transaction มีโอกาสบันทึกบางส่วนก่อนขั้นถัดไปล้มเหลว
- บั๊ก placeholder phone เกิน VARCHAR(32) แก้แล้วและทดสอบ PostgreSQL/SQLite ผ่าน แต่ต้องเก็บเป็น regression test ต่อไป
- Discover เรียก POST matches เมื่อ mount; backend บันทึก impression ทุกครั้ง จึงเพิ่มประวัติแม้ผู้ใช้เพียงสลับแท็บ
- Search refinement คืน `search_persisted=false`; UI แสดง criteria ใหม่ แต่กลับเข้าหน้าแล้วโหลด criteria ที่เคย confirm ไว้
- Home ใช้ 4 API รวมข้อมูลเอง: deduplicate/limit/timezone/ช่วงเวลาไม่ตรงกัน และใช้ประวัติคนที่เราเห็นเพื่อสื่อว่าคนอื่นเห็นเรา
- API client cast JSON เป็น generic type โดยไม่ validate runtime; บาง error ถูกแปลงเป็นข้อมูลว่างหรือกลืนเงียบ
- E2E responsive ยังอ้างข้อความเก่าและ navigation 4 แท็บ โดยไม่มี Home

## หลักของ API contract

1. ระบุ method/path, request/response schema, status/error codes, auth, side effects, retries และ idempotency ของทุก action
2. ใช้ persona ที่ confirm แล้วเป็นข้อมูลตัวตนหลัก; legacy profile ใช้ adapter ที่ชัดเจนและไม่ให้กลับมาเป็นแหล่งหลักโดยบังเอิญ
3. ผู้ใช้ปัจจุบันมาจาก authenticated token; ไม่เชื่อ user_id จาก client เพื่อเลือกข้อมูลส่วนตัว และตรวจ participant/owner สำหรับ resource ทุกชนิด
4. แยก response ของ Draft, ConfirmedPersona, SearchResult และ Notification ให้ตรง backend จริง พร้อม runtime validation และ contract tests
5. API error มี machine-readable code, ข้อความที่แสดงได้, retryability และ request_id; ไม่ส่ง SQL/provider credentials ให้ UI
6. แยก loading / empty / partial / error / stale; ไม่แสดง 0 แทนการโหลดล้มเหลว และไม่รายงาน success ก่อน server ยืนยัน
7. เก็บเวลามาตรฐาน UTC ใน storage แต่ aggregate ตาม timezone/period ที่ระบุใน response และใช้เหมือนกันทั้งหน้า
8. Endpoint ที่เสนอใหม่ด้านล่างเป็นเป้าหมายในแผน ยังไม่มีใน router ปัจจุบัน

## Flow matrix และผลที่ต้องได้

| Flow | API ปัจจุบัน / เป้าหมาย | งานแก้และเกณฑ์รับงาน |
|---|---|---|
| OTP | POST `/v1/auth/otp/request`, `/verify`; `/api/auth/otp/*` คงเป็น alias | ใช้ typed client เดียว ตรวจ input/cooldown/expiry/attempts/single use; แยก demo OTP จาก AI mode; token/user ต้องครบก่อนบันทึก session |
| Session / app start | เสนอ GET `/v1/session`, POST `/v1/auth/logout` | ตรวจ session ก่อนเปิด protected screens; session หมดอายุให้กลับ sign-in อย่างสอดคล้อง; logout revoke session/cache และปิด WS; ทดสอบ reload และสลับบัญชีโดยไม่เห็นข้อมูลเก่า |
| Profile load | GET `/v2/persona` + GET `/v1/profile/photos` | ใช้ confirmed persona สำหรับชื่อ/identity; 404 persona หมายถึง onboarding โดยไม่ปิดบัง 401/500; หน้าภาพรวมและ social ใช้ projection เดียวกัน |
| Extract | POST `/v2/persona/extract` | รองรับ identity fields แบบมี schema ร่วมกับ story แทนการหวังให้ LLM/parser ถอดข้อมูลฟอร์มกลับ; รวม limit ทั้ง payload ตามกฎเดียวกับ backend; ข้อมูลที่ผู้ใช้กรอกชัดเจนต้องไม่หาย |
| Extract result / review | response draft_id/persona/mode/expiry/evidence | ใช้ LLM จริงเมื่อเลือก provider mode; demo ต้องแจ้งชัด; ไม่แสดง confidence ที่เดา/กำหนดคงที่เป็นความมั่นใจของ LLM; ไม่อนุมานเพศ ฐานะ หรือ facts ที่ผู้ใช้ไม่ได้ให้ |
| Confirm / edit | POST `/v2/persona/confirm`, GET `/v2/persona` | draft ต้องเป็นเจ้าของ/ไม่หมดอายุ; response type ตรงจริง; บันทึก source prompts, persona, model/schema version และ embeddings ครบ; confirm ซ้ำปลอดภัย; refresh app shell/Home/Discover หลัง save |
| Photos | POST `/v1/profile/photos` → PUT upload URL → POST `/{id}/finalize` → GET list; PUT `/order`, DELETE `/{id}` | ตรวจ MIME/bytes/owner/limit/expiry; ไม่ส่ง bearer ไป external signed URL; pending/processing/ready/error ตรง worker; retry ไม่ upload/finalize ซ้ำผิดจังหวะ; reorder/main photo สะท้อนทุกหน้า |
| Discover initial | ปัจจุบัน POST `/v2/matches`; เสนอ GET `/v2/matches/current` | แยกอ่านผลค้นหาปัจจุบันกับการค้นหาใหม่; เปิดหน้า/สลับแท็บไม่เพิ่ม impression ซ้ำ; ถ้ายังไม่มีผลแสดง CTA ค้นหาอย่างชัดเจน |
| Search/refine | POST `/v2/matches` | ระบุว่า prompt เป็น temporary search หรือ preferences ที่บันทึก; ค่าเริ่มต้นให้ refinement เป็น search criteria ของ search_id นั้น และ UI บอกชัด; ไม่เปลี่ยน self identity; หากมีปุ่ม Save preferences ให้เพิ่ม write contract แยกและอัปเดตเฉพาะ preference embedding |
| Match cards / deck | SearchResult + local deck state | ทุก card ผูก candidate_id/search_id; score/explanation/coverage มาจาก response จริง; one-sided ห้ามเรียก reciprocal; swap/undo/reset เปลี่ยนการจัดแสดง ไม่สร้าง relationship หรือ impression ใหม่เอง |
| Send interest | POST `/v1/interests` | pending interest, notification และ outbox ต้อง commit เป็น logical operation เดียว; retry/concurrent submit ได้ interest เดิม ไม่ส่ง notification ซ้ำ; recipient เห็นคำขอจริง; มี recovery สำหรับข้อมูล partial จากบั๊กเก่า |
| Accept/reject | POST `/v1/interests/{id}/respond` | เฉพาะผู้รับ; transition pending ได้ครั้งเดียว; acceptance กับ notifications/outbox atomic; ใช้ชื่อจาก persona; แยก conflict จาก error จริง; reject ไม่เปิด chat |
| Connections | GET `/v1/interests`, GET `/v1/conversations` | incoming/outgoing/pending/accepted ไม่ปะปน; route action จาก Home ไปยังรายการที่เกี่ยวข้อง; badge ใช้สถานะ server และ refresh หลัง mutation |
| Chat | GET/POST `/v1/conversations/{id}/messages`, POST `/{id}/read`, `/ws` | เฉพาะ accepted participants ที่ไม่ถูก block; message id/cursor/client request id รองรับ dedup/retry; read marker ไม่เดินถอยหลัง; optimistic UI rollback/error ถูกต้อง; ปิดแล้วกลับมายังอ่านประวัติเดิมได้ |
| Notifications | เลือก `/v1/notifications` และ `/read` เป็น canonical; `/api/*` เป็น alias ไป contract เดียวกัน | ใช้แหล่งข้อมูล authoritative เดียว; response `{notifications,next_cursor,unread_count}` และ metadata actor_id/interest_id/conversation_id/type ครบ; cursor ลำดับคงที่; pagination ไม่ทำรายการหาย; mark-read ต้องยืนยัน owner และจำนวนที่แก้จริง |
| Realtime | `/ws` + notification/message sync APIs | event schema/version/id คงที่; reconnect/replay ด้วย cursor ไม่หายหรือซ้ำ; HTTP write เป็น source of truth; WS, polling และ mutation update ใช้ state merge เดียวกัน |
| History | GET `/v2/match-history` | นิยามคนไม่ซ้ำกับ impression แยกกัน; cursor pagination แทน limit 100 สำหรับประวัติทั้งหมด; แสดงเวลาจริงและ one-/two-sided ถูกต้อง; ไม่แสดง recommendation ว่าเป็น mutual connection |
| Insights | GET `/v2/match-insights` | period/timezone/start/end/sample size ชัดเจน; ค่าเฉลี่ย/coverage ใช้ช่วงเดียวกัน; ไม่เฉลี่ย unknown เป็น 0 และไม่อ้าง reciprocal ทั้งหมดถ้ามี one-sided |
| Home | เสนอ GET `/v2/home?period=week&timezone=Asia/Bangkok` | backend aggregate เฉพาะผู้ใช้จาก token: recommended_people, incoming_pending, outgoing_pending, mutual_connections, unread_messages, daily activity, score summary และ recent events; แสดงสิ่งที่ต้องทำต่อก่อนสถิติทั่วไป |
| Block | POST `/v1/blocks` | หลัง block ต้องหายจาก Discover/History/social/notifications ตาม policy เดียวกัน และส่ง message/subscribe ไม่ได้; invalidate cache และ fanout ที่เกี่ยวข้อง |
| Auxiliary / legacy | `/v1/profile`, `/v1/matches`, birth-chart aliases, email auth | ระบุ consumer ที่ยังใช้จริง; เก็บ compatibility ที่ทดสอบได้; API ที่ไม่มี UI ให้จัดเป็น auxiliary ไม่ถือว่า flow หน้าบ้านเสร็จ; ไม่ลบ legacy route ก่อน migrate consumer |

## แผนดำเนินงานตามลำดับ

### 1. ล็อก contract และ inventory

- ทำบัญชีทุกปุ่ม/หน้า/API/service/storage/provider พร้อม current vs target contract
- เพิ่ม schema ที่ตรวจได้และ typed API wrappers; เปรียบเทียบ schema กับ router เพื่อจับ path/method/response drift
- ระบุ loading/empty/error/success ทุก action และรายการ API ใหม่ที่ต้องเพิ่มจริง
- เกณฑ์ผ่าน: ไม่มี active UI action ที่ไม่รู้ endpoint, owner check, response หรือ side effect

### 2. Identity, session และ AI extraction

- ทำ canonical persona และ structured identity merge โดยใช้ facts จากผู้ใช้พร้อม provenance
- แยกโหมด OTP, extraction, embedding เพื่อใช้ demo OTP ร่วมกับ LLM จริงได้; backend คืน capabilities/mode ที่ UI อ่านได้
- Provider mode ต้องไม่ fallback เป็น mock เงียบ; แสดง unavailable/retry เมื่อ provider ล้ม และห้ามเขียนทับ confirmed persona
- ทดสอบกรณี Alex / อายุ 21 / Bangkok / CEO / matcha / running / content creator / cat: facts ที่ให้มาชัดเจนต้องเก็บครบหรือมีสถานะที่อธิบายได้; ไม่สร้างข้อมูลที่ไม่ได้ให้
- ทดลอง provider กับข้อมูลสังเคราะห์จำนวนน้อยก่อน re-extract/reindex 200 คน; งาน reindex ต้อง resumable, จำกัด concurrency และเก็บ model version ไม่ผสม hash vectors กับ semantic vectors
- ค่า confidence ที่ไม่มีฐานรองรับให้ไม่แสดง; statement เรื่องการเงินที่ผู้ใช้กล่าวเองต้องไม่ถูกแสดงเป็นข้อเท็จจริงที่ตรวจยืนยันแล้ว
- เกณฑ์ผ่าน: ส่ง request ถึง provider จริงและมีหลักฐาน request/result mode; save → reload คืน persona เดิม; หมด session ไม่เปิดข้อมูลคนก่อน

### 3. Social transactions และ notifications

- รวม interest/response + notifications + outbox ให้ atomic พร้อม stable event/idempotency keys
- ตรวจและ reconcile partial interests จากบั๊กก่อนหน้าโดยไม่สร้าง event ซ้ำ
- ย้าย initial load, reconnect, mark-read และ WS ไป notification contract เดียว
- เกณฑ์ผ่าน: send → received → accept → conversation → message → unread/read ผ่าน PostgreSQL จริง; retry, concurrency และ failure injection ไม่เกิดข้อมูลครึ่งเดียว

### 4. Search, History และ Home

- แยก read current search / execute new search / save preferences
- ทำ server-side aggregates สำหรับ Home และ daily activity; ใช้ timezone เดียวกับ response
- เปลี่ยน People matched เป็นชื่อที่สื่อ recommendation; mutual connections ใช้ accepted interests เท่านั้น
- แยก candidate impressions ที่เราเห็นกับการปรากฏของเราในผลค้นหาคนอื่น; ถ้าไม่มีข้อมูล inbound ห้ามกล่าวว่า profile getting noticed
- Recent activity ต้องแสดง events จริงพร้อมเวลาและ action target; แยกคำแนะนำออกจาก connection
- ตัวเลขหลังส่ง/รับ interest, accept, message, read และ block ต้อง update/invalidate อย่างสอดคล้อง
- เกณฑ์ผ่าน: SQL aggregates/API/UI ตรงกันทั้ง repeated search, >100 candidates, ขอบสัปดาห์ และผู้ใช้ A/B; API failure ไม่กลายเป็น 0/All caught up

### 5. Media และ lifecycle

- ทดสอบ upload จริงตั้งแต่ intent ถึงภาพ ready, worker restart, retry finalize, reorder, delete และ candidate gallery
- ตรวจ persistent storage ใน local container; UI ต้องไม่แสดงภาพ ready ที่ bytes หายหลัง restart
- ตรวจ public projection, ownership, block และ signed URL handling
- ตรวจ web session persistence กับ native hydration/storage แยกกัน; native ที่ยังไม่ได้รันจริงต้องระบุว่าไม่ verified
- เกณฑ์ผ่าน: restart แล้ว session/media state ถูกต้องตามโหมดที่ประกาศ และไม่มีข้อมูลข้ามบัญชี

### 6. Verification และ local rollout

- อัปเดต E2E ให้ตรง navigation 5 แท็บและข้อความปัจจุบัน โดยใช้ roles/test IDs และ business assertions
- Contract tests: schemas/status/errors/mode/aliases; PostgreSQL integration: transaction/constraints/ownership/idempotency
- Deterministic E2E แยกจาก provider-backed E2E อย่างชัดเจน; ผ่าน mock test ไม่เท่ากับยืนยัน LLM จริง
- Test matrix: first-time/returning users, missing persona, expired draft/token, 401/403/404/409/429/500, provider failure, offline/reconnect, 0/partial/full data, block และ parallel actions
- Build และ restart เฉพาะ container ที่เปลี่ยน; ไม่ reset local DB โดยอัตโนมัติ; รักษาข้อมูลที่ผู้ใช้ทดลองเพิ่ม
- รายงานผลเป็น pass/fail/not-run ต่อ flow พร้อม request_id/trace/screenshot ที่ไม่มี secret และระบุข้อจำกัดที่เหลือ

## Definition of done

- ทุก active UI action อยู่ใน flow matrix และผ่าน endpoint/schema/authorization/persistence/UI assertion
- ทุกข้อความที่กล่าวว่า LLM หรือ AI วิเคราะห์ มี mode และ provider execution ที่ยืนยันได้
- ไม่มีข้อมูลจำลองหรือ empty fallback ที่แสดงเป็นข้อมูลจริงโดยไม่บอกผู้ใช้
- Send/accept/reject/message/notification ไม่บันทึกค้างครึ่งหนึ่งเมื่อ error และ replay ไม่สร้างซ้ำ
- Home/History/Discover ใช้ความหมายและช่วงเวลาตรงกัน และข้อมูลของผู้ใช้ไม่ข้ามบัญชี
- Local stack ใช้ build ล่าสุดและมี walkthrough ที่ผู้ใช้ทำซ้ำได้; รายงานสถานะ web/native/provider แยกกัน

## จุดเริ่มงานที่เสนอ

เริ่ม contract inventory ที่จำเป็นต่อ P0 แล้วทำ LLM summaries/personality analysis ผ่าน backend จริงและ migrate synthetic users 200 คนให้ผ่านเกณฑ์ก่อน จากนั้นทำ session/social atomicity/notifications, Search/Home aggregates และ Media/E2E ตามลำดับ โดยแยก demo OTP ออกจาก provider AI เพื่อไม่ต้องใช้ mock extraction ระหว่างทดลอง local

แผนนี้ไม่เปลี่ยน runtime configuration ไม่เรียก provider แบบเสียค่าใช้จ่าย ไม่ re-seed/reindex และไม่ reset ข้อมูลระหว่างจัดทำแผน

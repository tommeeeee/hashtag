# Deploy Development Environment บน Railway

คู่มือนี้ใช้สำหรับสร้าง **shared development environment** ของ `hastag#` สำหรับ solo development โดยเริ่มจาก PostgreSQL + pgvector และ Rust API ก่อน แล้วค่อยเพิ่ม Web frontend, Firebase, Redis หรือ Kafka เมื่อจำเป็น

> ห้ามใช้ข้อมูลผู้ใช้จริงหรือ production credentials กับ environment นี้

## 1. เป้าหมายและขอบเขต

สถาปัตยกรรมเริ่มต้น:

```text
Expo / Browser บนเครื่อง local
              |
           HTTPS
              |
     Railway Rust API :8080
              |
     Private networking
              |
 Railway PostgreSQL 16 + pgvector :5432
```

ช่วงแรกยังไม่ต้อง deploy:

- Redis — API มี in-memory fallback สำหรับ development
- Kafka — core flow ใช้ PostgreSQL ได้ แต่ Kafka delivery จะยังไม่ถูกทดสอบ
- Frontend บน Railway — รัน Expo web บน local ก่อนเพื่อลดขั้นตอน
- Firebase — ทำหลังจาก API, database และ core flow บน dev ใช้งานได้

Environment ที่ควรแยกจากกัน:

| Environment | วัตถุประสงค์ | Database | ข้อมูล |
| --- | --- | --- | --- |
| Local | Unit tests และ E2E ที่ reset บ่อย | SQLite หรือ disposable Docker | ข้อมูลทดสอบชั่วคราว |
| Railway `dev` | Shared integration, mobile testing และ persistent seed | PostgreSQL + pgvector | Fictional users เท่านั้น |
| Railway `production` | ผู้ใช้จริงในอนาคต | แยก service และ credentials | ข้อมูลจริง |

## 2. สิ่งที่ต้องเตรียม

- Railway account และ GitHub repository ที่มี source code ล่าสุด
- Railway project ใหม่ เช่น `hastag-dev`
- Environment ชื่อ `dev`
- Node.js 20.19+ สำหรับ seed และ Expo บน local
- Railway CLI เฉพาะกรณีที่ต้องการใช้ command line ไม่จำเป็นสำหรับขั้นตอนผ่าน dashboard
- Domain หรือ generated Railway domain สำหรับ API

ไม่ควรนำ `.env`, API keys, database passwords หรือ generated token เข้า Git

## 3. สร้าง PostgreSQL + pgvector

### 3.1 สร้าง database service

1. ใน Railway project และ `dev` environment ให้เพิ่ม PostgreSQL service
2. ตั้งชื่อ service ให้จำง่าย เช่น `Postgres`
3. ใช้ PostgreSQL 16 ที่ติดตั้ง `pgvector` ให้ตรงกับ local compose ของโปรเจกต์
4. เปิด persistent volume และตรวจสอบตัวเลือก backup ตามแผนที่ใช้
5. เก็บ credentials ไว้ใน Railway variables เท่านั้น

ถ้า PostgreSQL template ที่เลือกไม่มี `pgvector` ให้ใช้ PostgreSQL service จาก image `pgvector/pgvector:pg16` พร้อม persistent volume ที่ `/var/lib/postgresql/data` แทน อย่าเปลี่ยนไปใช้ SQLite บน Railway dev เพราะเป้าหมายคือทดสอบ PostgreSQL และ vector search จริง

### 3.2 ตรวจสอบ extension

เปิด SQL query console ของ database แล้วรัน:

```sql
SELECT current_database();
SELECT * FROM pg_available_extensions WHERE name = 'vector';
CREATE EXTENSION IF NOT EXISTS vector;
SELECT extname, extversion FROM pg_extension WHERE extname = 'vector';
```

ต้องได้ผลลัพธ์ `extname = vector` ก่อน deploy API ถ้า `CREATE EXTENSION` ล้มเหลวเพราะ image ไม่รองรับ ให้เปลี่ยน database image ไม่ควรข้ามขั้นตอนนี้

### 3.3 ใช้ database เดียวก่อน

ช่วง dev ให้ใช้ PostgreSQL instance เดียวสำหรับ records และ vectors:

- ตั้ง `DATABASE_URL` ที่ API
- **ไม่ต้องตั้ง `VECTOR_DATABASE_URL`** เพื่อให้ backend ใช้ connection หลักสำหรับ pgvector ด้วย
- ค่อยแยก vector database เมื่อมีเหตุผลด้านขนาดข้อมูล ความปลอดภัย หรือ performance ที่วัดได้จริง

Backend จะรัน idempotent migrations จาก `backend/migrations` ตอน startup จึงควรเริ่มด้วย **API 1 replica** เพื่อหลีกเลี่ยง concurrent schema bootstrap

## 4. Deploy Rust API

### 4.1 สร้าง service

1. เพิ่ม service จาก GitHub repository ใน `dev` environment เดียวกับ PostgreSQL
2. ตั้งชื่อ เช่น `hastag-api`
3. ใช้ repository root เป็น build context
4. เลือก Dockerfile:

```text
infra/Dockerfile
```

5. ตั้ง health check:

| Setting | Value |
| --- | --- |
| Path | `/health` |
| Port | `8080` |
| Initial replicas | `1` |

6. เปิด public networking และ generate domain สำหรับ API
7. ใช้ HTTPS URL ที่ Railway สร้างให้เป็น `API_DEV_URL` ในเอกสารนี้ให้แทนด้วย domain จริง ไม่ต้องเดาชื่อ domain

### 4.2 ตั้ง environment variables

ตั้งค่าต่อไปนี้บน `hastag-api`:

| Variable | Value | หมายเหตุ |
| --- | --- | --- |
| `APP_ENV` | `development` | ห้ามใช้ `production` สำหรับ dev demo |
| `DEMO_MODE` | `true` | ใช้ deterministic matching และ demo OTP; ไม่ต้องมี AI key |
| `BIND_ADDR` | `0.0.0.0:8080` | ให้ container รับ traffic จาก Railway |
| `DATABASE_URL` | `${{Postgres.DATABASE_URL}}` | Railway reference variable สำหรับ private connection |
| `CORS_ORIGINS` | `http://localhost:8081,http://127.0.0.1:8081` | เพิ่ม web dev domain ภายหลังถ้ามี |
| `RUST_LOG` | `info` | เพิ่มเป็น `info,hastag_api=debug` เมื่อ debug |
| `KAFKA_REQUIRED` | ไม่ต้องตั้ง หรือ `false` | ยังไม่บังคับ Kafka |
| `REDIS_URL` | ไม่ต้องตั้ง | ใช้ in-memory fallback ชั่วคราว |
| `VECTOR_DATABASE_URL` | ไม่ต้องตั้ง | ใช้ database เดียวกับ `DATABASE_URL` |
| `KAFKA_BROKERS` | ไม่ต้องตั้ง | ยังไม่ deploy Kafka |

ถ้า database service ไม่ได้ชื่อ `Postgres` ให้แก้ reference variable ให้ตรงกับชื่อ service จริง หรือเลือก reference ผ่าน Railway variable editor แทนการพิมพ์เอง

อย่าใช้ `localhost`, `127.0.0.1`, `db` หรือ `vector-db` ใน `DATABASE_URL` บน Railway เพราะ hostname เหล่านั้นใช้สำหรับ local Docker Compose เท่านั้น API และ database บน Railway ควรใช้ private networking URL ไม่ใช่ public TCP proxy

### 4.3 Deploy และตรวจสอบ

Deploy แล้วเปิด logs เพื่อดูว่า:

- เชื่อม PostgreSQL สำเร็จ
- migrations รันสำเร็จ รวมถึง `CREATE EXTENSION IF NOT EXISTS vector`
- API bind ที่ `0.0.0.0:8080`
- ไม่มี `database initialization failed`

ตรวจ health จาก local:

```bash
curl --fail "$API_DEV_URL/health"
```

ผลลัพธ์ที่คาดหวัง:

```json
{"status":"ok"}
```

ถ้าใช้ shell ใหม่ให้กำหนดค่าก่อน โดยแทนที่ด้วย generated domain จริง:

```bash
export API_DEV_URL="https://<api-dev-domain>"
```

## 5. Seed fictional users

เริ่มด้วยจำนวนเล็กน้อยก่อน เช่น 12 users เพื่อลดเวลาและค่าใช้จ่าย:

```bash
cd "/path/to/hastag"
BASE_URL="$API_DEV_URL" SEED_COUNT=12 node scripts/seed.mjs
```

จากนั้นทดสอบด้วยบัญชีใน fixture ที่สร้างขึ้น โดยใช้เฉพาะบน dev

ข้อควรระวัง:

- ค่า default ของ script คือ 1,000 users จึงต้องกำหนด `SEED_COUNT` ทุกครั้งในช่วงแรก
- `DEMO_MODE=true` ทำให้ seed ผ่าน demo OTP ได้ ห้ามเปิดพฤติกรรมนี้บน production
- Script เขียน `fixtures/test-users-1000.json` ซึ่งมี dev URL, user IDs และ tokens อย่าคอมมิตไฟล์ที่สร้างจาก shared dev
- การ seed ซ้ำในเวลาใกล้กันอาจติด OTP cooldown หรือ rate limit ไม่ควรรัน retry loop
- ใช้ `SEED_COUNT=1000` เฉพาะ staging/performance test ที่เตรียม resource ไว้แล้ว

ตรวจว่า vectors ถูกสร้าง:

```sql
SELECT COUNT(*) AS profile_vectors FROM profile_vectors;
SELECT COUNT(*) AS profile_chunks FROM user_profile_chunks;
```

## 6. เชื่อม Expo จาก local

เมื่อ `API_DEV_URL` เป็น HTTPS และ `/health` ผ่านแล้ว:

```bash
npm --prefix mobile install
EXPO_PUBLIC_API_URL="$API_DEV_URL" npm --prefix mobile run web
```

สำหรับ simulator:

```bash
EXPO_PUBLIC_API_URL="$API_DEV_URL" npm --prefix mobile run ios
# หรือ
EXPO_PUBLIC_API_URL="$API_DEV_URL" npm --prefix mobile run android
```

สำหรับ physical device ให้เปิด Expo development build หรือ Expo Go ที่รองรับ feature ปัจจุบัน แล้วใช้ `EXPO_PUBLIC_API_URL` เดียวกัน ไม่ต้องใช้ LAN IP เมื่อ API อยู่บน Railway

ถ้า Expo ยังใช้ URL เก่า ให้หยุด process และ start ใหม่พร้อม clear Metro cache:

```bash
EXPO_PUBLIC_API_URL="$API_DEV_URL" npm --prefix mobile run start -- --clear
```

`EXPO_PUBLIC_API_URL` เป็น public configuration ไม่ใช่ secret และถูกฝังใน client bundle ได้

## 7. Deploy Expo web บน Railway — ทำภายหลังถ้าต้องการ

ขั้นตอนนี้ไม่จำเป็นสำหรับ API/database dev รอบแรก

1. สร้างอีก service จาก repository เดียวกัน เช่น `hastag-web`
2. ใช้ Dockerfile:

```text
infra/Dockerfile.frontend
```

3. ตั้ง health check ที่ `/health` port `8081`
4. ตั้ง **build-time variable / Docker build argument**:

```text
EXPO_PUBLIC_API_URL=https://<api-dev-domain>
```

5. Generate web domain
6. เพิ่ม origin เต็มของ web domain ใน `CORS_ORIGINS` ของ API เช่น:

```text
http://localhost:8081,http://127.0.0.1:8081,https://<web-dev-domain>
```

7. Redeploy API และ web

Origin ต้องมี scheme และไม่มี trailing path หรือ `/` ต่อท้าย การเปลี่ยน `EXPO_PUBLIC_API_URL` ต้อง rebuild frontend เพราะค่าถูกใช้ตอน `expo export` ไม่ใช่ runtime environment variable

## 8. Smoke test ก่อนใช้เป็น shared dev

ทดสอบอย่างน้อยรายการต่อไปนี้:

- [ ] `GET /health` ตอบ `200`
- [ ] Register/login ด้วยบัญชีทดสอบได้
- [ ] สร้างและแก้ไข profile ได้
- [ ] `profile_vectors` เพิ่มขึ้นหลังบันทึก profile
- [ ] Match request คืนผลลัพธ์และไม่เปิดเผย `status`, `birth_date` หรือ `birth_chart` ใน candidate
- [ ] User A ส่ง interest ไป User B ได้
- [ ] User B เห็น notification และ accept ได้
- [ ] ทั้งสองฝ่ายส่งและอ่านข้อความได้
- [ ] Block แล้วคู่สนทนาไม่สามารถติดต่อต่อได้
- [ ] Redeploy/restart API แล้ว users, profiles และ messages ยังอยู่
- [ ] Physical device หรือ simulator เชื่อม HTTPS API ได้

อย่ารัน Playwright suite ที่ล้างข้อมูลหรือใช้ fixed ports กับ shared dev ให้ automated destructive tests ใช้ local/disposable environment เท่านั้น

## 9. Firebase — ขั้นตอนถัดไปหลัง core dev ผ่าน

เมื่อพร้อมทำ Phone Auth และ push:

1. สร้าง Firebase project แยกสำหรับ `dev` และ `production`
2. เปิด Firebase Authentication provider แบบ Phone Number
3. ตั้ง test phone numbers สำหรับ development เพื่อไม่ส่ง SMS จริงระหว่างพัฒนา
4. ใช้ Expo development build สำหรับ native Firebase integration
5. Mobile ยืนยัน OTP กับ Firebase และรับ Firebase ID token
6. Backend ต้อง verify Firebase ID token และ map `firebase_uid` กับ user ใน PostgreSQL
7. แทนที่ mock OTP flow ปัจจุบัน ไม่ควรใช้ Firebase Auth และ mock OTP เป็น parallel production auth
8. เก็บ notification records ใน PostgreSQL เช่นเดิม แล้วใช้ Expo Notifications/FCM/APNs เป็น delivery channel
9. เพิ่ม device token registration, token cleanup, retry และ deduplication ก่อนเปิด push จริง

Firebase setup ยังไม่ถือว่าเสร็จจากการ deploy infrastructure ในเอกสารนี้ ต้องมีการเปลี่ยน backend และ mobile code พร้อมทดสอบบนอุปกรณ์จริง

## 10. เมื่อไรควรเพิ่ม Redis และ Kafka

### Redis

เพิ่มเมื่อต้องการอย่างน้อยหนึ่งอย่าง:

- Distributed rate limiting ระหว่างหลาย API replicas
- Shared query cache
- Redis Pub/Sub สำหรับ WebSocket fanout ข้าม API replicas
- Shared OTP state ถ้ายังใช้ OTP ของ backend เอง

หลังสร้าง Redis service ให้ตั้ง reference variable ที่ API:

```text
REDIS_URL=${{Redis.REDIS_URL}}
```

จากนั้นทดสอบ cache invalidation, rate limit, reconnect และ WebSocket อีกครั้ง อย่าถือว่าการใส่ `REDIS_URL` อย่างเดียวคือการตรวจสอบสำเร็จ

### Kafka

ยังไม่ต้องเพิ่มในช่วง MVP ถ้าไม่มี independent consumers, event replay, analytics pipeline หรือ throughput requirement ที่ PostgreSQL outbox รองรับไม่ได้

ข้อจำกัดสำคัญ: เมื่อไม่มี Kafka broker ปัจจุบัน `KafkaEventBus` จะจำลอง publish สำเร็จและ outbox relay สามารถ mark event ว่า processed ได้ ดังนั้น dev mode นี้ใช้ทดสอบ core database flow ได้ แต่ **ต้องไม่อ้างว่า Kafka delivery ทำงานจริง**

เมื่อ deploy Kafka จริงต้องทดสอบ broker durability, consumer offsets, retries, poison events และ monitoring ก่อนตั้ง:

```text
KAFKA_BROKERS=<private-bootstrap-servers>
KAFKA_REQUIRED=true
```

อย่าตั้ง `KAFKA_REQUIRED=true` ก่อน broker พร้อมใช้งาน เพราะ outbox processing จะล้มเหลวเมื่อ publish ไม่ได้

## 11. เปิด real AI provider บน dev เมื่อจำเป็น

เริ่มจาก `DEMO_MODE=true` เพื่อทดสอบ infrastructure ก่อน เมื่อต้องการ real embeddings/explanations ให้:

1. เพิ่ม provider credentials ผ่าน Railway secrets/variables
2. ตั้ง `AI_BASE_URL`, `AI_API_KEY`, `EMBEDDING_MODEL`, `AGENT_MODEL` หรือ provider-specific overrides ตาม `docs/OPERATIONS.md`
3. ใช้ embedding model ที่คืน 1,536 dimensions ให้ตรงกับ schema หรือเปลี่ยน schema และ code พร้อมกัน
4. เปลี่ยน `DEMO_MODE=false`
5. Redeploy และ seed บัญชีทดสอบชุดเล็กใหม่
6. ตรวจ logs, latency, provider errors และค่าใช้จ่าย

อย่าใช้ real provider keys ใน mobile และอย่าเปิด demo OTP บน production

## 12. การ deploy รอบถัดไป

สำหรับการ push เปลี่ยนแปลงเข้าสู่ dev:

1. รัน local tests ที่เกี่ยวข้อง
2. Push branch ที่ Railway เฝ้าดู
3. รอ build และ health check
4. ตรวจ deploy logs และ migration errors
5. รัน smoke test ด้านบน
6. ตรวจว่า seed data เดิมยังใช้งานได้

คง API ไว้ 1 replica ระหว่าง schema bootstrap ถ้าเพิ่ม replicas ในอนาคตให้ใช้ single migration/bootstrap job หรือ canary replica ก่อนขยายทั้งหมด

Rollback application ผ่าน Railway deployment history ได้ แต่ **application rollback ไม่ rollback database schema หรือข้อมูล** การ migrate ที่ไม่ใช่ additive ต้องมีแผนและ backup แยกต่างหาก

## 13. Troubleshooting

| อาการ | สาเหตุที่ควรตรวจ | วิธีแก้ |
| --- | --- | --- |
| API ไม่ขึ้นหรือ health check ล้มเหลว | `BIND_ADDR`, port หรือ migration error | ใช้ `0.0.0.0:8080`, health path `/health` และอ่าน deploy logs |
| `extension "vector" is not available` | PostgreSQL image ไม่มี pgvector | ใช้ image ที่รองรับ เช่น `pgvector/pgvector:pg16` |
| Database connection refused | ใช้ localhost, Docker hostname หรือ public URL ผิดประเภท | ใช้ Railway private `DATABASE_URL` reference |
| Database authentication failed | Reference ชี้ผิด service/environment | เลือก reference ใหม่จาก variable editor และ redeploy |
| Browser ติด CORS | Origin ไม่ตรงหรือมี trailing slash | ใส่ scheme + host + port ให้ตรงเป๊ะแล้ว redeploy API |
| Mobile เรียก local API เดิม | Expo bundle ยังเก็บ URL เก่า | Restart พร้อม `--clear` และตั้ง `EXPO_PUBLIC_API_URL` ใหม่ |
| Web deploy แล้ว API URL ไม่เปลี่ยน | ตั้งค่าเป็น runtime variable เท่านั้น | ตั้งเป็น build argument และ rebuild frontend |
| Seed ติด `403` หรือ `409` | OTP cooldown/rate limit | หยุด retry, รอช่วงเวลาที่กำหนด หรือ login ด้วย linked dev account |
| Match ไม่มีผลลัพธ์ | ยังไม่มี profiles/vectors หรือ hard filters ไม่ match | ตรวจจำนวน seed, `profile_vectors` และ criteria |
| Outbox event ถูก processed แต่ไม่มี Kafka message | Offline Kafka simulation | ตั้งค่า broker จริงและทดสอบ consumer ก่อนอ้างว่า event delivery สำเร็จ |

## 14. Security และ cost checklist

- [ ] แยก Railway project/environment และ Firebase project ระหว่าง dev/prod
- [ ] ใช้เฉพาะ fictional users บน dev
- [ ] ไม่ commit `.env`, passwords, Firebase service accounts หรือ seed manifest ที่มี tokens
- [ ] API ใช้ private database connection; เปิด public database port เฉพาะเมื่อจำเป็น
- [ ] ใช้ HTTPS สำหรับ API และ web
- [ ] `DEMO_MODE=true` เฉพาะ local/dev ที่ควบคุมการเข้าถึงได้
- [ ] เริ่มจาก 1 API replica และ database ขนาดเล็ก
- [ ] ตั้ง Railway spending limits/alerts ถ้าบัญชีรองรับ
- [ ] ตรวจค่าใช้จ่าย database volume, egress, AI provider และ SMS แยกกัน
- [ ] ปิดหรือลบ service ทดลองที่ไม่ใช้แล้วอย่างระมัดระวัง โดยไม่ลบ shared dev data ที่ยังต้องใช้

## Definition of Done สำหรับ dev รอบแรก

ถือว่า dev environment พร้อมใช้งานเมื่อ:

1. PostgreSQL + pgvector ทำงานและมี persistent volume
2. Railway API `/health` ผ่าน HTTPS
3. Seed fictional users สำเร็จและ vectors ถูกสร้าง
4. Local Expo เชื่อม Railway API ได้
5. Core flow ตั้งแต่ register ถึง chat/block ผ่าน smoke test
6. ข้อมูลยังคงอยู่หลัง redeploy
7. Secrets ไม่เข้า Git และ dev/prod ถูกแยกกัน
8. มีบันทึกชัดเจนว่า Firebase, Redis, Kafka และ real AI ยังไม่ได้เปิดหรือยังไม่ได้ verify

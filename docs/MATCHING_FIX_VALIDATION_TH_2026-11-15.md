# ผลแก้ไข Deploy และทดสอบ Matching

วันที่ 15 พฤศจิกายน 2026

## สถานะ

แก้โค้ดและ deploy backend Production ทั้ง `hastag-api` และ `hastag-chat` สำเร็จ ทั้งสอง `/health` ตอบ `status: ok` หน้าเว็บที่ใช้ถ่ายภาพเป็น build ใหม่บน `http://127.0.0.1:8081` เชื่อมกับ API และ chat ของ Production ไม่ได้อ้างว่ามี frontend hosting ใหม่บน Railway

**ผลทดสอบยืนยันข้อจำเป็นและการแก้บั๊กได้ แต่ยังไม่ควรรับรองว่า soft matching ตรงใจครบทุกข้อ** มีข้อจำกัดจาก provider 429 และพบความคล้ายทาง embedding ที่ยังไม่ใช่หลักฐานตรงว่าชอบกาแฟ

## สิ่งที่แก้ในรอบนี้

- ปกปิด reverse component ทั้งรายการ รวมข้อความที่ถูกนำไปสร้าง `reason`, summary, unknowns และคำอธิบายของอีกฝ่าย เพื่อปิดการรั่วของ dynamic preference label ทั้งผลใหม่และ legacy history ที่เรียก redactor เดียวกัน
- ส่ง hard age ไปกรองก่อนจำกัด ANN และเติมชุดผู้สมัครแบบมีขอบเขต 150 → 300 → 600 ต่อทิศทาง เมื่อยังได้ผลไม่ถึงห้าคน เงื่อนไขเชิงความหมายยังตรวจใน scorer ไม่ได้สร้าง synonym table ใหม่ใน Production
- เลิกตัด SQLite pool ทิ้งที่ 300 ก่อน scoring
- ส่ง `search_limited` เมื่อค้นหาถึงขอบเขตโดยยังได้ผลไม่พอ เพื่อให้ UI ไม่สรุปว่าคนตรงเงื่อนไขหมดแล้ว
- แยกคนที่ผ่านเฉพาะ hard requirements เป็น `tier=eligible`, `ranking_available=false`, `match_percent=null` และปรับ frontend/history/dashboard ให้ไม่แสดงเปอร์เซ็นต์สมมติ
- แก้ demo parser ให้รักษาคำปฏิเสธ และเก็บเงื่อนไข smoking แบบมีหลักฐาน แก้ demo chat กรณีเพิ่มสเปคให้เก็บข้อความเดิมไว้ด้วย การแก้ demo ไม่เปลี่ยน provider extraction เป็น keyword matching
- ให้ PostgreSQL gender regression initialize schema ก่อน cleanup เพื่อเริ่มจากฐานข้อมูลใหม่ได้

## ผลทดสอบก่อน Deploy

| ชุดตรวจ | ผล |
|---|---|
| Backend unit tests | ผ่าน 174/174 |
| Persona integration เดิม | ผ่าน 4/4 |
| Independent matching acceptance | ผ่าน 8/8 |
| PostgreSQL age false-empty + semantic hard-filter refill | ผ่าน 2/2 |
| PostgreSQL gender false-empty | ผ่าน 1/1 |
| Spec-search benchmark | ผ่าน 9/9; ส่วน dense ที่จำลองยังไม่ใช่ผล provider จริง |
| Mobile TypeScript | ผ่าน |
| Web production export | ผ่าน |

Acceptance ครอบคลุมการเปลี่ยนกาแฟเป็นวิ่งโดยไม่เปลี่ยน saved spec, reverse=0 ไม่กลายเป็น match สูง, hard-only ไม่ตอบว่างอย่างผิดความหมาย, ไม่ทำเงื่อนไขไม่สูบหาย, ไม่ให้คนชอบแมวได้ 100 จากคำว่าไม่ชอบแมว, เพิ่มสเปคแล้วไม่ทำของเดิมหาย และ private dynamic label ไม่รั่ว

เพิ่มการทดสอบที่ตรวจผลจริงว่าเงื่อนไขต้องไม่สูบตัดทั้งคนสูบและคนที่ไม่มีข้อมูล โดยไม่ผ่อน validation เพื่อให้เทสต์ผ่าน

PostgreSQL ใช้ container และฐานข้อมูลชั่วคราว แยกจาก Production และลบทิ้งหลังทดสอบ เวกเตอร์ใน regression ถูกกำหนดเพื่อสร้างสถานการณ์ยาก ไม่ใช่หลักฐาน recall ของโมเดลจริง

## ผลทดสอบบน Production จริง

ใช้บัญชี QA หนึ่งบัญชี และ provider จริง ไม่ได้ส่ง Notice หรือข้อความถึงผู้ใช้คนอื่น

### 1. การตีความคำขอ

คำขอ “ต้องเป็นผู้ชาย อายุ25ถึง35ปี ต้องไม่สูบบุหรี่ ชอบกาแฟ” ถูกตีความเป็น gender/age/smoking แบบ hard และ hobby coffee แบบ soft ครบ

### 2. เปลี่ยนสเปคผ่านหน้าจอ

ส่งข้อความผ่าน UI ให้เปลี่ยนอายุเป็น 30 ปีและคงเงื่อนไขอื่น ระบบตอบ `prompt_updated=true` และบันทึก:

> ต้องเป็นผู้ชาย อายุ30ปี ต้องไม่สูบบุหรี่ ชอบกาแฟ

เพศ smoking และความชอบกาแฟยังอยู่ครบ เป็นการทดสอบ agent จริง ไม่ใช่ demo

### 3. ผล matching หลังเปลี่ยนสเปค

API ตอบ HTTP 200, `mode=provider`, `search_limited=false` แสดงผลสี่คน และตรวจจาก response ว่า:

- ทั้งสี่เป็นชายอายุ 30
- smoking ของทั้งสี่เป็น `never` และมีสถานะ `required_pass`
- ไม่มี reverse components หลุดออกมา
- ทั้งสี่เป็น `also_like` คะแนนประมาณ 50–62 ไม่มีคนถึง primary 70 และไม่มีการ promote tier
- UI แสดงสี่คน ไม่มี JavaScript page error

**ข้อจำกัดด้าน soft matching ที่พบจริง:** evidence ที่ถูกเลือกให้ coffee มี `cafe hopping`, `camping`, `ทำขนม`, `k-pop` โดยตัวหลัง ๆ ไม่ใช่หลักฐานตรงว่าชอบกาแฟ จึงยืนยันได้เฉพาะว่า hard requirements ผ่าน ไม่ใช่ว่าทั้งสี่ตรงความชอบครบ ปัญหานี้ต้องประเมิน precision/calibration หรือ reranking ที่ตรวจความเกี่ยวข้องกับหลักฐานต่อ ไม่ควรเพิ่มคะแนนหรือแก้ด้วยการจับคู่คำแบบเฉพาะกิจ

### 4. Notice ล้มเหลว

สกัดเฉพาะ POST Notice ใน browser ก่อนออกเครือข่ายเพื่อจำลองความล้มเหลว หน้ารายละเอียดยังคงเปิด แสดงข้อความผิดพลาดและปุ่ม “ลองส่งอีกครั้ง” ไม่ขึ้นว่าส่งสำเร็จ ไม่มี Notice ถูกส่งถึงใครจริง

### 5. คำค้นช่วงอายุกว้าง

คำค้น 25–35 ปีไม่ผ่าน live smoke: API ตอบ 502 เพราะ embedding provider ตอบ 429 ใน scoring batch ที่มี 525 ข้อความ จึงยังยืนยันการใช้งานคำค้นกว้างบน Production ไม่ได้ ระบบไม่คืนผลจากสเปคเก่าหรือเดาคำตอบแทน

## Deployment

- API: `105b4f50-fdca-43d0-bf2c-b8bb05d21f58` — SUCCESS
- Chat: `1239f212-e508-44f6-bb10-39bbafbbebd9` — SUCCESS
- Chat build ครั้งแรกใช้ Railpack ผิดประเภทและล้มเหลว จึงแก้ `dockerfilePath=infra/Dockerfile` พร้อม healthcheck แล้ว deploy ใหม่ โดย deployment เดิมยังทำงานระหว่างแก้
- ใช้ release snapshot ของไฟล์ที่ tracked เพื่อไม่อัปโหลดสคริปต์ seed/log/ข้อมูล untracked ที่ไม่เกี่ยวข้อง มี SHA-256 ของ source ที่ deploy ใน `artifacts/matching-fix-2026-11-15/release.json`

## ภาพและหลักฐาน

อยู่ใน `artifacts/matching-fix-2026-11-15/`:

- `production-results-desktop.png` / `production-results-mobile.png`: ผลจริงหลังเปลี่ยนเป็นอายุ 30
- `production-match-detail.png`: รายละเอียดผลจริง
- `production-notice-retry-mobile.png`: การจำลอง Notice ล้มเหลวและปุ่มลองใหม่
- `production-wide-query-error-desktop.png`: ข้อผิดพลาดจากคำค้นกว้าง
- `ui-smoke.json`: HTTP 200, สี่แถว, สี่ also-like, ไม่มี page error และ Notice จริงเป็นศูนย์
- `production-refined-matches.json`: criterion-level evidence ของผลที่ใช้ตรวจ
- log ของ unit/integration/acceptance/PostgreSQL และ production smoke

ข้อที่ยังไม่ผ่านการรับรองคือความตรงของ soft preferences และการค้นกว้างภายใต้ quota ปัจจุบัน ภาพผลค้นหาสี่คนจึงเป็นหลักฐานของ hard eligibility และ flow ที่ทำงาน ไม่ใช่หลักฐานว่าความเข้ากันหรือความชอบกาแฟถูกต้องครบทุกคน

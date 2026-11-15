# Review การแก้ Matching ล่าสุดและผลทดสอบความต้องการผู้ใช้

วันที่: 15 พฤศจิกายน 2026

## ผลตัดสิน

**แก้ดีขึ้นจริง แต่ยังไม่ผ่านเกณฑ์ว่า matching ตอบความต้องการผู้ใช้ครบถ้วน** การแก้คะแนน การเลิก fallback ไปสเปคเก่า การคง tier และการแจ้ง Notice ล้มเหลวถูกทิศ แต่ยังพบ false-empty บน PostgreSQL จริง และการปกปิด private preference แบบ dynamic ยังไม่ครบ ส่วน demo ยังอ่านข้อห้ามและการเพิ่มสเปคผิด

ขอบเขต diff: 5 commits หลัง `d7a0f9e` ถึง `6b8e9e6` ได้แก่ `eb16ea2`, `12948c3`, `35baa61`, `8e83d95`, `6b8e9e6` ตรวจทั้ง diff และเส้นทาง HTTP ปัจจุบัน ไม่ได้เปลี่ยนโค้ดผลิตภัณฑ์ เพิ่มเฉพาะ audit tests และรายงาน

## Findings ที่ควรแก้ก่อนรับรอง

### 1. [P1] การแก้ false-empty ครอบคลุมเพศ แต่ยังพลาดคนที่ตรงช่วงอายุ

ตำแหน่ง: `backend/src/infrastructure/persona/store.rs:219–223`

ทดสอบกับ PostgreSQL 17 + pgvector ใน container ชั่วคราวและฐานข้อมูลว่างที่สร้างเฉพาะงานนี้:

- ผู้ใช้หญิงอายุ 29 ต้องการผู้ชายอายุ 25–35 และชอบกาแฟ
- มีผู้ชายอายุ 60 จำนวน 320 คน อยู่ใกล้เวกเตอร์ทั้ง forward และ reverse แต่ผิด hard age
- มีผู้ชายอายุ 30 หนึ่งคนตรงทุกข้อ อยู่ไกลเวกเตอร์กว่า
- ตรวจ ground truth ด้วย domain scorer ก่อนค้นหา: คนอายุ 30 ผ่าน hard requirements และมี forward alignment 100%
- API ตอบ HTTP 200, `pool_size=150`, `hard_conflict=150`, `matches=[]`, `also_like=[]`

จึงยืนยันได้ว่า **มีคนตรงจริง แต่ค้นหาไม่พบ** สาเหตุคือ SQL จำกัด 150 ต่อทิศทางหลังกรองเพศ แต่ยังไม่กรองช่วงอายุและไม่มีรอบเติมหลัง hard-filtering การแก้ล่าสุดช่วยเคส wrong-gender แต่ไม่ได้แก้ปัญหาชุดผู้สมัครหมดเพราะเงื่อนไขอื่น

ข้อเสนอ: ส่งช่วงอายุที่เป็นโครงสร้างไปกรองก่อนจำกัดชุด พร้อมเติมผู้สมัครต่อเมื่อ hard-filtering ทำให้เหลือน้อย สำหรับเงื่อนไขเชิงความหมายให้ประเมินต่อใน scorer โดยใช้การค้นเพิ่มแบบมีขอบเขต ไม่ต้องสร้างตาราง synonym ใน SQL

เคสทดสอบ: `backend/tests/matching_review_false_empty_pg.rs` ทดสอบ store/scorer/HTTP จริง แต่ใช้เวกเตอร์ที่กำหนดขึ้นและ demo embeddings ไม่ใช่ recall ของโมเดลจริง ไม่ยืนยันว่า query plan เลือก HNSW ทุกครั้ง

### 2. [P1] ปกปิด desired แล้ว แต่ label ของ private dynamic preference ยังรั่ว

ตำแหน่ง: `backend/src/domain/persona/scoring.rs:269–278` และการสร้างคำอธิบายก่อน redaction ที่ `backend/src/application/usecases/persona.rs:529–544`

สร้าง dynamic preference ของผู้สมัครที่มี label `กาแฟ_PRIVATE_LABEL_CANARY_X9` และ value/evidence เป็น `กาแฟ` ตรวจว่า persona นี้ผ่าน validator จริง จากนั้นเผยแพร่เข้า index และค้นผ่าน HTTP

ผล: `desired=null` และ `evidence=null` จริง แต่ marker ส่วนตัวยังปรากฏใน:

- `components[].attribute` ของทิศทาง them_to_you
- `reason`
- `match_explanation.them_to_you[].label` และ `.text`

ข้อเสนอ: ใช้ public DTO และหมวดที่ server กำหนดสำหรับข้อมูลอีกฝ่าย ห้ามนำ free-text label จาก preference ส่วนตัวมาเป็น public category และต้องสร้าง explanation/reason จากข้อมูลที่ผ่านการคัดเลือกแล้ว การล้างสอง field หลังสร้างคำอธิบายไม่เพียงพอ ตรวจทั้งผลค้นหา agent cards และ legacy history

เคสนี้ใช้ persona แบบควบคุมที่ผ่าน validation และ HTTP จริง ไม่ได้อ้างว่า Gemini จะสร้าง marker นี้เอง แต่พิสูจน์ว่า schema ที่ระบบยอมรับส่ง private free text ออกมาได้

### 3. [P2] คำขอที่มีเฉพาะข้อจำเป็นตอบว่าไม่พบ ทั้งที่มีคนผ่าน

ตำแหน่ง: `backend/src/application/usecases/persona.rs:515–548`

ผู้ใช้ระบุเพียง “ต้องเป็นผู้ชาย” มีผู้สมัครชายอายุ 30 ที่ยืนยัน persona แล้ว ไม่มีข้อขัดแย้ง API ตอบ `pool_size=1`, ทุก exclusion count เป็น 0 แต่ผลทั้งสองกลุ่มว่าง เพราะไม่มี soft criteria ให้คิดคะแนนและผล below-threshold ถูกทิ้ง

การไม่แต่งคะแนนความเข้ากันจาก hard eligibility เป็นหลักที่ถูกต้อง แต่ผลลัพธ์ปัจจุบันทำให้ UI บอกว่าหาคนตรงสเปคไม่ได้ ทั้งที่มีคนผ่านเงื่อนไข

ข้อเสนอ: ส่ง eligible/unranked แยกจากคะแนน compatibility หรือให้สถานะชัดว่าต้องการข้อมูลเพิ่มเพื่อจัดอันดับ ห้ามเปลี่ยนเป็นคำตอบว่าไม่มีคนตรง และไม่ต้องยกคะแนนเป็น 100 เพื่อให้แสดงผล

เป็นช่องว่างผลิตภัณฑ์ที่ยังเหลือ ไม่ได้พิสูจน์ว่าเพิ่งเกิดจาก commit ล่าสุด

## ผลทดสอบความต้องการผ่าน HTTP

| ความต้องการ/สถานการณ์ | ผลจริง | ผลประเมิน |
|---|---|---|
| เปลี่ยนจากต้องการคนชอบกาแฟเป็นคนชอบวิ่ง | ผลเปลี่ยนจาก Coffee เป็น Runner และสเปคที่บันทึกยังเป็นฉบับเดิม | ผ่าน |
| ผู้สมัครตรงความต้องการเรามาก แต่เราไม่ตรง soft gender preference ของเขาเลย | ไม่แสดงเป็น match คะแนนสูง | ผ่าน หลังแก้สูตร |
| ต้องไม่สูบบุหรี่ | demo ส่ง persona กลับโดยไม่มีเงื่อนไข smoking/ไม่สูบ | ไม่ผ่าน เฉพาะ demo ที่ทดสอบ |
| ไม่ชอบแมว | demo แนะนำคนชอบแมวเป็น primary 100% | ไม่ผ่าน เฉพาะ demo ที่ทดสอบ |
| เพิ่มชอบวิ่งด้วย หลังมี “ต้องเป็นผู้ชาย, ชอบกาแฟ” | demo บันทึกสเปคใหม่เป็น “เพิ่มชอบวิ่งด้วย” และทำสองข้อเดิมหาย | ไม่ผ่าน เฉพาะ demo ที่ทดสอบ |
| ต้องเป็นผู้ชายอย่างเดียว | มีชายผ่านเงื่อนไข แต่ API คืนผลว่าง | ไม่ผ่าน ด้านความหมายผลลัพธ์ |
| private dynamic label | marker หลุดผ่าน components/reason/explanation | ไม่ผ่าน |
| ชายอายุ 25–35 หลังผู้สมัครผิดอายุครองชุดเวกเตอร์ | คนตรงอายุ 30 หลุดจากชุดค้นหา | ไม่ผ่าน บน PostgreSQL จริง |

**สามเคส demo ไม่ใช่หลักฐานว่า Gemini production อ่านผิดแบบเดียวกัน** แต่พิสูจน์ว่าการให้ demo integration เดิมผ่านยังไม่พอสำหรับยืนยัน semantic intent preservation สาเหตุอยู่ที่ demo parser จับคำโดยไม่รักษาบริบทปฏิเสธ และ demo chat ใช้ข้อความล่าสุดแทนสเปคทั้งหมด

## สิ่งที่ตรวจแล้วดีขึ้น

- เส้นทาง search ไม่ fallback ไป stored preference embedding เมื่อสร้างเวกเตอร์ของ refined prompt ไม่สำเร็จแล้ว
- use case ไม่ใช้สูตร 75/25 เขียนทับ harmonic mean อีก และไม่ยก reverse=0 ให้เป็น forward เต็ม
- ลบการ promote also-like ให้เป็น primary โดยคะแนนไม่ถึง 70
- validation ล้มเหลวไม่แก้ value เป็น evidence และฝืนบันทึกต่อแบบเดิมแล้ว
- Notice catch ไม่ตั้งว่าส่งสำเร็จ และ modal มีข้อความผิดพลาด/ลองใหม่ จากการตรวจโค้ดและ typecheck; ไม่ได้ทดสอบคลิก UI ใน browser
- หน้ารายละเอียดเปลี่ยนชื่อคะแนนและบอกฝ่ายเดียว/สองฝ่ายแล้ว แต่ยังไม่ได้แสดง differences, unknowns และ coverage ครบ และหน้าผลลัพธ์ยังรวม tiers

## สรุปชุดทดสอบ

| ชุดทดสอบ | ผล |
|---|---|
| Persona integration เดิม | ผ่าน 4/4 |
| Persona domain tests | ผ่าน 31/31 |
| Spec-search benchmark | ผ่าน 9/9 แต่ dense vectors บางส่วนจัดแนวแบบจำลอง ไม่ใช่ provider จริง |
| Mobile TypeScript | ผ่าน |
| PostgreSQL gender false-empty ที่ผู้แก้เพิ่ม | ผ่าน 1/1 หลังเตรียมตารางเริ่มต้น: candidates 320, pool 60, matches 20 และไม่มี hard conflict |
| Independent acceptance probes 7 เคส | ผ่าน 2 ไม่ผ่าน 5 |
| Independent PostgreSQL age false-empty probe | ไม่ผ่าน 1/1 |

หมายเหตุ: เทสต์ `persona_false_empty_pg` เดิมเริ่มบนฐานข้อมูลใหม่ไม่ได้ในครั้งแรก เพราะ `DELETE FROM persona_profiles` ก่อนมีตาราง เมื่อเตรียมตารางตาม schema แล้วรันซ้ำจึงผ่าน ควรให้เทสต์ initialize schema เองก่อน cleanup

## รันซ้ำ

Audit probes ที่ยืนยันช่องว่างถูกทำเป็น opt-in ด้วย `#[ignore]` เพื่อไม่ทำให้คำสั่งเทสต์ปกติพังจาก known gaps แต่ยังรันและเห็น failures ได้โดยตรง ไม่ได้แก้ assertion ให้ผ่าน:

```sh
cargo test --manifest-path backend/Cargo.toml --test matching_review_acceptance -- --include-ignored --nocapture
```

PostgreSQL probe ต้องใช้ฐานข้อมูลใหม่ที่ทิ้งได้เท่านั้น เทสต์เพิ่ม persona จำลองและใช้ `DEMO_MODE=true`:

```sh
POSTGRES_TEST_DATABASE_URL=postgres://USER:PASSWORD@127.0.0.1:PORT/NEW_DISPOSABLE_DB \
  cargo test --manifest-path backend/Cargo.toml --test matching_review_false_empty_pg -- --ignored --nocapture
```

หลักฐานผลจริงอยู่ใน `artifacts/matching-review-2026-11-15/` พร้อม test source ที่เพิ่มไว้ ไม่ได้รันหรือเปลี่ยนข้อมูล production และไม่ได้เรียก Gemini จริงในการตรวจครั้งนี้

## งานถัดไปที่ควรส่งกลับผู้แก้

1. ปิด private dynamic label ทุก public surface และใช้ canary test ทั้ง payload
2. แก้ false-empty สำหรับ hard age พร้อม candidate refill และเทียบ exhaustive baseline
3. แยกไม่มีคะแนนจัดอันดับออกจากไม่มีผู้สมัครผ่านเงื่อนไข
4. ให้ demo รักษาข้อห้าม/เงื่อนไขจำเป็น/สเปคเดิมเมื่อเพิ่มข้อใหม่ หรือแจ้งข้อจำกัดชัดเจน แทนทำให้ดูเหมือนเข้าใจครบ
5. นำชุดความต้องการเดียวกันไปรันทดสอบผ่าน provider จริงและ PostgreSQL ก่อนอ้างว่าผู้ใช้ได้คนตรงใจ

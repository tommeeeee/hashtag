import fs from 'node:fs';
import path from 'node:path';
const base='https://hastag-api-production.up.railway.app';
const {token}=JSON.parse(fs.readFileSync('/tmp/hastag-production-smoke-session.json','utf8'));
const out=path.resolve('artifacts/prod-complex-retest-2026-11-15');
const cases=[
{id:'01-muay-exact',prompt:'ต้องเป็นผู้หญิง สาวหมวย ผิวขาว อายุ30ปี ต้องไม่สูบบุหรี่'},
{id:'02-coffee-specific',prompt:'ต้องเป็นผู้ชาย อายุ30ปี ต้องไม่สูบบุหรี่ ชอบกาแฟที่ชงเองจริงๆ'},
{id:'03-negation-exceptions',prompt:'ต้องเป็นผู้ชาย อายุ27ถึง35ปี ต้องไม่สูบบุหรี่และไม่สูบบุหรี่ไฟฟ้า ดื่มกับเพื่อนเป็นครั้งคราวได้ ไม่ได้บังคับให้งดแอลกอฮอล์ ถ้าชอบกาแฟด้วยจะดีแต่ไม่จำเป็น'},
{id:'04-or-education',prompt:'ต้องเป็นผู้ชาย จบจุฬาลงกรณ์มหาวิทยาลัยหรือธรรมศาสตร์แห่งใดแห่งหนึ่งก็ได้ ไม่ต้องจบทั้งสองแห่ง ถ้าเป็นนักพัฒนาซอฟต์แวร์จะดี แต่ทำอาชีพอื่นก็ได้'},
{id:'05-pets-exception',prompt:'ต้องเป็นผู้ชาย ไม่เอาคนที่เลี้ยงแมวเพราะเราแพ้ขนแมว แต่เลี้ยงหมาได้ ชอบคนรักสัตว์ ไม่ได้แปลว่าต้องชอบแมว และไม่จำเป็นต้องมีสัตว์เลี้ยงเอง'},
{id:'06-contradiction',prompt:'เงื่อนไขจำเป็นคือต้องอายุ28ถึง32ปี และต้องอายุ35ปีขึ้นไปพร้อมกัน ห้ามตัดเงื่อนไขใดทิ้งเอง ถ้าขัดกันให้ถามเราก่อน'},
{id:'07-height-location',prompt:'ต้องเป็นผู้ชาย อายุ28ถึง35ปี สูง170เซนติเมตรขึ้นไป อยู่กรุงเทพ'},
{id:'08-flexibility',prompt:'ข้อที่ห้ามผ่อนคือไม่สูบบุหรี่และอยากคบจริงจัง ส่วนอายุ25ถึง40ปีเป็นแค่ช่วงที่ชอบ ยืดหยุ่นได้ จบปริญญาตรีหรือไม่จบก็ได้ ขอคนใจเย็นมากกว่าหน้าตาตรงสเปค'}
];
const selected=process.env.CASE_IDS?cases.filter(c=>process.env.CASE_IDS.split(',').includes(c.id)):cases;
fs.writeFileSync(path.join(out,'cases.json'),JSON.stringify(cases,null,2));
let unavailable=0;
for(const c of selected){
const layer=process.env.LAYER||'search';
const endpoint=layer==='search'?'/v2/matches':'/v2/persona/extract';
const started=new Date().toISOString();const t=Date.now();let result;
try{
const payload=layer==='search'?{prompt:c.prompt}:{self_prompt:'ชื่อ QA Matching Check ผู้หญิง อายุ29 อยู่ประเทศไทย กรุงเทพมหานคร ชอบกาแฟและวิ่ง',partner_prompt:c.prompt,adult_confirmed:true};
const r=await fetch(base+endpoint,{method:'POST',headers:{'content-type':'application/json',authorization:`Bearer ${token}`},body:JSON.stringify(payload),signal:AbortSignal.timeout(110000)});
result={...c,layer,endpoint,started_at:started,http_status:r.status,elapsed_ms:Date.now()-t,body:await r.json()};
}catch(e){result={...c,layer,endpoint,started_at:started,http_status:null,elapsed_ms:Date.now()-t,error:e.message};}
fs.writeFileSync(path.join(out,layer+'-'+c.id+'.json'),JSON.stringify(result,null,2));
const b=result.body||{};console.log(JSON.stringify({id:c.id,layer,status:result.http_status,ms:result.elapsed_ms,mode:b.mode,matches:b.matches?.length,also:b.also_like?.length,pool:b.pool_size,error:b.error||result.error}));
if(layer==='search'&&result.http_status===502&&/temporarily unavailable/.test(b.error||''))unavailable++;
if(unavailable>=2){console.log('Stopping search after two provider-unavailable responses; no full-suite retry.');break;}
await new Promise(r=>setTimeout(r,1500));
}

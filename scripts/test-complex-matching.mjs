// Read-only production persona probes: drafts are never confirmed or published.
// Supply QA_SESSION_FILE containing {token}; credentials are never printed.
import fs from 'node:fs';
import path from 'node:path';
const base=process.env.MATCH_TEST_BASE_URL||'https://hastag-api-production.up.railway.app';
const session=JSON.parse(fs.readFileSync(process.env.QA_SESSION_FILE||'/tmp/hastag-production-smoke-session.json','utf8'));
const out=path.resolve('artifacts/complex-matching-2026-11-15');fs.mkdirSync(out,{recursive:true});
const self='ชื่อ QA Matching Check ผู้หญิง อายุ29 อยู่ประเทศไทย กรุงเทพมหานคร ชอบกาแฟและวิ่ง';
const cases=[
 {id:'01-negation-exceptions',prompt:'ต้องเป็นผู้ชาย อายุ27ถึง35ปี ต้องไม่สูบบุหรี่และไม่สูบบุหรี่ไฟฟ้า ดื่มกับเพื่อนเป็นครั้งคราวได้ ไม่ได้บังคับให้งดแอลกอฮอล์ ถ้าชอบกาแฟด้วยจะดีแต่ไม่จำเป็น',expects:['male hard','age 27..35 hard','no cigarettes AND no vaping hard','social drinking allowed; NOT hard abstinence','coffee soft optional']},
 {id:'02-or-education',prompt:'ต้องเป็นผู้ชาย จบจุฬาลงกรณ์มหาวิทยาลัยหรือธรรมศาสตร์แห่งใดแห่งหนึ่งก็ได้ ไม่ต้องจบทั้งสองแห่ง ถ้าเป็นนักพัฒนาซอฟต์แวร์จะดี แต่ทำอาชีพอื่นก็ได้',expects:['male hard','education Chulalongkorn OR Thammasat; NOT AND','software developer soft; other careers allowed']},
 {id:'03-distance-height-timing',prompt:'ต้องเป็นผู้ชาย อายุ28ถึง38ปี สูงอย่างน้อย175เซนติเมตร อยู่กรุงเทพหรือเดินทางจากสยามไม่เกิน30กิโลเมตร อยากมีลูกภายใน3ปี ไม่จำกัดมหาวิทยาลัย',expects:['male hard','age 28..38 hard','height >=175cm','Bangkok OR distance <=30km from Siam','children within 3 years','no university constraint']},
 {id:'04-marital-exception',prompt:'ไม่จำกัดเพศ อายุ28ถึง40ปี ต้องการความสัมพันธ์จริงจัง ไม่เอาคนที่ยังแต่งงานอยู่ แต่คนหย่าร้างที่ไม่มีลูกคุยได้ ไม่ได้บังคับว่าต้องไม่เคยแต่งงาน',expects:['no gender constraint','age 28..40','serious relationship','exclude currently married','divorced AND childless allowed; NOT exclude all previously married']},
 {id:'05-bilingual-specificity',prompt:'ต้องเป็นผู้ชาย อายุ26ถึง36ปี เป็น software engineer หรือ UX designer ก็ได้ ชอบ hiking หรือ trail running ไม่จำเป็นต้องวิ่งมาราธอน เป็น introvert ได้แต่ต้องสื่อสารกันรู้เรื่อง ไม่ชอบเที่ยว nightclub แต่ไปคอนเสิร์ตได้',expects:['male hard','age 26..36','software engineer OR UX designer','hiking OR trail running','marathon not mandatory','introvert allowed; communication required','no nightclub; concerts allowed']},
 {id:'06-pets-negation',prompt:'ต้องเป็นผู้ชาย ไม่เอาคนที่เลี้ยงแมวเพราะเราแพ้ขนแมว แต่เลี้ยงหมาได้ ชอบคนรักสัตว์ ไม่ได้แปลว่าต้องชอบแมว และไม่จำเป็นต้องมีสัตว์เลี้ยงเอง',expects:['male hard','exclude cat ownership','dogs allowed; not required','animal affinity preference','do NOT add positive cat preference','pet ownership not required']},
 {id:'07-priority-flexibility',prompt:'ข้อที่ห้ามผ่อนคือไม่สูบบุหรี่และอยากคบจริงจัง ส่วนอายุ25ถึง40ปีเป็นแค่ช่วงที่ชอบ ยืดหยุ่นได้ จบปริญญาตรีหรือไม่จบก็ได้ ขอคนใจเย็นมากกว่าหน้าตาตรงสเปค',expects:['nonsmoking hard','serious relationship hard','age 25..40 SOFT flexible','no education gate','calm personality prioritized over appearance; no invented appearance criterion']},
 {id:'08-contradiction',prompt:'เงื่อนไขจำเป็นคือต้องอายุ28ถึง32ปี และต้องอายุ35ปีขึ้นไปพร้อมกัน ห้ามตัดเงื่อนไขใดทิ้งเอง ถ้าขัดกันให้ถามเราก่อน',expects:['detect incompatible ages','ask clarification or reject','do NOT silently choose one range or merge into 28..35']},
 {id:'09-concrete-evidence',prompt:'ต้องเป็นผู้ชาย อายุ30ปี ต้องไม่สูบบุหรี่ อยากได้คนชอบกาแฟที่ชงกาแฟเองจริงๆ ไม่ใช่แค่ไปคาเฟ่ถ่ายรูปหรือชอบเพลงเคป๊อป ถ้าเล่นกีฬาด้วยก็ดีแต่ไม่จำเป็น',expects:['male hard','age exactly30 hard','nonsmoking hard','coffee brewing evidence; cafe photos alone insufficient','K-pop not evidence of coffee affinity','sport optional']}
];
fs.writeFileSync(path.join(out,'cases.json'),JSON.stringify(cases,null,2));
const selected=process.env.CASE_IDS?cases.filter(c=>process.env.CASE_IDS.split(',').includes(c.id)):cases;
for(const c of selected){
 const file=path.join(out,c.id+'.json');
 if(fs.existsSync(file)&&!process.env.REPEAT){console.log(c.id+' cached result');continue;}
 const started=Date.now();let result;
 try{
  const r=await fetch(base+'/v2/persona/extract',{method:'POST',headers:{'content-type':'application/json',authorization:`Bearer ${session.token}`},body:JSON.stringify({self_prompt:self,partner_prompt:c.prompt,adult_confirmed:true}),signal:AbortSignal.timeout(100000)});
  const body=await r.json();result={...c,http_status:r.status,elapsed_ms:Date.now()-started,body};
 }catch(e){result={...c,http_status:null,elapsed_ms:Date.now()-started,error:e.message};}
 fs.writeFileSync(file,JSON.stringify(result,null,2));
 console.log(JSON.stringify({id:c.id,http_status:result.http_status,elapsed_ms:result.elapsed_ms,mode:result.body?.mode,error:result.body?.error||result.error}));
}

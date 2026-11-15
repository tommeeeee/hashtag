import {existsSync, writeFileSync, mkdirSync} from 'node:fs';
if(existsSync('.env'))process.loadEnvFile('.env');
const base=(process.env.AI_BASE_URL||'').replace(/\/$/,'');
const key=process.env.EMBEDDING_API_KEY||process.env.AI_API_KEY||process.env.GEMINI_API_KEY;
if(!key)throw new Error('Provider key is not configured');
const model=process.env.EMBEDDING_MODEL;
const dims=Number(process.env.EMBEDDING_DIMENSIONS||1536);

// Ground-truth labeled spec→evidence pairs drawn from real prod cases (S1/S4) plus
// archetype/axis coverage. label: relevant | cross (cross-dimension noise) | partial.
const pairs=[
  // Genuine matches (should score high)
  {spec:'สาวหมวย',ev:'สาวหมวย',label:'relevant'},
  {spec:'หนุ่มตี๋',ev:'หนุ่มตี๋',label:'relevant'},
  {spec:'ผิวขาว',ev:'ผิวขาว',label:'relevant'},
  {spec:'ผิวขาว',ev:'fair',label:'relevant'},
  {spec:'ผิวแทน',ev:'warm_tan',label:'relevant'},
  {spec:'สายฝอ',ev:'สาวฝรั่ง',label:'relevant'},
  {spec:'coffee',ev:'ชงกาแฟเอง',label:'relevant'},
  {spec:'coffee',ev:'brew coffee',label:'relevant'},
  {spec:'จุฬา',ev:'Chulalongkorn University',label:'relevant'},
  // Cross-dimension noise (must be gated out)
  {spec:'ผิวขาว',ev:'สาวหมวย',label:'cross'},      // skin query vs face archetype
  {spec:'ผิวขาว',ev:'คาเฟ่ฮอปปิ้ง',label:'cross'},  // skin query vs cafe
  {spec:'coffee',ev:'K-pop',label:'cross'},         // coffee vs music
  {spec:'coffee',ev:'เลี้ยงหมา',label:'cross'},      // coffee vs pet
  {spec:'coffee',ev:'สาวหมวย',label:'cross'},       // coffee vs appearance
  {spec:'สาวหมวย',ev:'gaming',label:'cross'},       // face vs gaming
  {spec:'สาวหมวย',ev:'badminton',label:'cross'},    // face vs sport
  {spec:'สาวหมวย',ev:'ผิวขาว',label:'cross'},       // face query vs skin tone
  // Partial / arguably related (the hard boundary)
  {spec:'coffee',ev:'cafe hopping',label:'partial'},
  {spec:'coffee',ev:'คาเฟ่ฮอปปิ้ง',label:'partial'},
  {spec:'สาวหมวย',ev:'ผิวขาว ตาชั้นเดียว',label:'partial'}, // archetype description incl skin
];

const texts=[...new Set(pairs.flatMap(p=>[p.spec,p.ev]))];
console.log(`embedding ${texts.length} unique texts with ${model}...`);
const res=await fetch(`${base}/embeddings`,{method:'POST',headers:{Authorization:`Bearer ${key}`,'Content-Type':'application/json'},body:JSON.stringify({model,input:texts,dimensions:dims}),signal:AbortSignal.timeout(60000)});
const data=await res.json();
if(!res.ok){console.log(JSON.stringify({status:res.status,error:data.error?.status||data.error}));process.exit(1);}
const vecs={};
data.data.forEach((d,i)=>{vecs[texts[d.index??i]]=d.embedding;});
const cos=(a,b)=>{let d=0,na=0,nb=0;for(let i=0;i<a.length;i++){d+=a[i]*b[i];na+=a[i]*a[i];nb+=b[i]*b[i];}return na&&nb?d/Math.sqrt(na*nb):0;};

const rows=pairs.map(p=>({...p,sim:cos(vecs[p.spec],vecs[p.ev])}));
rows.sort((a,b)=>b.sim-a.sim);
for(const r of rows)console.log(`${r.sim.toFixed(3)}  [${r.label.padEnd(8)}] ${r.spec}  <->  ${r.ev}`);

const by={relevant:[],cross:[],partial:[]};
rows.forEach(r=>by[r.label].push(r.sim));
const stat=a=>a.length?{min:Math.min(...a).toFixed(3),max:Math.max(...a).toFixed(3),mean:(a.reduce((s,x)=>s+x,0)/a.length).toFixed(3)}:{};
console.log('\n=== distribution ===');
for(const k of Object.keys(by))console.log(k.padEnd(9),JSON.stringify(stat(by[k])));
const relMin=Math.min(...by.relevant), crossMax=Math.max(...by.cross);
console.log(`\nrelevant min=${relMin.toFixed(3)}  cross max=${crossMax.toFixed(3)}  separable=${relMin>crossMax}`);

mkdirSync('artifacts/relevance-gate-2026-11-15',{recursive:true});
writeFileSync('artifacts/relevance-gate-2026-11-15/measurement.json',JSON.stringify({model,rows,by},null,2));
writeFileSync('artifacts/relevance-gate-2026-11-15/embeddings.json',JSON.stringify(vecs));
console.log('\nsaved artifacts/relevance-gate-2026-11-15/{measurement,embeddings}.json');

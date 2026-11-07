import assert from 'node:assert/strict';
import {readFileSync,writeFileSync} from 'node:fs';
import {dirname,join} from 'node:path';
import {randomUUID,randomBytes,createHash} from 'node:crypto';
import {openAuditDatabase} from './lib/audit-db.mjs';
const report=JSON.parse(readFileSync('docs/REAL_MODEL_AUDIT.json','utf8'));
const path=report.artifacts.browser_context,context=JSON.parse(readFileSync(path,'utf8'));
const session={id:randomUUID(),token:randomBytes(32).toString('hex')};
const db=openAuditDatabase(context,dirname(path));db.insertSession(session.id,session.token);db.close();
async function post(path,body){const r=await fetch(context.base+path,{method:'POST',headers:{Authorization:`Bearer ${session.token}`,'Content-Type':'application/json'},body:JSON.stringify(body),signal:AbortSignal.timeout(90000)});const data=await r.json();assert.equal(r.status,200,JSON.stringify(data));return data;}
const draft=await post('/v2/persona/extract',{self_prompt:'My name is Rowan. I am male, age 30, living in Thailand. I work as a gardener. I love cats.',partner_prompt:'I would like someone who loves cats.',adult_confirmed:true});
assert.equal(draft.mode,'provider');await post('/v2/persona/confirm',{draft_id:draft.draft_id});
context.alternative=session;writeFileSync(path,JSON.stringify(context),{mode:0o600});console.log(JSON.stringify({seeded:'Rowan',mode:draft.mode,traits:draft.persona.self_profile.traits.map(t=>t.value)}));

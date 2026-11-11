// Run against a disposable seeded PostgreSQL instance. Never use real user accounts.
import assert from 'node:assert/strict';
import {readFile} from 'node:fs/promises';
const base=process.env.BASE_URL || 'http://127.0.0.1:8092';
const fixtures=JSON.parse(await readFile(new URL('../data/mock_users_200.json',import.meta.url),'utf8'));
async function call(path,body,token){const r=await fetch(base+path,{method:body?'POST':'GET',headers:{'Content-Type':'application/json',...(token?{Authorization:`Bearer ${token}`}:{})},...(body?{body:JSON.stringify(body)}:{})});const data=await r.json();assert.equal(r.status,200,JSON.stringify(data));return data;}
const user=fixtures[0];const auth=await call('/v1/auth/login',{email:user.email,password:user.password});
const result=await call('/v1/matches',{prompt:'A man in Thailand who likes hiking and coffee'},auth.token);
assert.ok(result.matches.length>0,'Real PostgreSQL vector search should retrieve candidates');
for(const m of result.matches){assert.notEqual(m.profile.id,auth.user_id);assert.equal(m.profile.country,'Thailand');assert.equal(m.profile.gender,'male');assert.ok(Number.isFinite(m.score));for(const field of ['status','birth_date','birth_chart','preferences'])assert.ok(!(field in m.profile),field);}
console.log(JSON.stringify({passed:true,engine:'PostgreSQL pgvector',candidates:result.matches.length,names:result.matches.map(x=>x.profile.display_name)},null,2));

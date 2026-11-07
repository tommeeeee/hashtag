import assert from 'node:assert/strict';
import {existsSync} from 'node:fs';
import {mkdtemp,writeFile,readFile} from 'node:fs/promises';
import {tmpdir} from 'node:os';
import {join,dirname} from 'node:path';
import {randomUUID,randomBytes} from 'node:crypto';
import {spawn} from 'node:child_process';
import {createServer} from 'node:http';
import {openAuditDatabase} from './lib/audit-db.mjs';
if(existsSync('.env'))process.loadEnvFile('.env');
const reuse=process.env.AUDIT_REUSE_CONTEXT==='true';
const previous=reuse?JSON.parse(await readFile('docs/REAL_MODEL_AUDIT.json','utf8')):null;
const priorContext=reuse?JSON.parse(await readFile(previous.artifacts.browser_context,'utf8')):null;
const dir=reuse?dirname(previous.artifacts.browser_context):await mkdtemp(join(tmpdir(),'hastag-real-audit-'));
const users=reuse?priorContext.users:Array.from({length:3},()=>({id:randomUUID(),token:randomBytes(32).toString('hex')}));
await writeFile(join(dir,'sessions.json'),JSON.stringify(users),{mode:0o600});
const report={date:new Date().toISOString(),models:{agent:process.env.AGENT_MODEL,embedding:process.env.EMBEDDING_MODEL},mode:'provider',database:process.env.AUDIT_PG_CONTAINER?'PostgreSQL 17 + pgvector real-model integration':'isolated SQLite integration',checks:[],limitations:['Synthetic session fixtures bypass SMS delivery','Small synthetic dataset does not validate production capacity or ANN recall'],artifacts:{}};
const upstreamBase=(process.env.AI_BASE_URL||'https://api.openai.com/v1').replace(/\/$/,'');
const upstreamAgent=(process.env.AGENT_BASE_URL||upstreamBase).replace(/\/$/,'');
const upstreamEmbedding=(process.env.EMBEDDING_BASE_URL||upstreamBase).replace(/\/$/,'');
const providerCalls=[];
const proxy=createServer(async(req,res)=>{
 try{
  const chunks=[];for await(const chunk of req)chunks.push(chunk);const body=Buffer.concat(chunks).toString();
  const embedding=req.url.startsWith('/embedding/');const upstream=(embedding?upstreamEmbedding:upstreamAgent)+'/'+req.url.split('/').slice(2).join('/');
  const response=await fetch(upstream,{method:'POST',headers:{Authorization:req.headers.authorization,'Content-Type':'application/json'},body,signal:AbortSignal.timeout(45000)});
  const text=await response.text();const request=JSON.parse(body);const data=JSON.parse(text);
  providerCalls.push({kind:embedding?'embedding':'extraction',status:response.status,model:request.model,...(embedding?{input_count:request.input.length,dimensions:data.data?.[0]?.embedding?.length}:{})});
  res.writeHead(response.status,{'Content-Type':'application/json'});res.end(text);
 }catch{res.writeHead(502,{'Content-Type':'application/json'});res.end('{"error":{"message":"Audit proxy upstream request failed"}}');}
});
await new Promise(resolve=>proxy.listen(8104,'127.0.0.1',resolve));
const server=spawn(process.env.AUDIT_BINARY||'/private/tmp/hastag-real-model-target/debug/examples/real_model_audit',[],{env:{...process.env,DEMO_MODE:'false',AGENT_BASE_URL:'http://127.0.0.1:8104/agent',EMBEDDING_BASE_URL:'http://127.0.0.1:8104/embedding',AUDIT_DATABASE_URL:process.env.AUDIT_DATABASE_URL||`sqlite://${join(dir,'audit.db')}?mode=rwc`,AUDIT_SESSIONS_FILE:join(dir,'sessions.json'),CORS_ORIGINS:'http://127.0.0.1:8103,http://localhost:8103',RUST_LOG:'error'},stdio:['ignore','pipe','pipe']});
let serverLog='';server.stdout.on('data',chunk=>serverLog+=chunk.toString());server.stderr.on('data',chunk=>serverLog+=chunk.toString());
const base='http://127.0.0.1:8102';
async function call(user,path,body,method='POST'){const r=await fetch(base+path,{method,headers:{Authorization:`Bearer ${user.token}`,...(body===undefined?{}:{'Content-Type':'application/json'})},...(body===undefined?{}:{body:JSON.stringify(body)}),signal:AbortSignal.timeout(90000)});const data=await r.json();assert.equal(r.status,200,`${path}: ${r.status} ${JSON.stringify(data)}`);return data;}
async function create(user,self,partner=''){const draft=await call(user,'/v2/persona/extract',{self_prompt:self,partner_prompt:partner,adult_confirmed:true});assert.equal(draft.mode,'provider');await call(user,'/v2/persona/confirm',{draft_id:draft.draft_id});return draft.persona;}
try{
 for(let n=0;n<90;n++){try{if((await fetch(base+'/health')).ok)break;}catch{}if(server.exitCode!==null)throw new Error('Audit server exited before ready');await new Promise(r=>setTimeout(r,1000));if(n===89)throw new Error('Audit server startup timeout');}
 if(reuse&&process.env.AUDIT_KEEP_SERVER==='true'){console.log('audit_ready_reused_context');await new Promise(()=>{});}
 const [viewer,primary,trap]=users;
 const self='My name is Iris. I am female, age 29, living in Thailand. I studied at Chulalongkorn University and work as a software engineer. I enjoy cats, coffee, running and reading. MBTI INFP.';
 const person=await create(viewer,self);
 assert.ok(person.self_profile.discovered_attributes.length>0);assert.equal(person.partner_preferences.criteria.length+person.partner_preferences.discovered_attributes.length,0);
 assert.equal(person.self_profile.age,29);assert.equal(person.self_profile.gender,'female');assert.equal(person.self_profile.mbti,'INFP');
 assert.equal(person.self_profile.education?.toLowerCase(),'chulalongkorn university');assert.equal(person.self_profile.occupation?.toLowerCase(),'software engineer');
 for(const trait of ['cat','coffee','running','reading'])assert.ok(person.self_profile.traits.some(t=>t.value.toLowerCase()===trait),`Missing stated trait ${trait}`);
 report.checks.push('Identity-only story extracts grounded typed nodes without fabricated preferences');
 await create(primary,'My name is Atlas. I am male, age 30, living in Thailand. I studied at Mahidol University and work as a designer. I enjoy cats, coffee, running and reading.','I prefer women who enjoy cats, coffee and running.');
 await create(trap,'My name is Willow. I am female, age 30, living in Thailand. I studied at Mahidol University and work as a designer. I enjoy cats, coffee, running and reading.','I prefer women who enjoy cats, coffee and running.');
 const savedBefore=await call(viewer,'/v2/persona',undefined,'GET');
 const db=openAuditDatabase({docker_container:process.env.AUDIT_PG_CONTAINER},dir);
 const vectorBefore=db.vectorProof(viewer.id);
 assert.equal(JSON.parse(vectorBefore.self_embedding).length,1536);
 report.checks.push('Real provider embeddings persisted with 1536 dimensions');
 const search=await call(viewer,'/v2/matches',{prompt:'The person must be male, age 25 to 38, living in Thailand. I like someone who enjoys cats, coffee and running.'});
 assert.equal(search.mode,'provider');assert.equal(search.search_persisted,false);
 const results=[...search.matches,...search.also_like];assert.ok(results.some(m=>m.profile.id===primary.id),'Eligible real-model candidate must be retrieved');assert.ok(!results.some(m=>m.profile.id===trap.id),'Hard gender filter must exclude trap');assert.ok(!results.some(m=>m.profile.id===viewer.id));
 const after=await call(viewer,'/v2/persona',undefined,'GET');assert.deepEqual(after,savedBefore,'Search must not rewrite identity or its persisted embeddings');
 assert.ok(search.interpreted_preferences.discovered_attributes.length>0);
 assert.ok(search.interpreted_preferences.criteria.some(c=>c.attribute==='gender'&&c.value==='male'&&c.kind==='hard'),'Must extract mandatory gender');
 assert.ok(search.interpreted_preferences.criteria.some(c=>c.attribute==='age'&&c.min===25&&c.max===38),'Must extract explicit age range');
 assert.deepEqual(db.vectorProof(viewer.id),vectorBefore,'Query must not rewrite either stored embedding');
 db.close();
 assert.ok(providerCalls.filter(c=>c.kind==='extraction'&&c.status===200).length>=4);
 assert.ok(providerCalls.filter(c=>c.kind==='embedding'&&c.status===200).length>=4);
 report.provider_calls=providerCalls;
 report.checks.push('Independent real-LLM preference prompt extracts typed nodes and returns eligible matches','Wrong-gender candidate and self excluded','Search preserves the confirmed identity record byte-for-byte');
 const interest=await call(viewer,'/v1/interests',{recipient_id:primary.id});
 await call(primary,`/v1/interests/${encodeURIComponent(interest.id)}/respond`,{accept:true});
 await call(viewer,`/v1/conversations/${encodeURIComponent(interest.id)}/messages`,{body:'Hello, shall we talk about our cats?'});
 const messages=await call(primary,`/v1/conversations/${encodeURIComponent(interest.id)}/messages`,undefined,'GET');assert.ok(messages.messages.some(m=>m.body.includes('cats')));
 report.checks.push('Interest -> recipient acceptance -> authorized private chat');
 report.summary={self_nodes:person.self_profile.discovered_attributes.length,preference_nodes:search.interpreted_preferences.discovered_attributes.length,matches:search.matches.length,also_like:search.also_like.length,score:results.find(m=>m.profile.id===primary.id).match_percent};
 await writeFile(join(dir,'browser-context.json'),JSON.stringify({users,base,self,docker_container:process.env.AUDIT_PG_CONTAINER}),{mode:0o600});
 report.artifacts.browser_context=join(dir,'browser-context.json');
 report.passed=true;
 await writeFile('docs/REAL_MODEL_AUDIT.json',JSON.stringify(report,null,2));
 console.log(JSON.stringify(report,null,2));
 if(process.env.AUDIT_KEEP_SERVER==='true'){console.log('audit_server_kept_running');await new Promise(()=>{});}
}catch(e){report.passed=false;report.error=e.message;report.provider_calls=providerCalls;await writeFile('docs/REAL_MODEL_AUDIT.json',JSON.stringify(report,null,2));console.error(e.message);process.exitCode=1;}
finally{if(process.env.AUDIT_KEEP_SERVER!=='true'||!report.passed){server.kill('SIGTERM');proxy.close();}}

import {test,expect} from '@playwright/test';
import {readFileSync,writeFileSync} from 'node:fs';
import {dirname,join} from 'node:path';
import {randomUUID,randomBytes,createHash} from 'node:crypto';
import {openAuditDatabase} from '../../scripts/lib/audit-db.mjs';

test('real models: self-only story -> persisted embedding -> independent prompt -> match -> acceptance -> chat',async({browser,request})=>{
 const report=JSON.parse(readFileSync('docs/REAL_MODEL_AUDIT.json','utf8'));
 const fixture=JSON.parse(readFileSync(report.artifacts.browser_context,'utf8'));
 const id=randomUUID(),token=randomBytes(32).toString('hex');
 const db=openAuditDatabase(fixture,dirname(report.artifacts.browser_context));db.insertSession(id,token);db.close();
 const context=await browser.newContext({viewport:{width:1100,height:950}});
 await context.addInitScript(({token,id})=>{localStorage.setItem('hastag_token',token);localStorage.setItem('hastag_user',JSON.stringify({id,phone:'+66000000000'}));},{token,id});
 const page=await context.newPage();
 try{
  await page.goto('/');await page.getByRole('button',{name:'Profile',exact:true}).click();
  await expect(page.getByLabel('About you',{exact:true})).toBeVisible();
  expect(await page.getByLabel('Education',{exact:true}).count()).toBe(0);
  expect(await page.getByLabel('Birth date',{exact:true}).count()).toBe(0);
  await page.getByLabel('About you',{exact:true}).fill('ชื่อณิชา เป็นผู้หญิง อายุ29 อยู่ประเทศไทย จบจุฬาลงกรณ์มหาวิทยาลัย ทำงานเป็นวิศวกรซอฟต์แวร์ ชอบแมว กาแฟ วิ่ง อ่านหนังสือ MBTI INFP');
  const checkbox=page.getByRole('checkbox',{name:'I am 18 or older',exact:true});await checkbox.check();
  const extraction=page.waitForResponse(r=>r.url().endsWith('/v2/persona/extract')&&r.request().method()==='POST');
  await page.getByRole('button',{name:'Analyze with AI',exact:true}).click();const extractionResponse=await extraction;const draft=await extractionResponse.json();expect(extractionResponse.ok(),JSON.stringify(draft)).toBeTruthy();expect(draft.mode).toBe('provider');expect(draft.persona.self_profile.age).toBe(29);expect(draft.persona.self_profile.gender).toBe('female');expect(draft.persona.self_profile.mbti).toBe('INFP');expect(draft.persona.partner_preferences.criteria).toHaveLength(0);
  const confirm=page.waitForResponse(r=>r.url().endsWith('/v2/persona/confirm')&&r.request().method()==='POST');
  await page.getByRole('button',{name:'Confirm and find matches',exact:true}).click();expect((await confirm).ok()).toBeTruthy();
  await expect(page.getByLabel('Conversational partner search',{exact:true})).toBeVisible();
  const before=await request.get(fixture.base+'/v2/persona',{headers:{Authorization:`Bearer ${token}`}});const snapshot=await before.json();
  await page.getByLabel('Conversational partner search',{exact:true}).fill('ขอคนที่เป็นผู้ชายเท่านั้น ส่วนความชอบอยากได้คนที่รักแมว ชอบกาแฟ และวิ่ง');
  const matching=page.waitForResponse(r=>r.url().endsWith('/v2/matches')&&r.request().method()==='POST'&&r.request().postDataJSON()?.prompt);
  await page.getByRole('button',{name:'Send search refinement',exact:true}).click();const matchingResponse=await matching;const result=await matchingResponse.json();expect(matchingResponse.ok(),JSON.stringify(result)).toBeTruthy();expect(result.mode).toBe('provider');expect(result.search_persisted).toBe(false);const matches=[...result.matches,...result.also_like];expect(matches.some(m=>m.profile.id===fixture.users[1].id)).toBeTruthy();expect(matches.some(m=>m.profile.id===fixture.users[2].id)).toBeFalsy();expect(matches.some(m=>m.profile.id===id)).toBeFalsy();
  if(fixture.alternative)expect(result.also_like.some(m=>m.profile.id===fixture.alternative.id)).toBeTruthy();
  const after=await request.get(fixture.base+'/v2/persona',{headers:{Authorization:`Bearer ${token}`}});expect(await after.json()).toEqual(snapshot);
  await page.getByRole('button',{name:'Interested in Atlas',exact:true}).click();
  const interests=await request.get(fixture.base+'/v1/interests',{headers:{Authorization:`Bearer ${fixture.users[1].token}`}});const list=(await interests.json()).interests;const interest=list.find(i=>i.sender_id===id);expect(interest?.status).toBe('pending');
  const recipientContext=await browser.newContext();
  await recipientContext.addInitScript(({token,id})=>{localStorage.setItem('hastag_token',token);localStorage.setItem('hastag_user',JSON.stringify({id,phone:'+66000000001'}));},{token:fixture.users[1].token,id:fixture.users[1].id});
  const recipient=await recipientContext.newPage();await recipient.goto('/');
  await expect(recipient.getByTestId(`persona-match-${fixture.users[0].id}`).getByText('Unknown',{exact:true})).toBeVisible();
  await recipient.getByRole('button',{name:'Connections',exact:true}).click();
  await expect(recipient.getByText('Realtime WebSocket active',{exact:true})).toBeVisible();
  await recipient.getByRole('button',{name:`Accept interest ${interest.id}`,exact:true}).click();
  await page.getByRole('button',{name:'Connections',exact:true}).click();await expect(page.getByText('Realtime WebSocket active',{exact:true})).toBeVisible();await page.getByRole('button',{name:'Chat with Atlas',exact:true}).click();await page.getByLabel('Message',{exact:true}).fill('Cats and coffee sound like a good start.');await page.getByRole('button',{name:'Send message',exact:true}).click();await expect(page.getByText('Cats and coffee sound like a good start.',{exact:true})).toBeVisible();
  const reply=await request.get(`${fixture.base}/v1/conversations/${encodeURIComponent(interest.id)}/messages`,{headers:{Authorization:`Bearer ${fixture.users[1].token}`}});expect((await reply.json()).messages.some(m=>m.body==='Cats and coffee sound like a good start.')).toBeTruthy();
  await recipientContext.close();
  await page.screenshot({path:'e2e/artifacts/real-model-chat.png',fullPage:true});
  await page.getByRole('button',{name:'Discover',exact:true}).click();await page.setViewportSize({width:390,height:844});await expect(page.getByLabel('Conversational partner search',{exact:true})).toBeVisible();expect(await page.evaluate(()=>document.documentElement.scrollWidth<=innerWidth)).toBeTruthy();await page.screenshot({path:'e2e/artifacts/real-model-mobile.png',fullPage:true});
  report.browser={passed:true,also_like_count:result.also_like.length,language:'Thai',checked_at:new Date().toISOString(),flow:'Thai self-only UI onboarding, real extraction and embeddings, Thai independent search, filter exclusion, identity preservation, interest, recipient UI acceptance, authenticated WebSocket and chat',screenshots:['e2e/artifacts/real-model-chat.png','e2e/artifacts/real-model-mobile.png'],sms_transport:'not tested; synthetic session fixture'};writeFileSync('docs/REAL_MODEL_AUDIT.json',JSON.stringify(report,null,2));
 }finally{await context.close();}
});

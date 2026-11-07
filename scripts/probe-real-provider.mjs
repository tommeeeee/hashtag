import {existsSync} from 'node:fs';
if(existsSync('.env'))process.loadEnvFile('.env');
const base=(process.env.AI_BASE_URL||'https://api.openai.com/v1').replace(/\/$/,'');
const key=process.env.AI_API_KEY||process.env.GEMINI_API_KEY||process.env.OPENAI_API_KEY;
if(!key)throw new Error('Provider key is not configured');
const requests=[['agent',`${process.env.AGENT_BASE_URL||base}/chat/completions`,{model:process.env.AGENT_MODEL,temperature:0,max_tokens:100,response_format:{type:'json_object'},messages:[{role:'user',content:'Return only JSON {"working":true}.'}]}],['embedding',`${process.env.EMBEDDING_BASE_URL||base}/embeddings`,{model:process.env.EMBEDDING_MODEL,input:['Synthetic integration check: likes cats and coffee.'],dimensions:Number(process.env.EMBEDDING_DIMENSIONS||1536)}]];
for(const [kind,url,body]of requests){
 try{const response=await fetch(url,{method:'POST',headers:{Authorization:`Bearer ${kind==='agent'?(process.env.AGENT_API_KEY||key):(process.env.EMBEDDING_API_KEY||key)}`,'Content-Type':'application/json'},body:JSON.stringify(body),signal:AbortSignal.timeout(40000)});const data=await response.json();console.log(JSON.stringify({kind,status:response.status,model:body.model,...(response.ok?kind==='agent'?{valid_json:!!JSON.parse(data.choices[0].message.content).working}:{dimensions:data.data?.[0]?.embedding?.length}:{provider_error_code:data.error?.code,provider_error_status:data.error?.status})}));}catch(e){console.log(JSON.stringify({kind,error:e.name}));process.exitCode=1;}
}

// Explicitly synthetic local credentials; use only against the seeded disposable test API.
import {execFileSync} from 'node:child_process';
import {readFile} from 'node:fs/promises';
const base=process.env.BASE_URL || 'http://127.0.0.1:8092';
const [user]=JSON.parse(await readFile(new URL('../data/mock_users_200.json',import.meta.url),'utf8'));
const response=await fetch(base+'/v1/auth/login',{method:'POST',headers:{'Content-Type':'application/json'},body:JSON.stringify({email:user.email,password:user.password})});
if(!response.ok)throw new Error('Synthetic account login failed');
const {token}=await response.json();
execFileSync('k6',['run','infra/load.js'],{stdio:'inherit',env:{...process.env,BASE_URL:base,TOKEN:token,VUS:process.env.VUS||'5',DURATION:process.env.DURATION||'5s',MATCH_P95_MS:process.env.MATCH_P95_MS||'1500'}});

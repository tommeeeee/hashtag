// Disposable test databases only; never accepts application-provided SQL.
import {DatabaseSync} from 'node:sqlite';
import {execFileSync} from 'node:child_process';
import {createHash} from 'node:crypto';
import {join} from 'node:path';
export function openAuditDatabase(context,dir){
 if(context.docker_container){
  const query=sql=>execFileSync('docker',['exec',context.docker_container,'psql','-U','postgres','-d','hastag_audit','-Atc',sql],{encoding:'utf8'}).trim();
  const uuid=id=>{if(!/^[0-9a-f-]{36}$/.test(id))throw new Error('Expected synthetic UUID');return id;};
  return{
   insertSession(id,token){uuid(id);const hash=createHash('sha256').update(token).digest('hex');const data=JSON.stringify({user_id:id,expires_at:Math.floor(Date.now()/1000)+3600});query(`INSERT INTO records(kind,id,owner,peer,data) VALUES('session','${hash}','${id}','','${data}')`);},
   vectorProof(id){return JSON.parse(query(`SELECT json_build_object('self_embedding', self_embedding::text,'preference_embedding',preference_embedding::text) FROM persona_profiles WHERE owner='${uuid(id)}'`));},
   close(){}
  };
 }
 const db=new DatabaseSync(join(dir,'audit.db'));
 return{
  insertSession(id,token){db.prepare('INSERT INTO records(kind,id,owner,peer,data) VALUES(?,?,?,?,?)').run('session',createHash('sha256').update(token).digest('hex'),id,'',JSON.stringify({user_id:id,expires_at:Math.floor(Date.now()/1000)+3600}));},
  vectorProof(id){return db.prepare('SELECT self_embedding,preference_embedding FROM persona_profiles WHERE owner=?').get(id);},close(){db.close();}
 };
}

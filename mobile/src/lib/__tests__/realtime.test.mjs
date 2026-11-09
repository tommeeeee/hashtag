import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {stripTypeScriptTypes} from 'node:module';

function compiled(path) {
  return stripTypeScriptTypes(readFileSync(new URL(path,import.meta.url),'utf8'))
    .replace(/import[\s\S]*?from '[^']+';\n/g,'').replace(/^export /gm,'');
}
const ui = new Function(`${compiled('../socialUi.ts')}\nreturn {mergeNotification,notificationKind,notificationCopy};`)();
const flush = async () => {for(let i=0;i<8;i++) await Promise.resolve();};
function harness(noCrypto = false) {
  const calls=[],sockets=[],timers=new Map(),intervals=new Map();let timerId=0;
  class FakeSocket {
    static OPEN=1;static CONNECTING=0;
    readyState=0;frames=[];
    constructor(url){this.url=url;sockets.push(this);}
    open(){this.readyState=1;this.onopen?.();this.receive({type:'authenticated',connection_id:'af38ff14-67cd-4a8f-8481-cfd0bf395c15'});}
    receive(data){this.onmessage?.({data:JSON.stringify(data)});}
    send(raw){this.frames.push(raw);const data=raw==='ping'?{type:'ping'}:JSON.parse(raw);
      if(data.type==='ping')this.receive({type:'pong'});
      if(data.type==='conversation.read')queueMicrotask(()=>this.receive({type:'conversation.read.ack',request_id:data.request_id,data:{conversation_id:data.conversation_id,read_at:new Date().toISOString()}}));
    }
    close(){this.readyState=3;this.onclose?.();}
  }
  const conversation={id:'ab',other_user_id:'b',other_name:'Bee',unread_count:0};
  const api=async(path,method='GET',body)=>{calls.push({path,method,body});
    if(path==='/v1/interests')return {interests:[]};
    if(path==='/v1/conversations')return {conversations:[{...conversation}]};
    if(path.startsWith('/v1/notifications'))return {notifications:[]};
    if(path.includes('/messages')&&method==='GET')return {messages:[],next_before:null,next_after:null,has_more:false};
    throw new Error(`Unexpected HTTP request: ${method} ${path}`);
  };
  const deps={api,...ui,globalThis:noCrypto ? {} : globalThis,WebSocket:FakeSocket,getToken:()=> 'secret-token',getWsUrl:(token,since)=>`ws://test/ws?since=${since}${token?`&token=${token}`:''}`,
    AppState:{currentState:'active',addEventListener:()=>({remove(){}})},useMemo:fn=>fn(),useSyncExternalStore:(_subscribe,get)=>get(),
    setTimeout:(fn,ms)=>{const id=++timerId;timers.set(id,{fn,ms});return id;},clearTimeout:id=>timers.delete(id),
    setInterval:(fn,ms)=>{const id=++timerId;intervals.set(id,{fn,ms});return id;},clearInterval:id=>intervals.delete(id)};
  const names=Object.keys(deps);
  const exports=new Function(...names,`${compiled('../realtime.tsx')}\nreturn {bindRealtimeUser,subscribe,getSnapshot,openChat,setChatVisible,setChatDraft,sendChat,retryChatMessage};`)(...names.map(name=>deps[name]));
  const unsubscribe=exports.subscribe(()=>{});exports.bindRealtimeUser('a');
  return {...exports,calls,sockets,timers,intervals,cleanup(){exports.bindRealtimeUser('');unsubscribe();}};
}
function acknowledge(socket,command,id='server-1') {
  const message={id,client_message_id:command.request_id,conversation_id:command.conversation_id,sender_id:'a',body:command.body,created_at:new Date().toISOString()};
  socket.receive({type:'message.ack',request_id:command.request_id,message});return message;
}
function lastCommand(socket,type) {return socket.frames.filter(raw=>raw!=='ping').map(JSON.parse).filter(frame=>frame.type===type).at(-1);}

test('one authenticated socket and bootstrap snapshot; heartbeats and duplicate auth never poll HTTP',async()=>{
  const h=harness();try{
    h.sockets[0].open();await flush();
    assert.equal(h.sockets.length,1);assert.ok(!h.sockets[0].url.includes('secret-token'));
    assert.equal(h.calls.length,3);
    h.sockets[0].receive({type:'authenticated'});
    for(let i=0;i<10;i++)for(const timer of h.intervals.values())timer.fn();
    await flush();assert.equal(h.calls.length,3);assert.equal(h.getSnapshot().wsStatus,'connected');
  }finally{h.cleanup();}
});
test('sending and read receipts use WS; duplicate events do not duplicate messages, unread counts or notifications',async()=>{
  const h=harness();try{
    const socket=h.sockets[0];socket.open();await flush();
    h.setChatVisible(true);await h.openChat('ab');await flush();const httpCount=h.calls.length;
    assert.ok(lastCommand(socket,'conversation.read'));
    h.setChatDraft('same words');const first=h.sendChat();
    const command=lastCommand(socket,'message.send');assert.ok(command.request_id);
    const message=acknowledge(socket,command);await first;
    socket.receive({type:'message',message});socket.receive({type:'message',message});
    assert.equal(h.getSnapshot().messages.length,1);
    h.setChatDraft('same words');const second=h.sendChat();const secondCommand=lastCommand(socket,'message.send');
    assert.notEqual(secondCommand.request_id,command.request_id);acknowledge(socket,secondCommand,'server-2');await second;
    assert.equal(h.getSnapshot().messages.length,2);
    h.setChatVisible(false);
    const incoming={id:'from-b',conversation_id:'ab',sender_id:'b',body:'hello',created_at:new Date().toISOString()};
    socket.receive({type:'message',message:incoming,notification:{id:'notif-b'}});socket.receive({type:'message',message:incoming,notification:{id:'notif-b'}});
    assert.equal(h.getSnapshot().conversations[0].unread_count,1);
    assert.equal(h.getSnapshot().notifications.length,1);
    assert.equal(h.calls.length,httpCount);assert.ok(h.calls.every(c=>c.method==='GET'));
  }finally{h.cleanup();}
});
test('a timeout exposes retry with the same message ID and does not overwrite a newer draft',async()=>{
  const h=harness();try{
    const socket=h.sockets[0];socket.open();await flush();await h.openChat('ab');
    h.setChatDraft('first');const sending=h.sendChat();const first=lastCommand(socket,'message.send');
    h.setChatDraft('newer draft');
    const timeout=[...h.timers.values()].find(t=>t.ms===12000);timeout.fn();await sending;
    assert.equal(h.getSnapshot().draft,'newer draft');assert.equal(h.getSnapshot().messages[0].delivery,'failed');
    const retry=h.retryChatMessage(h.getSnapshot().messages[0].id);const again=lastCommand(socket,'message.send');
    assert.equal(again.request_id,first.request_id);acknowledge(socket,again);await retry;
    assert.equal(h.getSnapshot().messages.length,1);assert.equal(h.getSnapshot().messages[0].delivery,'sent');
    assert.ok(h.calls.every(c=>c.method==='GET'));
  }finally{h.cleanup();}
});
test('disconnected sends preserve the draft and never fall back to HTTP',async()=>{
  const h=harness();try{
    const socket=h.sockets[0];socket.open();await flush();await h.openChat('ab');socket.close();
    h.setChatDraft('keep me');const before=h.calls.length;await h.sendChat();
    assert.equal(h.getSnapshot().draft,'keep me');assert.equal(h.calls.length,before);
    assert.equal(h.getSnapshot().wsStatus,'reconnecting');
    const reconnect=[...h.timers.values()].find(t=>t.ms<2000);reconnect.fn();
    const next=h.sockets[1];next.open();await flush();
    assert.equal(h.calls.length,before+4); // one recovery inbox snapshot and open-thread history
    socket.onclose?.();assert.equal(h.getSnapshot().wsStatus,'connected');
  }finally{h.cleanup();}
});
test('notification labels identify the actor rather than the signed-in sender of an outgoing notice',()=>{
  const interests=[{id:'a:b',sender_id:'a',recipient_id:'b',sender_profile:{display_name:'Me'},recipient_profile:{display_name:'Bee'}}];
  assert.equal(ui.notificationCopy({id:'n',kind:'accepted',actor_id:'b',interest_id:'a:b',created_at:''},[],interests),'You and Bee are connected. You can chat now.');
  assert.equal(ui.notificationKind({id:'n',kind:'accepted',conversation_id:'a:b',created_at:''}),'accepted');
});

test('native clients without browser crypto generate valid unique IDs from the authenticated connection nonce',async()=>{
  const h=harness(true);try{
    const socket=h.sockets[0];socket.open();await flush();await h.openChat('ab');
    h.setChatDraft('native one');const first=h.sendChat();const one=lastCommand(socket,'message.send');
    assert.match(one.request_id,/^[a-f0-9]{8}-[a-f0-9]{4}-4[a-f0-9]{3}-[89ab][a-f0-9]{3}-[a-f0-9]{12}$/);
    acknowledge(socket,one);await first;
    h.setChatDraft('native two');const second=h.sendChat();const two=lastCommand(socket,'message.send');
    assert.notEqual(one.request_id,two.request_id);acknowledge(socket,two,'native-2');await second;
  }finally{h.cleanup();}
});

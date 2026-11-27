// Run a native release outside the checkout against a loopback provider.
import assert from 'node:assert/strict'
import {spawn,execFileSync} from 'node:child_process'
import {once} from 'node:events'
import {createServer} from 'node:http'
import {mkdtemp,readFile,mkdir,writeFile,chmod,rm,readdir} from 'node:fs/promises'
import os from 'node:os'
import path from 'node:path'
const root=process.cwd(),archive=path.resolve(process.argv[2]||`release/nekostream-${process.platform}-${process.arch}.tar.gz`)
const temp=await mkdtemp(path.join(os.tmpdir(),'nekostream-installed-'))
let server
const evidence={platform:process.platform,arch:process.arch,outsideCheckout:true,tests:[]}
async function run(binary,args,env){const child=spawn(binary,args,{cwd:temp,env,stdio:['ignore','pipe','pipe']});let stdout='',stderr='';child.stdout.on('data',v=>{stdout+=v});child.stderr.on('data',v=>{stderr+=v});const [code]=await once(child,'exit');return{code,stdout,stderr}}
try{
 execFileSync(process.platform==='win32'?'tar.exe':'tar',['-xf',archive,'-C',temp]);
 const directory=path.join(temp,(await readdir(temp))[0]),binary=path.join(directory,process.platform==='win32'?'nekostream.exe':'nekostream'),data=path.join(temp,'data');
 const env={...process.env,PATH:process.platform==='win32'?process.env.SystemRoot+'\\System32':'/usr/bin:/bin'};
 for(const name of ['NEKOSTREAM_PLAYER_DIR','NEKOSTREAM_DATA_DIR','NEKOSTREAM_ELECTRON_PATH','NEKOSTREAM_RUST_BINARY'])delete env[name];
 const invoke=async(args)=>{const result=await run(binary,[...args,'--json','--data-dir',data],env);assert.equal(result.code,0,result.stderr);return JSON.parse(result.stdout).data};
 const doctor=await invoke(['doctor']);assert.equal(doctor.engine,'rust');assert.equal(path.resolve(doctor.playerDir),path.join(directory,'player'));evidence.tests.push('native doctor discovers packaged player');
 const names=await readdir(directory);assert(!names.includes('dist'));assert(!names.includes('bin'));evidence.tests.push('no dist/Node CLI packaged');
 await invoke(['settings','set','discordRpcEnabled','false']);await invoke(['settings','set','autoPlayNext','false']);
 server=createServer((request,response)=>{
  let body='';request.on('data',chunk=>{body+=chunk});request.on('end',()=>{
   let html;
   if(request.url==='/ajax/player'){html=body.includes('backup=1')?JSON.stringify({success:true,html:"<a data-href='hash' data-play='iframe'>HDX</a>"}):JSON.stringify({link:'https://abyss.to/fixture'})}
   else if(request.url.includes('xem-phim'))html="<div class='list-episode'><a class='episode-link' data-id='101' href='/phim/fixture-a1/tap-001-101.html' title='Tập1'>1</a></div>";
   else if(request.url==='/phim/fixture-a1/')html="<h1 class='Title'>Packaged Anime</h1><div class='TPost'><div class='Description'>Package fixture description.</div></div>";
   else html="<article class='TPostMv'><a href='/phim/fixture-a1/'><img src='/poster.jpg' alt='Packaged Anime'></a><h2>Packaged Anime</h2></article>";
   response.writeHead(200,{'Content-Type':request.url==='/ajax/player'?'application/json':'text/html'});response.end(html)
  })
 });server.listen(0,'127.0.0.1');await once(server,'listening');const base=`http://127.0.0.1:${server.address().port}`;
 const cards=await invoke(['search','packaged','--base-url',base]);assert.equal(cards[0].id,'fixture-a1');evidence.tests.push('native search parses loopback provider without Node');
 const resolved=await invoke(['resolve','101','--server','HDX','--base-url',base]);assert.equal(resolved.type,'iframe');evidence.tests.push('native resolve retains iframe');
 if(process.platform!=='win32'){
  const runtime=path.join(temp,'external runtime with spaces'),capture=path.join(temp,'context-capture.json');
  await writeFile(runtime,`#!/usr/bin/python3\nimport os,json,base64\np=os.environ['NEKOSTREAM_CLI_CONTEXT_FILE']\ns=json.loads(base64.b64decode(os.environ['NEKOSTREAM_CLI_STREAM']))\nwith open(p) as f:c=json.load(f)\nwith open(os.environ['NEKOSTREAM_TEST_CAPTURE'],'w') as f:json.dump({'type':s['type'],'contextPath':p,'version':c['version']},f)\n`);await chmod(runtime,0o700);
  env.NEKOSTREAM_ELECTRON_PATH=runtime;env.NEKOSTREAM_TEST_CAPTURE=capture;
  assert.equal((await invoke(['watch','fixture-a1','--episode','1','--server','HDX','--base-url',base])).played,true);
  const captured=JSON.parse(await readFile(capture));assert.equal(captured.type,'iframe');assert.equal(captured.version,1);
  await assert.rejects(readFile(captured.contextPath));assert.equal((await invoke(['history','list']))[0].episodeId,'101');evidence.tests.push('packaged assets validate; private snapshot cleaned; successful external child records history');
 }
 evidence.passed=true;
}finally{if(server)await new Promise(resolve=>server.close(resolve));await mkdir(path.join(root,'rust/research'),{recursive:true});await writeFile(path.join(root,'rust/research/native-package-smoke.json'),JSON.stringify(evidence,null,2)+'\n');await rm(temp,{recursive:true,force:true,maxRetries:5,retryDelay:200})}
console.log(JSON.stringify(evidence,null,2))

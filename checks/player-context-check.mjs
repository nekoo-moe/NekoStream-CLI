import assert from 'node:assert/strict'
import { createRequire } from 'node:module'
import { mkdtempSync,writeFileSync,rmSync,readFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
const require=createRequire(import.meta.url)
const {readPlayerSessions}=require('../player-context.cjs')
const {rewritePlaylist}=require('../player-proxy.cjs')
const policy=await import('../player-policy.ts')
const dir=mkdtempSync(join(tmpdir(),'nekostream-context-test-'))
try{
 const path=join(dir,'context.json')
 assert.deepEqual(readPlayerSessions(undefined),[])
 writeFileSync(path,JSON.stringify({version:1,sessions:[{cookies:[{name:'synthetic',value:'not-real'}]},null,{cookies:4}]}),{mode:0o600})
 assert.equal(readPlayerSessions(path).length,1)
 writeFileSync(path,JSON.stringify({version:2,sessions:[]}))
 assert.throws(()=>readPlayerSessions(path),/Unsupported player context/)
 writeFileSync(path,'!'.repeat(1024*1024+1))
 assert.throws(()=>readPlayerSessions(path),/Invalid player context/)
 assert.doesNotMatch(readFileSync('player-main.js','utf8'),/require\(['"]\.\/dist\//)
 const playlist='#EXTM3U\n#EXT-X-KEY:METHOD=AES-128,URI="keys/k"\n#EXTINF:1,\nsegment.ts\n'
 const rewritten=rewritePlaylist(playlist,'https://storage.googleapiscdn.com/hls/index.m3u8','https://animevietsub.site/',policy.parseMediaProxyUrl)
 assert.ok(rewritten.includes('nekostream-media://proxy?'))
 assert.ok(rewritten.includes('URI="nekostream-media://proxy?'))
 assert.throws(()=>rewritePlaylist('#EXTM3U\nhttps://untrusted.example/segment.ts','https://storage.googleapiscdn.com/index.m3u8','',policy.parseMediaProxyUrl),/disallowed/)
 console.log('player-context-check: private versioned handoff and standalone policy imports pass')
}finally{rmSync(dir,{recursive:true,force:true})}

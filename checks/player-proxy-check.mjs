import assert from 'node:assert/strict'
import { createRequire } from 'node:module'
import { parseMediaProxyUrl } from '../player/policy.ts'
const {installMediaProxy,proxyUrl,unwrapPngTransportStream}=createRequire(import.meta.url)('../player-proxy.cjs')
// A long PNG prefix reproduces FE's layout without retaining provider media.
const imageChunk=Buffer.alloc(1212)
imageChunk.writeUInt32BE(1200,0)
imageChunk.write('IDAT',4)
imageChunk.write('IEND',100) // Embedded marker must not replace chunk parsing.
const png=Buffer.concat([Buffer.from([137,80,78,71,13,10,26,10]),imageChunk,Buffer.from([0,0,0,0,73,69,78,68,0,0,0,0])])
const packets=Buffer.alloc(188*6)
for(let offset=0;offset<packets.length;offset+=188)packets.set([0x47,0x40,0,0x10],offset)
const wrapped=Buffer.concat([png,packets])
assert.deepEqual(unwrapPngTransportStream(wrapped),packets)
assert.equal(unwrapPngTransportStream(packets),null)
assert.equal(unwrapPngTransportStream(png),null)
assert.equal(unwrapPngTransportStream(wrapped.subarray(0,-1)),null)
assert.equal(unwrapPngTransportStream(Buffer.concat([png,packets.subarray(0,188*4)])),null)
const brokenSync=Buffer.from(wrapped);brokenSync[png.length+188*3]=0
assert.equal(unwrapPngTransportStream(brokenSync),null)
const brokenChunk=Buffer.from(wrapped);brokenChunk.writeUInt32BE(0xffffffff,8)
assert.equal(unwrapPngTransportStream(brokenChunk),null)
let handler
const calls=[]
let mode='range'
let cancelled=false
const target={protocol:{handle:(scheme,fn)=>{assert.equal(scheme,'nekostream-media');handler=fn}},fetch:async(url,init)=>{
 calls.push({url,init})
 if(mode==='png-image')return new Response(png,{headers:{'Content-Type':'image/png'}})
 if(mode==='png-ts')return new Response(wrapped,{headers:{'Content-Type':'image/png','Content-Length':String(wrapped.length),'Content-Encoding':'identity','Content-Range':`bytes 0-${wrapped.length-1}/${wrapped.length}`,'Accept-Ranges':'bytes','ETag':'wrapped'}})
 if(mode==='range')return new Response(new Uint8Array([1,2,3]),{status:206,headers:{'Content-Range':'bytes 0-2/100','Content-Type':'video/mp4'}})
 if(mode==='redirect')return new Response(new ReadableStream({cancel(){cancelled=true}}),{status:302,headers:{location:'https://untrusted.example/stolen'}})
 if(mode==='relative-redirect'&&!url.endsWith('/redirected/index.m3u8'))return new Response(null,{status:307,headers:{location:'redirected/index.m3u8'}})
 if(typeof mode==='number')return new Response(null,{status:mode,headers:{'Content-Type':'application/vnd.apple.mpegurl'}})
 if(mode==='network-error')throw new Error('offline')
 return new Response('#EXTM3U\n#EXT-X-KEY:METHOD=AES-128,URI="key.bin"\nsegment.ts\n',{headers:{'Content-Type':'application/vnd.apple.mpegurl','Content-Length':'1','ETag':'stale'}})
}}
installMediaProxy(target,parseMediaProxyUrl,{Origin:'https://animevietsub.site',Referer:'https://animevietsub.site/'})
const source=proxyUrl('https://storage.googleapiscdn.com/video.mp4','https://animevietsub.site/phim/test/')
let response=await handler(new Request(source,{headers:{Range:'bytes=0-2'}}))
assert.equal(response.status,206)
assert.equal(response.headers.get('Content-Range'),'bytes 0-2/100')
assert.equal(calls[0].init.headers.get('Range'),'bytes=0-2')
assert.equal(calls[0].init.headers.get('Referer'),'https://animevietsub.site/phim/test/')
assert.equal(calls[0].init.referrer,'https://animevietsub.site/phim/test/')
assert.equal(calls[0].init.referrerPolicy,'unsafe-url')
assert.deepEqual(new Uint8Array(await response.arrayBuffer()),new Uint8Array([1,2,3]))
mode='playlist'
response=await handler(new Request(proxyUrl('https://storage.googleapiscdn.com/index.m3u8','https://animevietsub.site/')))
assert.equal(response.headers.has('Content-Length'),false)
assert.equal(response.headers.has('ETag'),false)
assert.match(await response.text(),/URI="nekostream-media:\/\/proxy/)
mode='redirect'
response=await handler(new Request(source))
assert.equal(response.status,502)
assert.equal(calls.at(-1).url,'https://storage.googleapiscdn.com/video.mp4')
assert.equal((await handler(new Request(source,{method:'POST'}))).status,405)
assert.equal(cancelled,true)
mode='relative-redirect'
response=await handler(new Request(proxyUrl('https://storage.googleapiscdn.com/index.m3u8','https://animevietsub.site/')))
assert.equal(response.status,200)
assert.equal(calls.at(-1).url,'https://storage.googleapiscdn.com/redirected/index.m3u8')
assert.match(await response.text(),/url=https%3A%2F%2Fstorage.googleapiscdn.com%2Fredirected%2Fsegment.ts/)
for(const status of [204,205,304]){
 mode=status
 response=await handler(new Request(proxyUrl('https://storage.googleapiscdn.com/index.m3u8','https://animevietsub.site/')))
 assert.equal(response.status,status)
 assert.equal(response.body,null)
}
mode='range'
response=await handler(new Request(source,{method:'HEAD'}))
assert.equal(response.status,206)
assert.equal(response.body,null)
assert.equal(response.headers.get('Content-Range'),'bytes 0-2/100')
assert.equal(calls.at(-1).init.method,'HEAD')
response=await handler(new Request('nekostream-media://proxy?url=file:///etc/passwd',{method:'HEAD'}))
assert.equal(response.status,400)
assert.equal(response.body,null)
mode='network-error'
response=await handler(new Request(source,{method:'HEAD'}))
assert.equal(response.status,502)
assert.equal(response.body,null)
mode='png-ts'
for(let cdn=1;cdn<=7;cdn++){
 response=await handler(new Request(proxyUrl(`https://cdn${cdn}.nonprofitimgs.asia/fixture.png`,'https://anime47.best/')))
 assert.equal(response.status,200)
 assert.equal(response.headers.get('Content-Type'),'video/mp2t')
 for(const header of ['Content-Length','Content-Encoding','Content-Range','Accept-Ranges','ETag'])assert.equal(response.headers.has(header),false)
 assert.deepEqual(Buffer.from(await response.arrayBuffer()),packets)
}
response=await handler(new Request(proxyUrl('https://pl.vlogphim.net/fixture.png','https://anime47.best/')))
assert.equal(response.headers.get('Content-Type'),'image/png')
assert.deepEqual(Buffer.from(await response.arrayBuffer()),wrapped)
response=await handler(new Request(proxyUrl('https://cdn1.nonprofitimgs.asia/fixture.png','https://anime47.best/'),{headers:{Range:'bytes=0-100'}}))
assert.equal(response.headers.get('Content-Type'),'image/png')
assert.deepEqual(Buffer.from(await response.arrayBuffer()),wrapped)
response=await handler(new Request(proxyUrl('https://cdn1.nonprofitimgs.asia/fixture.png','https://anime47.best/'),{method:'HEAD'}))
assert.equal(response.body,null)
assert.equal(response.headers.get('Content-Type'),'image/png')
mode='png-image'
response=await handler(new Request(proxyUrl('https://cdn1.nonprofitimgs.asia/ordinary.png','https://anime47.best/')))
assert.equal(response.headers.get('Content-Type'),'image/png')
assert.deepEqual(Buffer.from(await response.arrayBuffer()),png)
console.log('player-proxy-check: referrer policy, validated FE PNG/TS, unchanged other media/Range/HEAD, HLS rewrite, redirects and no-body statuses pass')

// Same committed HTML, same canonical JSON result boundary, both implementations.
import {readFileSync,writeFileSync} from 'node:fs'
import {performance} from 'node:perf_hooks'
import {createRequire} from 'node:module'
import {parseAvs as original} from '../reference/avs-parsers.ts'
const require=createRequire(import.meta.url)
const native=require('./index.cjs').parseAvs
const result={boundary:'HTML string -> canonical JSON string; native bridge included',network:false,rows:[]}
for(const [kind,fixture] of [['cards','home-latest'],['detail','detail'],['episodes','episodes']]) {
 const html=readFileSync(new URL(`../../checks/fixtures/animevietsub/${fixture}.html`,import.meta.url),'utf8')
 const args=[kind,html,'fixture-anime','https://animevietsub.news',1700000000000]
 if(original(...args)!==native(...args))throw Error('Parity failure '+kind)
 const rows={kind,bytes:Buffer.byteLength(html),iterations:50}
 for(const [name,fn] of [['typescript',original],['rust',native]]) {
  for(let i=0;i<5;i++)fn(...args)
  const times=[]
  for(let i=0;i<50;i++){const t=performance.now();fn(...args);times.push(performance.now()-t)}
  times.sort((a,b)=>a-b);rows[name]={p50Ms:times[25],p95Ms:times[47]}
 }
 rows.p50Speedup=rows.typescript.p50Ms/rows.rust.p50Ms
 result.rows.push(rows)
}
writeFileSync(new URL('./parser-benchmark.json',import.meta.url),JSON.stringify(result,null,2)+'\n')
console.log(JSON.stringify(result,null,2))

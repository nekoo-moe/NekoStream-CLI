/** Package a native CLI plus retained iframe runtime; never publish or install. */
import { execFileSync } from 'node:child_process'
import { cpSync,existsSync,mkdirSync,readFileSync,writeFileSync,rmSync } from 'node:fs'
import { createHash } from 'node:crypto'
import { basename,join,resolve } from 'node:path'
const target=process.env.NEKOSTREAM_PACKAGE_TARGET || `${process.platform}-${process.arch}`
const binary=process.env.NEKOSTREAM_RUST_BINARY || `rust/app/target/release/nekostream${process.platform==='win32'?'.exe':''}`
if(!existsSync(binary)) throw new Error(`Missing Rust binary ${binary}. Run npm run build:rust first.`)
if(!existsSync('player-runtime/player-policy.cjs')) throw new Error('Run npm run build to compile standalone iframe player policy.')
const out=resolve('release',`nekostream-${target}`)
rmSync(out,{recursive:true,force:true})
mkdirSync(join(out,'player','node_modules'),{recursive:true})
cpSync(binary,join(out,process.platform==='win32'?'nekostream.exe':'nekostream'))
for(const file of ['player-main.js','player-context.cjs','player-proxy.cjs','player.html','webview-preload.js','isolate.js','isolate.css','player-runtime']) cpSync(file,join(out,'player',file),{recursive:true})
for(const dependency of ['artplayer','hls.js','eruda']) cpSync(join('node_modules',dependency),join(out,'player','node_modules',dependency),{recursive:true})
writeFileSync(join(out,'README.txt'),`NekoStream CLI ${JSON.parse(readFileSync('package.json')).version}\n\nRun ./nekostream help (Windows: nekostream.exe help).\nHDX/DU use iframe in the bundled player.\nInstall the external Electron runtime with: nekostream runtime install\nScraping browser: set NEKOSTREAM_CHROMIUM or install Chrome/Chromium.\nPlayer discovery: ./player next to executable; NEKOSTREAM_PLAYER_DIR overrides.\nNo Node CLI/npm runtime or local website is required.\nData remains in ~/.nekostream-cli/.\n`)
const archive=`${out}.${process.platform==='win32'?'zip':'tar.gz'}`
if(process.platform==='win32') execFileSync('tar.exe',['-a','-cf',archive,'-C',resolve('release'),basename(out)],{stdio:'inherit'})
else execFileSync('tar',['-czf',archive,'-C',resolve('release'),basename(out)],{stdio:'inherit'})
writeFileSync(`${archive}.sha256`,`${createHash('sha256').update(readFileSync(archive)).digest('hex')}  ${basename(archive)}\n`)
console.log(JSON.stringify({directory:out,archive,checksum:`${archive}.sha256`}))

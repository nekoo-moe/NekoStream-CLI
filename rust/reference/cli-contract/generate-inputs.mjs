import { writeFileSync } from 'node:fs'
const inputs=[]
const add=(value)=>inputs.push({fn:'legacy_cli_contract',args:[typeof value==='string'?value:JSON.stringify(value)]})
for (const args of [[],['--help'],['-h'],['help'],['--version'],['-v'],['unknown'],['--desktop'],['--web'],['--app'],['desktop'],['web'],['😺'],['Tiếng Việt'],[''],['one\ntwo'],['--help','--version'],['unknown','-v'],['unknown','--help'],['--version','--help'],['--help','unknown'],['--'],['--','--version'],['--help','--help'],['-h','-v'],['--VERSION'],['-V'],['--help=true'],['help','other'],['help','--version'],['a\0b'],['--help','a\0b']]) add(args)
for (const value of ['bad-json','null','{}','[1]','[null]','[true]','["--help",4]']) add(value)
writeFileSync(new URL('./inputs.jsonl',import.meta.url),inputs.map(JSON.stringify).join('\n')+'\n')

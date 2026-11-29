import { writeFileSync } from 'node:fs'
import crypto from 'node:crypto'
import { storageCodec } from './index.ts'
const inputs = []
const add = value => inputs.push({ fn: 'storageCodec', args: [typeof value === 'string' ? value : JSON.stringify(value)] })
const identities = [['synthetic-host', 'synthetic-user'], ['máy-tính', 'người-dùng'], ['HOST', 'user name']]
for (const [hostname, username] of identities) {
  for (const value of ['', 'session', '{"provider":"animevietsub","cookies":[]}', 'Tiếng Việt 日本語 😺', 'line\nnewline\ttab\u0000zero']) {
    const iv = '000102030405060708090a0b'
    const request = { operation: 'encrypt', value, hostname, username, iv }
    add(request)
    const encoded = JSON.parse(storageCodec(JSON.stringify(request))).value
    add({ operation: 'decrypt', value: encoded, hostname, username })
    add({ operation: 'decrypt', value: encoded, hostname: hostname + '-wrong', username })
    add({ operation: 'decrypt', value: encoded.replace(/gcm1:(.):/, 'gcm1:ff:'), hostname, username })
    const key = crypto.createHash('sha256').update(`nekostream-cli:${hostname}:${username}:auth-v1`).digest()
    const legacyIv = Buffer.from('000102030405060708090a0b0c0d0e0f', 'hex')
    const cipher = crypto.createCipheriv('aes-256-cbc', key, legacyIv)
    const legacy = legacyIv.toString('hex') + ':' + Buffer.concat([cipher.update(value, 'utf8'), cipher.final()]).toString('base64')
    add({ operation: 'decrypt', value: legacy, hostname, username })
  }
}
for (const value of ['plain:aGVsbG8=', '', 'bad', 'gcm1:', 'gcm1:00:00:AA==', '00000000000000000000000000000000:AA==', 'gcm1:000102030405060708090a0b:00000000000000000000000000000000:AAAA', 'gcm1:gggggggggggggggggggggggg:gggggggggggggggggggggggggggggggg:AAAA']) add({ operation: 'decrypt', value, hostname: 'host', username: 'user' })
for (const value of ['not-json', '[]', 'null', '{}', '{"hostname":"h"}', '{"hostname":"h","username":"u","operation":"other"}', '{"hostname":"h","username":"u","operation":"encrypt","value":"v","iv":"bad"}']) add(value)
writeFileSync(new URL('./inputs.jsonl', import.meta.url), inputs.map(x => JSON.stringify(x)).join('\n') + '\n')
console.log(`Generated ${inputs.length} synthetic codec calls`)

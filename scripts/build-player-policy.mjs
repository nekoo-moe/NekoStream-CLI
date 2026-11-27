// Compile-time copy of the policy modules only. The iframe runtime must work
// without the TypeScript CLI's dist/ tree or its encrypted storage module.
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs'

mkdirSync('player-runtime', { recursive: true })
writeFileSync('player-runtime/player-policy.cjs', readFileSync('dist/policy.js', 'utf8')
  .replace('require("./adblock-policy")', 'require("./adblock-policy.cjs")'))
writeFileSync('player-runtime/adblock-policy.cjs', readFileSync('dist/adblock-policy.js'))

// Compile-time copy of the policy modules only. The iframe runtime must work
// without the TypeScript CLI's dist/ tree or its encrypted storage module.
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs'

mkdirSync('player-runtime', { recursive: true })
writeFileSync('player-runtime/player-policy.cjs', readFileSync('dist/player-policy.js', 'utf8')
  .replace('require("./scrapers/adblock-policy")', 'require("./adblock-policy.cjs")'))
writeFileSync('player-runtime/adblock-policy.cjs', readFileSync('dist/scrapers/adblock-policy.js'))

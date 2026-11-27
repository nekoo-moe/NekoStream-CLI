// Versioned Rust/TypeScript CLI -> iframe player session handoff. No storage or
// crypto dependency: the CLI owns decryption, the player owns host validation.
const fs = require('node:fs')

function readPlayerSessions(contextFile) {
  if (!contextFile) return []
  const stat = fs.statSync(contextFile)
  if (!stat.isFile() || stat.size > 1024 * 1024) throw new Error('Invalid player context file')
  const context = JSON.parse(fs.readFileSync(contextFile, 'utf8'))
  if (context.version !== 1 || !Array.isArray(context.sessions)) {
    throw new Error('Unsupported player context version')
  }
  return context.sessions.filter((entry) => entry && Array.isArray(entry.cookies))
}

module.exports = { readPlayerSessions }

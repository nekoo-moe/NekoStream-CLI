/**
 * Offline tests for storage, encryption, and downgrade prevention.
 *
 * Exercises the security properties highlighted in CODE_ASSESSMENT.md:
 * - Encryption produces AES-256-GCM records prefixed with `gcm1:`
 * - Tampering with ciphertext or auth tag fails closed (returns null)
 * - The legacy `plain:` escape hatch is strictly rejected
 * - Storage operations (settings, history, auth session) work as expected
 */

import assert from 'node:assert/strict'
import fs from 'node:fs'
import os from 'node:os'
import path from 'node:path'

// Point HOME / USERPROFILE to a temp directory before importing storage
const TEMP_HOME = fs.mkdtempSync(path.join(os.tmpdir(), 'nekostream-storage-check-'))
process.env.HOME = TEMP_HOME
process.env.USERPROFILE = TEMP_HOME

const {
  GCM_PREFIX,
  encryptPayload,
  decryptPayload,
  ensureDataDir,
  loadSettings,
  saveSettings,
  loadHistory,
  saveHistoryEntry,
  clearHistory,
  loadAuthSession,
  saveAuthSession,
  clearAuthSession,
  clearAuthSessionCache,
} = await import('../storage')

// ── Encryption / Downgrade Prevention ────────────────────────────────────────

function testCrypto(): void {
  const sample = JSON.stringify({ token: 'secret-token-123', user: 'alice' })
  const encrypted = encryptPayload(sample)

  // Must use GCM format
  assert.ok(encrypted.startsWith(GCM_PREFIX), 'Encrypted payload must start with gcm1:')

  // Valid decryption
  const decrypted = decryptPayload(encrypted)
  assert.equal(decrypted, sample, 'Decrypted payload must match original')

  // Reject 'plain:' downgrade attack
  const fakePlain = 'plain:' + Buffer.from(sample).toString('base64')
  assert.equal(decryptPayload(fakePlain), null, 'Must reject unauthenticated plain: downgrade')

  // Reject tampered tag
  const [ivHex, tagHex, dataB64] = encrypted.slice(GCM_PREFIX.length).split(':')
  const tamperedTag = tagHex.slice(0, -2) + (tagHex.endsWith('00') ? 'ff' : '00')
  const tamperedPayload = `${GCM_PREFIX}${ivHex}:${tamperedTag}:${dataB64}`
  assert.equal(decryptPayload(tamperedPayload), null, 'Must reject tampered auth tag')
  assert.equal(
    decryptPayload(`${GCM_PREFIX}${ivHex}:${tagHex.slice(0, -2)}:${dataB64}`),
    null,
    'Must reject truncated auth tag'
  )

  // Reject tampered ciphertext
  const tamperedData = Buffer.from(dataB64, 'base64')
  tamperedData[0] ^= 0xff
  const tamperedDataPayload = `${GCM_PREFIX}${ivHex}:${tagHex}:${tamperedData.toString('base64')}`
  assert.equal(decryptPayload(tamperedDataPayload), null, 'Must reject tampered ciphertext')

  // Reject malformed payloads
  assert.equal(decryptPayload(''), null)
  assert.equal(decryptPayload('random-garbage'), null)
  assert.equal(decryptPayload(`${GCM_PREFIX}invalid`), null)

  console.log('  ok  crypto encryption, integrity, and downgrade rejection')
}

// ── Settings ─────────────────────────────────────────────────────────────────

function testSettings(): void {
  ensureDataDir()
  const initial = loadSettings()
  assert.equal(initial.defaultProvider, 'animevietsub')
  assert.equal(initial.autoPlayNext, false)

  saveSettings({ autoPlayNext: true, defaultQuality: '720p' })
  const updated = loadSettings()
  assert.equal(updated.autoPlayNext, true)
  assert.equal(updated.defaultQuality, '720p')

  console.log('  ok  settings load and save')
}

// ── History ──────────────────────────────────────────────────────────────────

function testHistory(): void {
  ensureDataDir()
  clearHistory()
  assert.deepEqual(loadHistory(), [])

  saveHistoryEntry({
    provider: 'animevietsub',
    animeId: 'one-piece',
    animeTitle: 'One Piece',
    episodeId: 'ep-1',
    episodeTitle: 'Tập 1',
  })

  let history = loadHistory()
  assert.equal(history.length, 1)
  assert.equal(history[0].animeId, 'one-piece')

  // Saving another episode of the same anime deduplicates by animeId
  saveHistoryEntry({
    provider: 'animevietsub',
    animeId: 'one-piece',
    animeTitle: 'One Piece',
    episodeId: 'ep-2',
    episodeTitle: 'Tập 2',
  })

  history = loadHistory()
  assert.equal(history.length, 1)
  assert.equal(history[0].episodeId, 'ep-2')

  clearHistory()
  assert.deepEqual(loadHistory(), [])

  console.log('  ok  history deduplication and clear')
}

// ── Auth Sessions ────────────────────────────────────────────────────────────

function testAuthSessions(): void {
  ensureDataDir()
  clearAuthSessionCache()

  const sessionData = {
    provider: 'animevietsub' as const,
    cookies: [
      {
        name: 'session_id',
        value: 'abc123xyz',
        domain: '.animevietsub.sale',
        path: '/',
        secure: true,
        httpOnly: true,
      },
    ],
    capturedAt: new Date().toISOString(),
    source: 'interactive-login' as const,
    authConfirmed: true,
    userDisplayName: 'NekoTester',
  }

  saveAuthSession('animevietsub', sessionData)

  const loaded = loadAuthSession('animevietsub')
  assert.ok(loaded !== null)
  assert.equal(loaded?.userDisplayName, 'NekoTester')
  assert.equal(loaded?.cookies.length, 1)
  assert.equal(loaded?.cookies[0].value, 'abc123xyz')

  // Clear cache and verify re-read from disk
  clearAuthSessionCache()
  const reloaded = loadAuthSession('animevietsub')
  assert.equal(reloaded?.userDisplayName, 'NekoTester')

  // Clear session
  clearAuthSession('animevietsub')
  assert.equal(loadAuthSession('animevietsub'), null)

  console.log('  ok  auth session persistence and caching')
}

testCrypto()
testSettings()
testHistory()
testAuthSessions()

// Cleanup temp home
try {
  fs.rmSync(TEMP_HOME, { recursive: true, force: true })
} catch {}

console.log('\nstorage-check: all checks passed\n')

/** Characterization boundary: run the original codec with synthetic identity/IV. */
import crypto from 'node:crypto'
import os from 'node:os'
import { decryptPayload, encryptPayload } from '../../../storage'

export function storageCodec(requestJson: string): string {
  let request: Record<string, unknown>
  try {
    const parsed = JSON.parse(requestJson)
    if (!parsed || typeof parsed !== 'object' || Array.isArray(parsed)) return JSON.stringify({ error: 'invalid_request' })
    request = parsed
  } catch {
    return JSON.stringify({ error: 'invalid_request' })
  }
  if (typeof request.hostname !== 'string' || typeof request.username !== 'string') return JSON.stringify({ error: 'invalid_identity' })
  if (request.operation !== 'encrypt' && request.operation !== 'decrypt') return JSON.stringify({ error: 'invalid_operation' })
  if (typeof request.value !== 'string') return JSON.stringify({ error: 'invalid_value' })
  const oldHostname = os.hostname
  const oldUserInfo = os.userInfo
  const oldRandomBytes = crypto.randomBytes
  os.hostname = () => request.hostname as string
  os.userInfo = (() => ({ username: request.username as string })) as typeof os.userInfo
  try {
    if (request.operation === 'encrypt') {
      if (typeof request.iv !== 'string' || !/^[a-fA-F0-9]{24}$/.test(request.iv)) return JSON.stringify({ error: 'invalid_iv' })
      const bytes = Buffer.from(request.iv, 'hex')
      crypto.randomBytes = (() => bytes) as typeof crypto.randomBytes
      return JSON.stringify({ value: encryptPayload(request.value) })
    }
    return JSON.stringify({ value: decryptPayload(request.value) })
  } catch {
    return JSON.stringify({ error: 'crypto_error' })
  } finally {
    os.hostname = oldHostname
    os.userInfo = oldUserInfo
    crypto.randomBytes = oldRandomBytes
  }
}

/**
 * NekoStream Unified Error Taxonomy
 *
 * Defines typed errors for scraping, provider outages, authentication,
 * rate limiting, and storage failures.
 */

export class ProviderUnavailableError extends Error {
  constructor(public readonly providerName: string, message?: string) {
    super(
      message ||
        `${providerName}: Máy chủ đang bảo trì hoặc gặp sự cố tạm thời. Vui lòng thử lại sau.`
    )
    this.name = 'ProviderUnavailableError'
  }

  static [Symbol.hasInstance](instance: unknown): boolean {
    return (
      instance instanceof Error &&
      (instance.name === 'ProviderUnavailableError' ||
        instance.name === 'SiteDownError' ||
        (instance as { constructor?: { name?: string } }).constructor?.name ===
          'ProviderUnavailableError' ||
        (instance as { constructor?: { name?: string } }).constructor?.name === 'SiteDownError')
    )
  }
}

/**
 * Backward-compatible alias for ProviderUnavailableError.
 * Ensures existing tests and checks using SiteDownError continue to work seamlessly.
 */
export const SiteDownError = ProviderUnavailableError
export type SiteDownError = ProviderUnavailableError

export class AuthenticationRequiredError extends Error {
  constructor(public readonly providerName: string, message?: string) {
    super(
      message ||
        `${providerName}: Yêu cầu đăng nhập tài khoản để thực hiện thao tác này.`
    )
    this.name = 'AuthenticationRequiredError'
  }

  static [Symbol.hasInstance](instance: unknown): boolean {
    return (
      instance instanceof Error &&
      (instance.name === 'AuthenticationRequiredError' ||
        (instance as { constructor?: { name?: string } }).constructor?.name ===
          'AuthenticationRequiredError')
    )
  }
}

export class RateLimitedError extends Error {
  constructor(
    public readonly providerName: string,
    public readonly retryAfterSeconds?: number,
    message?: string
  ) {
    super(
      message ||
        `${providerName}: Bị giới hạn tần suất yêu cầu (Rate limit). Vui lòng thử lại sau ${
          retryAfterSeconds ? `${retryAfterSeconds} giây` : 'chốc lát'
        }.`
    )
    this.name = 'RateLimitedError'
  }

  static [Symbol.hasInstance](instance: unknown): boolean {
    return (
      instance instanceof Error &&
      (instance.name === 'RateLimitedError' ||
        (instance as { constructor?: { name?: string } }).constructor?.name ===
          'RateLimitedError')
    )
  }
}

export class BlockedRequestError extends Error {
  constructor(
    public readonly url: string,
    public readonly statusCode?: number,
    public readonly reason?: string
  ) {
    super(
      `Yêu cầu bị chặn (${statusCode || 'Unknown'}): ${url}${
        reason ? ` - ${reason}` : ''
      }`
    )
    this.name = 'BlockedRequestError'
  }

  static [Symbol.hasInstance](instance: unknown): boolean {
    return (
      instance instanceof Error &&
      (instance.name === 'BlockedRequestError' ||
        (instance as { constructor?: { name?: string } }).constructor?.name ===
          'BlockedRequestError')
    )
  }
}

export class StreamNotFoundError extends Error {
  constructor(
    public readonly serverName?: string,
    public readonly details?: string
  ) {
    super(
      `Không tìm thấy luồng phát video${
        serverName ? ` từ máy chủ ${serverName}` : ''
      }${details ? `: ${details}` : '.'}`
    )
    this.name = 'StreamNotFoundError'
  }

  static [Symbol.hasInstance](instance: unknown): boolean {
    return (
      instance instanceof Error &&
      (instance.name === 'StreamNotFoundError' ||
        (instance as { constructor?: { name?: string } }).constructor?.name ===
          'StreamNotFoundError')
    )
  }
}

export class StorageError extends Error {
  constructor(
    public readonly path?: string,
    public readonly operation?: string,
    originalError?: unknown
  ) {
    super(
      `Lỗi lưu trữ dữ liệu (${operation || 'I/O'})${path ? ` tại ${path}` : ''}${
        originalError instanceof Error ? `: ${originalError.message}` : ''
      }`
    )
    this.name = 'StorageError'
  }

  static [Symbol.hasInstance](instance: unknown): boolean {
    return (
      instance instanceof Error &&
      (instance.name === 'StorageError' ||
        (instance as { constructor?: { name?: string } }).constructor?.name ===
          'StorageError')
    )
  }
}


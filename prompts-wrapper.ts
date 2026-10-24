import chalk from 'chalk'
import readline from 'readline'
import { glyphs, palette } from './cli/theme'
import {
  centerPad,
  contentWidth,
  padRight,
  truncate,
  visibleLength
} from './cli/text'
import { repaintScreen } from './ui'
import { isDebugModeEnabled } from './logger'

export class Separator {
  readonly separator: string
  constructor(separator = '') {
    this.separator = separator
  }
}

export type PromptChoice<T = unknown> = {
  title?: string
  value?: T
  description?: string
  separator?: string
}

export type PromptResult<Name extends string, Value> = Partial<Record<Name, Value>>

export interface SelectPromptOptions<Name extends string, Value> {
  type: 'select'
  name: Name
  message?: string
  choices: PromptChoice<Value>[]
  pageSize?: number
  allowBack?: boolean
}

export interface SearchPromptOptions<Name extends string, Value> {
  type: 'search'
  name: Name
  message?: string
  choices: PromptChoice<Value>[]
  pageSize?: number
  searchLimit?: number
  allowBack?: boolean
}

export interface GridPromptOptions<Name extends string, Value> {
  type: 'grid'
  name: Name
  message?: string
  choices: PromptChoice<Value>[]
  pageSize?: number
  columns?: number
  initial?: number
}

export interface TextPromptOptions<Name extends string> {
  type: 'text'
  name: Name
  message?: string
  initial?: string
}

export interface ConfirmPromptOptions<Name extends string> {
  type: 'confirm'
  name: Name
  message?: string
  initial?: boolean
}

export type PromptOptions<Name extends string, Value> =
  | SelectPromptOptions<Name, Value>
  | SearchPromptOptions<Name, Value>
  | GridPromptOptions<Name, Value>
  | TextPromptOptions<Name>
  | ConfirmPromptOptions<Name>

type GridChoice = {
  name: string
  value: unknown
}

const GOBACK_SENTINEL = '__GOBACK__'

function shouldOfferBack(message: string, explicitAllowBack?: boolean): boolean {
  if (explicitAllowBack !== undefined) return explicitAllowBack
  return /esc|back|quay lại|thoát/i.test(message)
}

function normalizeMessage(message: string): string {
  return message
    .replace(/\(Press Esc to go back\)/gi, '')
    .replace(/\(Esc: Thoát\)/gi, '')
    .replace(/\(Esc: quay lại\)/gi, '')
    .replace(/\(Esc để quay lại\)/gi, '')
    .replace(/\s+/g, ' ')
    .trim()
}

function normalized(value: string): string {
  return value.toLowerCase().normalize('NFD').replace(/[\u0300-\u036f]/g, '')
}

function clearPromptLines(renderedLines: number): boolean {
  if (renderedLines <= 0 || isDebugModeEnabled()) return false
  readline.moveCursor(process.stdout, 0, -renderedLines)
  readline.cursorTo(process.stdout, 0)
  readline.clearScreenDown(process.stdout)
  return true
}

interface Item<Value> {
  isSeparator: boolean
  title: string
  value?: Value
  description?: string
}

function prepareItems<Value>(
  choices: PromptChoice<Value>[],
  includeBack: boolean
): Item<Value>[] {
  const items: Item<Value>[] = []
  let hasBack = false

  for (const c of choices) {
    if (c.separator) {
      items.push({ isSeparator: true, title: c.separator })
      continue
    }
    const val = String(c.value ?? '').toLowerCase()
    const tit = String(c.title ?? '').toLowerCase()
    if (val === 'back' || val === '__back__' || tit.includes('quay lại')) {
      hasBack = true
    }
    items.push({
      isSeparator: false,
      title: c.title || String(c.value ?? ''),
      value: c.value,
      description: c.description
    })
  }

  if (includeBack && !hasBack) {
    items.push({
      isSeparator: false,
      title: 'Quay lại',
      value: GOBACK_SENTINEL as any,
      description: 'trở về màn hình trước'
    })
  }

  return items
}

function computeDynamicWidth<T>(
  items: Item<T>[],
  message: string,
  minWidth = 74,
  maxWidthCap = 104
): number {
  const termCols = process.stdout.columns || 80
  const termMax = Math.max(54, termCols - 4)

  let needed = Math.max(minWidth, visibleLength(message) + 16)

  for (const it of items) {
    if (it.isSeparator) {
      needed = Math.max(needed, visibleLength(it.title || '') + 12)
      continue
    }
    const titleLen = visibleLength(it.title || '')
    const descLen = it.description ? visibleLength(it.description) + 4 : 0
    const rowNeeded = titleLen + descLen + 12
    if (rowNeeded > needed) {
      needed = rowNeeded
    }
  }

  const cappedMax = Math.min(maxWidthCap, termMax)
  return Math.max(minWidth > termMax ? termMax : minWidth, Math.min(needed, cappedMax))
}

function boxRow(content: string, width: number, pad: string): string {
  const inner = width - 2
  let cLen = visibleLength(content)
  if (cLen > inner) {
    content = truncate(content, inner)
    cLen = visibleLength(content)
  }
  const spaces = Math.max(0, inner - cLen)
  return `${pad}${chalk.hex(palette.border)('│')}${content}${' '.repeat(spaces)}${chalk.hex(palette.border)('│')}`
}

function twoColumnRow(left: string, right: string, width: number, pad: string, highlight = false): string {
  const inner = width - 2
  let rLen = visibleLength(right)
  let lLen = visibleLength(left)

  if (lLen + rLen > inner) {
    if (rLen > 0) {
      const maxRight = Math.min(rLen, Math.floor(inner * 0.35))
      const availForLeft = inner - maxRight - 1
      if (lLen > availForLeft) {
        left = truncate(left, availForLeft)
        lLen = visibleLength(left)
      }
      const availForRight = inner - lLen - 1
      right = availForRight >= 6 ? truncate(right, availForRight) : ''
      rLen = visibleLength(right)
    } else {
      left = truncate(left, inner)
      lLen = visibleLength(left)
    }
  }

  const spaces = Math.max(0, inner - lLen - rLen)
  let interior = `${left}${' '.repeat(spaces)}${right}`
  if (highlight) {
    // Full-bleed selection bar, the way coding-agent TUIs mark the focused row.
    interior = chalk.bgHex(palette.selectionBg)(interior)
  }
  return `${pad}${chalk.hex(palette.border)('│')}${interior}${chalk.hex(palette.border)('│')}`
}

/** Dialog divider `├───┤` separating the title bar and footer from the body. */
function dividerRow(width: number, pad: string): string {
  return `${pad}${chalk.hex(palette.border)(`├${'─'.repeat(width - 2)}┤`)}`
}

/** Keybind hint segments: keys slightly brighter than their labels. */
function hintText(pairs: [string, string][]): string {
  return pairs
    .map(([key, label]) => `${chalk.hex(palette.soft)(key)} ${chalk.hex(palette.muted)(label)}`)
    .join(chalk.hex(palette.subtle)(' · '))
}

/**
 * Terminal-resize support shared by every prompt.
 *
 * Erases the drawn prompt, lets the screen repaint its static header at the
 * new width, then redraws the dialog centered. Returns the listener to remove
 * in the prompt's cleanup.
 */
function makeResizeHandler(render: () => void, getLines: () => number, resetLines: () => void): () => void {
  return () => {
    if (!process.stdout.isTTY) return
    if (getLines() > 0) clearPromptLines(getLines())
    resetLines()
    repaintScreen()
    render()
  }
}

/** In-dialog section heading: `── LABEL ─────`, caps in muted gray. */
function sectionRow(label: string, width: number, pad: string): string {
  const inner = width - 2
  const heading = label.toUpperCase()
  const lead = `  ── ${heading} `
  const dashes = Math.max(0, inner - visibleLength(lead))
  return boxRow(
    `${chalk.hex(palette.subtle)('──')} ${chalk.hex(palette.muted).bold(heading)} ${chalk.hex(
      palette.border
    )(glyphs.horizontal.repeat(dashes))}`,
    width,
    pad
  )
}

/** Footer bar inside the dialog: hints left, page indicator right. */
function footerRow(hints: string, page: string, width: number, pad: string): string {
  return twoColumnRow(`  ${hints}`, page ? `${chalk.hex(palette.subtle)(page)}  ` : '  ', width, pad)
}

function emptyRow(width: number, pad: string): string {
  return `${pad}${chalk.hex(palette.border)('│')}${' '.repeat(width - 2)}${chalk.hex(palette.border)('│')}`
}

function topRow(width: number, pad: string): string {
  return `${pad}${chalk.hex(palette.border)(`╭${'─'.repeat(width - 2)}╮`)}`
}

function bottomRow(width: number, pad: string): string {
  return `${pad}${chalk.hex(palette.border)(`╰${'─'.repeat(width - 2)}╯`)}`
}

// ── Select Card ─────────────────────────────────────────────────────────────

async function selectCard<Value>(
  options: SelectPromptOptions<any, Value>,
  signal: AbortSignal
): Promise<Value | undefined> {
  const includeBack = shouldOfferBack(options.message || '', options.allowBack)
  const items = prepareItems(options.choices || [], includeBack)
  const message = normalizeMessage(options.message || 'Chọn')
  const pageSize = options.pageSize || 12

  let query = ''
  let selected = 0
  let renderedLines = 0

  function getFilteredSelectables(): { item: Item<Value>; originalIndex: number }[] {
    const term = normalized(query.trim())
    const result: { item: Item<Value>; originalIndex: number }[] = []
    items.forEach((item, index) => {
      if (item.isSeparator) return
      if (!term) {
        result.push({ item, originalIndex: index })
        return
      }
      const haystack = normalized(`${item.title} ${item.description || ''}`)
      if (haystack.includes(term)) {
        result.push({ item, originalIndex: index })
      }
    })
    return result
  }

  return await new Promise((resolve) => {
    const cleanup = () => {
      process.stdin.off('keypress', onKeypress)
      signal.removeEventListener('abort', onAbort)
      process.stdout.off('resize', handleResize)
      process.stdout.write('\x1B[?25h')
    }

    const done = (val: Value | undefined) => {
      cleanup()
      clearPromptLines(renderedLines)
      resolve(val === (GOBACK_SENTINEL as any) ? undefined : val)
    }

    const onAbort = () => {
      cleanup()
      clearPromptLines(renderedLines)
      resolve(undefined)
    }

    const render = () => {
      clearPromptLines(renderedLines)

      const filtered = getFilteredSelectables()
      if (selected >= filtered.length) {
        selected = Math.max(0, filtered.length - 1)
      }

      const width = computeDynamicWidth(items, message, 74, 104)
      const pad = centerPad(width)
      const inner = width - 2
      const pageCount = Math.max(1, Math.ceil(filtered.length / pageSize))
      const currentPage = Math.max(0, Math.min(pageCount - 1, Math.floor(selected / pageSize)))

      const lines: string[] = []

      // Dialog frame: title bar / divider / body / divider / hint bar.
      lines.push(topRow(width, pad))
      const headerRight = query
        ? `${chalk.hex(palette.primary).bold(query)} ${chalk.hex(palette.subtle)('· esc')}  `
        : `${chalk.hex(palette.subtle)('esc')}  `
      lines.push(
        twoColumnRow(`  ${chalk.bold.hex(palette.text)(message)}`, headerRight, width, pad)
      )
      lines.push(dividerRow(width, pad))
      lines.push(emptyRow(width, pad))

      if (filtered.length === 0) {
        lines.push(boxRow(`  ${chalk.hex(palette.muted)('không tìm thấy mục nào phù hợp')}`, width, pad))
      } else {
        const pageStart = currentPage * pageSize
        const pageItems = filtered.slice(pageStart, pageStart + pageSize)

        if (!query.trim()) {
          const firstOrig = pageItems[0]?.originalIndex ?? 0
          const lastOrig = pageItems[pageItems.length - 1]?.originalIndex ?? items.length - 1

          let prevSep: Item<Value> | null = null
          for (let i = 0; i < firstOrig; i++) {
            if (items[i].isSeparator) prevSep = items[i]
          }

          if (prevSep) {
            lines.push(sectionRow(prevSep.title, width, pad))
          }

          for (let i = firstOrig; i <= lastOrig; i++) {
            const it = items[i]
            if (it.isSeparator) {
              lines.push(sectionRow(it.title, width, pad))
              continue
            }

            const itemIndexInFiltered = filtered.findIndex((f) => f.originalIndex === i)
            const isCurrent = filtered[selected]?.originalIndex === i
            const hotkey =
              itemIndexInFiltered >= 0 && itemIndexInFiltered < 9
                ? isCurrent
                  ? chalk.hex(palette.selectionMeta).bold(`${itemIndexInFiltered + 1} `)
                  : chalk.hex(palette.border)(`${itemIndexInFiltered + 1} `)
                : '  '

            const availForContent = inner - 6 - 2

            let titleText = it.title
            let descText = it.description || ''
            const titleLen = visibleLength(titleText)
            const descLen = visibleLength(descText)

            if (descLen > 0) {
              if (titleLen + descLen + 4 > availForContent) {
                if (titleLen <= availForContent - 14) {
                  descText = truncate(descText, availForContent - titleLen - 4)
                } else {
                  titleText = truncate(titleText, availForContent - 14)
                  descText = truncate(descText, 10)
                }
              }
            } else {
              if (titleLen > availForContent) {
                titleText = truncate(titleText, availForContent)
              }
            }

            const left = `  ${hotkey}${
              isCurrent
                ? chalk.hex(palette.selectionFg).bold(titleText)
                : chalk.hex(palette.soft)(titleText)
            }`
            const right = descText
              ? `${
                  isCurrent
                    ? chalk.hex(palette.selectionMeta)(descText)
                    : chalk.hex(palette.subtle)(descText)
                }  `
              : ''
            lines.push(twoColumnRow(left, right, width, pad, isCurrent))
          }
        } else {
          for (let i = 0; i < pageItems.length; i++) {
            const entry = pageItems[i]
            const isCurrent = pageStart + i === selected
            const availForContent = inner - 4 - 2

            let titleText = entry.item.title
            let descText = entry.item.description || ''
            const titleLen = visibleLength(titleText)
            const descLen = visibleLength(descText)

            if (descLen > 0) {
              if (titleLen + descLen + 4 > availForContent) {
                if (titleLen <= availForContent - 14) {
                  descText = truncate(descText, availForContent - titleLen - 4)
                } else {
                  titleText = truncate(titleText, availForContent - 14)
                  descText = truncate(descText, 10)
                }
              }
            } else {
              if (titleLen > availForContent) {
                titleText = truncate(titleText, availForContent)
              }
            }

            const left = `  ${
              isCurrent
                ? chalk.hex(palette.selectionFg).bold(titleText)
                : chalk.hex(palette.soft)(titleText)
            }`
            const right = descText
              ? `${
                  isCurrent
                    ? chalk.hex(palette.selectionMeta)(descText)
                    : chalk.hex(palette.subtle)(descText)
                }  `
              : ''
            lines.push(twoColumnRow(left, right, width, pad, isCurrent))
          }
        }
      }

      lines.push(emptyRow(width, pad))
      lines.push(dividerRow(width, pad))
      lines.push(
        footerRow(
          hintText([
            ['↑↓', 'di chuyển'],
            ['1-9', 'chọn nhanh'],
            ['enter', 'chọn'],
            ['esc', 'quay lại']
          ]),
          pageCount > 1 ? `${currentPage + 1}/${pageCount}` : '',
          width,
          pad
        )
      )
      lines.push(bottomRow(width, pad))

      process.stdout.write(`${lines.join('\n')}\n`)
      renderedLines = lines.length
    }

    const onKeypress = (_str: string, key: any) => {
      const filtered = getFilteredSelectables()

      if (!query && _str >= '1' && _str <= '9') {
        const targetIdx = Number(_str) - 1
        if (targetIdx < filtered.length) {
          selected = targetIdx
          render()
          return
        }
      }

      if (key?.name === 'escape') {
        done(undefined)
        return
      }

      if (key?.name === 'backspace') {
        if (query.length > 0) {
          query = query.slice(0, -1)
          selected = 0
          render()
        }
        return
      }

      if (key?.name === 'return' || key?.name === 'enter') {
        if (filtered[selected]) {
          done(filtered[selected].item.value)
        } else {
          done(undefined)
        }
        return
      }

      if (key?.name === 'up') {
        if (filtered.length > 0) {
          selected = (selected - 1 + filtered.length) % filtered.length
          render()
        }
        return
      }

      if (key?.name === 'down') {
        if (filtered.length > 0) {
          selected = (selected + 1) % filtered.length
          render()
        }
        return
      }

      if (key?.name === 'pageup') {
        if (filtered.length > 0) {
          selected = Math.max(0, selected - pageSize)
          render()
        }
        return
      }

      if (key?.name === 'pagedown') {
        if (filtered.length > 0) {
          selected = Math.min(filtered.length - 1, selected + pageSize)
          render()
        }
        return
      }

      if (_str && _str >= ' ' && !key?.ctrl && !key?.meta && key?.name !== 'return') {
        query += _str
        selected = 0
        render()
        return
      }
    }

    const handleResize = makeResizeHandler(render, () => renderedLines, () => {
      renderedLines = 0
    })
    signal.addEventListener('abort', onAbort)
    process.stdin.on('keypress', onKeypress)
    process.stdout.on('resize', handleResize)
    process.stdout.write('\x1B[?25l')
    render()
  })
}

// ── Search Card ─────────────────────────────────────────────────────────────

async function searchCard<Value>(
  options: SearchPromptOptions<any, Value>,
  signal: AbortSignal
): Promise<Value | undefined> {
  const includeBack = shouldOfferBack(options.message || '', options.allowBack)
  const items = prepareItems(options.choices || [], includeBack).filter((it) => !it.isSeparator)
  const message = normalizeMessage(options.message || 'Tìm kiếm')
  const pageSize = options.pageSize || 12

  let query = ''
  let selected = 0
  let renderedLines = 0

  function getFiltered(): Item<Value>[] {
    const term = normalized(query.trim())
    if (!term) return items
    return items.filter((it, index) => {
      const haystack = normalized(`${index + 1} ${it.title} ${it.description || ''}`)
      return haystack.includes(term)
    })
  }

  return await new Promise((resolve) => {
    const cleanup = () => {
      process.stdin.off('keypress', onKeypress)
      signal.removeEventListener('abort', onAbort)
      process.stdout.off('resize', handleResize)
      process.stdout.write('\x1B[?25h')
    }

    const done = (val: Value | undefined) => {
      cleanup()
      clearPromptLines(renderedLines)
      resolve(val === (GOBACK_SENTINEL as any) ? undefined : val)
    }

    const onAbort = () => {
      cleanup()
      clearPromptLines(renderedLines)
      resolve(undefined)
    }

    const render = () => {
      clearPromptLines(renderedLines)

      const filtered = getFiltered()
      if (selected >= filtered.length) {
        selected = Math.max(0, filtered.length - 1)
      }

      const width = computeDynamicWidth(items, message, 74, 104)
      const pad = centerPad(width)
      const inner = width - 2
      const pageCount = Math.max(1, Math.ceil(filtered.length / pageSize))
      const currentPage = Math.max(0, Math.min(pageCount - 1, Math.floor(selected / pageSize)))

      const lines: string[] = []
      lines.push(topRow(width, pad))
      lines.push(
        twoColumnRow(
          `  ${chalk.bold.hex(palette.text)(message)}`,
          `${chalk.hex(palette.subtle)('esc')}  `,
          width,
          pad
        )
      )
      lines.push(dividerRow(width, pad))

      // Search input line
      const searchPlaceholder = query ? '' : chalk.hex(palette.subtle)('gõ để lọc...')
      const searchLine = `  ${chalk.hex(palette.primary)(glyphs.cursor)} ${chalk.hex(palette.text)(query)}${searchPlaceholder}`
      lines.push(boxRow(searchLine, width, pad))
      lines.push(emptyRow(width, pad))

      if (filtered.length === 0) {
        lines.push(boxRow(`  ${chalk.hex(palette.muted)('không tìm thấy kết quả phù hợp')}`, width, pad))
      } else {
        const pageStart = currentPage * pageSize
        const pageItems = filtered.slice(pageStart, pageStart + pageSize)

        for (let i = 0; i < pageItems.length; i++) {
          const it = pageItems[i]
          const isCurrent = pageStart + i === selected
          const availForContent = inner - 4 - 2

          let titleText = it.title
          let descText = it.description || ''
          const titleLen = visibleLength(titleText)
          const descLen = visibleLength(descText)

          if (descLen > 0) {
            if (titleLen + descLen + 4 > availForContent) {
              if (titleLen <= availForContent - 14) {
                descText = truncate(descText, availForContent - titleLen - 4)
              } else {
                titleText = truncate(titleText, availForContent - 14)
                descText = truncate(descText, 10)
              }
            }
          } else {
            if (titleLen > availForContent) {
              titleText = truncate(titleText, availForContent)
            }
          }

          const left = `  ${
            isCurrent
              ? chalk.hex(palette.selectionFg).bold(titleText)
              : chalk.hex(palette.soft)(titleText)
          }`
          const right = descText
            ? `${
                isCurrent
                  ? chalk.hex(palette.selectionMeta)(descText)
                  : chalk.hex(palette.subtle)(descText)
              }  `
            : ''
          lines.push(twoColumnRow(left, right, width, pad, isCurrent))
        }
      }

      lines.push(emptyRow(width, pad))
      lines.push(dividerRow(width, pad))
      lines.push(
        footerRow(
          hintText([
            ['gõ', 'để lọc'],
            ['↑↓', 'di chuyển'],
            ['enter', 'chọn'],
            ['esc', 'quay lại']
          ]),
          pageCount > 1 ? `${currentPage + 1}/${pageCount}` : '',
          width,
          pad
        )
      )
      lines.push(bottomRow(width, pad))

      process.stdout.write(`${lines.join('\n')}\n`)
      renderedLines = lines.length
    }

    const onKeypress = (_str: string, key: any) => {
      const filtered = getFiltered()

      if (key?.name === 'escape') {
        done(undefined)
        return
      }

      if (key?.name === 'backspace') {
        if (query.length > 0) {
          query = query.slice(0, -1)
          selected = 0
          render()
        }
        return
      }

      if (key?.name === 'return' || key?.name === 'enter') {
        if (filtered[selected]) {
          done(filtered[selected].value)
        } else {
          done(undefined)
        }
        return
      }

      if (key?.name === 'up') {
        if (filtered.length > 0) {
          selected = (selected - 1 + filtered.length) % filtered.length
          render()
        }
        return
      }

      if (key?.name === 'down') {
        if (filtered.length > 0) {
          selected = (selected + 1) % filtered.length
          render()
        }
        return
      }

      if (key?.name === 'pageup') {
        if (filtered.length > 0) {
          selected = Math.max(0, selected - pageSize)
          render()
        }
        return
      }

      if (key?.name === 'pagedown') {
        if (filtered.length > 0) {
          selected = Math.min(filtered.length - 1, selected + pageSize)
          render()
        }
        return
      }

      if (_str && _str >= ' ' && !key?.ctrl && !key?.meta && key?.name !== 'return') {
        query += _str
        selected = 0
        render()
      }
    }

    const handleResize = makeResizeHandler(render, () => renderedLines, () => {
      renderedLines = 0
    })
    signal.addEventListener('abort', onAbort)
    process.stdin.on('keypress', onKeypress)
    process.stdout.on('resize', handleResize)
    process.stdout.write('\x1B[?25l')
    render()
  })
}

// ── Text Input Card ─────────────────────────────────────────────────────────

async function inputCard(
  options: TextPromptOptions<any>,
  signal: AbortSignal
): Promise<string | undefined> {
  const message = normalizeMessage(options.message || 'Nhập')
  let value = options.initial || ''
  let renderedLines = 0

  return await new Promise((resolve) => {
    const cleanup = () => {
      process.stdin.off('keypress', onKeypress)
      signal.removeEventListener('abort', onAbort)
      process.stdout.off('resize', handleResize)
      process.stdout.write('\x1B[?25h')
    }

    const done = (val: string | undefined) => {
      cleanup()
      clearPromptLines(renderedLines)
      resolve(val)
    }

    const onAbort = () => {
      cleanup()
      clearPromptLines(renderedLines)
      resolve(undefined)
    }

    const render = () => {
      clearPromptLines(renderedLines)

      const width = contentWidth(74, 54)
      const pad = centerPad(width)

      const lines: string[] = []
      lines.push(topRow(width, pad))
      lines.push(
        twoColumnRow(
          `  ${chalk.bold.hex(palette.text)(message)}`,
          `${chalk.hex(palette.subtle)('esc')}  `,
          width,
          pad
        )
      )
      lines.push(dividerRow(width, pad))
      lines.push(emptyRow(width, pad))

      const cursorChar = chalk.hex(palette.primary)('█')
      const inputLine = `  ${chalk.hex(palette.primary)(glyphs.cursor)} ${chalk.hex(palette.text)(value)}${cursorChar}`
      lines.push(boxRow(inputLine, width, pad))

      lines.push(emptyRow(width, pad))
      lines.push(dividerRow(width, pad))
      lines.push(
        footerRow(
          hintText([
            ['enter', 'xác nhận'],
            ['esc', 'quay lại']
          ]),
          '',
          width,
          pad
        )
      )
      lines.push(bottomRow(width, pad))

      process.stdout.write(`${lines.join('\n')}\n`)
      renderedLines = lines.length
    }

    const onKeypress = (_str: string, key: any) => {
      if (key?.name === 'escape') {
        done(undefined)
        return
      }

      if (key?.name === 'return' || key?.name === 'enter') {
        done(value)
        return
      }

      if (key?.name === 'backspace') {
        if (value.length > 0) {
          value = value.slice(0, -1)
          render()
        }
        return
      }

      if (_str && _str >= ' ' && !key?.ctrl && !key?.meta && key?.name !== 'return') {
        value += _str
        render()
      }
    }

    const handleResize = makeResizeHandler(render, () => renderedLines, () => {
      renderedLines = 0
    })
    signal.addEventListener('abort', onAbort)
    process.stdin.on('keypress', onKeypress)
    process.stdout.on('resize', handleResize)
    process.stdout.write('\x1B[?25l')
    render()
  })
}

// ── Confirm Card ────────────────────────────────────────────────────────────

async function confirmCard(
  options: ConfirmPromptOptions<any>,
  signal: AbortSignal
): Promise<boolean | undefined> {
  const message = normalizeMessage(options.message || 'Xác nhận?')
  let confirmed = options.initial ?? false
  let renderedLines = 0

  return await new Promise((resolve) => {
    const cleanup = () => {
      process.stdin.off('keypress', onKeypress)
      signal.removeEventListener('abort', onAbort)
      process.stdout.off('resize', handleResize)
      process.stdout.write('\x1B[?25h')
    }

    const done = (val: boolean | undefined) => {
      cleanup()
      clearPromptLines(renderedLines)
      resolve(val)
    }

    const onAbort = () => {
      cleanup()
      clearPromptLines(renderedLines)
      resolve(undefined)
    }

    const render = () => {
      clearPromptLines(renderedLines)

      const width = contentWidth(74, 54)
      const pad = centerPad(width)

      const lines: string[] = []
      lines.push(topRow(width, pad))
      lines.push(
        twoColumnRow(
          `  ${chalk.bold.hex(palette.text)(message)}`,
          `${chalk.hex(palette.subtle)('esc')}  `,
          width,
          pad
        )
      )
      lines.push(dividerRow(width, pad))
      lines.push(emptyRow(width, pad))

      const yesPill = confirmed
        ? `  ${chalk.hex(palette.primary).bold(`${glyphs.cursor} có`)}`
        : `    ${chalk.hex(palette.subtle)('có')}`
      const noPill = !confirmed
        ? `  ${chalk.hex(palette.primary).bold(`${glyphs.cursor} không`)}`
        : `    ${chalk.hex(palette.subtle)('không')}`

      const optLine = `  ${yesPill}      ${noPill}`
      lines.push(boxRow(optLine, width, pad))

      lines.push(emptyRow(width, pad))
      lines.push(dividerRow(width, pad))
      lines.push(
        footerRow(
          hintText([
            ['←→', 'chọn'],
            ['enter', 'xác nhận'],
            ['esc', 'quay lại']
          ]),
          '',
          width,
          pad
        )
      )
      lines.push(bottomRow(width, pad))

      process.stdout.write(`${lines.join('\n')}\n`)
      renderedLines = lines.length
    }

    const onKeypress = (_str: string, key: any) => {
      if (key?.name === 'escape') {
        done(undefined)
        return
      }

      if (key?.name === 'return' || key?.name === 'enter') {
        done(confirmed)
        return
      }

      if (key?.name === 'left' || key?.name === 'right') {
        confirmed = !confirmed
        render()
        return
      }

      if (_str?.toLowerCase() === 'y') {
        confirmed = true
        render()
        return
      }

      if (_str?.toLowerCase() === 'n') {
        confirmed = false
        render()
        return
      }
    }

    const handleResize = makeResizeHandler(render, () => renderedLines, () => {
      renderedLines = 0
    })
    signal.addEventListener('abort', onAbort)
    process.stdin.on('keypress', onKeypress)
    process.stdout.on('resize', handleResize)
    process.stdout.write('\x1B[?25l')
    render()
  })
}

// ── Select Grid ─────────────────────────────────────────────────────────────

function getGridChoices(choices: PromptChoice[]): GridChoice[] {
  return choices
    .filter((choice) => !choice.separator)
    .map((choice) => ({
      name: choice.title || String(choice.value ?? ''),
      value: choice.value
    }))
}

function gridLayout(choices: GridChoice[]) {
  const width = contentWidth(78, 56)
  const longest = choices.reduce((max, choice) => Math.max(max, visibleLength(choice.name)), 0)
  const columnWidth = Math.max(14, Math.min(24, longest + 2))
  const columns = Math.max(1, Math.min(5, Math.floor(width / (columnWidth + 3)), choices.length))
  const maxRows = Math.max(5, Math.min(10, (process.stdout.rows || 30) - 14))
  const rows = Math.max(1, Math.min(maxRows, Math.ceil(choices.length / columns)))
  const pageSize = columns * rows
  return { columnWidth, columns, rows, pageSize, width }
}

function filterGridChoices(choices: GridChoice[], query: string): GridChoice[] {
  const term = normalized(query.trim())
  if (!term) return choices

  return choices.filter((choice, index) => {
    const haystack = normalized(`${index + 1} ${choice.name} ${String((choice.value as any)?.number ?? '')}`)
    return haystack.includes(term)
  })
}

function findNumericChoice(choices: GridChoice[], query: string): GridChoice | undefined {
  const raw = query.trim()
  if (!/^\d+$/.test(raw)) return undefined
  const target = Number(raw)

  return choices.find((choice, index) => {
    const valueNumber = Number((choice.value as any)?.number)
    if (Number.isFinite(valueNumber) && valueNumber === target) return true
    if (index + 1 === target) return true
    return new RegExp(`\\b0*${target}\\b`).test(choice.name)
  })
}

async function selectGrid(options: any, signal: AbortSignal): Promise<unknown> {
  const choices = getGridChoices(options.choices || [])
  if (choices.length === 0) return undefined

  let selected = 0
  let page = 0
  let query = ''
  let renderedLines = 0
  const message = normalizeMessage(options.message || 'Chọn tập phim')

  return await new Promise((resolve) => {
    const cleanup = () => {
      process.stdin.off('keypress', onKeypress)
      signal.removeEventListener('abort', onAbort)
      process.stdout.off('resize', handleResize)
      process.stdout.write('\x1B[?25h')
    }

    const done = (value: unknown) => {
      cleanup()
      clearPromptLines(renderedLines)
      resolve(value)
    }

    const onAbort = () => {
      cleanup()
      clearPromptLines(renderedLines)
      resolve(undefined)
    }

    const render = () => {
      clearPromptLines(renderedLines)

      const filtered = filterGridChoices(choices, query)
      const { columnWidth, columns, rows, pageSize, width } = gridLayout(filtered)
      const pad = centerPad(width)
      const pageCount = Math.max(1, Math.ceil(filtered.length / pageSize))
      page = Math.max(0, Math.min(page, pageCount - 1))
      selected = Math.max(0, Math.min(selected, Math.max(0, filtered.length - 1)))
      const pageStart = page * pageSize
      const pageChoices = filtered.slice(pageStart, pageStart + pageSize)
      const selectedOnPage = selected - pageStart

      const lines: string[] = []
      lines.push(topRow(width, pad))
      lines.push(
        twoColumnRow(
          `  ${chalk.bold.hex(palette.text)(message)}`,
          `${chalk.hex(palette.subtle)('esc')}  `,
          width,
          pad
        )
      )
      lines.push(dividerRow(width, pad))

      const searchHint = query
        ? `${chalk.hex(palette.primary).bold(query)} ${chalk.hex(palette.subtle)('· gõ số tập')}`
        : chalk.hex(palette.subtle)('gõ số tập để tìm...')
      lines.push(boxRow(`  ${chalk.hex(palette.primary)(glyphs.cursor)} ${searchHint}`, width, pad))
      lines.push(emptyRow(width, pad))

      for (let row = 0; row < rows; row++) {
        const cells: string[] = []

        for (let col = 0; col < columns; col++) {
          const index = col * rows + row
          if (index >= pageChoices.length) continue

          const isCur = index === selectedOnPage
          const prefix = isCur ? chalk.hex(palette.primary)(`${glyphs.cursor} `) : '  '
          const label = truncate(pageChoices[index].name, columnWidth - 2)
          const cell = `${prefix}${isCur ? chalk.hex(palette.primary).bold(label) : chalk.hex(palette.soft)(label)}`
          cells.push(padRight(cell, columnWidth))
        }

        const rowContent = cells.join(chalk.hex(palette.border)(' │ '))
        lines.push(boxRow(`  ${rowContent}`, width, pad))
      }

      lines.push(emptyRow(width, pad))
      lines.push(dividerRow(width, pad))
      lines.push(
        footerRow(
          hintText([
            ['↑↓←→', 'di chuyển'],
            ['pgup/pgdn', 'trang'],
            ['enter', 'chọn'],
            ['esc', 'quay lại']
          ]),
          filtered.length > pageSize ? `${page + 1}/${pageCount}` : '',
          width,
          pad
        )
      )
      lines.push(bottomRow(width, pad))

      process.stdout.write(`${lines.join('\n')}\n`)
      renderedLines = lines.length
    }

    const onKeypress = (_str: string, key: any) => {
      const filtered = filterGridChoices(choices, query)
      const { rows, pageSize } = gridLayout(filtered)
      const pageCount = Math.max(1, Math.ceil(filtered.length / pageSize))

      if (key?.name === 'escape') {
        done(undefined)
        return
      }

      if (key?.name === 'backspace') {
        query = query.slice(0, -1)
        selected = 0
        page = 0
        render()
        return
      }

      if (key?.name === 'return' || key?.name === 'enter') {
        const numericChoice = findNumericChoice(choices, query)
        if (numericChoice) {
          done(numericChoice.value)
          return
        }
        if (filtered[selected]) {
          done(filtered[selected].value)
        } else {
          render()
        }
        return
      }

      if (_str && _str >= ' ' && !key?.ctrl && !key?.meta && key?.name !== 'return') {
        query += _str
        selected = 0
        page = 0
        render()
        return
      }

      if (key?.name === 'pageup') {
        page = Math.max(0, page - 1)
        selected = page * pageSize
        render()
        return
      }

      if (key?.name === 'pagedown') {
        page = Math.min(pageCount - 1, page + 1)
        selected = page * pageSize
        render()
        return
      }

      if (key?.name === 'up') selected = Math.max(0, selected - 1)
      if (key?.name === 'down') selected = Math.min(filtered.length - 1, selected + 1)
      if (key?.name === 'left') selected = Math.max(0, selected - rows)
      if (key?.name === 'right') selected = Math.min(filtered.length - 1, selected + rows)
      page = Math.floor(selected / pageSize)

      render()
    }

    const handleResize = makeResizeHandler(render, () => renderedLines, () => {
      renderedLines = 0
    })
    signal.addEventListener('abort', onAbort)
    process.stdin.on('keypress', onKeypress)
    process.stdout.on('resize', handleResize)
    process.stdout.write('\x1B[?25l')
    render()
  })
}

// ── Exported Prompts Facade ─────────────────────────────────────────────────

export default async function prompts<Name extends string, Value = any>(
  options: PromptOptions<Name, Value>
): Promise<PromptResult<Name, Value>> {
  const ac = new AbortController()

  if (process.stdin.isTTY) {
    readline.emitKeypressEvents(process.stdin)
  }

  try {
    if (options.type === 'grid') {
      const result = await selectGrid(options, ac.signal)
      return result !== undefined ? ({ [options.name]: result } as PromptResult<Name, Value>) : {}
    }

    if (options.type === 'select') {
      const result = await selectCard(options, ac.signal)
      return result !== undefined ? ({ [options.name]: result } as PromptResult<Name, Value>) : {}
    }

    if (options.type === 'search') {
      const result = await searchCard(options, ac.signal)
      return result !== undefined ? ({ [options.name]: result } as PromptResult<Name, Value>) : {}
    }

    if (options.type === 'text') {
      const result = await inputCard(options, ac.signal)
      return result !== undefined ? ({ [options.name]: result } as PromptResult<Name, Value>) : {}
    }

    if (options.type === 'confirm') {
      const result = await confirmCard(options, ac.signal)
      return result !== undefined ? ({ [options.name]: result } as PromptResult<Name, Value>) : {}
    }
  } catch (err: any) {
    if (err.name === 'ExitPromptError' || err.name === 'AbortPromptError' || err.message === 'ESC_PRESSED') {
      return {}
    }
    throw err
  }

  return {}
}

import chalk from 'chalk'
import * as fs from 'fs'
import * as path from 'path'
import { isDebugModeEnabled } from './logger'
import type { AnimeDetail } from './scrapers/base'
import { glyphs, palette, uiText } from './cli/theme'
import {
  cleanDescription,
  cleanInline,
  contentWidth,
  centerLine,
  centerPad,
  padRight,
  truncate,
  visibleLength,
  wrapText
} from './cli/text'

export type StatusItem = {
  label: string
  value?: string | number | null
}

/**
 * Repaint hook for the current static screen (logo, banner, info cards).
 *
 * Centering is computed from the terminal width at draw time, so a terminal
 * resize leaves previously printed headers misaligned until they are drawn
 * again. Interactive prompts call {@link repaintScreen} on the stdout resize
 * event; each screen registers how to redraw its static parts here.
 */
let screenRepaint: (() => void) | null = null

export function setScreenRepaint(fn: (() => void) | null): void {
  screenRepaint = fn
}

export function repaintScreen(): void {
  screenRepaint?.()
}

export function clearScreen() {
  if (isDebugModeEnabled()) return

  process.stdout.write('\x1B[2J\x1B[3J\x1B[H')
  if (process.stdin.isTTY) {
    try {
      process.stdin.setRawMode(false)
      process.stdin.setRawMode(true)
    } catch {
      // Some terminals do not expose raw mode consistently.
    }
  }
}

export function getVersion(): string {
  try {
    const isCompiled = __dirname.endsWith('dist') || __dirname.endsWith('dist\\') || __dirname.endsWith('dist/')
    const basePath = isCompiled ? path.join(__dirname, '..') : __dirname
    const pkg = JSON.parse(fs.readFileSync(path.join(basePath, 'package.json'), 'utf-8'))
    return pkg.version || 'unknown'
  } catch {
    return 'unknown'
  }
}

const LOGO_LINES = [
  '█▄  █ █▀▀▀ █  █ █▀▀█   ▄▀▀▀ ▀▀█▀▀ █▀▀█ █▀▀▀ █▀▀█ █▀▄▀█',
  '█ ▀▄█ █▀▀  █▄▀  █  █   ▀▀▀▄   █   █▀▀▄ █▀▀  █▄▄█ █ █ █',
  '▀   ▀ ▀▀▀▀ ▀  ▀ ▀▀▀▀   ▀▀▀▀   ▀   ▀  ▀ ▀▀▀▀ ▀  ▀ ▀   ▀'
]
const LOGO_WIDTH = 54
// Vertical shade fade, bright at the top: the wordmark reads as one sculpted
// block instead of three flat rows.
const LOGO_SHADES = ['#eeeeee', '#a8a8a8', '#6e6e6e']
const TAGLINE = 'stream anime, right in your terminal'

export function printLogo() {
  const pad = centerPad(LOGO_WIDTH)

  console.log('')
  LOGO_LINES.forEach((line, index) => {
    console.log(`${pad}${chalk.hex(LOGO_SHADES[index]).bold(line)}`)
  })
  console.log(`${pad}${uiText.brand(glyphs.star)} ${uiText.subtle(TAGLINE)}`)
  console.log(`${pad}${uiText.border(glyphs.horizontal.repeat(LOGO_WIDTH))}`)
  console.log('')
}

export function printStatusBadge(badgeText: string) {
  console.log(centerLine(badgeText, visibleLength(badgeText)))
  console.log('')
}

/** Minimal sign-off shared by the exit action and Ctrl+C. */
export function printGoodbye() {
  const line = `${uiText.brand(glyphs.star)} ${uiText.title('nekostream')} ${uiText.subtle(
    '— hẹn gặp lại ~ meow'
  )}`
  console.log('')
  console.log(centerLine(line, visibleLength(line)))
  console.log('')
}

function borderLine(width: number, left: string, right: string, active = false): string {
  const color = active ? uiText.activeBorder : uiText.border
  return color(`${left}${glyphs.horizontal.repeat(width - 2)}${right}`)
}

function boxedLine(content: string, width: number, active = false): string {
  const left = active ? uiText.activeBorder(glyphs.vertical) : uiText.border(glyphs.vertical)
  const right = uiText.border(glyphs.vertical)
  return `${left} ${padRight(content, width - 4)} ${right}`
}

function renderMeta(label: string, value?: string | number | null) {
  return `${uiText.label(label)} ${uiText.value(cleanInline(value))}`
}

function renderMetadataLines(items: StatusItem[], innerWidth: number): string[] {
  const divider = chalk.hex(palette.subtle)(`  ${glyphs.dot}  `)
  const pieces = items.map((item) => renderMeta(item.label, item.value))
  return wrapText(pieces.join(divider), innerWidth)
}

/** Thin labeled rule in the Claude Code style: `─ mô tả ─────`. */
function railSection(label: string, width: number): string {
  const lead = ` ${label} `
  const dashes = Math.max(1, width - visibleLength(lead) - 2)
  return `${uiText.subtle(glyphs.horizontal)}${uiText.muted(lead)}${uiText.border(
    glyphs.horizontal.repeat(dashes)
  )}`
}

function printRailHeader(anime: AnimeDetail, width: number, pad: string) {
  const rail = uiText.accent(glyphs.bar)
  console.log(pad + `${rail} ${uiText.title(truncate(anime.title, width))}`)

  if (anime.titleAlt) {
    console.log(pad + `${rail} ${uiText.muted(truncate(anime.titleAlt, width))}`)
  }
}

function animeMetadata(anime: AnimeDetail): StatusItem[] {
  const genres = anime.genres && anime.genres.length > 0 ? anime.genres.join(', ') : undefined
  return [
    { label: 'Tập', value: anime.episodeCount },
    { label: 'Năm', value: anime.year && anime.year > 1900 ? anime.year : undefined },
    { label: 'Trạng thái', value: anime.status },
    { label: 'Thể loại', value: genres }
  ]
}

export function printBanner(title?: string, subtitle?: string) {
  const heading = title ? uiText.title(title.toLowerCase()) : uiText.title('nekostream')
  const sub = subtitle ? `  ${uiText.subtle(glyphs.dot)}  ${uiText.subtitle(subtitle.toLowerCase())}` : ''
  const line = `${uiText.brand(glyphs.bar)} ${heading}${sub}`

  console.log('')
  console.log(centerLine(line, visibleLength(line)))
  console.log('')
}

export function printUpdateNotice(currentVersion: string, latestVersion: string, packageName: string) {
  const width = contentWidth(74, 54)
  const pad = centerPad(width)
  const innerWidth = width - 4
  const title = `${uiText.warning('cập nhật mới')} ${uiText.danger(currentVersion)} ${uiText.subtle('→')} ${uiText.success(latestVersion)}`
  const command = `npm i -g ${packageName}@latest`

  console.log('')
  console.log(pad + borderLine(width, glyphs.topLeft, glyphs.topRight, true))
  console.log(pad + boxedLine(`${uiText.brand('nekostream')} ${uiText.subtle(glyphs.dot)} ${title}`, width, true))
  console.log(pad + borderLine(width, glyphs.teeLeft, glyphs.teeRight))
  for (const line of wrapText('Vui lòng cập nhật CLI để tiếp tục sử dụng ứng dụng.', innerWidth)) {
    console.log(pad + boxedLine(uiText.quietValue(line), width))
  }
  console.log(pad + boxedLine(`${uiText.label('lệnh')} ${uiText.focus(command)}`, width))
  console.log(`${pad}${borderLine(width, glyphs.bottomLeft, glyphs.bottomRight)}\n`)
}

export function printStatusStrip(items: StatusItem[]) {
  const pieces = items.map((item) => renderMeta(item.label, item.value))
  const text = pieces.join(chalk.hex(palette.subtle)('  ·  '))
  console.log(centerLine(text, visibleLength(text)))
  console.log('')
}

export function drawAnimeCard(anime: AnimeDetail) {
  const width = contentWidth(74, 54)
  const pad = centerPad(width)
  const innerWidth = width - 4
  const rail = uiText.accent(glyphs.bar)
  const description = cleanDescription(anime.descriptionVi) ||
    cleanDescription(anime.description) ||
    cleanDescription(anime.descriptionEn)

  console.log('')
  printRailHeader(anime, innerWidth, pad)

  for (const line of renderMetadataLines(animeMetadata(anime), innerWidth)) {
    console.log(pad + `${rail} ${line}`)
  }

  if (description) {
    console.log(pad + rail)
    console.log(pad + `${rail} ${railSection('mô tả', innerWidth)}`)
    for (const line of wrapText(description, innerWidth).slice(0, 6)) {
      console.log(pad + `${rail} ${uiText.quietValue(line)}`)
    }
  }

  console.log('')
}

export function drawAnimeInfoCard(anime: AnimeDetail, selectedEpisode?: string) {
  const width = contentWidth(74, 54)
  const pad = centerPad(width)
  const innerWidth = width - 4
  const rail = uiText.accent(glyphs.bar)

  console.log('')
  printRailHeader(anime, innerWidth, pad)

  for (const line of renderMetadataLines(animeMetadata(anime), innerWidth)) {
    console.log(pad + `${rail} ${line}`)
  }

  if (selectedEpisode) {
    console.log(pad + rail)
    for (const line of wrapText(`${renderMeta('Đang chọn', selectedEpisode)}`, innerWidth)) {
      console.log(pad + `${rail} ${line}`)
    }
  }

  console.log('')
}

export function printHint(message: string) {
  console.log(centerLine(`${uiText.subtle(glyphs.pointer)} ${uiText.muted(message.toLowerCase())}`))
}

export function printEmpty(message: string) {
  console.log(centerLine(`${uiText.warning(glyphs.empty)} ${uiText.warning(message.toLowerCase())}`))
}

export function printSuccess(message: string) {
  console.log(centerLine(`${uiText.success(glyphs.bullet)} ${uiText.success(message.toLowerCase())}`))
}

export function printError(message: string) {
  console.log(centerLine(`${uiText.danger(glyphs.crossMark)} ${uiText.danger(message)}`))
}

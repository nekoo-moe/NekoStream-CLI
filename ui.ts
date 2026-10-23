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
  '█▀▀█ █▀▀█ █  █ █▀▀█  █▀▀█ ▀▀█▀▀ █▀▀█ █▀▀█ █▀▀█ █▀▄▀█',
  '█  █ █▀▀▀ █▄▀  █  █  ▀▀▀█   █   █▀▀▄ █▀▀▀ █▄▄█ █ █ █',
  '▀  ▀ ▀▀▀▀ ▀  ▀ ▀▀▀▀  ▀▀▀▀   ▀   ▀  ▀ ▀▀▀▀ ▀  ▀ ▀   ▀'
]
const LOGO_WIDTH = 53

export function printLogo() {
  const version = getVersion()
  const pad = centerPad(LOGO_WIDTH)

  console.log('')
  for (const line of LOGO_LINES) {
    const p1 = chalk.bold.white(line.slice(0, 20))
    const p2 = chalk.hex('#94a3b8')(line.slice(20, 36))
    const p3 = chalk.hex('#64748b')(line.slice(36))
    console.log(`${pad}${p1}${p2}${p3}`)
  }

  const verText = uiText.subtle(`v${version}`)
  console.log(centerLine(verText, visibleLength(verText)))
  console.log('')
}

export function printStatusBadge(badgeText: string) {
  console.log(centerLine(badgeText, visibleLength(badgeText)))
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

function innerRule(label: string, width: number): string {
  const text = label ? ` ${label} ` : ''
  const fill = glyphs.horizontal.repeat(Math.max(0, width - visibleLength(text)))
  return uiText.border(`${text}${fill}`)
}

function renderMeta(label: string, value?: string | number | null) {
  return `${uiText.label(label)} ${uiText.value(cleanInline(value))}`
}

function renderMetadataLines(items: StatusItem[], innerWidth: number): string[] {
  const divider = chalk.hex(palette.subtle)(`  ${glyphs.dot}  `)
  const pieces = items.map((item) => renderMeta(item.label, item.value))
  return wrapText(pieces.join(divider), innerWidth)
}

function printPanelHeader(anime: AnimeDetail, width: number, innerWidth: number, pad: string) {
  console.log(pad + boxedLine(uiText.accent(truncate(anime.title, innerWidth)), width, true))

  if (anime.titleAlt) {
    console.log(pad + boxedLine(uiText.muted(truncate(anime.titleAlt, innerWidth)), width, true))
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
  const heading = title ? uiText.title(title) : uiText.title('NekoStream')
  const sub = subtitle ? `  ${uiText.subtle('·')}  ${uiText.subtitle(subtitle)}` : ''
  const line = `${chalk.hex(palette.primary)('● ')}${heading}${sub}`

  console.log('')
  console.log(centerLine(line, visibleLength(line)))
  console.log('')
}

export function printUpdateNotice(currentVersion: string, latestVersion: string, packageName: string) {
  const width = contentWidth(74, 54)
  const pad = centerPad(width)
  const innerWidth = width - 4
  const title = `${uiText.warning('Cập nhật mới')} ${uiText.danger(currentVersion)} ${uiText.subtle('->')} ${uiText.success(latestVersion)}`
  const command = `npm i -g ${packageName}@latest`

  console.log('')
  console.log(pad + borderLine(width, glyphs.topLeft, glyphs.topRight, true))
  console.log(pad + boxedLine(`${uiText.brand('NekoStream')} ${uiText.subtle(glyphs.dot)} ${title}`, width, true))
  console.log(pad + borderLine(width, glyphs.teeLeft, glyphs.teeRight))
  for (const line of wrapText('Vui lòng cập nhật CLI để tiếp tục sử dụng ứng dụng.', innerWidth)) {
    console.log(pad + boxedLine(uiText.value(line), width))
  }
  console.log(pad + boxedLine(`${uiText.label('Lệnh')} ${uiText.focus(command)}`, width))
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
  const description = cleanDescription(anime.descriptionVi) ||
    cleanDescription(anime.description) ||
    cleanDescription(anime.descriptionEn)

  console.log(pad + borderLine(width, glyphs.topLeft, glyphs.topRight, true))
  printPanelHeader(anime, width, innerWidth, pad)
  console.log(pad + borderLine(width, glyphs.teeLeft, glyphs.teeRight))

  for (const line of renderMetadataLines(animeMetadata(anime), innerWidth)) {
    console.log(pad + boxedLine(line, width))
  }

  if (description) {
    console.log(pad + boxedLine('', width))
    console.log(pad + boxedLine(innerRule('Mô tả', innerWidth), width))
    for (const line of wrapText(description, innerWidth).slice(0, 6)) {
      console.log(pad + boxedLine(uiText.muted(line), width))
    }
  }

  console.log(`${pad}${borderLine(width, glyphs.bottomLeft, glyphs.bottomRight)}\n`)
}

export function drawAnimeInfoCard(anime: AnimeDetail, selectedEpisode?: string) {
  const width = contentWidth(74, 54)
  const pad = centerPad(width)
  const innerWidth = width - 4

  console.log(pad + borderLine(width, glyphs.topLeft, glyphs.topRight, true))
  printPanelHeader(anime, width, innerWidth, pad)
  console.log(pad + borderLine(width, glyphs.teeLeft, glyphs.teeRight))

  for (const line of renderMetadataLines(animeMetadata(anime), innerWidth)) {
    console.log(pad + boxedLine(line, width))
  }

  if (selectedEpisode) {
    console.log(pad + boxedLine('', width))
    for (const line of wrapText(`${renderMeta('Đang chọn', selectedEpisode)}`, innerWidth)) {
      console.log(pad + boxedLine(line, width))
    }
  }

  console.log(`${pad}${borderLine(width, glyphs.bottomLeft, glyphs.bottomRight)}\n`)
}

export function printHint(message: string) {
  console.log(centerLine(uiText.muted(message)))
}

export function printEmpty(message: string) {
  console.log(centerLine(uiText.warning(message)))
}

export function printSuccess(message: string) {
  console.log(centerLine(uiText.success(message)))
}

export function printError(message: string) {
  console.log(centerLine(uiText.danger(message)))
}

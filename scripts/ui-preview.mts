/**
 * Renders the CLI surfaces without a TTY and produces:
 *  - an alignment report (every boxed row must have identical visible width)
 *  - an HTML preview with real ANSI colors -> scripts/ui-preview.html
 *
 * Run: npx tsx scripts/ui-preview.mts
 */
import chalk from 'chalk'
import { visibleLength } from '../cli/text'

chalk.level = 3
process.stdout.columns = 100
process.stdout.rows = 40

// Late imports so the fake terminal size is set before any layout happens.
const { printLogo, printBanner, drawAnimeCard, drawAnimeInfoCard, printUpdateNotice, printGoodbye, printHint, printEmpty, printSuccess, printError } = await import('../ui')
const prompts = (await import('../prompts-wrapper')).default

const sleep = (ms: number) => new Promise((r) => setTimeout(r, ms))

const origWrite = process.stdout.write.bind(process.stdout)
let capturing = false
let buffer = ''
process.stdout.write = ((chunk: unknown) => {
  if (capturing && typeof chunk === 'string') buffer += chunk
  return true
}) as typeof process.stdout.write

async function snapshot(render: () => Promise<unknown> | void): Promise<string> {
  buffer = ''
  capturing = true
  const pending = render()
  await sleep(120)
  capturing = false
  const snap = buffer
  process.stdin.emit('keypress', '', { name: 'escape' })
  await pending
  return snap
}

function snapshotStatic(render: () => void): string {
  buffer = ''
  capturing = true
  render()
  capturing = false
  return buffer
}

// ── Fixtures ────────────────────────────────────────────────────────────────

const fakeAnime = {
  id: 'kimetsu',
  source: 'animevietsub',
  title: 'Kimetsu no Yaiba: Mugen Train Arc',
  titleAlt: '鬼滅之刃 无限列车篇 · Thanh Gươm Diệt Quỷ',
  genres: ['Hành động', 'Cổ đại', 'Siêu nhiên'],
  episodeCount: 12,
  year: 2021,
  status: 'Đang chiếu',
  descriptionVi:
    'Sau các sự kiện tại dinh thự Hớt Tóc, Tanjiro và đồng đội được điều động lên chuyến tàu vô tận để truy lùng con quỷ cấp cao Enmu. Đêm dài nhất của họ bắt đầu từ đây.',
}

const homeChoices = [
  { separator: 'khám phá' },
  { title: 'tìm anime', value: 'search', description: 'tìm kiếm theo tên phim' },
  { title: 'đang thịnh hành', value: 'trending', description: 'danh sách nổi bật từ provider' },
  { title: 'mới cập nhật', value: 'latest', description: 'các tập vừa được cập nhật' },
  { separator: 'tài khoản · heiznerd' },
  { title: 'hộp phim', value: 'favorites' },
  { title: 'lịch sử', value: 'history' },
  { separator: 'hệ thống' },
  { title: 'mở ứng dụng desktop', value: 'open_desktop', description: 'cửa sổ xem phim native app' },
  { title: 'mở giao diện web', value: 'open_web', description: 'xem phim trên trình duyệt' },
  { title: 'tiếp tục xem', value: 'history', description: 'lịch sử xem phim local' },
  { title: 'cài đặt hệ thống', value: 'settings', description: 'tùy chỉnh hệ thống & domain' },
  { title: 'thoát', value: 'exit' },
]

const animeChoices = [
  { title: ' 1. Kimetsu no Yaiba: Mugen Train Arc', description: 'đang chiếu' },
  { title: ' 2. Jujutsu Kaisen 2nd Season', description: 'hoàn thành' },
  { title: ' 3. Sousou no Frieren', description: '2023' },
  { title: ' 4. Vinland Saga', description: 'đang chiếu' },
].map((c) => ({ ...c, value: c.title }))

const episodeChoices = Array.from({ length: 24 }, (_, i) => ({
  title: `${i + 1}. Tập ${i + 1}`,
  value: { number: i + 1 },
}))

// ── Render phases ───────────────────────────────────────────────────────────

const phases: { name: string; frame: string }[] = []

phases.push({
  name: 'home header',
  frame:
    snapshotStatic(() => {
      printLogo()
    }) +
    snapshotStatic(() => {
      console.log(`${chalk.hex('#7fd88f')('●')} ${chalk.hex('#eeeeee').bold('animevietsub')}${chalk.hex('#484848')('  ·  ')}${chalk.hex('#b5b5b5')('heiznerd')}${chalk.hex('#484848')('  ·  ')}${chalk.hex('#5f5f5f')('v2026.4.6')}\n`)
    }),
})

phases.push({ name: 'select dialog (home)', frame: await snapshot(() => prompts({ type: 'select', name: 'action', message: 'trang chủ', choices: homeChoices })) })

phases.push({ name: 'select dialog (filtered)', frame: await snapshot(() => prompts({ type: 'select', name: 'action', message: 'trang chủ', choices: homeChoices.slice(0, 5) })) })

phases.push({
  name: 'anime card',
  frame: snapshotStatic(() => {
    printBanner('provider: animevietsub', 'đang thịnh hành')
    drawAnimeCard(fakeAnime as never)
  }),
})

phases.push({
  name: 'anime info card',
  frame: snapshotStatic(() => {
    printBanner('chọn server', fakeAnime.title)
    drawAnimeInfoCard(fakeAnime as never, 'Tập 7 — Đêm trên tàu vô tận')
  }),
})

phases.push({ name: 'search dialog', frame: await snapshot(() => prompts({ type: 'search', name: 'animeId', message: 'chọn anime (esc: quay lại)', pageSize: 8, choices: animeChoices })) })

phases.push({ name: 'episode grid', frame: await snapshot(() => prompts({ type: 'grid', name: 'episode', message: 'chọn tập phim (esc: quay lại)', choices: episodeChoices })) })

phases.push({ name: 'text input', frame: await snapshot(() => prompts({ type: 'text', name: 'keyword', message: 'nhập tên anime cần tìm (esc: quay lại)' })) })

phases.push({ name: 'confirm', frame: await snapshot(() => prompts({ type: 'confirm', name: 'confirm', message: 'bạn có chắc muốn xóa toàn bộ lịch sử?' })) })

phases.push({
  name: 'notices + update',
  frame:
    snapshotStatic(() => {
      printHint('domain animevietsub đã đổi → animevietsub.tv')
      printEmpty('không tìm thấy kết quả phù hợp')
      printSuccess('đã xóa lịch sử')
      printError('không tải được server phát')
    }) + snapshotStatic(() => printUpdateNotice('2026.4.6', '2026.5.0', 'nekostream')) + snapshotStatic(() => printGoodbye()),
})

process.stdout.write = origWrite

// ── Alignment report ────────────────────────────────────────────────────────

let misalignments = 0
// stripAnsi in cli/text does not cover private-mode sequences like ESC[?25l,
// which appear in raw frames; widen the pattern for measurement only.
const stripAll = (line: string) => line.replace(/\x1b\[[0-9;?]*[a-zA-Z]/g, '')
for (const { name, frame } of phases) {
  const widths = frame
    .split('\n')
    .filter((line) => stripAll(line).includes('│') || stripAll(line).match(/[╭╰├]/))
    .map((line) => visibleLength(stripAll(line)))
  const unique = [...new Set(widths)]
  if (unique.length > 1) {
    misalignments++
    console.error(`[MISALIGNED] ${name}: widths ${unique.join(', ')}`)
  }
}
console.error(misalignments === 0 ? '[OK] all boxed rows aligned' : `[FAIL] ${misalignments} phase(s) misaligned`)

// ── ANSI -> HTML ────────────────────────────────────────────────────────────

function ansiToHtml(input: string): string {
  const escaped = input.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;')
  let fg = ''
  let bg = ''
  let bold = false
  let html = ''
  let open = false

  const flush = () => {
    if (open) html += '</span>'
    open = false
  }
  const openSpan = () => {
    const styles: string[] = []
    if (fg) styles.push(`color:${fg}`)
    if (bg) styles.push(`background:${bg}`)
    if (bold) styles.push('font-weight:700')
    if (styles.length > 0) {
      html += `<span style="${styles.join(';')}">`
      open = true
    }
  }

  const pattern = /\x1b\[([0-9;?]*)([a-zA-Z])/g
  let last = 0
  let match: RegExpExecArray | null
  while ((match = pattern.exec(escaped)) !== null) {
    html += escaped.slice(last, match.index)
    last = match.index + match[0].length
    const [codesRaw, cmd] = [match[1], match[2]]
    if (cmd === 'm') {
      const codes = codesRaw.split(';').filter(Boolean).map(Number)
      flush()
      for (let i = 0; i < codes.length; i++) {
        const code = codes[i]
        if (code === 0) { fg = ''; bg = ''; bold = false }
        else if (code === 1) bold = true
        else if (code === 22) bold = false
        else if (code === 39) fg = ''
        else if (code === 49) bg = ''
        else if (code === 38 && codes[i + 1] === 2) {
          fg = `rgb(${codes[i + 2]},${codes[i + 3]},${codes[i + 4]})`
          i += 4
        } else if (code === 48 && codes[i + 1] === 2) {
          bg = `rgb(${codes[i + 2]},${codes[i + 3]},${codes[i + 4]})`
          i += 4
        }
      }
      openSpan()
    }
    // Non-SGR sequences (cursor moves, screen clears, cursor hide) are dropped.
  }
  html += escaped.slice(last)
  flush()
  return html
}

const sections = phases
  .map(
    (phase) => `<section><h2>${phase.name}</h2><pre>${ansiToHtml(phase.frame)}</pre></section>`
  )
  .join('\n')

const html = `<!doctype html>
<html><head><meta charset="utf-8"><title>nekostream · ui preview</title>
<style>
  body { background:#0a0a0a; color:#eeeeee; font-family:'JetBrains Mono','Cascadia Mono',Consolas,monospace; margin:0; padding:32px; }
  h1 { font-size:18px; color:#9d7cd8; margin:0 0 24px; }
  h2 { font-size:12px; color:#808080; text-transform:uppercase; letter-spacing:.08em; margin:28px 0 8px; }
  pre { background:#050505; border:1px solid #1e1e1e; border-radius:8px; padding:12px 16px; font-size:13px; line-height:1.45; overflow-x:auto; margin:0; }
  section { max-width:900px; }
</style></head>
<body><h1>✶ nekostream — ui preview (opencode-dark theme)</h1>${sections}</body></html>`

await import('fs').then((fs) => fs.writeFileSync(new URL('./ui-preview.html', import.meta.url), html, 'utf-8'))
console.error('[OK] preview written to scripts/ui-preview.html')

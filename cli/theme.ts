import chalk from 'chalk'

export const palette = {
  primary: '#38bdf8',
  accent: '#38bdf8',
  cyan: '#38bdf8',
  green: '#10b981',
  yellow: '#f59e0b',
  red: '#f43f5e',
  text: '#f8fafc',
  muted: '#64748b',
  subtle: '#475569',
  border: '#334155',
  borderActive: '#38bdf8'
}

export const uiText = {
  brand: chalk.hex(palette.primary).bold,
  title: chalk.hex(palette.text).bold,
  subtitle: chalk.hex(palette.muted),
  section: chalk.hex(palette.muted).bold,
  label: chalk.hex(palette.primary).bold,
  value: chalk.white,
  quietValue: chalk.hex(palette.text),
  muted: chalk.hex(palette.muted),
  subtle: chalk.hex(palette.subtle),
  success: chalk.hex(palette.green),
  warning: chalk.hex(palette.yellow),
  danger: chalk.hex(palette.red),
  border: chalk.hex(palette.border),
  activeBorder: chalk.hex(palette.borderActive),
  accent: chalk.hex(palette.accent),
  focus: chalk.hex(palette.cyan).bold
}

export const glyphs = {
  topLeft: '╭',
  topRight: '╮',
  bottomLeft: '╰',
  bottomRight: '╯',
  horizontal: '─',
  vertical: '│',
  teeLeft: '├',
  teeRight: '┤',
  cross: '┼',
  dot: '·',
  pointer: '›',
  bar: '▌',
  bullet: '●',
  back: '←',
  play: '▶',
  next: '↓',
  prev: '↑'
}

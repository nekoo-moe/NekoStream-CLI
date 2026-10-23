import chalk from 'chalk'

/**
 * Palette modeled on coding-agent CLIs (OpenCode's default dark theme).
 *
 * A gray monochrome scale carries the entire text hierarchy; orange is the
 * single interactive color (selection bar, active borders, focus); purple is
 * the brand accent (wordmark, rails, headings). Everything else is reserved
 * for feedback so color always encodes meaning, never decoration.
 */
export const palette = {
  // Interactive (OpenCode "interactive" hue): selection, cursor, active border.
  primary: '#fab283',
  // Brand accent (OpenCode "accent" hue): wordmark, rails, section headings.
  accent: '#9d7cd8',
  cyan: '#56b6c2',
  green: '#7fd88f',
  yellow: '#f5a742',
  red: '#e06c75',
  text: '#eeeeee',
  soft: '#b5b5b5',
  muted: '#808080',
  subtle: '#5f5f5f',
  border: '#484848',
  borderActive: '#fab283',
  selectionBg: '#fab283',
  selectionFg: '#1e1e1e',
  selectionMeta: '#6b4a26'
}

export const uiText = {
  brand: chalk.hex(palette.accent).bold,
  title: chalk.hex(palette.text).bold,
  subtitle: chalk.hex(palette.muted),
  section: chalk.hex(palette.muted).bold,
  label: chalk.hex(palette.muted).bold,
  value: chalk.hex(palette.text),
  quietValue: chalk.hex(palette.soft),
  soft: chalk.hex(palette.soft),
  muted: chalk.hex(palette.muted),
  subtle: chalk.hex(palette.subtle),
  success: chalk.hex(palette.green),
  warning: chalk.hex(palette.yellow),
  danger: chalk.hex(palette.red),
  border: chalk.hex(palette.border),
  activeBorder: chalk.hex(palette.borderActive),
  accent: chalk.hex(palette.accent),
  focus: chalk.hex(palette.primary).bold,
  /** Text painted on the orange selection bar. */
  selected: chalk.bgHex(palette.selectionBg).hex(palette.selectionFg).bold,
  /** Secondary text (descriptions, hotkeys) painted on the selection bar. */
  selectedMeta: chalk.bgHex(palette.selectionBg).hex(palette.selectionMeta)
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
  bar: '▍',
  bullet: '●',
  back: '←',
  play: '▶',
  next: '↓',
  prev: '↑',
  cursor: '❯',
  empty: '○',
  crossMark: '✗',
  star: '✶'
}

/** Spinner tuned to match the theme: braille dots spinning in warm orange. */
export const spinnerStyle = {
  interval: 80,
  frames: ['⠋', '⠙', '⠹', '⠸', '⠼', '⠴', '⠦', '⠧', '⠇', '⠏']
}

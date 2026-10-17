/** @type {import('tailwindcss').Config} */
export default {
  content: ['./index.html', './src/**/*.{vue,js,ts,jsx,tsx}'],
  theme: {
    extend: {
      colors: {
        bg: '#0f0b13',
        'bg-2': '#1a1420',
        'bg-3': '#251c2d',
        cream: '#fff1ea',
        'cream-75': '#c9b8bf',
        'cream-50': '#86747f',
        'cream-25': '#483b47',
        accent: '#ff5c93',
        rose: '#e0306f',
        orange: '#ff9a5c',
        peach: '#ffb27a',
        pink: '#ffc2e2',
        violet: '#8a5cff',
        lilac: '#a78bff',
        mint: '#7be3b8',
        sky: '#6ad0ff',
      },
      fontFamily: {
        sans: ['"Be Vietnam Pro"', 'sans-serif'],
        mono: ['"JetBrains Mono"', 'monospace'],
      },
      borderRadius: {
        card: '24px',
        modal: '32px',
        pill: '999px',
      },
    },
  },
  plugins: [],
}


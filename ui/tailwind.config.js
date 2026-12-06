import { colors } from './palette.js';

/** @type {import('tailwindcss').Config} */
export default {
  content: ['./src/**/*.{html,js,svelte,ts}'],
  darkMode: 'class',
  theme: {
    extend: {
      fontFamily: {
        heading: ['Georgia', 'Times New Roman', 'DejaVu Serif', 'Noto Serif', 'serif'],
        body: ['-apple-system', 'BlinkMacSystemFont', 'Segoe UI', 'Roboto', 'Oxygen', 'Ubuntu', 'Cantarell', 'sans-serif'],
        mono: ['SF Mono', 'Menlo', 'Monaco', 'Courier New', 'monospace']
      },
      letterSpacing: {
        brand: '0.15em',
        nav: '0.05em',
        heading: '-0.01em',
        button: '0.02em'
      },
      colors,
      maxWidth: {
        'content': '56rem', // ~896px, Sanctuary content width
        // DES-028: one container for header, main and footer (brand doc: 900px).
        'page': '56.25rem',
      },
      typography: (theme) => ({
        DEFAULT: {
          css: {
            maxWidth: 'none',
            color: theme('colors.text.light'),
            lineHeight: '1.7',
            a: {
              color: theme('colors.lapis.DEFAULT'),
              '&:hover': {
                color: theme('colors.lapis.dark'),
              },
            },
          },
        },
        dark: {
          css: {
            color: theme('colors.text.dark'),
            a: {
              color: theme('colors.lapis.light'),
            },
          },
        },
      }),
    },
  },
  plugins: [
    require('@tailwindcss/typography'),
  ],
}

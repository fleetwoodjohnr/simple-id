import { ACCENTS } from './accents'

/** Kept in localStorage so that they apply before the first paint and on the lock screen. */
export type ThemePref = 'light' | 'dark' | 'system'
const THEME = 'simple-id-theme'
const ACCENT = 'simple-id-accent'
const DARK = '(prefers-color-scheme: dark)'

export function storedTheme(): ThemePref {
  const v = localStorage.getItem(THEME)
  return v === 'light' || v === 'dark' ? v : 'system'
}

export const storedAccent = () => ACCENTS.find((a) => a.id === localStorage.getItem(ACCENT))?.id ?? ACCENTS[0].id

export function applyTheme(pref: ThemePref) {
  localStorage.setItem(THEME, pref)
  document.documentElement.classList.toggle('dark', pref === 'dark' || (pref === 'system' && matchMedia(DARK).matches))
}

export function applyAccent(id: string) {
  const a = ACCENTS.find((x) => x.id === id) ?? ACCENTS[0]
  localStorage.setItem(ACCENT, a.id)
  document.documentElement.style.setProperty('--accent', a.color)
}

export function watchSystemTheme() {
  matchMedia(DARK).addEventListener('change', () => storedTheme() === 'system' && applyTheme('system'))
}

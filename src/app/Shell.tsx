import { Database, FolderClosed, Lock, Monitor, Moon, Palette, PanelLeft, Search, Settings, Sun } from 'lucide-react'
import { IconBtn, Menu, MenuContent, MenuItem, MenuTrigger, Tip, cx } from '../ui'
import { ReportsPage } from '../pages/Reports'
import { SearchPage } from '../pages/Search'
import { SettingsPage } from '../pages/Settings'
import { SourcesPage } from '../pages/Sources'
import { ACCENTS } from './accents'
import { Logo } from './Logo'
import { lock, set, setCollapsed, useApp, type Page } from './store'
import { applyAccent, applyTheme, type ThemePref } from './theme'

const PAGES: { id: Page; label: string; icon: typeof Search }[] = [
  { id: 'search', label: 'Search', icon: Search },
  { id: 'reports', label: 'Reports', icon: FolderClosed },
  { id: 'sources', label: 'Data Sources', icon: Database },
  { id: 'settings', label: 'Settings', icon: Settings },
]

export const THEMES: { id: ThemePref; label: string; icon: typeof Sun }[] = [
  { id: 'light', label: 'Light', icon: Sun },
  { id: 'dark', label: 'Dark', icon: Moon },
  { id: 'system', label: 'System', icon: Monitor },
]

export const pickTheme = (theme: ThemePref) => {
  applyTheme(theme)
  set({ theme })
}

export const pickAccent = (accent: string) => {
  applyAccent(accent)
  set({ accent })
}

export function Shell() {
  const page = useApp((s) => s.page)
  const theme = useApp((s) => s.theme)
  const accent = useApp((s) => s.accent)
  const collapsed = useApp((s) => s.collapsed)
  const searching = useApp((s) => s.searching)
  const update = useApp((s) => !!s.update?.version)
  const ThemeIcon = THEMES.find((t) => t.id === theme)!.icon

  return (
    <div className="flex h-screen overflow-hidden bg-bg">
      <nav aria-label="Main" className={cx('flex shrink-0 flex-col border-r border-border bg-panel-2', collapsed ? 'w-14' : 'w-56')}>
        <div className={cx('flex items-center gap-2 p-3', collapsed && 'justify-center')}>
          <Logo />
          {!collapsed && (
            <span className="min-w-0 flex-1">
              <span className="block truncate text-[13px] font-semibold">Simple-ID</span>
              <span className="block text-[11px] text-text-3">{searching ? 'Searching…' : 'Unlocked'}</span>
            </span>
          )}
        </div>
        <div className={cx('flex gap-1 px-2 pb-2', collapsed && 'flex-col items-center')}>
          <IconBtn
            label="New search"
            shortcut="Mod-k"
            onClick={() => {
              set({ page: 'search' })
              setTimeout(() => document.getElementById('first-name')?.focus(), 50)
            }}
          >
            <Search className="size-4" />
          </IconBtn>
          <IconBtn label="Lock" shortcut="Mod-l" onClick={lock}>
            <Lock className="size-4" />
          </IconBtn>
          <Menu>
            <MenuTrigger asChild>
              <IconBtn label="Colour" tip={false}>
                <Palette className="size-4" />
              </IconBtn>
            </MenuTrigger>
            <MenuContent>
              {ACCENTS.map((a) => (
                <MenuItem key={a.id} icon={<span className="size-3.5 rounded-full" style={{ background: a.color }} />} onSelect={() => pickAccent(a.id)}>
                  {a.label}
                  {accent === a.id ? ' ✓' : ''}
                </MenuItem>
              ))}
            </MenuContent>
          </Menu>
          <Menu>
            <MenuTrigger asChild>
              <IconBtn label="Theme" tip={false}>
                <ThemeIcon className="size-4" />
              </IconBtn>
            </MenuTrigger>
            <MenuContent>
              {THEMES.map((t) => (
                <MenuItem key={t.id} icon={<t.icon className="size-3.5" />} onSelect={() => pickTheme(t.id)}>
                  {t.label}
                  {theme === t.id ? ' ✓' : ''}
                </MenuItem>
              ))}
            </MenuContent>
          </Menu>
          <IconBtn label={collapsed ? 'Expand sidebar' : 'Collapse sidebar'} shortcut="Mod-b" onClick={() => setCollapsed(!collapsed)}>
            <PanelLeft className="size-4" />
          </IconBtn>
        </div>
        <ul className="min-h-0 flex-1 overflow-y-auto px-2 pb-2">
          {PAGES.map((p) => (
            <li key={p.id}>
              <Tip label={collapsed ? p.label : undefined} side="right">
                <button
                  aria-label={p.label}
                  aria-current={page === p.id ? 'page' : undefined}
                  onClick={() => set({ page: p.id })}
                  className={cx(
                    'flex w-full items-center gap-2.5 rounded-md px-2.5 py-1.5 text-[13px]',
                    page === p.id ? 'bg-accent-soft font-medium text-accent-ink' : 'text-text-2 hover:bg-hover hover:text-text',
                    collapsed && 'justify-center',
                  )}
                >
                  <p.icon className="size-4 shrink-0" />
                  {!collapsed && <span className="truncate">{p.label}</span>}
                  {p.id === 'settings' && update && <span aria-label="Update available" className="ml-auto size-2 shrink-0 rounded-full bg-accent" />}
                </button>
              </Tip>
            </li>
          ))}
        </ul>
      </nav>
      <main className="min-w-0 flex-1">
        {page === 'search' && <SearchPage />}
        {page === 'reports' && <ReportsPage />}
        {page === 'sources' && <SourcesPage />}
        {page === 'settings' && <SettingsPage />}
      </main>
    </div>
  )
}

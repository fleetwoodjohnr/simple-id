import { useEffect, useState } from 'react'
import { invoke } from '@tauri-apps/api/core'
import { TooltipProvider, cx } from '../ui'
import { Shell } from './Shell'
import { checkUpdates, get, lock, set, setCollapsed, toast, useApp, type Source } from './store'
import { applyAccent, applyTheme, storedAccent, storedTheme, watchSystemTheme } from './theme'
import { Unlock } from './Unlock'

const IDLE = 600_000

/** Locks after ten minutes without input, and tells the backend while someone is here. */
function useIdleLock(active: boolean) {
  useEffect(() => {
    if (!active) return
    let last = Date.now()
    let touched = last
    const expired = () => {
      if (Date.now() - last < IDLE) return false
      lock()
      return true
    }
    const activity = () => {
      if (expired()) return
      last = Date.now()
      if (last - touched > 15_000) {
        touched = last
        invoke('touch', { token: get().token }).catch(lock)
      }
    }
    const events = ['keydown', 'pointerdown', 'pointermove', 'wheel'] as const
    events.forEach((e) => window.addEventListener(e, activity, { passive: true }))
    const timer = setInterval(expired, 1000)
    return () => {
      clearInterval(timer)
      events.forEach((e) => window.removeEventListener(e, activity))
    }
  }, [active])
}

export function App() {
  const unlocked = useApp((s) => !!s.token)
  const notice = useApp((s) => s.notice)
  const [recovery, setRecovery] = useState('')
  useIdleLock(unlocked)

  useEffect(() => {
    applyAccent(storedAccent())
    applyTheme(storedTheme())
    watchSystemTheme()
    invoke<Source[]>('source_list').then(
      (sources) => set({ sources }),
      () => toast('Open Simple ID as a desktop application.', true),
    )
    const keys = (e: KeyboardEvent) => {
      if (!(e.ctrlKey || e.metaKey) || e.altKey || e.shiftKey || !get().token) return
      const key = e.key.toLowerCase()
      if (key === 'l') lock()
      else if (key === 'b') setCollapsed(!get().collapsed)
      else if (key === 'k') {
        set({ page: 'search' })
        setTimeout(() => document.getElementById('first-name')?.focus(), 50)
      } else return
      e.preventDefault()
    }
    window.addEventListener('keydown', keys)
    // Quiet when offline: the Settings page reports failures of a check asked for.
    const updates = () => void checkUpdates(true).catch(() => {})
    const first = setTimeout(updates, 5000)
    const hourly = setInterval(updates, 3_600_000)
    return () => {
      window.removeEventListener('keydown', keys)
      clearTimeout(first)
      clearInterval(hourly)
    }
  }, [])

  return (
    <TooltipProvider>
      {unlocked && !recovery ? <Shell /> : <Unlock recovery={recovery} setRecovery={setRecovery} />}
      {notice && (
        <div role="status" className={cx('slide-up fixed bottom-4 right-4 z-[100] max-w-md rounded-xl border border-border bg-elev px-4 py-3 text-[13px] shadow-[var(--shadow-pop)]', notice.error && 'text-danger')}>
          {notice.text}
        </div>
      )}
    </TooltipProvider>
  )
}

import { Channel, invoke } from '@tauri-apps/api/core'
import { create } from 'zustand'
import { emptyQuery, newReport, queryName, savable, type Finding, type Query, type Report, type SourceStatus } from './report'
import { storedAccent, storedTheme, type ThemePref } from './theme'

export type Page = 'search' | 'reports' | 'sources' | 'settings'
export type Saved = { id: string; name: string; updated: string }
export type Source = { id: string; label: string; input: string; host: string; sends: string; about: string }
export type UpdateStatus = { current: string; version: string | null; blocked: string | null; stale: boolean }
type SearchEvent = { source: string; status: SourceStatus['status']; message: string; findings: Omit<Finding, 'key'>[] }

type State = {
  token: string
  page: Page
  draft: Query
  report: Report | null
  /** Set once the report is saved; later changes save themselves. */
  reportId: string
  searching: boolean
  sources: Source[]
  update: UpdateStatus | null
  notice: { text: string; error: boolean } | null
  theme: ThemePref
  accent: string
  collapsed: boolean
}

const signedOut = { token: '', page: 'search' as Page, draft: emptyQuery, report: null, reportId: '', searching: false, notice: null }

export const useApp = create<State>(() => ({
  ...signedOut,
  sources: [],
  update: null,
  theme: storedTheme(),
  accent: storedAccent(),
  collapsed: localStorage.getItem('simple-id-sidebar') === 'collapsed',
}))

export const set = useApp.setState
export const get = useApp.getState

let noticeTimer = 0
export function toast(text: string, error = false) {
  clearTimeout(noticeTimer)
  set({ notice: { text, error } })
  noticeTimer = window.setTimeout(() => set({ notice: null }), error ? 9000 : 4000)
}

export function lock() {
  clearTimeout(saveTimer)
  generation++
  set(signedOut)
  void invoke('lock')
}

/** A command that needs the unlocked workspace. */
export async function call<T>(command: string, args: Record<string, unknown> = {}): Promise<T> {
  try {
    return await invoke<T>(command, { token: get().token, ...args })
  } catch (error) {
    if (error === 'Workspace locked') lock()
    throw error
  }
}

/** Runs an action and shows what went wrong. A cancelled dialog is not an error. */
export async function run(action: () => Promise<unknown>) {
  try {
    await action()
  } catch (error) {
    if (error !== 'Cancelled') toast(String(error), true)
  }
}

let saveTimer = 0
/** Counts searches and locks, so that late results never land in another report. */
let generation = 0

export async function save() {
  saveTimer = 0
  const { report, reportId } = get()
  if (!report) return
  // Chosen here, so that two saves in flight write the same report.
  const id = reportId || crypto.randomUUID()
  set({ reportId: id })
  try {
    await call('report_save', { id, name: queryName(report.query), body: savable(report) })
  } catch (error) {
    if (get().reportId === id) set({ reportId })
    throw error
  }
}

/** Changes the open report. A change the person made saves it, so that notes and decisions are
 *  never lost to the idle lock or a new search; results arriving are saved only once it has been. */
export function edit(change: (report: Report) => Report, byPerson = true) {
  const report = get().report
  if (!report) return
  set({ report: change(report) })
  if (byPerson || get().reportId) {
    clearTimeout(saveTimer)
    saveTimer = window.setTimeout(() => void run(save), 600)
  }
}

/** Leaves the open report, writing any change still waiting. */
export async function closeReport() {
  const waiting = saveTimer !== 0
  clearTimeout(saveTimer)
  if (get().reportId || waiting) await run(save)
  saveTimer = 0
  generation++
  set({ report: null, reportId: '' })
}

export async function openReport(id: string) {
  await closeReport()
  const report = await call<Report>('report_get', { id })
  // Saved while a search was running: those sources never reported back.
  for (const source of Object.values(report.statuses)) {
    if (source.status === 'running') Object.assign(source, { status: 'failed', message: 'Interrupted. Search again.' })
  }
  set({ report, reportId: id, page: 'search' })
}

export async function startSearch(query: Query) {
  if (get().searching) return toast('The last search is still running.', true)
  set({ searching: true })
  await closeReport()
  const mine = ++generation
  set({ draft: query, report: newReport(query), page: 'search' })
  let answered = false
  const channel = new Channel<SearchEvent>()
  channel.onmessage = (event) => {
    if (mine !== generation) return
    answered = true
    edit((report) => ({
      ...report,
      statuses: { ...report.statuses, [event.source]: { status: event.status, message: event.message, count: event.findings.length } },
      findings: [...report.findings, ...event.findings.map((f, i) => ({ ...f, key: `${event.source}-${i}` }))],
    }), false)
  }
  try {
    await call('search', { query, onEvent: channel })
  } catch (error) {
    // Rejected before anything ran: back to the form, with what was typed.
    if (mine === generation && !answered) set({ report: null })
    if (get().token) toast(String(error), true)
  } finally {
    if (get().token) set({ searching: false })
  }
}

export function setCollapsed(collapsed: boolean) {
  localStorage.setItem('simple-id-sidebar', collapsed ? 'collapsed' : 'open')
  set({ collapsed })
}

export async function checkUpdates(automatic: boolean) {
  const update = await invoke<UpdateStatus | null>('update_check', { automatic })
  if (!update) return
  set({ update })
  if (!automatic && !update.version) toast(update.stale ? 'No newer version, but the release information has expired.' : 'You have the latest version.')
}

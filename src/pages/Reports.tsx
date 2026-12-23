import { useEffect, useState } from 'react'
import { FileText, Trash2 } from 'lucide-react'
import { call, openReport, run, set, useApp, type Saved } from '../app/store'
import { Btn, Card, IconBtn, Modal, Page, inputCls } from '../ui'

export function ReportsPage() {
  const [reports, setReports] = useState<Saved[]>()
  const [filter, setFilter] = useState('')
  const [doomed, setDoomed] = useState<Saved | null>(null)
  const openId = useApp((s) => s.reportId)

  const load = () => run(async () => setReports(await call<Saved[]>('report_list')))
  useEffect(() => void load(), [])

  const remove = (report: Saved) =>
    run(async () => {
      // Close it first, so that a pending autosave cannot bring it back.
      if (report.id === openId) set({ report: null, reportId: '' })
      await call('report_delete', { id: report.id })
      setDoomed(null)
      await load()
    })

  const shown = reports?.filter((r) => r.name.toLowerCase().includes(filter.toLowerCase())) ?? []

  return (
    <Page title="Reports" description="Saved on this computer, encrypted.">
      <div className="mx-auto max-w-3xl space-y-3">
        {!!reports?.length && <input aria-label="Filter reports" className={inputCls} placeholder="Filter by name" value={filter} onChange={(e) => setFilter(e.target.value)} />}
        <Card>
          {reports && !shown.length && <p className="text-[13px] text-text-2">{reports.length ? 'No report matches.' : 'No saved reports yet.'}</p>}
          <ul className="divide-y divide-border">
            {shown.map((r) => (
              <li key={r.id} className="flex items-center gap-2">
                <button className="flex min-w-0 flex-1 items-center gap-3 rounded-md px-2 py-2 text-left hover:bg-hover" onClick={() => void run(() => openReport(r.id))}>
                  <FileText className="size-4 shrink-0 text-text-3" />
                  <span className="min-w-0">
                    <span className="block truncate text-[13px] font-medium">{r.name}</span>
                    <span className="block text-[11.5px] text-text-3">Updated {r.updated.slice(0, 10)}</span>
                  </span>
                </button>
                <IconBtn label={`Delete ${r.name}`} onClick={() => setDoomed(r)}>
                  <Trash2 className="size-4" />
                </IconBtn>
              </li>
            ))}
          </ul>
        </Card>
      </div>
      <Modal
        open={!!doomed}
        onOpenChange={(o) => !o && setDoomed(null)}
        title={`Delete the report on ${doomed?.name}?`}
        description="The report, its notes and your decisions are removed. This cannot be undone."
        footer={
          <>
            <Btn onClick={() => setDoomed(null)}>Cancel</Btn>
            <Btn variant="danger" onClick={() => doomed && void remove(doomed)}>
              Delete report
            </Btn>
          </>
        }
      />
    </Page>
  )
}

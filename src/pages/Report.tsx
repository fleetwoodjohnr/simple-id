import { useState, type FormEvent } from 'react'
import { Check, Download, ExternalLink, Plus, Save, Search, Trash2, X } from 'lucide-react'
import { FORMATS, render, type Format } from '../app/export'
import { links } from '../app/links'
import { CATEGORIES, inCategory, judge, level, nameQuery, queryName, ranked, storable, trusted, type Category, type Finding, type Report } from '../app/report'
import { call, closeReport, edit, run, save, set, startSearch, toast, useApp } from '../app/store'
import { Badge, Btn, Card, Field, IconBtn, Menu, MenuContent, MenuItem, MenuSep, MenuTrigger, Modal, Page, Switch, cx, inputCls } from '../ui'

type Tab = 'summary' | Category | 'links' | 'notes' | 'sources'

const TONES = { confirmed: 'success', likely: 'accent', possible: 'warn', rejected: 'muted' } as const
const LABELS = { confirmed: 'Confirmed', likely: 'Likely match', possible: 'Possible match', rejected: 'Not them' } as const

const open = (url: string) => void run(() => call('open_url', { url }))

export function ReportView({ report }: { report: Report }) {
  const [tab, setTab] = useState<Tab>('summary')
  const [possible, setPossible] = useState(false)
  const [adding, setAdding] = useState(false)
  const saved = useApp((s) => !!s.reportId)
  const running = Object.values(report.statuses).filter((s) => s.status === 'running').length

  const exportAs = (format: Format) =>
    run(async () => {
      const bytes = await render(report, format, possible)
      await call('export', { ext: format, bytes: Array.from(bytes) })
      toast('Report exported. The file is not encrypted.')
    })

  const sections = sectionsOf(report)
  const skipped = Object.entries(report.statuses).filter(([, s]) => s.status === 'skipped' && s.message.includes('Settings'))
  const labels = useApp((s) => skipped.map(([id]) => s.sources.find((x) => x.id === id)?.label ?? id).join(', '))

  const count = (category: Category) => report.findings.filter((f) => inCategory(f, category) && level(f) !== 'rejected').length
  const tabs: { id: Tab; label: string; count?: number }[] = [
    { id: 'summary', label: 'Summary' },
    ...sections.map((c) => ({ ...c, count: count(c.id) })),
    { id: 'links', label: 'Search Links' },
    { id: 'notes', label: 'Notes' },
    { id: 'sources', label: 'Sources', count: running || undefined },
  ]
  const category = CATEGORIES.find((c) => c.id === tab)

  return (
    <Page
      title={queryName(report.query)}
      description={running ? `Searching ${running} more source${running === 1 ? '' : 's'}…` : saved ? 'Saved. Changes are kept automatically.' : 'Not saved'}
      actions={
        <div className="flex flex-wrap gap-2">
          <Btn onClick={() => setAdding(true)}>
            <Plus className="size-4" /> Add finding
          </Btn>
          {!saved && (
            <Btn variant="primary" onClick={() => void run(save)}>
              <Save className="size-4" /> Save report
            </Btn>
          )}
          <Menu>
            <MenuTrigger asChild>
              <Btn>
                <Download className="size-4" /> Export
              </Btn>
            </MenuTrigger>
            <MenuContent align="end">
              {FORMATS.map((f) => (
                <MenuItem key={f} onSelect={() => void exportAs(f)}>
                  {f.toUpperCase()}
                </MenuItem>
              ))}
              <MenuSep />
              <MenuItem onSelect={(e) => (e.preventDefault(), setPossible(!possible))}>{possible ? '✓ ' : ''}Include possible matches</MenuItem>
            </MenuContent>
          </Menu>
          <Btn variant="ghost" onClick={() => void closeReport()}>
            New search
          </Btn>
        </div>
      }
    >
      <div className="mx-auto flex max-w-5xl gap-5">
        <ul role="tablist" aria-label="Report sections" className="sticky top-0 w-48 shrink-0 self-start">
          {tabs.map((t) => (
            <li key={t.id}>
              <button
                role="tab"
                aria-selected={tab === t.id}
                onClick={() => setTab(t.id)}
                className={cx('flex w-full items-center justify-between gap-2 rounded-md px-2.5 py-1.5 text-left text-[13px]', tab === t.id ? 'bg-accent-soft font-medium text-accent-ink' : 'text-text-2 hover:bg-hover')}
              >
                <span className="truncate">{t.label}</span>
                {!!t.count && <span className="tabular text-[11.5px] text-text-3">{t.count}</span>}
              </button>
            </li>
          ))}
        </ul>
        <div role="tabpanel" className="min-w-0 flex-1 space-y-3">
          {labels && (
            <p className="flex flex-wrap items-center gap-2 rounded-xl border border-border bg-panel p-3 text-[12.5px] text-text-2">
              <span className="min-w-0 flex-1">Not searched for want of a key: {labels}.</span>
              <Btn size="sm" onClick={() => set({ page: 'settings' })}>
                Add keys
              </Btn>
            </p>
          )}
          {tab === 'summary' && <Summary report={report} go={setTab} />}
          {category && <Findings report={report} category={category.id} />}
          {tab === 'links' && <Links report={report} />}
          {tab === 'notes' && (
            <Card title="Notes">
              <textarea
                aria-label="Notes"
                className={cx(inputCls, 'h-72 py-2 leading-relaxed')}
                maxLength={20000}
                value={report.notes}
                onChange={(e) => edit((r) => ({ ...r, notes: e.target.value }))}
              />
            </Card>
          )}
          {tab === 'sources' && <Statuses report={report} />}
        </div>
      </div>
      <AddFinding open={adding} close={() => setAdding(false)} initial={category && category.id !== 'enformion' ? category.id : 'contact'} />
    </Page>
  )
}

/** EnformionGO appears only when it was asked. */
const sectionsOf = (report: Report) => CATEGORIES.filter((c) => c.id !== 'enformion' || report.statuses.enformion)

function Summary({ report, go }: { report: Report; go: (tab: Tab) => void }) {
  // EnformionGO results stay on their own tab: not merged with the rest.
  const good = report.findings.filter((f) => storable(f) && trusted(f))
  const unreviewed = report.findings.filter((f) => level(f) === 'possible').length
  const unique = (values: string[]) => [...new Set(values.filter(Boolean))]
  const q = report.query
  const facts: [string, string[]][] = [
    ['Searched for', unique([[q.first, q.middle, q.last].filter(Boolean).join(' '), q.email, q.phone, q.username, q.address, [q.city, q.state].filter(Boolean).join(', '), q.birthYear ? `born ${q.birthYear}` : ''])],
    ['Addresses', unique(good.map((f) => f.address))],
    ['Phone numbers', unique(good.flatMap((f) => (f.source === 'phone' ? [f.title] : f.fields.filter(([k]) => k === 'Practice phone' || k === 'Phone').map(([, v]) => v))))],
    ['Email addresses', unique(good.flatMap((f) => f.fields.filter(([k]) => k === 'Email' || k === 'Public email').map(([, v]) => v)))],
    ['Associated people', unique(good.filter(isPerson).map((f) => (f.relation ? `${f.title} (${f.relation})` : f.title)))],
  ]
  return (
    <>
      <Card title="At a glance">
        <dl className="select-text space-y-2 text-[13px]">
          {facts.map(([label, values]) => (
            <div key={label} className="grid grid-cols-[9rem_1fr] gap-2">
              <dt className="text-text-3">{label}</dt>
              <dd className="break-words">{values.length ? values.map((v) => <div key={v}>{v}</div>) : <span className="text-text-3">Nothing confirmed or likely</span>}</dd>
            </div>
          ))}
        </dl>
      </Card>
      <div className="grid gap-3 sm:grid-cols-2 lg:grid-cols-4">
        {sectionsOf(report).map((c) => {
          const all = report.findings.filter((f) => inCategory(f, c.id))
          return (
            <button key={c.id} onClick={() => go(c.id)} className="rounded-xl border border-border bg-panel p-3 text-left hover:bg-hover">
              <span className="block text-[12px] text-text-3">{c.label}</span>
              <span className="tabular block text-[22px] font-semibold">{all.filter(trusted).length}</span>
              <span className="block text-[11.5px] text-text-3">{all.filter((f) => level(f) === 'possible').length} to review</span>
            </button>
          )
        })}
      </div>
      {unreviewed > 0 && (
        <p className="rounded-xl border border-border bg-panel p-4 text-[12.5px] leading-relaxed text-text-2">
          <Badge tone="warn">{unreviewed} possible</Badge> These share a name or username only and may be other people. Check each one, then choose <b>Same person</b> or <b>Not them</b>. Until then they stay out of this summary and out of exports.
        </p>
      )}
    </>
  )
}

/** A record naming a person, not a page about one. */
const isPerson = (f: Finding) => f.category === 'people' && f.source !== 'web' && f.source !== 'news'

function Findings({ report, category }: { report: Report; category: Category }) {
  const [rejected, setRejected] = useState(false)
  const all = ranked(report.findings.filter((f) => inCategory(f, category)))
  const hidden = all.filter((f) => level(f) === 'rejected').length
  return (
    <>
      {category === 'enformion' && all.length > 0 && <p className="text-[12.5px] text-text-2">From your EnformionGO account. Its terms do not allow storing these, so they are not saved or exported.</p>}
      {all
        .filter((f) => rejected || level(f) !== 'rejected')
        .map((f) => (
          <FindingCard key={f.key} finding={f} />
        ))}
      {all.length === hidden && (
        <Card>
          <p className="text-[13px] text-text-2">
            {category === 'enformion' ? 'Nothing from EnformionGO. Its results are never saved, so search again to see them. See Sources for what happened.' : 'Nothing found here. That does not mean nothing exists: free sources are incomplete. Try Search Links, or add what you find by hand.'}
          </p>
        </Card>
      )}
      {hidden > 0 && (
        <label className="flex items-center gap-2 text-[12.5px] text-text-2">
          <Switch label="Show rejected records" checked={rejected} onChange={setRejected} /> Show {hidden} marked “Not them”
        </label>
      )}
    </>
  )
}

function FindingCard({ finding: f }: { finding: Finding }) {
  const source = useApp((s) => s.sources.find((x) => x.id === f.source)?.label ?? (f.manual ? 'Added by you' : f.source === 'phone' ? 'Worked out on this computer' : f.source))
  const current = level(f)
  const decide = (verdict: 'yes' | 'no') => edit((r) => judge(r, f.key, f.verdict === verdict ? undefined : verdict))
  return (
    <article className={cx('rounded-xl border border-border bg-panel p-4', current === 'rejected' && 'opacity-60')}>
      <div className="flex items-start gap-2">
        <h3 className="select-text min-w-0 flex-1 break-words text-[14px] font-semibold">
          {f.title}
          {f.relation && <span className="font-normal text-text-3"> · {f.relation}</span>}
        </h3>
        <Badge tone={TONES[current]}>{LABELS[current]}</Badge>
      </div>
      <p className="mt-0.5 text-[11.5px] text-text-3">{f.reasons.join(' · ')}</p>
      {(f.address || f.fields.length > 0) && (
        <dl className="select-text mt-2 space-y-1 text-[12.5px]">
          {(f.address ? [['Address', f.address], ...f.fields] : f.fields).map(([k, v]) => (
            <div key={k} className="grid grid-cols-[9rem_1fr] gap-2">
              <dt className="text-text-3">{k}</dt>
              <dd className="min-w-0 whitespace-pre-wrap break-words">{v}</dd>
            </div>
          ))}
        </dl>
      )}
      <div className="mt-3 flex flex-wrap items-center gap-1.5">
        <Btn size="sm" variant={f.verdict === 'yes' ? 'soft' : 'secondary'} aria-pressed={f.verdict === 'yes'} onClick={() => decide('yes')}>
          <Check className="size-3.5" /> Same person
        </Btn>
        <Btn size="sm" variant={f.verdict === 'no' ? 'soft' : 'secondary'} aria-pressed={f.verdict === 'no'} onClick={() => decide('no')}>
          <X className="size-3.5" /> Not them
        </Btn>
        {f.url && (
          <Btn size="sm" variant="ghost" title={f.url} onClick={() => open(f.url)}>
            <ExternalLink className="size-3.5" /> Open source
          </Btn>
        )}
        {(isPerson(f) || (f.category === 'enformion' && f.relation)) && (
          <Btn size="sm" variant="ghost" onClick={() => void startSearch(nameQuery(f.title))}>
            <Search className="size-3.5" /> Search this person
          </Btn>
        )}
        <span className="ml-auto text-[11.5px] text-text-3">
          {source} · {f.retrieved.slice(0, 10)}
        </span>
        {f.manual && (
          <IconBtn label="Remove" onClick={() => edit((r) => ({ ...r, findings: r.findings.filter((x) => x.key !== f.key) }))}>
            <Trash2 className="size-3.5" />
          </IconBtn>
        )}
      </div>
    </article>
  )
}

function Links({ report }: { report: Report }) {
  const all = links(report.query)
  const groups = [...new Set(all.map((l) => l.group))]
  return (
    <>
      <p className="text-[12.5px] leading-relaxed text-text-2">These open in your browser. Simple ID does not read them. Add anything useful with “Add finding”. Opening a link sends your search terms to that site.</p>
      {groups.map((group) => (
        <Card key={group} title={group}>
          <div className="flex flex-wrap gap-2">
            {all
              .filter((l) => l.group === group)
              .map((l) => (
                <Btn key={l.label} size="sm" title={l.url} onClick={() => open(l.url)}>
                  {l.label} <ExternalLink className="size-3" />
                </Btn>
              ))}
          </div>
        </Card>
      ))}
      {!groups.length && <Card>No links for this input.</Card>}
    </>
  )
}

const STATUS_TONES = { running: 'accent', done: 'success', failed: 'danger', skipped: 'muted' } as const

function Statuses({ report }: { report: Report }) {
  const sources = useApp((s) => s.sources)
  return (
    <Card title="Where this search looked">
      <ul className="divide-y divide-border">
        {Object.entries(report.statuses).map(([id, s]) => (
          <li key={id} className="flex flex-wrap items-center gap-2 py-2 text-[13px]">
            <span className="w-44 shrink-0">{sources.find((x) => x.id === id)?.label ?? id}</span>
            <Badge tone={STATUS_TONES[s.status]}>{s.status === 'done' ? (s.count ? `${s.count} found` : 'Nothing found') : s.status}</Badge>
            <span className="min-w-0 flex-1 text-[12px] text-text-3">{s.message}</span>
          </li>
        ))}
      </ul>
      {!Object.keys(report.statuses).length && <p className="text-[13px] text-text-2">No online source takes this input. Use Search Links.</p>}
    </Card>
  )
}

function AddFinding({ open: shown, close, initial }: { open: boolean; close: () => void; initial: Category }) {
  const [chosen, setChosen] = useState<Category | null>(null)
  const section = chosen ?? initial
  const done = () => {
    setChosen(null)
    close()
  }
  const submit = (e: FormEvent<HTMLFormElement>) => {
    e.preventDefault()
    const v = Object.fromEntries(new FormData(e.currentTarget)) as Record<string, string>
    const url = v.url.trim()
    const finding: Finding = {
      key: `manual-${crypto.randomUUID()}`,
      source: 'manual',
      category: section,
      title: v.title.trim(),
      fields: v.details.trim() ? [['Details', v.details.trim()]] : [],
      url: /^https?:\/\//i.test(url) ? url : url && `https://${url}`,
      address: v.address.trim(),
      relation: v.relation?.trim() ?? '',
      group: '',
      strength: 'likely',
      reasons: ['Added by you'],
      retrieved: new Date().toISOString(),
      verdict: 'yes',
      manual: true,
    }
    if (!finding.title) return
    edit((r) => ({ ...r, findings: [...r.findings, finding] }))
    done()
  }
  return (
    <Modal open={shown} onOpenChange={(o) => !o && done()} title="Add finding" description="Record something you found yourself. Keep the address of the page you found it on.">
      <form onSubmit={submit} className="space-y-3 pb-2">
        <Field label="Section">
          <select name="category" className={inputCls} value={section} onChange={(e) => setChosen(e.target.value as Category)}>
            {CATEGORIES.filter((c) => c.id !== 'enformion').map((c) => (
              <option key={c.id} value={c.id}>
                {c.label}
              </option>
            ))}
          </select>
        </Field>
        <Field label="Title or name">
          <input name="title" required maxLength={200} className={inputCls} autoComplete="off" />
        </Field>
        {section === 'people' && (
          <Field label="Relationship">
            <input name="relation" maxLength={60} className={inputCls} placeholder="Sister, business partner…" autoComplete="off" />
          </Field>
        )}
        <Field label="Address">
          <input name="address" maxLength={300} className={inputCls} autoComplete="off" />
        </Field>
        <Field label="Details">
          <textarea name="details" maxLength={2000} className={cx(inputCls, 'h-24 py-2')} />
        </Field>
        <Field label="Source page">
          <input name="url" maxLength={2000} className={inputCls} placeholder="https://" autoComplete="off" />
        </Field>
        <div className="flex justify-end">
          <Btn variant="primary" type="submit">
            Add
          </Btn>
        </div>
      </form>
    </Modal>
  )
}

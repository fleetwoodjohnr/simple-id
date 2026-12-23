import { useEffect, useState, type FormEvent } from 'react'
import { Search } from 'lucide-react'
import { emptyQuery, isSearchable, type Query } from '../app/report'
import { call, run, set, startSearch, toast, useApp } from '../app/store'
import { Btn, Card, Field, Page, Switch, inputCls } from '../ui'
import { ReportView } from './Report'

export function SearchPage() {
  const report = useApp((s) => s.report)
  return report ? <ReportView report={report} /> : <SearchForm />
}

function SearchForm() {
  const q = useApp((s) => s.draft)
  const searching = useApp((s) => s.searching)
  const change = (patch: Partial<Query>) => set({ draft: { ...q, ...patch } })
  const [paid, setPaid] = useState(false)
  useEffect(() => void run(async () => setPaid((await call<Record<string, boolean>>('key_status')).enformion_password ?? false)), [])

  const text = (key: 'first' | 'middle' | 'last' | 'email' | 'phone' | 'username' | 'address' | 'city' | 'state', label: string, extra: { id?: string; placeholder?: string; maxLength?: number } = {}) => (
    <Field label={label}>
      <input name={key} className={inputCls} value={q[key]} onChange={(e) => change({ [key]: e.target.value })} autoComplete="off" spellCheck={false} {...extra} />
    </Field>
  )

  const submit = (e: FormEvent) => {
    e.preventDefault()
    if (!isSearchable(q)) return toast('Enter a name, email, phone number, username or address.', true)
    void startSearch(q)
  }

  return (
    <Page title="Search" description="Fill in what you know. City, state, email or phone find far more of the right person than a name alone.">
      <form onSubmit={submit} className="mx-auto max-w-3xl space-y-4">
        <Card title="Name">
          <div className="grid gap-3 sm:grid-cols-3">
            {text('first', 'First name', { id: 'first-name' })}
            {text('middle', 'Middle name or initial')}
            {text('last', 'Last name')}
          </div>
          <div className="mt-3 grid gap-3 sm:grid-cols-3">
            {text('city', 'City')}
            {text('state', 'State', { placeholder: 'TX', maxLength: 2 })}
            <Field label="Birth year">
              <input name="birthYear" className={inputCls} inputMode="numeric" maxLength={4} value={q.birthYear ?? ''} onChange={(e) => change({ birthYear: Number(e.target.value.replace(/\D/g, '')) || null })} />
            </Field>
          </div>
        </Card>
        <Card title="Contact and online">
          <div className="grid gap-3 sm:grid-cols-3">
            {text('email', 'Email')}
            {text('phone', 'Phone number')}
            {text('username', 'Username')}
          </div>
          <div className="mt-3">{text('address', 'Street address', { placeholder: '123 Main St' })}</div>
          <label className="mt-3 flex items-center gap-2 text-[12.5px] text-text-2">
            <Switch label="Check adult sites for the username" checked={q.nsfw} onChange={(nsfw) => change({ nsfw })} />
            Check adult sites for the username
          </label>
        </Card>
        {paid && (
          <label className="flex items-center gap-2 text-[12.5px] text-text-2">
            <Switch label="Use EnformionGO" checked={q.enformion} onChange={(enformion) => change({ enformion })} />
            Use EnformionGO for this search (uses your monthly matches)
          </label>
        )}
        <div className="flex flex-wrap items-center gap-3">
          <Btn variant="primary" size="lg" type="submit" disabled={searching}>
            <Search className="size-4" />
            {searching ? 'Still searching…' : 'Search'}
          </Btn>
          <Btn variant="ghost" onClick={() => set({ draft: emptyQuery })}>
            Clear
          </Btn>
          <span className="min-w-0 flex-1 text-[12px] text-text-3">Each source receives only what it needs. See Data Sources.</span>
        </div>
      </form>
    </Page>
  )
}

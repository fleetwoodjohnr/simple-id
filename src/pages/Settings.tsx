import { useEffect, useState, type FormEvent } from 'react'
import { invoke } from '@tauri-apps/api/core'
import { ACCENTS } from '../app/accents'
import { NOTICE } from '../app/report'
import { THEMES, pickAccent, pickTheme } from '../app/Shell'
import { call, checkUpdates, run, toast, useApp } from '../app/store'
import { Badge, Btn, Card, Page, Switch, cx, inputCls } from '../ui'

const KEYS = [
  { name: 'tavily', label: 'Tavily key (web search)', hint: 'Recommended. Free: 1,000 searches a month, no card. One person takes about ten.', signup: 'https://app.tavily.com/' },
  { name: 'enformion_name', label: 'EnformionGO access profile name', hint: 'For addresses, phones and relatives. 100 free matches a month, then paid. Written for business use.', signup: 'https://go.enformion.com/' },
  { name: 'enformion_password', label: 'EnformionGO access profile password', hint: 'From the Keys page of your EnformionGO account.', signup: 'https://go.enformion.com/' },
  { name: 'courtlistener', label: 'CourtListener token', hint: 'Needed for court records. Free account: 5 requests a minute, 125 a day.', signup: 'https://www.courtlistener.com/register/' },
  { name: 'fec', label: 'api.data.gov key (campaign donations)', hint: 'Optional. Without one the shared demo key is used, which runs out quickly.', signup: 'https://api.data.gov/signup/' },
]

export function SettingsPage() {
  const theme = useApp((s) => s.theme)
  const accent = useApp((s) => s.accent)
  return (
    <Page title="Settings">
      <div className="mx-auto max-w-2xl space-y-4">
        <Card title="Appearance">
          <div className="flex flex-wrap gap-2">
            {THEMES.map((t) => (
              <Btn key={t.id} variant={theme === t.id ? 'soft' : 'secondary'} aria-pressed={theme === t.id} onClick={() => pickTheme(t.id)}>
                <t.icon className="size-4" /> {t.label}
              </Btn>
            ))}
          </div>
          <div className="mt-3 flex flex-wrap gap-2">
            {ACCENTS.map((a) => (
              <button
                key={a.id}
                aria-label={a.label}
                aria-pressed={accent === a.id}
                title={a.label}
                onClick={() => pickAccent(a.id)}
                className={cx('size-7 rounded-full', accent === a.id && 'ring-2 ring-offset-2 ring-offset-panel ring-text')}
                style={{ background: a.color }}
              />
            ))}
          </div>
        </Card>
        <ApiKeys />
        <Updates />
        <Card title="About">
          <p className="text-[12.5px] leading-relaxed text-text-2">{NOTICE}</p>
          <p className="mt-2 text-[12.5px] leading-relaxed text-text-2">The app locks after ten minutes without input. Username detection uses the WhatsMyName dataset (CC BY-SA 4.0).</p>
        </Card>
      </div>
    </Page>
  )
}

function ApiKeys() {
  const [set, setSet] = useState<Record<string, boolean>>({})
  const load = () => run(async () => setSet(await call('key_status')))
  useEffect(() => void load(), [])
  const store = (name: string, value: string) =>
    run(async () => {
      await call('key_set', { name, value })
      await load()
      toast(value ? 'Key saved.' : 'Key removed.')
    })
  return (
    <Card title="API keys">
      {KEYS.map((key) => (
        <form
          key={key.name}
          className="mb-4 last:mb-0"
          onSubmit={(e: FormEvent<HTMLFormElement>) => {
            e.preventDefault()
            const form = e.currentTarget
            const value = String(new FormData(form).get('value') ?? '').trim()
            if (value) void store(key.name, value).then(() => form.reset())
          }}
        >
          <div className="mb-1.5 flex items-center gap-2">
            <label htmlFor={key.name} className="text-[12px] font-medium text-text-2">
              {key.label}
            </label>
            {set[key.name] && <Badge tone="success">Saved</Badge>}
          </div>
          <div className="flex gap-2">
            <input id={key.name} name="value" type="password" className={inputCls} placeholder={set[key.name] ? 'Enter a new key to replace it' : 'Paste the key'} autoComplete="off" />
            <Btn type="submit">Save</Btn>
            {set[key.name] && (
              <Btn variant="ghost" onClick={() => void store(key.name, '')}>
                Remove
              </Btn>
            )}
          </div>
          <p className="mt-1 text-[11.5px] text-text-3">
            {key.hint}{' '}
            <button type="button" className="text-accent-ink hover:underline" onClick={() => void run(() => call('open_url', { url: key.signup }))}>
              Get one
            </button>
          </p>
        </form>
      ))}
    </Card>
  )
}

function Updates() {
  const update = useApp((s) => s.update)
  const [info, setInfo] = useState<{ current: string; automatic: boolean }>()
  const [busy, setBusy] = useState('')
  const load = () => run(async () => setInfo(await invoke('update_info')))
  useEffect(() => void load(), [])

  const during = (label: string, action: () => Promise<unknown>) => {
    setBusy(label)
    void run(action).finally(() => setBusy(''))
  }

  return (
    <Card title="Updates">
      <p className="text-[13px]">Version {info?.current}</p>
      <label className="mt-2 flex items-center gap-2 text-[12.5px] text-text-2">
        <Switch label="Check for updates every day" checked={!!info?.automatic} onChange={(on) => void run(() => invoke('update_automatic', { on }).then(load))} />
        Check for updates every day
      </label>
      {update?.version && <p className="mt-2 text-[13px]">Version {update.version} is available.</p>}
      {update?.blocked && <p className="mt-1 text-[12.5px] text-warn">{update.blocked}</p>}
      <div className="mt-3 flex gap-2">
        <Btn disabled={!!busy} onClick={() => during('Checking…', () => checkUpdates(false))}>
          Check now
        </Btn>
        {update?.version && !update.blocked && (
          <Btn variant="primary" disabled={!!busy} onClick={() => during('Updating…', () => invoke('update_install'))}>
            Install and restart
          </Btn>
        )}
        {busy && <span className="self-center text-[12px] text-text-3">{busy}</span>}
      </div>
    </Card>
  )
}

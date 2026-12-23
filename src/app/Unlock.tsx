import { useEffect, useState, type FormEvent, type ReactNode } from 'react'
import { invoke } from '@tauri-apps/api/core'
import { Btn, Card, Field, inputCls } from '../ui'
import { Logo } from './Logo'
import { NOTICE } from './report'
import { set } from './store'

const Centered = ({ title, children }: { title: string; children: ReactNode }) => (
  <div className="flex h-screen overflow-y-auto bg-bg p-6">
    <div className="m-auto w-full max-w-md">
      <div className="mb-4 flex flex-col items-center gap-2 text-center">
        <Logo className="size-14" />
        <h1 className="text-[20px] font-semibold tracking-[-0.015em]">{title}</h1>
      </div>
      <Card>{children}</Card>
    </div>
  </div>
)

export function Unlock({ recovery, setRecovery }: { recovery: string; setRecovery: (code: string) => void }) {
  const [exists, setExists] = useState<boolean>()
  const [password, setPassword] = useState('')
  const [confirm, setConfirm] = useState('')
  const [error, setError] = useState('')
  const [busy, setBusy] = useState(false)

  useEffect(() => {
    invoke<boolean>('initialized').then(setExists, (e) => setError(String(e)))
  }, [recovery])

  if (recovery)
    return (
      <Centered title="Save your recovery key">
        <p className="text-[13px] leading-relaxed text-text-2">It opens your saved reports if you forget the password. It is shown only now. Keep it somewhere other than this computer.</p>
        <p className="select-text my-3 break-all rounded-lg bg-panel-2 p-3 font-mono text-[13px]">{recovery}</p>
        <Btn variant="primary" className="w-full" onClick={() => setRecovery('')}>
          I saved my key
        </Btn>
      </Centered>
    )

  const create = exists === false
  const submit = async (e: FormEvent) => {
    e.preventDefault()
    if (create && password !== confirm) return setError('The passwords do not match.')
    setBusy(true)
    setError('')
    try {
      const view = await invoke<{ token: string; recovery: string | null }>('unlock', { password, create })
      setPassword('')
      setConfirm('')
      setRecovery(view.recovery ?? '')
      set({ token: view.token })
    } catch (err) {
      setError(String(err))
    } finally {
      setBusy(false)
    }
  }

  return (
    <Centered title={create ? 'Welcome to Simple-ID' : 'Simple-ID is locked'}>
      <form onSubmit={submit} className="space-y-3">
        {create && <p className="text-[13px] leading-relaxed text-text-2">Search public records and open sources about a person. Saved reports are encrypted on this computer.</p>}
        <Field label={create ? 'New password (12 characters or more)' : 'Password or recovery key'}>
          <input name="password" type="password" className={inputCls} autoFocus value={password} onChange={(e) => setPassword(e.target.value)} autoComplete="off" />
        </Field>
        {create && (
          <>
            <Field label="Repeat the password">
              <input name="confirm" type="password" className={inputCls} value={confirm} onChange={(e) => setConfirm(e.target.value)} autoComplete="off" />
            </Field>
            <p className="rounded-lg bg-panel-2 p-3 text-[12px] leading-relaxed text-text-2">{NOTICE}</p>
          </>
        )}
        {error && (
          <p role="alert" className="text-[12.5px] text-danger">
            {error}
          </p>
        )}
        <Btn variant="primary" type="submit" className="w-full" disabled={busy || !password || exists === undefined}>
          {busy ? 'Working…' : create ? 'Create workspace' : 'Unlock'}
        </Btn>
      </form>
    </Centered>
  )
}

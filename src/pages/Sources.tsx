import { useApp } from '../app/store'
import { Badge, Card, Page } from '../ui'

const INPUTS: Record<string, string> = { name: 'Name', email: 'Email', username: 'Username', address: 'Address', any: 'Anything', guess: 'Name or email', lookup: 'When switched on' }

export function SourcesPage() {
  const sources = useApp((s) => s.sources)
  return (
    <Page title="Data Sources" description="Official and open sources, and services you give a key for. Searches run only when you press Search.">
      <div className="mx-auto grid max-w-4xl gap-3 sm:grid-cols-2">
        {sources.map((s) => (
          <Card key={s.id}>
            <div className="flex items-start gap-2">
              <h2 className="min-w-0 flex-1 text-[13.5px] font-semibold">{s.label}</h2>
              <Badge>{INPUTS[s.input]}</Badge>
            </div>
            <p className="mt-1 text-[12.5px] leading-relaxed text-text-2">{s.about}</p>
            <p className="mt-2 text-[11.5px] leading-relaxed text-text-3">
              Sends: {s.sends}
              <br />
              To: {s.host}
            </p>
          </Card>
        ))}
        <Card>
          <h2 className="text-[13.5px] font-semibold">Phone numbers</h2>
          <p className="mt-1 text-[12.5px] leading-relaxed text-text-2">Country and line type are worked out on this computer. No free source names a number’s owner; use the search links in a report.</p>
          <p className="mt-2 text-[11.5px] text-text-3">Sends: nothing</p>
        </Card>
      </div>
    </Page>
  )
}

// The report: what was searched, what came back, and what the person has decided about it.
import { parsePhoneNumberFromString } from 'libphonenumber-js/max'

export const NOTICE =
  'Simple ID is not a consumer reporting agency. Its results are not a consumer report under the Fair Credit Reporting Act and must not be used to decide on employment, housing, credit, insurance or any other eligibility. Matches may concern a different person with the same name. Use it lawfully, and not to stalk or harass anyone.'

export type Query = {
  first: string
  middle: string
  last: string
  email: string
  phone: string
  username: string
  address: string
  city: string
  state: string
  birthYear: number | null
  nsfw: boolean
  /** Spend EnformionGO matches on this search. */
  enformion: boolean
}

export const emptyQuery: Query = { first: '', middle: '', last: '', email: '', phone: '', username: '', address: '', city: '', state: '', birthYear: null, nsfw: false, enformion: false }

export type Category = 'contact' | 'people' | 'court' | 'watchlist' | 'work' | 'donations' | 'social' | 'web' | 'breaches' | 'enformion'

export type Finding = {
  key: string
  source: string
  category: Category
  title: string
  fields: [string, string][]
  url: string
  address: string
  relation: string
  group: string
  strength: 'likely' | 'possible'
  reasons: string[]
  retrieved: string
  /** What the person decided. Unset means not reviewed. */
  verdict?: 'yes' | 'no'
  manual?: boolean
}

export type SourceStatus = { status: 'running' | 'done' | 'failed' | 'skipped'; message: string; count: number }

export type Report = {
  version: 1
  created: string
  query: Query
  findings: Finding[]
  statuses: Record<string, SourceStatus>
  notes: string
}

export const CATEGORIES: { id: Category; label: string }[] = [
  { id: 'contact', label: 'Contact & Addresses' },
  { id: 'people', label: 'Relatives & Associates' },
  { id: 'court', label: 'Court & Criminal' },
  { id: 'watchlist', label: 'Watchlists' },
  { id: 'work', label: 'Work & Licences' },
  { id: 'donations', label: 'Donations' },
  { id: 'social', label: 'Social' },
  { id: 'web', label: 'Web & News' },
  { id: 'breaches', label: 'Breaches' },
  { id: 'enformion', label: 'EnformionGO' },
]

export type Level = 'confirmed' | 'likely' | 'possible' | 'rejected'

export const level = (f: Finding): Level => (f.verdict === 'yes' ? 'confirmed' : f.verdict === 'no' ? 'rejected' : f.strength)

/** Counts towards the summary and exports by default: confirmed, or likely and not rejected. */
export const trusted = (f: Finding) => level(f) === 'confirmed' || level(f) === 'likely'

/** EnformionGO's terms forbid storing its results or merging them with other data. */
export const storable = (f: Finding) => f.category !== 'enformion'

/** A category's findings. Anything with an address also belongs under contact. */
export const inCategory = (f: Finding, category: Category) => f.category === category || (category === 'contact' && !!f.address && storable(f))

/** A report as it may be written to disk. */
export function savable(report: Report): Report {
  const statuses = { ...report.statuses }
  if (statuses.enformion?.status === 'done') statuses.enformion = { status: 'skipped', count: 0, message: 'Results are not saved. Search again to see them.' }
  return { ...report, findings: report.findings.filter(storable), statuses }
}

const ORDER: Record<Level, number> = { confirmed: 0, likely: 1, possible: 2, rejected: 3 }
export const ranked = (findings: Finding[]) => [...findings].sort((a, b) => ORDER[level(a)] - ORDER[level(b)])

/** Sets or clears a decision. Deciding a profile decides everything found through it (its group);
 *  deciding one relative or account listed under it decides only that record. */
export function judge(report: Report, key: string, verdict: Finding['verdict']): Report {
  const target = report.findings.find((f) => f.key === key)
  if (!target) return report
  // A group's first record is the profile the others were found through.
  const profile = !!target.group && report.findings.find((f) => f.group === target.group) === target
  const same = (f: Finding) => f.key === key || (profile && f.group === target.group)
  return { ...report, findings: report.findings.map((f) => (same(f) ? { ...f, verdict } : f)) }
}

export function queryName(q: Query) {
  return [q.first, q.middle, q.last].filter(Boolean).join(' ') || q.email || q.phone || q.username || q.address
}

/** A person's name as a new search: the first and last words, the rest as the middle name. */
export function nameQuery(name: string): Query {
  const words = name.trim().split(/\s+/)
  const first = words.shift() ?? ''
  const last = words.pop() ?? ''
  return { ...emptyQuery, first, middle: words.join(' '), last }
}

export function isSearchable(q: Query) {
  return !!(q.last || q.email || q.phone || q.username || q.address)
}

const PHONE_TYPES: Record<string, string> = {
  MOBILE: 'Mobile',
  FIXED_LINE: 'Landline',
  FIXED_LINE_OR_MOBILE: 'Landline or mobile',
  TOLL_FREE: 'Toll free',
  PREMIUM_RATE: 'Premium rate',
  VOIP: 'Internet (VoIP)',
  PAGER: 'Pager',
}

/** What a number says on its own, worked out on this computer. No free source names its owner. */
export function phoneFinding(phone: string, now: string): Finding | null {
  const parsed = parsePhoneNumberFromString(phone, 'US')
  if (!parsed?.isPossible()) return null
  const country = parsed.country ? (new Intl.DisplayNames(['en'], { type: 'region' }).of(parsed.country) ?? parsed.country) : ''
  const fields: [string, string][] = [
    ['International form', parsed.formatInternational()],
    ['Country', country],
    ['Line type', PHONE_TYPES[parsed.getType() ?? ''] ?? 'Unknown'],
    ['Valid number', parsed.isValid() ? 'Yes' : 'No: not an assigned range'],
  ]
  return {
    key: 'phone',
    source: 'phone',
    category: 'contact',
    title: parsed.formatNational(),
    fields: fields.filter(([, v]) => v),
    url: '',
    address: '',
    relation: '',
    group: '',
    strength: 'likely',
    reasons: ['The number you entered'],
    retrieved: now,
  }
}

export const newReport = (query: Query, now = new Date().toISOString()): Report => {
  const phone = query.phone ? phoneFinding(query.phone, now) : null
  return { version: 1, created: now, query, findings: phone ? [phone] : [], statuses: {}, notes: '' }
}

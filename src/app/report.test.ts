import { describe, expect, it } from 'vitest'
import { blocks, html, render } from './export'
import { links } from './links'
import { emptyQuery, inCategory, judge, level, nameQuery, newReport, phoneFinding, savable, trusted, type Finding, type Report } from './report'

const finding = (key: string, extra: Partial<Finding> = {}): Finding => ({
  key,
  source: 'test',
  category: 'court',
  title: key,
  fields: [['Detail', '<script>alert(1)</script>']],
  url: 'https://example.com/?a="><img>',
  address: '',
  relation: '',
  group: '',
  strength: 'possible',
  reasons: ['Same name'],
  retrieved: '2026-01-02T00:00:00Z',
  ...extra,
})

const report = (): Report => ({
  ...newReport({ ...emptyQuery, first: 'Alex', last: 'Example' }, '2026-01-02T00:00:00Z'),
  findings: [finding('maybe'), finding('likely', { strength: 'likely' }), finding('parent', { group: 'Q1' }), finding('child', { group: 'Q1', category: 'people' })],
})

const titles = (r: Report, possible: boolean) => blocks(r, possible).map((b) => b.title)

describe('decisions', () => {
  it('leaves possible matches out until confirmed', () => {
    expect(report().findings.filter(trusted).map((f) => f.key)).toEqual(['likely'])
    expect(titles(report(), false)).not.toContain('maybe')
    expect(titles(report(), true)).toContain('maybe')
    expect(titles(judge(report(), 'maybe', 'yes'), false)).toContain('maybe')
  })

  it('decides only the one relative when a relative is rejected', () => {
    const one = judge(report(), 'child', 'no')
    expect(one.findings.filter((f) => f.verdict).map((f) => f.key)).toEqual(['child'])
  })

  it('never exports a rejected record, and a profile decides its group', () => {
    const rejected = judge(report(), 'parent', 'no')
    expect(rejected.findings.filter((f) => level(f) === 'rejected').map((f) => f.key)).toEqual(['parent', 'child'])
    expect(titles(rejected, true)).not.toContain('child')
    expect(judge(rejected, 'parent', undefined).findings.every((f) => !f.verdict)).toBe(true)
  })
})

describe('EnformionGO results', () => {
  const paid = (): Report => ({
    ...report(),
    findings: [...report().findings, finding('paid-card', { category: 'enformion', strength: 'likely', address: '1 Secret St', verdict: 'yes' })],
    statuses: { enformion: { status: 'done', message: '', count: 1 } },
  })

  it('are never saved, exported or filed with other records', async () => {
    const kept = savable(paid())
    expect(JSON.stringify(kept)).not.toContain('Secret')
    expect(kept.statuses.enformion?.status).toBe('skipped')
    for (const format of ['html', 'json'] as const) expect(new TextDecoder().decode(await render(paid(), format, true))).not.toContain('Secret')
    expect(paid().findings.filter((f) => inCategory(f, 'contact'))).toEqual([])
  })
})

describe('exports', () => {
  it('escapes provider text', () => {
    const out = html(report(), true)
    expect(out).not.toContain('<script>')
    expect(out).not.toContain('<img>')
  })

  it('writes each format', async () => {
    const decode = (b: Uint8Array) => new TextDecoder().decode(b)
    expect(decode(await render(report(), 'pdf', true)).startsWith('%PDF')).toBe(true)
    expect(JSON.parse(decode(await render(report(), 'json', false))).findings).toHaveLength(1)
    expect(decode(await render(report(), 'html', false))).toContain('Fair Credit Reporting Act')
  }, 30000)
})

describe('inputs', () => {
  it('reads a phone number locally', () => {
    const found = phoneFinding('(202) 456-1111', 'now')
    expect(found?.title).toBe('(202) 456-1111')
    expect(found?.fields).toContainEqual(['Country', 'United States'])
    expect(phoneFinding('12', 'now')).toBeNull()
  })

  it('splits a name for a follow-up search', () => {
    expect(nameQuery('Sam Q. Public Example')).toMatchObject({ first: 'Sam', middle: 'Q. Public', last: 'Example' })
  })

  it('builds only https links, with input escaped', () => {
    const all = links({ ...emptyQuery, first: 'Alex', last: "O'Example & co", phone: '202-456-1111', email: 'a@example.com', username: 'a_b', address: '1 Test St?x=#', city: 'Austin', state: 'TX' })
    expect(all.length).toBeGreaterThan(20)
    for (const link of all) {
      const url = new URL(link.url)
      expect(url.protocol).toBe('https:')
      expect(link.url).not.toMatch(/ |x=#/)
    }
    expect(all.find((l) => l.label === 'FastPeopleSearch')?.url).toContain('/name/alex-o-example-co_austin-tx')
    expect(links(emptyQuery)).toEqual([])
  })
})

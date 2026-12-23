// Report exports. Only confirmed and likely records unless possible matches are asked for;
// records marked "not them" are never included.
import { CATEGORIES, NOTICE, inCategory, level, queryName, ranked, storable, trusted, type Report } from './report'

export const FORMATS = ['pdf', 'html', 'json'] as const
export type Format = (typeof FORMATS)[number]

export function exported(report: Report, possible: boolean) {
  return report.findings.filter((f) => storable(f) && (trusted(f) || (possible && level(f) === 'possible')))
}

type Block = { heading?: string; title?: string; lines: string[] }

export function blocks(report: Report, possible: boolean): Block[] {
  const findings = exported(report, possible)
  const q = report.query
  const out: Block[] = [
    {
      title: `Simple ID report: ${queryName(q)}`,
      lines: [
        NOTICE,
        `Created ${report.created.slice(0, 10)}`,
        possible ? 'Includes unreviewed possible matches. They may concern other people.' : 'Confirmed and likely matches only.',
      ],
    },
  ]
  const listed = new Set<string>()
  for (const { id, label } of CATEGORIES) {
    const items = ranked(findings.filter((f) => inCategory(f, id) && !listed.has(f.key)))
    if (!items.length) continue
    out.push({ heading: label, lines: [] })
    for (const f of items) {
      listed.add(f.key)
      out.push({
        title: f.relation ? `${f.title} (${f.relation})` : f.title,
        lines: [
          `Match: ${level(f)}. ${f.reasons.join('; ')}`,
          ...(f.address ? [`Address: ${f.address}`] : []),
          ...f.fields.map(([k, v]) => `${k}: ${v}`),
          `Source: ${f.source}, retrieved ${f.retrieved.slice(0, 10)}`,
          ...(f.url ? [f.url] : []),
        ],
      })
    }
  }
  if (report.notes.trim()) out.push({ heading: 'Notes', lines: [report.notes] })
  const gaps = Object.entries(report.statuses).filter(([, s]) => s.status !== 'done')
  if (gaps.length) out.push({ heading: 'Sources not searched', lines: gaps.map(([id, s]) => `${id}: ${s.message || s.status}`) })
  return out
}

const escape = (s: string) => s.replace(/[&<>"']/g, (c) => `&#${c.charCodeAt(0)};`)

export function html(report: Report, possible: boolean) {
  const body = blocks(report, possible)
    .map((b) => (b.heading ? `<h2>${escape(b.heading)}</h2>` : b.title ? `<h3>${escape(b.title)}</h3>` : '') + b.lines.map((l) => `<p>${escape(l)}</p>`).join(''))
    .join('\n')
  return `<!doctype html><meta charset="utf-8"><meta http-equiv="Content-Security-Policy" content="default-src 'none'; style-src 'unsafe-inline'"><title>Simple ID report</title><style>body{font:14px/1.5 system-ui,sans-serif;max-width:46rem;margin:2rem auto;padding:0 1rem}p{margin:.15rem 0;white-space:pre-wrap;overflow-wrap:anywhere}h2{border-bottom:1px solid #ccc;margin-top:2rem}</style>\n${body}\n`
}

async function pdf(report: Report, possible: boolean): Promise<Uint8Array> {
  const maker = (await import('pdfmake/build/pdfmake')).default
  const fonts = (await import('pdfmake/build/vfs_fonts')).default
  const content = blocks(report, possible).flatMap((b) => [
    ...(b.heading ? [{ text: b.heading, fontSize: 14, bold: true, margin: [0, 14, 0, 4] as [number, number, number, number] }] : []),
    ...(b.title ? [{ text: b.title, fontSize: 11, bold: true, margin: [0, 8, 0, 2] as [number, number, number, number] }] : []),
    ...b.lines.map((text) => ({ text, fontSize: 9 })),
  ])
  const doc = maker.createPdf({ content }, undefined, undefined, fonts)
  return new Promise((resolve) => doc.getBuffer(resolve))
}

export async function render(report: Report, format: Format, possible: boolean): Promise<Uint8Array> {
  if (format === 'pdf') return pdf(report, possible)
  const text = format === 'html' ? html(report, possible) : JSON.stringify({ notice: NOTICE, created: report.created, query: report.query, findings: exported(report, possible), notes: report.notes }, null, 2)
  return new TextEncoder().encode(text)
}

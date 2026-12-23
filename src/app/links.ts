// One-click searches on sites that have no free API, or do not allow programs to read them. They
// open in the browser; nothing is fetched by the app. A site may change its address format.
import { parsePhoneNumberFromString } from 'libphonenumber-js/max'
import type { Query } from './report'

export type Link = { group: string; label: string; url: string }

const e = encodeURIComponent
const slug = (s: string) => s.trim().toLowerCase().replace(/[^\p{L}\p{N}]+/gu, '-').replace(/^-|-$/g, '')
const web = (terms: string) => `https://duckduckgo.com/?q=${e(terms)}`
const google = (terms: string) => `https://www.google.com/search?q=${e(terms)}`

export function links(q: Query): Link[] {
  const out: Link[] = []
  const add = (group: string, label: string, url: string) => out.push({ group, label, url })
  const place = [q.city, q.state].filter(Boolean).join(', ')

  if (q.first && q.last) {
    const name = `${q.first} ${q.last}`
    const quoted = `"${name}"`
    const citySt = q.city && q.state ? `_${slug(q.city)}-${slug(q.state)}` : q.state ? `_${slug(q.state)}` : ''
    add('People search', 'TruePeopleSearch', `https://www.truepeoplesearch.com/results?name=${e(name)}${place ? `&citystatezip=${e(place)}` : ''}`)
    add('People search', 'FastPeopleSearch', `https://www.fastpeoplesearch.com/name/${slug(name)}${citySt}`)
    add('People search', 'CyberBackgroundChecks', `https://www.cyberbackgroundchecks.com/people/${slug(name)}${q.state ? `/${slug(q.state)}` : ''}`)

    add('People search', 'Whitepages', `https://www.whitepages.com/name/${e(name.replace(/\s+/g, '-'))}${q.city && q.state ? `/${e(q.city.replace(/\s+/g, '-'))}-${q.state}` : q.state ? `/${q.state}` : ''}`)
    add('People search', 'ThatsThem', `https://thatsthem.com/name/${e(name.replace(/\s+/g, '-'))}${q.city && q.state ? `/${e(q.city.replace(/\s+/g, '-'))}-${q.state}` : ''}`)
    add('People search', 'Spokeo', `https://www.spokeo.com/${e(name.replace(/\s+/g, '-'))}`)
    add('People search', 'Radaris', `https://radaris.com/p/${e(q.first)}/${e(q.last)}/`)
    add('People search', 'USPhoneBook', `https://www.usphonebook.com/${slug(name)}`)

    add('Court & criminal', 'Sex offender registry (NSOPW)', 'https://www.nsopw.gov/search-public-sex-offender-registries')
    add('Court & criminal', 'Victim notification / custody (VINELink)', 'https://vinelink.vineapps.com/')
    add('Court & criminal', 'Federal court cases (PACER locator)', 'https://pcl.uscourts.gov/')
    add('Court & criminal', `${q.state || 'State'} court case search`, web(`${q.state} official court case search by name`))
    add('Court & criminal', `${q.state || 'State'} prison inmate search`, web(`${q.state} department of corrections inmate search`))
    add('Court & criminal', 'Interpol red notices', 'https://www.interpol.int/en/How-we-work/Notices/Red-Notices/View-Red-Notices')

    add('Family & history', 'FamilySearch records', `https://www.familysearch.org/search/record/results?q.givenName=${e(q.first)}&q.surname=${e(q.last)}${q.state ? `&q.residencePlace=${e(q.state)}` : ''}`)
    add('Family & history', 'Find a Grave', `https://www.findagrave.com/memorial/search?firstname=${e(q.first)}&lastname=${e(q.last)}`)
    add('Family & history', 'Obituaries (may list relatives)', google(`${quoted} obituary ${place}`.trim()))

    add('Work & money', 'SEC company filings', `https://www.sec.gov/edgar/search/#/q=${e(quoted)}`)
    add('Work & money', 'Company officers (OpenCorporates)', `https://opencorporates.com/officers?q=${e(name)}`)
    add('Work & money', 'Property records', web(`${quoted} ${place} county assessor property records`))

    add('Social & web', 'Web search', web(`${quoted} ${place}`.trim()))
    add('Social & web', 'Google', google(`${quoted} ${place}`.trim()))
    add('Social & web', 'LinkedIn', `https://www.linkedin.com/search/results/people/?keywords=${e(name)}`)
    add('Social & web', 'Facebook', `https://www.facebook.com/search/people/?q=${e(name)}`)
    add('Social & web', 'X', `https://x.com/search?q=${e(quoted)}&f=user`)
    add('Social & web', 'Instagram', google(`site:instagram.com ${quoted}`))
  }

  if (q.phone) {
    const parsed = parsePhoneNumberFromString(q.phone, 'US')
    const national = parsed?.country === 'US' || parsed?.countryCallingCode === '1' ? String(parsed.nationalNumber) : ''
    if (national.length === 10) {
      const dashed = `${national.slice(0, 3)}-${national.slice(3, 6)}-${national.slice(6)}`
      add('Phone owner', 'TruePeopleSearch (phone)', `https://www.truepeoplesearch.com/results?phoneno=${national}`)
      add('Phone owner', 'FastPeopleSearch (phone)', `https://www.fastpeoplesearch.com/${dashed}`)
      add('Phone owner', 'USPhoneBook (phone)', `https://www.usphonebook.com/${dashed}`)
      add('Phone owner', 'ThatsThem (phone)', `https://thatsthem.com/phone/${dashed}`)
      add('Phone owner', 'Web search for the number', web(`"${dashed}" OR "(${national.slice(0, 3)}) ${dashed.slice(4)}"`))
    } else {
      add('Phone owner', 'Web search for the number', web(`"${q.phone}"`))
    }
  }

  if (q.email) {
    add('Email', 'Web search for the address', web(`"${q.email}"`))
    add('Email', 'Have I Been Pwned', 'https://haveibeenpwned.com/')
  }

  if (q.username) {
    add('Username', 'Web search for the username', web(`"${q.username}"`))
    add('Username', 'Reddit', `https://www.reddit.com/user/${e(q.username)}`)
  }

  if (q.address) {
    const full = [q.address, q.city, q.state].filter(Boolean).join(', ')
    add('Address', 'TruePeopleSearch (residents)', `https://www.truepeoplesearch.com/resultaddress?streetaddress=${e(q.address)}&citystatezip=${e(place)}`)
    add('Address', 'Map', `https://www.openstreetmap.org/search?query=${e(full)}`)
    add('Address', 'Property records', web(`"${q.address}" ${place} county assessor property records`))
  }
  return out
}

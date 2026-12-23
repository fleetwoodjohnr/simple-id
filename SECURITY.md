# Security and privacy

Simple ID has not had an independent security review.

## What leaves your computer

A search sends parts of what you typed, directly from your computer, to the services below. Each sees
your IP address. There is no Simple ID server, account or telemetry.

| Sent | To |
|---|---|
| Name, city, state, and any email, phone, username or address | www.bing.com, or api.tavily.com once you add its key |
| Name, city and state | news.google.com |
| Name and state | data.colorado.gov, data.ct.gov, data.delaware.gov, data.illinois.gov, data.ny.gov, health.data.ny.gov, data.oregon.gov, data.texas.gov, data.wa.gov, data.kingcounty.gov, api.open.fec.gov, npiregistry.cms.hhs.gov |
| Name | api.fbi.gov, www.bop.gov, www.courtlistener.com, www.wikidata.org, pub.orcid.org, api.github.com, public.api.bsky.app, mastodon.social, api.stackexchange.com |
| Name, city, state, email and phone, **only when switched on** | devapi.enformion.com, with your account's name and password |
| Nothing (lists are downloaded, then searched locally) | sanctionslistservice.ofac.treas.gov, oig.hhs.gov |
| Email address | api.xposedornot.com, api.github.com |
| SHA-256 of the email address | api.gravatar.com |
| Domain of a private email address | rdap.org and the registry it redirects to |
| Username, usernames guessed from the name, and the part of the email before `@` | each of about 590 websites in the WhatsMyName dataset |
| Street address | geocoding.geo.census.gov |
| Version check | github.com |

A username search, including the guessed ones that run for any name or email search, is visible to every site checked; some are dating or, if you turn them on, adult
sites. Search Links send your terms to the site only when you click one.

## Storage

- Reports, notes, decisions and API keys are in one SQLCipher database. Its random 256-bit key is
  wrapped with Argon2id (64 MiB, three passes, four lanes) and AES-256-GCM, once by the password and
  once by the recovery key. Losing both loses the data.
- The workspace locks after ten idle minutes. While unlocked, a compromised operating system or a
  process with your access can read it. No claim is made about swap, screenshots or memory erasure.
- EnformionGO results are held in the window's memory only: not saved, not exported.
- Exports are plain files. The downloaded OFAC and HHS lists are public data, cached unencrypted.
- Deleting a report removes it from the database; it is not a guarantee against disk forensics.

## Network and window

- Only the Rust side reaches the network: HTTPS, size limits and timeouts. The window's content
  security policy allows no remote connections, scripts or images.
- Result links open in your browser only if they are `http` or `https`.

## Updates

The release information is signed offline and checked against keys built into the app before any
download. Information older than already seen, expired information and lower versions are refused;
each download must have a valid signature and match the signed SHA-256. CI holds no signing key.

## Reporting

Open a GitHub issue asking for a private contact. Do not put vulnerability details or anyone's personal
data in the issue.

Rust dependency advisories are checked with `cargo audit`. Six warnings remain open, from the GTK and
desktop stack, including RUSTSEC-2024-0429 in `glib` on Linux.

# Simple ID

[Releases](https://github.com/fleetwoodjohnr/simple-id/releases) · [Release notes](RELEASE_NOTES.md) · [Security and privacy](SECURITY.md)
[![Desktop checks](https://github.com/fleetwoodjohnr/simple-id/actions/workflows/ci.yml/badge.svg)](https://github.com/fleetwoodjohnr/simple-id/actions/workflows/ci.yml)

Simple ID searches public records and open sources about a person and collects the results in one
report. Enter a name, email address, phone number, username or street address. It runs on Linux and
keeps saved reports encrypted on your computer.

![A report, shown with made-up data](docs/report.png)

> Simple ID is not a consumer reporting agency. Its results are not a consumer report under the Fair
> Credit Reporting Act and must not be used to decide on employment, housing, credit, insurance or
> any other eligibility. Use it lawfully, and not to stalk or harass anyone.

## What it can and cannot find

It searches the web and news, official records and open sources. How much comes back depends on the
person: their web presence, the states they have lived in and the keys you add. **A name alone finds
far less than a name with a city, state, email or phone number.**

| You enter | Searched |
|---|---|
| Name | Web and news; licence, business and booking records of CO, CT, DE, IL, NY, OR, TX and WA; FBI Wanted, federal inmates, OFAC sanctions, HHS exclusions, CourtListener, FEC donations, NPI medical licences; Wikidata, ORCID, GitHub, Bluesky, Mastodon, Stack Overflow; usernames guessed from the name, kept only if the page shows the full name |
| Email | Web search, XposedOrNot breaches, Gravatar, GitHub, registration of a private domain, and the part before `@` as a username on about 590 sites |
| Username | Web search and about 590 sites, using the [WhatsMyName](https://github.com/WebBreacher/WhatsMyName) dataset |
| Phone | Web search; country and line type, worked out offline |
| Street address | Web search and the US Census geocoder |

**Addresses, phone numbers and relatives of private people** are mostly not published for free. With
your own [EnformionGO](https://go.enformion.com/) account, switched on per search, Simple ID asks
their people search too. Those results appear on their own tab and are **never saved or exported**,
because their API terms forbid storing or merging them. A report's **Search Links** also open free
people-search, court, registry and family-history sites in your browser.

Coverage is mainly the United States. There are no open state records here for the other states.

## Reading a report

A shared name does not make two records the same person. Each result is marked:

- **Possible match** — same name or username only.
- **Likely match** — also agrees on a city, birth year or full middle name, or on state and middle initial.
- **Confirmed** / **Not them** — your decision.

Only confirmed and likely results appear in the summary and in exports, unless you choose *Include
possible matches*. Court stories from web and news search always start as possible. The **Sources** tab lists what was searched, what found nothing, what was skipped
and what failed. "Nothing found" never means nothing exists.

## Install

Download from [Releases](https://github.com/fleetwoodjohnr/simple-id/releases):

- **Fedora, openSUSE** — RPM.
- **Debian, Ubuntu** — DEB.
- **Other distributions** — AppImage.

Each comes for `x86_64` and `aarch64`. Windows and macOS are no longer built; 0.1.0 was their last
release.

Versions from 0.2.0 check GitHub for updates once a day (Settings → Updates) and install them after
verifying their signature. 0.1.0 has no updater: install 0.2.0 by hand.

## First use

1. Choose a password of 12 characters or more and save the recovery key it shows once.
2. Fill in what you know and press **Search**.
3. Review possible matches. Adding a decision, note or finding saves the report; **Save report**
   saves one you have not changed.
4. Export as PDF, HTML or JSON. **Exported files are not encrypted.**

Keys, entered in Settings and stored in the encrypted database:

- [Tavily](https://app.tavily.com/) — **recommended**. Free, 1,000 searches a month, no card; one
  person takes about ten. Without it web search uses Bing's RSS feed, which often returns nothing
  relevant.
- [CourtListener token](https://www.courtlistener.com/register/) — free, required for court records.
- [api.data.gov key](https://api.data.gov/signup/) — free, for donations; without it the shared demo
  key runs out quickly.
- [EnformionGO](https://go.enformion.com/) access profile name and password — 100 free matches a
  month, then paid; signup may ask for a card. Its terms are written for business use and forbid use
  for any purpose the FCRA covers.

The Bing and Google News feeds are offered by their owners for personal feed readers only.

Shortcuts: Ctrl + K new search, Ctrl + L lock, Ctrl + B sidebar. The app locks after ten
minutes without input.

Data lives in `~/.local/share/dev.simpleid.desktop`. Cases made with 0.1.0 stay on disk but are not
shown by 0.2.0.

## Build and test

Node.js 24, Rust 1.90 or later, the [Tauri prerequisites](https://v2.tauri.app/start/prerequisites/)
and a full Perl for the bundled OpenSSL. On Fedora with the minimal Perl and system OpenSSL headers,
`export OPENSSL_NO_VENDOR=1` (the build then depends on the system's OpenSSL).

```sh
npm ci
npm run tauri dev
npm test
node --test scripts/release-manifest.test.mjs
cargo test --workspace --locked
```

- Live check of every source, with test and public-figure inputs:
  `cargo test -p simple-id live -- --ignored --nocapture`
- Desktop workflow (Linux): build with `npm run build && cargo build -p simple-id --features tauri/custom-protocol`,
  then `bash e2e/run.sh`. Needs tauri-driver 2.x, WebKitWebDriver, Xvfb and ImageMagick.
- Update rehearsal (Linux): `scripts/update-rehearsal.sh` builds two versions with a throwaway key and
  checks that bad releases are refused and a good one installs.

## Release

1. Set the version in `package.json`, `package-lock.json`, `Cargo.toml` and `src-tauri/tauri.conf.json`;
   update `RELEASE_NOTES.md`.
2. Push a `vX.Y.Z` tag. The Release workflow builds both architectures and leaves a **draft**.
3. On the computer with the release key: `scripts/sign-release.sh vX.Y.Z`. It checks build provenance,
   signs and publishes. The signed release information lasts 180 days; renew it with
   `scripts/sign-release.sh --refresh vX.Y.Z`.

The keys are in `~/.config/simple-id-release/` and nowhere else. **Back that folder up.** If both the
active and spare key are lost, installed copies can never update again.

## Licence

MIT or Apache-2.0. `src-tauri/data/wmn-data.json` is from the WhatsMyName project, © Micah Hoffman,
[CC BY-SA 4.0](https://creativecommons.org/licenses/by-sa/4.0/). The crypto crate and interface
components derive from Simple Vault; the updater from Simple Files and Simple Vault.

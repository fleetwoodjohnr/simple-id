# Simple-ID

[Releases](https://github.com/fleetwoodjohnr/simple-id/releases) · [Release notes](RELEASE_NOTES.md) · [Security and privacy](SECURITY.md)
[![Desktop checks](https://github.com/fleetwoodjohnr/simple-id/actions/workflows/ci.yml/badge.svg)](https://github.com/fleetwoodjohnr/simple-id/actions/workflows/ci.yml)

Simple-ID searches public records and open sources about a person and collects the results in one
report. Enter a name, email address, phone number, username or street address. It runs on Windows,
macOS and Linux, and keeps saved reports encrypted on your computer.

![A report, shown with made-up data](docs/report.png)

> Simple-ID is not a consumer reporting agency. Its results are not a consumer report under the Fair
> Credit Reporting Act and must not be used to decide on employment, housing, credit, insurance or
> any other eligibility. Use it lawfully, and not to stalk or harass anyone.

## What it can and cannot find

It uses only free official and open sources. Commercial people-search services buy their data from
brokers; Simple-ID does not. Expect good results for court, wanted and sanctions records,
professional licences, donations, usernames and email exposure. **Relatives and address history of
ordinary private people are mostly not available for free.** Family links come only for publicly
notable people (Wikidata). For the rest, a report's **Search Links** open free people-search, court,
sex-offender registry and family-history sites in your browser, and **Add finding** records what you
find there.

| You enter | Searched automatically |
|---|---|
| Name (with city, state, birth year to narrow) | FBI Wanted, Federal Bureau of Prisons inmate locator, OFAC sanctions, HHS exclusions list, CourtListener, FEC donations, NPI medical licences, Wikidata, ORCID, GitHub |
| Email | XposedOrNot breaches, Gravatar, GitHub, registration of a private domain |
| Username | About 600 sites, using the [WhatsMyName](https://github.com/WebBreacher/WhatsMyName) dataset |
| Phone | Country and line type, worked out offline. No free source names the owner |
| Street address | US Census geocoder |

Coverage is mainly the United States.

## Reading a report

A shared name does not make two records the same person. Each result is marked:

- **Possible match** — same name or username only.
- **Likely match** — also agrees on a city, birth year or full middle name, or on state and middle initial.
- **Confirmed** / **Not them** — your decision.

Only confirmed and likely results appear in the summary and in exports, unless you choose *Include
possible matches*. The **Sources** tab lists what was searched, what found nothing, what was skipped
and what failed. "Nothing found" never means nothing exists.

## Install

Download from [Releases](https://github.com/fleetwoodjohnr/simple-id/releases):

- **Windows** — `x86_64` EXE or MSI for Intel and AMD, `aarch64` EXE for Windows on Arm.
- **macOS** — the universal DMG.
- **Linux** — RPM (Fedora), DEB (Debian, Ubuntu) or AppImage, `x86_64` or `aarch64`.

Windows builds have no publisher signature and the Mac build is ad hoc signed without notarisation,
so both systems will warn you on first start.

Versions from 0.2.0 check GitHub for updates once a day (Settings → Updates) and install them after
verifying their signature. 0.1.0 has no updater: install 0.2.0 by hand.

## First use

1. Choose a password of 12 characters or more and save the recovery key it shows once.
2. Fill in what you know and press **Search**.
3. Review possible matches. Adding a decision, note or finding saves the report; **Save report**
   saves one you have not changed.
4. Export as PDF, HTML or JSON. **Exported files are not encrypted.**

Optional free keys, entered in Settings, are stored in the encrypted database:

- [CourtListener token](https://www.courtlistener.com/register/) — required for court records.
- [api.data.gov key](https://api.data.gov/signup/) — for donations; without it the shared demo key runs out quickly.

Shortcuts: Ctrl/⌘ + K new search, Ctrl/⌘ + L lock, Ctrl/⌘ + B sidebar. The app locks after ten
minutes without input.

Data lives in `~/.local/share/dev.simpleid.desktop` (Linux), `%LOCALAPPDATA%\dev.simpleid.desktop`
(Windows) or `~/Library/Application Support/dev.simpleid.desktop` (macOS). Cases made with 0.1.0 stay
on disk but are not shown by 0.2.0.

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
2. Push a `vX.Y.Z` tag. The Release workflow builds every platform and leaves a **draft**.
3. On the computer with the release key: `scripts/sign-release.sh vX.Y.Z`. It checks build provenance,
   signs and publishes. The signed release information lasts 180 days; renew it with
   `scripts/sign-release.sh --refresh vX.Y.Z`.

The keys are in `~/.config/simple-id-release/` and nowhere else. **Back that folder up.** If both the
active and spare key are lost, installed copies can never update again.

## Licence

MIT or Apache-2.0. `src-tauri/data/wmn-data.json` is from the WhatsMyName project, © Micah Hoffman,
[CC BY-SA 4.0](https://creativecommons.org/licenses/by-sa/4.0/). The crypto crate and interface
components derive from Simple Vault; the updater from Simple Files and Simple Vault.

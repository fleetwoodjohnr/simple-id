# Architecture and developer reference

```mermaid
flowchart LR
 UI[Local React webview] -->|Tauri IPC| Host[Rust command handlers]
 Host -->|session token| Catalog[Encrypted catalog]
 Catalog -->|case key| DB[Encrypted evidence journal]
 Host -->|single organization ID| Providers[SEC or GLEIF]
 Providers -->|selected fields and digest| DB
 DB -->|case view| UI
 UI -->|reviewed report bytes| Save[Native save dialog]
 Host -->|encrypted package| Save
```

## Commands

Only the local main window receives the six application permissions. Path selection takes place in Rust. Commands reject on error. Rejected requests do not return provider bodies or local paths.

| Command | Inputs | Result |
|---|---|---|
| initialized | none | Whether the keys file exists |
| unlock | password, create flag | Workspace view and a one-time recovery string on creation |
| action | token, case ID, operation, data | Updated view or null for touch |
| package_case | token, independent password, importing flag | View after backup or restored copy |
| export | token, extension, bytes | Completion after a native file dialog |
| lock | none | Drops the session |

A view carries the token, case summaries, active case ID if selected, and the active journal newest first. Create takes name and purpose. Select and archive use a case ID. Lookup requires provider, identifier, organization acknowledgement and an SEC contact when applicable. Manual, note, review, link and task append observations. Reviews and links reference an existing source or manual entry by integer ID. Touch refreshes inactivity tracking.

## Storage

The OS app-local folder for dev.simpleid.desktop contains keys, index.db and opaque case files. SQLCipher schema version 1 uses a catalog of cases with encrypted names, purposes, archived flags and random database keys. Each case has an entries table keyed by integer ID with kind, JSON body and UTC creation timestamp. The kind and ID index supports filtering. The current application loads the active case in memory. Newer versions are rejected.

A .sidcase file holds a 32-byte salt followed by an authenticated Simple Vault stream with Simple-ID v1 context. Its JSON contains a sidcase-1 marker, name, purpose and entry list. Restore validates size, entry order, field types and evidence references and creates a fresh database. Maximum package size is 16 MiB. Keep original files until the restored copy has been checked.

## Source compatibility

| Source | Request and result | Access |
|---|---|---|
| [SEC EDGAR](https://www.sec.gov/search-filings/edgar-application-programming-interfaces) | Company CIK, latest form, accession, filing date, industry and incorporation | Free. Administrative contact in the user agent under the [SEC access policy](https://www.sec.gov/search-filings/edgar-search-assistance/accessing-edgar-data). Live testing pending. |
| [GLEIF](https://www.gleif.org/en/lei-data/gleif-api) | LEI, legal name, jurisdiction, status and last update | Free. [Data terms](https://www.gleif.org/en/meta/lei-data-terms-of-use/). Live corporate lookup tested. |
| Local manual evidence | User-entered observation, source, URL, identifier and optional date | No requests. Accuracy and authorization require review. |
| Local phone metadata | International formatting and numbering-plan classification | Offline libphonenumber-js. Carrier and subscriber unknown. |

Requests are limited to fixed HTTPS origins with redirects disabled, one start per second, a 20-second timeout and an 8 MB response cap. Store selected fields, timestamps, URL and SHA-256 of the response. The hash does not reconstruct the response. No other API integrations are enabled.

To add an organization adapter, review and document terms, pricing, permissible inputs, returned fields, retention and attribution. Add a typed endpoint validator and bounded parser in sources.rs, a UI disclosure, synthetic success and failure tests and an opt-in live contract test. Personal searches require the future consent enforcement service. No third-party extension runtime exists.

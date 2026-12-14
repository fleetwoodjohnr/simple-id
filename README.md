# Simple-ID

[Download Simple-ID v0.1.0](https://github.com/fleetwoodjohnr/simple-id/releases/tag/v0.1.0) · [Release notes](RELEASE_NOTES.md)
[![Desktop checks](https://github.com/fleetwoodjohnr/simple-id/actions/workflows/ci.yml/badge.svg)](https://github.com/fleetwoodjohnr/simple-id/actions/workflows/ci.yml)

Simple-ID is a local desktop workspace for recording authorized research, checking organization records, reviewing evidence and producing cited reports. **0.1.0 is an unsigned development build.** Use synthetic or approved test data. See [implementation status](tasks/todo.md) before evaluating a workflow.

![Synthetic evidence in the Linux desktop test](docs/evidence.png)

## First investigation

1. Create a workspace. Keep the recovery key separate from the device. Either the password or the key unlocks every case.
2. Open **Investigations**, supply a case name and authorized purpose, and create the case. Document consent and limits in Notebook. Archive closes the case. Restore makes it available again.
3. Choose **Search** to enter a manual observation or retrieve an organization by CIK or LEI. The SEC option requires your authorized administrative email. Check exactly which fields will leave the device. Saved evidence remains available offline.
4. In **Public Records**, compare the source, dates, identifiers and limitations. Add a written assessment and grade source reliability and information credibility separately. Verification requires A or B reliability and independent confirmation. This is the analyst’s judgment about the observation. It does not prove personal identity. A later review supersedes an earlier decision and keeps its history. Unrelated observations stay out of reports.
5. Record a documented link from an evidence item in **Relationship Graph**. Drag nodes and use the wheel to zoom. Select an edge or its row to inspect evidence. Graph exports include names. **Timeline** uses the recorded event date when known and collection date otherwise.
6. **Reports** previews the fields included in PDF, DOCX, Markdown, HTML, CSV and JSON. By default names, links and narrative text are withheld. Clear that checkbox to include full citations. Check the preview before saving. Use a new file name. Exported files are readable outside Simple-ID.
7. Under **Investigations**, back up the selected case as a password-protected .sidcase file. This includes the full case, even when report redaction is active. Test import with a new copy. Imported verified assessments require review again. Keep the package password safe.
8. Use Ctrl/⌘ + K for search and Ctrl/⌘ + L to lock. The workspace locks after ten minutes without keyboard or pointer activity. Lock before leaving or suspending the device.

The privacy checklist and profile inventory are manual. Phone, email and domain checks run locally. They cannot identify subscribers or establish account control. Only research your own personal data or information you have documented consent to handle. Never use this build for employment, housing, credit or insurance eligibility decisions.

## Build and test

Install Node.js 24, stable Rust 1.90 or later, full Perl for bundled OpenSSL and the [Tauri native prerequisites](https://v2.tauri.app/start/prerequisites/) for your OS. Linux uses WebKitGTK 4.1. For development on Fedora with the minimal Perl installation and system OpenSSL development libraries, export OPENSSL_NO_VENDOR=1 before Cargo or Tauri commands. This produces a system-specific build.

    npm ci
    npm run tauri dev

For a standalone local test executable with embedded web assets, run

    npm run build
    cargo build --locked -p simple-id --features tauri/custom-protocol
    ./target/debug/simple-id

Run checks with

    npm test
    cargo test --workspace --locked
    npm audit --omit=dev
    cargo audit

On Linux, after building the standalone executable, install tauri-driver, WebKitWebDriver, Xvfb, ImageMagick, dbus-run-session and Python 3. Run `bash e2e/run.sh`. The test uses a private temporary profile and leaves synthetic screenshots in its printed directory. For an optional network test run `cargo test -p simple-id gleif_live -- --ignored`. The optional SEC contract test requires an authorized administrative email in the SIMPLE_ID_SEC_CONTACT environment variable. Only run `cargo test -p simple-id sec_live -- --ignored` if you are authorized to send that contact to SEC EDGAR. Regular tests do not contact providers.

Run `npm run tauri build` for local packaging. Manual workflow dispatch on a branch builds candidate installers. A matching vMAJOR.MINOR.PATCH tag runs the desktop checks, builds ten installers, generates SHA-256 checksums and GitHub provenance, then publishes the release. OS publisher signatures and automatic updates are pending.

## Technical reference

- [Architecture, command interface and source matrix](docs/architecture.md)
- [Security model and known limits](SECURITY.md)
- [Implementation sequence](tasks/plan.md) and [checklist](tasks/todo.md)

Licensed under MIT or Apache-2.0. The crypto crate, styling tokens and WebDriver harness derive from Simple Vault a973712. SQLCipher initialization follows Simple Budget 6b95468. Both projects use the same dual licensing. See LICENSE-MIT and LICENSE-APACHE.

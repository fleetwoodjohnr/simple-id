# Simple-ID acceptance checklist

## Foundation and first investigation

- [x] Standalone repository, Suite desktop shell, theme switch, shortcuts, restricted IPC, CI definition
- [x] SQLCipher case databases and catalog, recovery key, archive, idle lock and encrypted case exchange
- [x] Manual observations, notes, evidence review, corrections, and normalized local search
- [x] Organization lookups by CIK and LEI, with fixed destinations and retrieval metadata
- [x] Live GLEIF organization test
- [x] Synthetic SEC and GLEIF failure cases and optional live SEC test
- [ ] Run live SEC test with an authorized operator contact
- [x] Report preview, optional redaction and PDF, DOCX, Markdown, HTML, CSV and JSON writers
- [ ] Validate all saved formats in native readers, including non-Latin text and hostile input
- [ ] Complete attachments, bookmarks, case tags, retention, deletion, migrations and automatic backups
- [ ] Add OS secret storage, suspend/session lock events and configurable timeout

## Analysis and authorized sources

- [x] Name and repeated identifier warnings with manual claim assessments
- [ ] Indexed fuzzy matching, weighted scoring calibration, contradictory evidence and reversible merge decisions
- [x] Evidence-linked graph, PNG/SVG writers and chronology
- [ ] Graph grouping, saved positions, confidence controls and timeline filters
- [x] Local phone, email and domain checks, profile inventory and manual privacy checklist
- [ ] Enforce documented consent, scope, expiry and revocation before any external personal lookup
- [ ] Source permissions matrix in app, configuration, usage, credits, cancellation, retries and cache
- [ ] Federal awards, publications, sanctions and campaign finance integrations after provider review
- [ ] Review court agreements and jurisdictional limits before implementing restricted adapters
- [ ] Consent-based profile APIs, privacy remediation and authorized monitoring
- [ ] Local and remote AI with citation checks and explicit disclosure controls
- [ ] Complete plugin SDK, restricted runtime, report templates and native Suite handoff

## Production gates

- [x] Linux desktop smoke test with a temporary profile
- [x] Standalone Linux portable archive and workflow test on the development host
- [x] Local unsigned x86-64 RPM and DEB development bundles
- [ ] Test installers on clean Windows, macOS and Linux hosts and supported ARM64 targets
- [ ] Accessibility, adversarial import, large-case performance and independent security reviews
- [ ] Address dependency warnings and verify full vendored OpenSSL builds
- [x] Connect public GitHub repository and start desktop CI
- [ ] Configure signing and provenance verification with protected keys
- [ ] Stable, beta and development signed feeds, rollback protection, backup and migration rehearsals
- [ ] Release documentation, reproducible install matrix and public release
- [x] Local development AppImage workflow test in extract-and-run mode

# Security posture

This development build has not undergone independent security review. Keep production personal information out of it.

- The main storage threat is offline theft of the workspace. SQLCipher protects the catalog and case databases. Random 256-bit keys are wrapped with Argon2id (64 MiB, three passes, four lanes) and AES-256-GCM sealed streams. The password and recovery code independently unwrap the catalog key. Losing both prevents recovery.
- Session tokens restrict command use to an unlocked workspace. Renderer state contains the active case while unlocked. A compromised operating system, keylogger, malicious process with equivalent access or compromised unlocked webview may read it. No guarantee is made about swap, screenshots or memory erasure.
- Native dialogs choose output paths. Reports and graph exports are plaintext. Imported packages authenticate possession of a password, not authorship. Use trusted packages only. Archive retains data. There is no secure deletion or retention scheduler yet.
- A case purpose and an organization confirmation are recorded or requested from the analyst. The app cannot independently validate legal authority. It does not provide external person searches. Manual entries can contain sensitive data. Restrict access and review output carefully.
- Network access in the interface is limited by CSP. Organization requests disclose the selected identifier, network metadata and, for SEC, the contact configured on that request. No analytics, remote AI or update requests are enabled.
- Before public release, resolve or explicitly review Rust dependency warnings, including RUSTSEC-2024-0429 in the GTK stack. Repeat tests against supported OS versions with bundled OpenSSL. Verify platform signing, migration rollback, sensitive-data handling, malicious import behavior and deletion before deployment.

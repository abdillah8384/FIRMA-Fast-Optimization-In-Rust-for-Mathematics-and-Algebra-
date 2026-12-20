# Security Policy — FIRMA v0.4.1

FIRMA follows **First Principles** defense-in-depth engineering to protect users, models, and release artifacts against tampering, injection, and supply-chain compromise.

## Honest Security Boundary (Open Source vs. Encryption)

Source code published in a public GitHub repository **cannot** be kept secret via encryption (any binary must decrypt itself in memory to run, and encrypted source code cannot be audited or built by contributors). Real protection against hackers and malware injection relies on **integrity, least privilege, input validation, and OS-native secret protection**:

1. **Strict Content Security Policy (CSP):**  
   `studio/src-tauri/tauri.conf.json` enforces a strict CSP (`default-src 'self'; script-src 'self'; object-src 'none'; frame-ancestors 'none'; base-uri 'self'`) to block XSS and remote script injection inside the Tauri WebView.
2. **Cryptographic Integrity Verification (SHA-256):**  
   Release builds publish `SHA256SUMS.txt`. The embedded pure-Rust FIPS 180-4 SHA-256 module (`studio/src-tauri/src/security.rs`) verifies files and solver plugins using constant-time digest comparison before loading.
3. **OS-Native Encryption at Rest (Windows DPAPI):**  
   Sensitive local configuration values are protected with Windows DPAPI (`CryptProtectData` / `CryptUnprotectData`), binding encrypted blobs to the current OS user account rather than storing plaintext secrets on disk.
4. **Input & Path Hardening:**  
   - Parser payloads are bounded (`MAX_MODEL_SOURCE_BYTES = 16 MiB`) to prevent DoS/stack-exhaustion attacks.
   - File paths reject null bytes and parent-directory traversal (`..`).
5. **Memory Safety:**  
   Core parsing, IR lowering, routing, and native solvers are implemented in safe Rust (`firma-syntax`, `firma-ir`, `firma-fosi`).

## Verifying Release Integrity

Before running downloaded Windows binaries, verify their SHA-256 checksum against `SHA256SUMS.txt`:

```powershell
Get-FileHash .\FIRMA-Studio-0.4.1-windows-x64-setup.exe -Algorithm SHA256
Get-Content .\SHA256SUMS.txt
```

## Reporting a Vulnerability

Please **do not** open public issues for security vulnerabilities. Report suspected vulnerabilities privately to the repository maintainer with steps to reproduce, affected version (`0.4.1`), and impact assessment.

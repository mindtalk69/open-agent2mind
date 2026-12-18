# Key storage per OS

Type: `wayfinder:task` · Status: open · Assignee: — · Blocked by: —
Map: [open-agent2mind](MAP.md)

## Question

On each OS the shell will run on, can another program running as the same user read a secret the shell stored,
and does the OS prompt first? [Scoped tokens](22-scoped-tokens.md) decided the Core key lives in the OS store
(via the Rust `keyring` crate) with an optional Stronghold password lock; this task turns the assumed behaviour
into facts. HITL: needs the operator's machines.

Use a **dummy secret only** (service `a2m-keytest`, user `probe`, value `not-a-real-key`), never a real token.

Checklist, Linux first, then Windows, then macOS:

1. Store the dummy secret with a minimal `keyring` program (or the shell once it exists).
2. From a different program, read it as the same user, and note whether a prompt appears:
   - Linux desktop (Secret Service): `secret-tool lookup service a2m-keytest username probe`
   - Linux headless (keyutils): `keyctl show @u` and `keyctl print <id>`; also note whether Secret Service is
     available at all
   - Windows (Credential Manager): `cmdkey /list` and a PowerShell read with the CredentialManager module
   - macOS (Keychain): `security find-generic-password -s a2m-keytest -w`
3. Repeat with the Stronghold lock on: confirm the snapshot file cannot be read without the password.
4. Delete the dummy secret.

Record per OS: store used, readable by another program (yes/no), prompt (yes/no), and any setup needed.

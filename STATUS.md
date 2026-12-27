# STATUS — SigmaOS-umask

- Status: Beta
- Implementation: complete
- Tests: `cargo test` — 16 green (6 unit + 10 CLI); clippy `-D warnings` + fmt clean
- Verification: `umask -S` output byte-identical to bash for masks
  0002/0022; symbolic round-trips verified; effective modes correct

## Known limits

- Process-local set only (inherent to umask(2)); no shell-builtin
  persistence — document usage in rc files.
- No who-copy perm letters or special bits in symbolic mode.

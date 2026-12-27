# SigmaOS-umask

File-creation mask (`umask`) engine for SigmaOS — octal and symbolic
(`u=rwx,g=rx,o=rx`) parsing/rendering, effective-mode computation,
and `umask(2)` get/set wrappers.

## Usage

```sh
sigmaos-umask              # print current mask (0022)
sigmaos-umask -S           # symbolic form: u=rwx,g=rx,o=rx
sigmaos-umask -p           # reusable form: umask 0022
sigmaos-umask 027          # set mask (this process only)
sigmaos-umask -S go=       # symbolic set against current mask
sigmaos-umask --show-file  # also show file 0666→? and dir 0777→? modes
```

## Semantics (verified vs bash `umask`)

- `-S` output shows the permissions that remain *allowed*:
  mask `0022` → `u=rwx,g=rx,o=rx`; mask `0002` → `u=rwx,g=rwx,o=rx`.
- Symbolic input describes allowed perms; `=`/`+`/`-` ops apply per
  who-class against the current mask; empty perm (`o=`) allows none.
- Effective mode = `base & ~mask`: file `0666`, dir `0777` bases.

## Differences / limits

- Standalone binary: `set` affects only its own process (umask is
  per-process; persist via shell rc). The lib is the reusable part.
- Special bits (setuid/setgid/sticky) cannot occur in a umask —
  Linux masks them off; `-S` renders only the nine perm bits.
- Symbolic perm letters limited to `r w x X -`; who-copy letters
  (`u`/`g`/`o` in perm position) and `s`/`t` are rejected.

## License

GPL-3.0-or-later.

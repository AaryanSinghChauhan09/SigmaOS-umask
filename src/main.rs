//! sigmaos-umask — file-creation mask CLI.

#![forbid(unsafe_code)]

use sigmaos_umask_lib as umask;
use std::env;
use std::process::ExitCode;

const USAGE: &str = "\
sigmaos-umask — get or set the file-creation mask (umask)

Usage: sigmaos-umask [OPTIONS] [MASK]

With no MASK, prints the current process umask in octal.
MASK may be octal (022, 0022, 0o022) or symbolic (u=rwx,g=rx,o=rx).

Options:
  -S, --symbolic   print/accept symbolic form (default output is octal)
  -p, --print      print reusable command form: umask 0022
      --show-file FILE   also show effective modes for a hypothetical
                         file (0666) and dir (0777) under this mask
      --help        show this help
      --version     print version

Note: as a standalone process, setting the mask only affects this
process — persist via shell rc files (e.g. `umask 022` in .profile).
";

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    let mut symbolic_out = false;
    let mut print_form = false;
    let mut show_modes = false;
    let mut mask_arg: Option<String> = None;

    for a in &args {
        match a.as_str() {
            "--help" | "-h" => {
                print!("{USAGE}");
                return ExitCode::SUCCESS;
            }
            "--version" => {
                println!("sigmaos-umask {}", env!("CARGO_PKG_VERSION"));
                return ExitCode::SUCCESS;
            }
            "-S" | "--symbolic" => symbolic_out = true,
            "-p" | "--print" => print_form = true,
            "--show-file" => show_modes = true,
            _ if a.starts_with('-') => {
                eprintln!("sigmaos-umask: unknown option: {a}");
                return ExitCode::from(2);
            }
            _ => {
                if mask_arg.is_some() {
                    eprintln!("sigmaos-umask: multiple masks given");
                    return ExitCode::from(2);
                }
                mask_arg = Some(a.clone());
            }
        }
    }

    // No mask: report current.
    let Some(spec) = mask_arg else {
        let cur = umask::get_umask();
        if symbolic_out {
            println!("{}", umask::to_symbolic(cur));
        } else if print_form {
            println!("umask {}", umask::to_octal(cur));
        } else {
            println!("{}", umask::to_octal(cur));
        }
        if show_modes {
            println!(
                "file: {:04o}  dir: {:04o}",
                umask::effective_mode(0o666, cur),
                umask::effective_mode(0o777, cur)
            );
        }
        return ExitCode::SUCCESS;
    };

    // Mask given: parse (symbolic if it contains non-octal chars or -S).
    let cur = umask::get_umask();
    let new_mask = if symbolic_out || spec.contains(|c: char| !c.is_ascii_digit()) {
        match umask::parse_symbolic(&spec, cur) {
            Ok(m) => m,
            Err(e) => {
                eprintln!("sigmaos-umask: {e}");
                return ExitCode::from(1);
            }
        }
    } else {
        match umask::parse_octal(&spec) {
            Ok(m) => m,
            Err(e) => {
                eprintln!("sigmaos-umask: {e}");
                return ExitCode::from(1);
            }
        }
    };

    umask::set_umask(new_mask);
    if symbolic_out {
        println!("{}", umask::to_symbolic(new_mask));
    } else if print_form {
        println!("umask {}", umask::to_octal(new_mask));
    }
    // GNU prints nothing on successful set (unless -p/-S)
    ExitCode::SUCCESS
}

//! plymouth-themes — SigmaOS Plymouth theme manager.
//!
//! Usage:
//!   plymouth-themes list [dir]           List installed themes
//!   plymouth-themes show <name> [dir]    Show theme details
//!   plymouth-themes validate <file>      Validate a .plymouth file
//!   plymouth-themes default [dir]        Show the default theme
//!
//! Default dir: /usr/share/plymouth/themes (override with arg or
//! PLYMOUTH_THEMES_DIR).

use sigmaos_plymouth_themes::plymouth;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

fn themes_dir(args: &[String], idx: usize) -> PathBuf {
    args.get(idx)
        .map(PathBuf::from)
        .or_else(|| std::env::var("PLYMOUTH_THEMES_DIR").ok().map(PathBuf::from))
        .unwrap_or_else(|| PathBuf::from("/usr/share/plymouth/themes"))
}

fn emit(s: &str) -> ExitCode {
    let mut out = std::io::stdout().lock();
    match out.write_all(s.as_bytes()).and_then(|_| out.flush()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) if e.kind() == std::io::ErrorKind::BrokenPipe => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("plymouth-themes: write failed: {e}");
            ExitCode::FAILURE
        }
    }
}

fn usage() -> ! {
    eprintln!("usage: plymouth-themes list|show|validate|default [dir|file]");
    std::process::exit(2);
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some(cmd) = args.first() else { usage() };
    let dir = themes_dir(&args, 2);

    match cmd.as_str() {
        "list" => {
            let entries = plymouth::scan_dir(&dir);
            let mut s = String::new();
            for e in &entries {
                s.push_str(&format!(
                    "{}\t{}\t{} images\t{}\n",
                    e.file.name, e.file.module, e.image_count, e.file.description
                ));
            }
            s.push_str(&format!(
                "# {} theme(s) in {}\n",
                entries.len(),
                dir.display()
            ));
            emit(&s)
        }
        "show" => {
            let Some(name) = args.get(1) else { usage() };
            let entries = plymouth::scan_dir(&dir);
            match entries
                .iter()
                .find(|e| e.file.name.eq_ignore_ascii_case(name))
            {
                Some(e) => {
                    let f = &e.file;
                    let mut s = format!(
                        "name: {}\ndescription: {}\nmodule: {}\nfile: {}\n",
                        f.name,
                        f.description,
                        f.module,
                        f.path.display()
                    );
                    s.push_str("\n[module keys]\n");
                    for (k, v) in &f.module_keys {
                        s.push_str(&format!("  {k} = {v}\n"));
                    }
                    for (phase, kvs) in &f.phases {
                        s.push_str(&format!("\n[{phase}]\n"));
                        for (k, v) in kvs {
                            s.push_str(&format!("  {k} = {v}\n"));
                        }
                    }
                    emit(&s)
                }
                None => {
                    eprintln!("plymouth-themes: no theme named '{name}'");
                    ExitCode::FAILURE
                }
            }
        }
        "validate" => {
            let Some(file) = args.get(1) else { usage() };
            match plymouth::parse_file(Path::new(file)) {
                Ok(t) => {
                    println!("ok: {} (module {})", t.name, t.module);
                    ExitCode::SUCCESS
                }
                Err(e) => {
                    eprintln!("plymouth-themes: {e}");
                    ExitCode::FAILURE
                }
            }
        }
        "default" => match plymouth::default_theme(&dir) {
            Some(p) => {
                println!("{}", p.display());
                ExitCode::SUCCESS
            }
            None => {
                eprintln!("plymouth-themes: no default theme found");
                ExitCode::FAILURE
            }
        },
        _ => usage(),
    }
}

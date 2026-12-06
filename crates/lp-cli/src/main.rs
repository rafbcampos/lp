use std::alloc::System;
use std::path::Path;
use std::process::ExitCode;

use lp_cli::{Error, generate, golden, loops, module_check, offers, presets, scale, stress, wav};
use stats_alloc::{INSTRUMENTED_SYSTEM, StatsAlloc};

#[global_allocator]
static ALLOCATOR: &StatsAlloc<System> = &INSTRUMENTED_SYSTEM;

const USAGE: &str = "\
usage:
  lp-cli render <log.lplog> <out.wav>   render a command log to a WAV file
  lp-cli golden <dir> [--bless]         check every command log in <dir> against its
                                        reference audio and replies; --bless rewrites them
  lp-cli module-check <dir>             check the module in <dir> against every rule for
                                        modules; run it in release to measure CPU
  lp-cli presets <out-dir>              render every preset to WAV outside the
                                        repository and fail if any sounds faulty
  lp-cli generate <dir>                 write the TypeScript protocol files into <dir>
  lp-cli offers <out-dir>               take offers into new songs and render each to WAV
  lp-cli chords <out-dir>               four palette chords, a loop and a bass idea, rendered to WAV
                                        outside the repository, with what was taken
  lp-cli loops <out-dir> [genre ...]    take each drum loop (of the genres named, or all)
                                        into a new song and render it to WAV
  lp-cli scale <out-dir>                grow songs up to every limit of the model and time
                                        opening, editing, saving and undoing each; run it in release
  lp-cli stress <out-dir>               write the stress project as command logs outside the
                                        repository and time each; run it in release";

fn run(args: &[String]) -> Result<(), Error> {
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    match args.as_slice() {
        ["render", log, out] => {
            let rendered = golden::render(Path::new(log))?;
            wav::write(Path::new(out), &rendered)
        }
        ["golden", dir] => {
            let logs = golden::logs(Path::new(dir))?;
            if logs.is_empty() {
                return Err(format!("no command logs in {dir}").into());
            }
            for log in &logs {
                golden::check(log)?;
                println!("ok {}", log.display());
            }
            Ok(())
        }
        ["golden", dir, "--bless"] => {
            for log in golden::logs(Path::new(dir))? {
                golden::bless(&log)?;
                println!("blessed {}", log.display());
            }
            Ok(())
        }
        ["module-check", dir] => {
            for line in module_check::check(Path::new(dir))? {
                println!("{line}");
            }
            Ok(())
        }
        ["presets", out] => {
            let (report, flagged) = presets::render_all(Path::new(out))?;
            print!("{report}");
            if flagged > 0 {
                return Err(format!("{flagged} renders are flagged").into());
            }
            Ok(())
        }
        ["generate", dir] => generate::write_all(Path::new(dir)),
        ["chords", out] => {
            print!("{}", offers::render_chords(Path::new(out))?);
            Ok(())
        }
        ["offers", out] => {
            print!("{}", offers::render_all(Path::new(out))?);
            Ok(())
        }
        ["scale", out] => {
            print!("{}", scale::measure(Path::new(out))?);
            Ok(())
        }
        ["stress", out] => {
            print!("{}", stress::measure(Path::new(out))?);
            Ok(())
        }
        ["loops", out, genres @ ..] => {
            print!("{}", loops::render_all(Path::new(out), genres)?);
            Ok(())
        }
        _ => Err(USAGE.into()),
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match run(&args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}

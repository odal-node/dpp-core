//! The command line the W3C VC-JOSE-COSE test suite runs against `dpp-vc`.
//!
//! The suite starts this program once per row, in a container, with the arguments of
//! `tests/test-util.js`, and reads the JSON file named by `--output`. See
//! `.github/oracle/vc-jose-cose/README.md`.
//!
//! Exit status: 0 when a verdict was written, whichever it is (a refusal is a correct
//! answer to a row that expects one), and 2 when none could be, with the reason on
//! stderr and no output file.

// A command line says why it refused on stderr: that is its contract (see above), and
// the suite shows it beside the verdict.
#![allow(clippy::print_stderr)]

use std::ffi::OsString;
use std::path::Path;
use std::process::ExitCode;
use std::{fs, io};

mod args;
mod feature;
mod paths;
mod run;

use args::{Args, Command};
use feature::Feature;

fn main() -> ExitCode {
    match answer(std::env::args_os().skip(1)) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("error: {message}");
            ExitCode::from(2)
        }
    }
}

fn answer<I: IntoIterator<Item = T>, T: Into<OsString>>(args: I) -> Result<(), String> {
    // The suite reads whatever is at `--output`, so a file left by an earlier run
    // would score this one. Nothing is left: either a verdict is written below, or
    // the run is an error with no file. That includes a usage error, so the files are
    // cleared before the arguments are parsed.
    let args: Vec<OsString> = args.into_iter().map(Into::into).collect();
    clear_outputs(&args)?;
    let args = args
        .into_iter()
        .map(|arg| {
            arg.into_string()
                .map_err(|arg| format!("{} is not UTF-8", arg.display()))
        })
        .collect::<Result<Vec<String>, String>>()?;
    let args = args::parse(args)?;

    let feature = Feature::parse(&args.feature)?;
    let verdict = judge(&args, feature)?;
    if let run::Verdict::Failure(reason) = &verdict {
        eprintln!("refused: {reason}");
    }
    let text = serde_json::to_string(&verdict.to_json()).map_err(|e| e.to_string())?;
    fs::write(&args.output, text)
        .map_err(|e| format!("cannot write {}: {e}", args.output.display()))
}

/// Removes each file that the raw arguments name after `--output`, before `parse` has
/// judged them. A missing file is nothing to clear. A `--output` with no value after it
/// names no file, so there is nothing to clear. A file that is also read is not cleared:
/// that would delete the caller's key or input. Every other one still is, and then the run
/// is refused.
///
/// The flags are looked for at every place, because a command line that is out of step is
/// cleared for too. A file that is itself named `--input` is therefore taken for a flag, and
/// refused rather than deleted.
fn clear_outputs(raw: &[OsString]) -> Result<(), String> {
    let after = |flag: &'static str| {
        raw.windows(2)
            .filter(move |pair| pair[0] == flag)
            .map(|pair| Path::new(&pair[1]))
    };
    let same = |a: &Path, b: &Path| {
        a == b || matches!((a.canonicalize(), b.canonicalize()), (Ok(a), Ok(b)) if a == b)
    };
    let mut also_read = None;
    for path in after("--output") {
        if after("--input")
            .chain(after("--key"))
            .any(|read| same(read, path))
        {
            also_read = Some(path);
            continue;
        }
        match fs::remove_file(path) {
            Ok(()) => {}
            Err(e) if e.kind() == io::ErrorKind::NotFound => {}
            Err(e) => return Err(format!("cannot clear {}: {e}", path.display())),
        }
    }
    also_read.map_or(Ok(()), |path| {
        Err(format!("--output names a file to read: {}", path.display()))
    })
}

fn judge(args: &Args, feature: Feature) -> Result<run::Verdict, String> {
    // `--sd` is an unusable input unless the command issues an SD-JWT feature. An empty
    // list is refused too, because the flag was given, which is not the same as no flag.
    if args.sd.is_some() && !(args.command == Command::Issue && feature.is_sd_jwt()) {
        return Err("--sd applies only to issuing an SD-JWT feature".to_owned());
    }
    let read = |path: &std::path::Path| {
        fs::read_to_string(path).map_err(|e| format!("cannot read {}: {e}", path.display()))
    };
    let (input, key) = (read(&args.input)?, read(&args.key)?);
    match args.command {
        Command::Issue => {
            let disclose = args.sd.as_deref().map(paths::parse_sd).transpose()?;
            run::issue(feature, &input, &key, &disclose.unwrap_or_default())
        }
        Command::Verify => run::verify(feature, &input, &key),
    }
}

#[cfg(test)]
mod tests;

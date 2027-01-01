// =============================================================================
// EH3D-MANUFACTURING-PROFILE - src/cli.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
// SPDX-License-Identifier: GPL-3.0-or-later
//! The command line. It is a thin layer: parsing the arguments and printing; the checks live in the other modules.
//!
//! Exit codes: 0 everything is as expected, 1 the profile has findings or the design has violations, 2 the input or the arguments are unusable.

use crate::config::Config;
use crate::error::MproError;
use crate::profile::{measurements_from_json, Profile};
use eh3d_cli_kit::out::CheckedOut;
use eh3d_cli_kit::text::one_line;
use std::io::Write;
use std::path::Path;

const USAGE: &str = "\
eh3d-manufacturing-profile [--config FILE] <command>

  check <profile.json>                     list what is wrong: numbers without a unit, bad limits, conflicting tools, restrictions without a source
  hash <profile.json>                      print the SHA-256 that cites the content of the profile
  diff <old.json> <new.json>               tell what changed between two versions of a profile: limits tighter, looser, added or removed, tools and sources
  cite <profile.json>                      print the citation of the profile (name, kind, version and SHA-256) for another record to keep
  check-citation <citation.json> <profile.json>
                                           say whether the citation is of this content, of the profile before it changed, or of another profile;
                                           a test record or a technical passport that keeps citations (`profiles`) can be given in place of the citation
  check-tools <profile.json> <crib.json>   compare the tool table with the crib of the tool manager: numbers it lacks and diameters that differ
  from-machine <machine.json>              make the profile of a machine file of the server (the body of POST /work/machines of a cnc or laser machine);
                                           the profile is printed as JSON and the settings that were not translated are told on the error output
  verify <profile.json> <measurements.json>
                                           compare the measurements of a design (a JSON object of quantity to number) with the limits;
                                           the profile is checked first and nothing is compared while it has findings

Exit codes: 0 nothing found, 1 findings or violations, 2 unusable input.
";

/// Reads an input file by the rule of the suite (`eh3d-cli-kit`): only a regular file, never more than the limit, UTF-8.
fn read_text(path: &Path, limit: u64) -> Result<String, MproError> {
    eh3d_cli_kit::text::read_text(path, limit).map_err(|error| {
        let io = |kind, message: &str| MproError::Io {
            path: path.to_path_buf(),
            source: std::io::Error::new(kind, message.to_string()),
        };
        match error.code {
            eh3d_safepath::SafeCode::TooLarge => MproError::TooLarge { what: "input file" },
            eh3d_safepath::SafeCode::NotRegularFile => {
                io(std::io::ErrorKind::InvalidInput, "it is not a regular file")
            }
            eh3d_safepath::SafeCode::NotUtf8 => io(
                std::io::ErrorKind::InvalidData,
                "stream did not contain valid UTF-8",
            ),
            _ => MproError::Io {
                path: path.to_path_buf(),
                source: std::io::Error::other(error.detail),
            },
        }
    })
}

/// Run the command line with the given arguments (without the program name). Returns the exit code.
pub fn run(args: &[String], out: &mut dyn Write, err: &mut dyn Write) -> i32 {
    let mut checked = CheckedOut::new(out);
    let code = run_unchecked(args, &mut checked, err);
    match checked.finish() {
        Ok(()) => code,
        Err(error) => {
            let _ = writeln!(err, "error: the result could not be written: {error}");
            2
        }
    }
}

/// The command line itself; what it prints goes through [`CheckedOut`].
fn run_unchecked(args: &[String], out: &mut dyn Write, err: &mut dyn Write) -> i32 {
    if args.iter().any(|a| a == "--help" || a == "-h") {
        let _ = out.write_all(USAGE.as_bytes());
        return 0;
    }
    match dispatch(args, out, err) {
        Ok(code) => code,
        Err(None) => {
            let _ = err.write_all(USAGE.as_bytes());
            2
        }
        Err(Some(error)) => {
            let _ = writeln!(err, "error: {}", one_line(&error.to_string()));
            2
        }
    }
}

fn print_findings(out: &mut dyn Write, findings: &[crate::profile::Finding]) {
    for f in findings {
        let subject = if f.subject.is_empty() {
            String::new()
        } else {
            format!(" [{}]", f.subject)
        };
        let line = format!("{}{}: {}", f.code.as_str(), subject, f.message);
        let _ = writeln!(out, "{}", one_line(&line));
    }
}

fn dispatch(
    args: &[String],
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> Result<i32, Option<MproError>> {
    let mut args = args.to_vec();
    let mut config = Config::default();
    if args.first().map(String::as_str) == Some("--config") {
        if args.len() < 3 {
            return Err(None);
        }
        config = Config::parse(&read_text(Path::new(&args[1]), 1024 * 1024).map_err(Some)?)
            .map_err(Some)?;
        args.drain(..2);
    }
    let load = |path: &String| -> Result<Profile, Option<MproError>> {
        let text = read_text(Path::new(path), config.max_file_bytes).map_err(Some)?;
        Profile::from_json(&text, &config).map_err(Some)
    };
    let rest: Vec<&str> = args.iter().map(String::as_str).collect();
    match rest.as_slice() {
        ["check", _] => {
            let profile = load(&args[1])?;
            let findings = profile.check(&config);
            print_findings(out, &findings);
            let _ = writeln!(out, "# {} findings", findings.len());
            if profile.limits.is_empty() {
                let _ = writeln!(
                    out,
                    "# the profile has no limits: a design is held to nothing by it"
                );
            }
            Ok(if findings.is_empty() { 0 } else { 1 })
        }
        ["hash", _] => {
            let profile = load(&args[1])?;
            let _ = writeln!(out, "{}", profile.hash());
            Ok(0)
        }
        ["diff", _, _] => {
            let (old, new) = (load(&args[1])?, load(&args[2])?);
            let changes = crate::diff::diff(&old, &new);
            for c in &changes {
                let _ = writeln!(out, "{}", one_line(&c.explanation()));
            }
            let loosened = crate::diff::loosened(&changes);
            let _ = writeln!(
                out,
                "# {} changes, {} hold a design to less than before",
                changes.len(),
                loosened
            );
            if let Some(version) = new.version {
                if old.version == new.version && !changes.is_empty() {
                    let _ = writeln!(
                        out,
                        "# the content changed and the version is still {version}"
                    );
                }
            }
            let failed = if config.diff_fail_only_on_loosened {
                loosened > 0
            } else {
                !changes.is_empty()
            };
            Ok(if failed { 1 } else { 0 })
        }
        ["cite", _] => {
            let profile = load(&args[1])?;
            let findings = profile.check(&config);
            if !findings.is_empty() {
                print_findings(out, &findings);
                let _ = writeln!(
                    out,
                    "# {} findings in the profile: it is not cited",
                    findings.len()
                );
                return Ok(1);
            }
            let json = serde_json::to_string_pretty(&crate::citation::cite(&profile))
                .map_err(|e| Some(MproError::BadJson(e.to_string())))?;
            let _ = writeln!(out, "{json}");
            Ok(0)
        }
        ["check-citation", _, _] => {
            let text = read_text(Path::new(&args[1]), config.max_file_bytes).map_err(Some)?;
            let citations = crate::citation::citations_in(&text).map_err(Some)?;
            let profile = load(&args[2])?;
            let (code, line) = match crate::citation::judge(&citations, &profile) {
                crate::citation::Cited::Same => (0, "cited: the citation is of this profile"),
                crate::citation::Cited::Changed => (
                    1,
                    "changed: the citation is of this profile with other content",
                ),
                crate::citation::Cited::Other => (1, "other: the citation is of another profile"),
            };
            let _ = writeln!(out, "{line}");
            Ok(code)
        }
        ["check-tools", _, _] => {
            let profile = load(&args[1])?;
            let text = read_text(Path::new(&args[2]), config.max_file_bytes).map_err(Some)?;
            let crib = crate::crib::read_crib(&text, &config).map_err(Some)?;
            if profile.tools.is_empty() {
                let _ = writeln!(out, "# nothing was compared: the profile has no tools");
                return Ok(1);
            }
            let findings = crate::crib::compare_tools(&profile, &crib, &config);
            print_findings(out, &findings);
            let _ = writeln!(out, "# {} findings", findings.len());
            Ok(if findings.is_empty() { 0 } else { 1 })
        }
        ["from-machine", _] => {
            let text = read_text(Path::new(&args[1]), config.max_file_bytes).map_err(Some)?;
            let made = crate::machine_file::from_machine_file(&text).map_err(Some)?;
            let json = serde_json::to_string_pretty(&made.profile)
                .map_err(|e| Some(MproError::BadJson(e.to_string())))?;
            let _ = writeln!(out, "{json}");
            if !made.not_mapped.is_empty() {
                let _ = writeln!(
                    err,
                    "# {} settings were not translated and are not in the profile: {}",
                    made.not_mapped.len(),
                    one_line(&made.not_mapped.join(", "))
                );
            }
            if !made.absent.is_empty() {
                let _ = writeln!(
                    err,
                    "# {} settings that bound a job are not in the file, so the profile does not limit them: {}",
                    made.absent.len(),
                    made.absent.join(", ")
                );
            }
            Ok(0)
        }
        ["verify", _, _] => {
            let profile = load(&args[1])?;
            if config.check_before_verify {
                let findings = profile.check(&config);
                if !findings.is_empty() {
                    print_findings(out, &findings);
                    let _ = writeln!(
                        out,
                        "# {} findings in the profile: nothing was compared",
                        findings.len()
                    );
                    return Ok(1);
                }
            }
            let text = read_text(Path::new(&args[2]), config.max_file_bytes).map_err(Some)?;
            let measurements = measurements_from_json(&text).map_err(Some)?;
            let violations = profile.verify(&measurements, &config).map_err(Some)?;
            for v in &violations {
                let _ = writeln!(
                    out,
                    "{}: {}",
                    crate::Code::Violation.as_str(),
                    one_line(&v.explanation())
                );
            }
            let _ = writeln!(out, "# {} violations", violations.len());
            let unmeasured = profile.unmeasured(&measurements);
            if !unmeasured.is_empty() {
                let _ = writeln!(
                    out,
                    "# {} limits not evaluated, no measurement answers them: {}",
                    unmeasured.len(),
                    one_line(&unmeasured.join(", "))
                );
            }
            let unlimited = profile.unlimited(&measurements);
            if !unlimited.is_empty() {
                let _ = writeln!(
                    out,
                    "# warning: {} measurements were compared with nothing, no limit mentions them: {}",
                    unlimited.len(),
                    one_line(&unlimited.join(", "))
                );
            }
            let compared = profile.limits.keys().any(|name| {
                (name.starts_with("min_") || name.starts_with("max_")) && !unmeasured.contains(name)
            });
            if !compared {
                let _ = writeln!(
                    out,
                    "# nothing was compared: no limit of the profile has a measurement"
                );
            }
            let missing = config.require_all_limits_measured && !unmeasured.is_empty();
            Ok(if compared && violations.is_empty() && !missing {
                0
            } else {
                1
            })
        }
        _ => Err(None),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn call(list: &[&str]) -> (i32, String, String) {
        let args: Vec<String> = list.iter().map(|s| s.to_string()).collect();
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let code = run(&args, &mut out, &mut err);
        (
            code,
            String::from_utf8(out).unwrap(),
            String::from_utf8(err).unwrap(),
        )
    }

    const GOOD: &str = r#"{"name":"Board house","kind":"supplier","source":"price list",
        "limits":{"min_track_mm":{"value":0.15,"remedy":"widen the tracks"}}}"#;
    const BAD: &str = r#"{"name":"Board house","kind":"supplier",
        "limits":{"min_track":{"value":0.15}}}"#;

    #[test]
    fn check_hash_and_verify_exit_codes() {
        let work = tempfile::tempdir().unwrap();
        let good = work.path().join("good.json");
        let bad = work.path().join("bad.json");
        let ok = work.path().join("ok.json");
        let low = work.path().join("low.json");
        fs::write(&good, GOOD).unwrap();
        fs::write(&bad, BAD).unwrap();
        fs::write(&ok, r#"{"track_mm":0.2}"#).unwrap();
        fs::write(&low, r#"{"track_mm":0.1}"#).unwrap();
        let (good, bad, ok, low) = (
            good.to_str().unwrap(),
            bad.to_str().unwrap(),
            ok.to_str().unwrap(),
            low.to_str().unwrap(),
        );
        assert_eq!(call(&["check", good]).0, 0);
        let (code, text, _) = call(&["check", bad]);
        assert_eq!(code, 1);
        assert!(
            text.contains("PHOENIX-MPRO-001") && text.contains("PHOENIX-MPRO-004"),
            "{text}"
        );
        let (code, hash, _) = call(&["hash", good]);
        assert_eq!((code, hash.trim().len()), (0, 64));
        assert_eq!(call(&["verify", good, ok]).0, 0);
        let (code, text, _) = call(&["verify", good, low]);
        assert_eq!(code, 1);
        assert!(
            text.contains("PHOENIX-MPRO-006") && text.contains("widen the tracks"),
            "{text}"
        );
    }

    #[test]
    fn bad_input_and_bad_arguments_exit_2() {
        let work = tempfile::tempdir().unwrap();
        let broken = work.path().join("broken.json");
        let numbers = work.path().join("numbers.json");
        fs::write(&broken, "{").unwrap();
        fs::write(&numbers, r#"{"track_mm":"wide"}"#).unwrap();
        let good = work.path().join("good.json");
        fs::write(&good, GOOD).unwrap();
        let (code, _, err) = call(&["check", broken.to_str().unwrap()]);
        assert_eq!(code, 2);
        assert!(err.contains("cannot be read"));
        assert_eq!(
            call(&["verify", good.to_str().unwrap(), numbers.to_str().unwrap()]).0,
            2
        );
        assert_eq!(call(&[]).0, 2);
        assert_eq!(call(&["check"]).0, 2);
        assert_eq!(call(&["check", "no-such-file.json"]).0, 2);
        assert_eq!(call(&["--config", "x"]).0, 2);
    }

    #[test]
    fn the_limits_without_a_measurement_are_said_and_can_make_verify_fail() {
        let work = tempfile::tempdir().unwrap();
        let good = work.path().join("good.json");
        let empty = work.path().join("empty.json");
        let cfg = work.path().join("c.cfg");
        fs::write(&good, GOOD).unwrap();
        fs::write(&empty, "{}").unwrap();
        fs::write(&cfg, "require_all_limits_measured = on\n").unwrap();
        let (code, text, _) = call(&["verify", good.to_str().unwrap(), empty.to_str().unwrap()]);
        assert_eq!(code, 1);
        assert!(text.contains("# nothing was compared"), "{text}");
        assert!(
            text.contains("# 0 violations") && text.contains("limits not evaluated"),
            "{text}"
        );
        let (code, _, _) = call(&[
            "--config",
            cfg.to_str().unwrap(),
            "verify",
            good.to_str().unwrap(),
            empty.to_str().unwrap(),
        ]);
        assert_eq!(code, 1);
    }

    #[test]
    fn verify_compares_nothing_while_the_profile_has_findings() {
        let work = tempfile::tempdir().unwrap();
        let bad = work.path().join("bad.json");
        let low = work.path().join("low.json");
        let cfg = work.path().join("c.cfg");
        fs::write(&bad, BAD).unwrap();
        fs::write(&low, r#"{"track_mm":0.1}"#).unwrap();
        fs::write(&cfg, "check_before_verify = off\n").unwrap();
        let (code, text, _) = call(&["verify", bad.to_str().unwrap(), low.to_str().unwrap()]);
        assert_eq!(code, 1);
        assert!(
            text.contains("PHOENIX-MPRO-001") && text.contains("nothing was compared"),
            "{text}"
        );
        assert!(!text.contains("violations"), "{text}");
        let (_, text, _) = call(&[
            "--config",
            cfg.to_str().unwrap(),
            "verify",
            bad.to_str().unwrap(),
            low.to_str().unwrap(),
        ]);
        assert!(text.contains("violations"), "{text}");
    }

    #[test]
    fn a_settings_file_makes_unknown_measurements_an_error() {
        let work = tempfile::tempdir().unwrap();
        let good = work.path().join("good.json");
        let extra = work.path().join("extra.json");
        let cfg = work.path().join("c.cfg");
        fs::write(&good, GOOD).unwrap();
        fs::write(&extra, r#"{"track_mm":0.2,"weight_count":3}"#).unwrap();
        fs::write(&cfg, "reject_unknown_measurements = on\n").unwrap();
        let (code, _, err) = call(&[
            "--config",
            cfg.to_str().unwrap(),
            "verify",
            good.to_str().unwrap(),
            extra.to_str().unwrap(),
        ]);
        assert_eq!(code, 2);
        assert!(err.contains("weight_count"), "{err}");
    }

    #[test]
    fn a_measurement_written_twice_ends_with_2_and_names_it() {
        let work = tempfile::tempdir().unwrap();
        let good = work.path().join("good.json");
        let twice = work.path().join("twice.json");
        fs::write(&good, GOOD).unwrap();
        fs::write(&twice, r#"{"track_mm":0.1,"track_mm":0.2}"#).unwrap();
        let (code, out, err) = call(&["verify", good.to_str().unwrap(), twice.to_str().unwrap()]);
        assert_eq!(code, 2, "{out}");
        assert!(err.contains("track_mm"), "{err}");
        assert!(!out.contains("violations"), "{out}");
    }

    #[test]
    fn a_verification_that_compares_no_limit_does_not_succeed() {
        let work = tempfile::tempdir().unwrap();
        let none = work.path().join("none.json");
        let other = work.path().join("other.json");
        std::fs::write(&none, r#"{"name":"m","kind":"machine"}"#).unwrap();
        std::fs::write(&other, r#"{"height_mm":3}"#).unwrap();
        let (code, text, _) = call(&["verify", none.to_str().unwrap(), other.to_str().unwrap()]);
        assert_eq!(code, 1, "{text}");
        assert!(text.contains("# nothing was compared"), "{text}");
    }

    #[test]
    fn a_directory_a_file_that_is_not_text_and_a_file_too_large_exit_2() {
        let work = tempfile::tempdir().unwrap();
        let binary = work.path().join("binary.json");
        let big = work.path().join("big.json");
        let cfg = work.path().join("c.cfg");
        fs::write(&binary, [0xff_u8, 0xfe, 0x00, 0x7b]).unwrap();
        fs::write(&big, GOOD).unwrap();
        fs::write(&cfg, "max_file_bytes = 10\n").unwrap();
        let dir = work.path().to_str().unwrap();
        let (code, out, err) = call(&["check", dir]);
        assert_eq!(code, 2, "{out}");
        assert!(err.starts_with("error: "), "{err}");
        assert_eq!(err.lines().count(), 1, "{err}");
        let (code, _, err) = call(&["hash", binary.to_str().unwrap()]);
        assert_eq!(code, 2);
        assert!(err.contains("cannot read"), "{err}");
        let (code, _, err) = call(&[
            "--config",
            cfg.to_str().unwrap(),
            "check",
            big.to_str().unwrap(),
        ]);
        assert_eq!(code, 2);
        assert!(err.contains("limit exceeded"), "{err}");
        // a settings file that is a directory or cannot be read is not defaults
        assert_eq!(call(&["--config", dir, "check", dir]).0, 2);
        assert_eq!(call(&["--config", "no-such.cfg", "check", "x"]).0, 2);
    }

    #[test]
    fn a_profile_and_measurements_saved_with_a_byte_order_mark_are_read() {
        let work = tempfile::tempdir().unwrap();
        let good = work.path().join("good.json");
        let low = work.path().join("low.json");
        let cfg = work.path().join("c.cfg");
        fs::write(&good, format!("\u{feff}{GOOD}")).unwrap();
        fs::write(&low, "\u{feff}{\"track_mm\":0.1}").unwrap();
        fs::write(&cfg, "\u{feff}check_before_verify = on\n").unwrap();
        let (code, out, _) = call(&["check", good.to_str().unwrap()]);
        assert_eq!((code, out.as_str()), (0, "# 0 findings\n"));
        let (code, out, _) = call(&[
            "--config",
            cfg.to_str().unwrap(),
            "verify",
            good.to_str().unwrap(),
            low.to_str().unwrap(),
        ]);
        assert_eq!(code, 1, "{out}");
        assert!(out.contains("PHOENIX-MPRO-006"), "{out}");
    }

    #[test]
    fn names_read_from_the_input_cannot_start_a_line_of_their_own() {
        let work = tempfile::tempdir().unwrap();
        let file = |name: &str, text: &str| {
            let path = work.path().join(name);
            std::fs::write(&path, text).unwrap();
            path.to_string_lossy().into_owned()
        };
        let call = |list: &[&str]| {
            let args: Vec<String> = list.iter().map(|s| s.to_string()).collect();
            let (mut out, mut err) = (Vec::new(), Vec::new());
            let code = run(&args, &mut out, &mut err);
            let out = String::from_utf8(out).unwrap();
            let err = String::from_utf8(err).unwrap();
            for c in out.chars().chain(err.chars()) {
                assert!(
                    c == '\n' || !(c.is_control() || c == '\u{2028}' || c == '\u{2029}'),
                    "{c:?} in {out}{err}"
                );
            }
            (code, out, err)
        };
        let bad = file(
            "bad.json",
            r#"{"name":"m","kind":"machine","limits":{"min_track\nforged\u2028":{"value":1}}}"#,
        );
        let (code, out, _) = call(&["check", &bad]);
        assert_eq!(code, 1, "{out}");
        assert!(out.contains("forged"), "{out}");
        for line in out.lines() {
            assert!(
                line.starts_with("PHOENIX-") || line.starts_with("# "),
                "{out}"
            );
        }
        let good = file(
            "good.json",
            r#"{"name":"m","kind":"machine","source":"list\nforged","limits":{"min_track_mm":{"value":0.15,"remedy":"widen\u2028forged"},"min_gap\nforged_mm":{"value":1}}}"#,
        );
        let low = file("low.json", r#"{"track_mm":0.1}"#);
        let (code, out, _) = call(&["verify", &good, &low]);
        assert_eq!(code, 1, "{out}");
        assert!(out.contains("PHOENIX-MPRO-006"), "{out}");
        assert!(out.contains("forged"), "{out}");
        for line in out.lines() {
            assert!(
                line.starts_with("PHOENIX-") || line.starts_with("# "),
                "{out}"
            );
        }
        let unknown = file("unknown.json", r#"{"x\nforged\u2028":1}"#);
        let (code, _, err) = call(&["check", &unknown]);
        assert_eq!(code, 2, "{err}");
        assert_eq!(err.lines().count(), 1, "{err}");
        assert!(err.contains("forged"), "{err}");
    }
}

#[cfg(test)]
mod citation_and_crib_tests {
    use super::*;
    use std::fs;

    fn call(list: &[&str]) -> (i32, String, String) {
        let args: Vec<String> = list.iter().map(|s| s.to_string()).collect();
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let code = run(&args, &mut out, &mut err);
        (
            code,
            String::from_utf8(out).unwrap(),
            String::from_utf8(err).unwrap(),
        )
    }

    fn file(dir: &tempfile::TempDir, name: &str, text: &str) -> String {
        let path = dir.path().join(name);
        fs::write(&path, text).unwrap();
        path.to_string_lossy().into_owned()
    }

    const ONE: &str = r#"{"name":"m","kind":"machine","version":1,"tools":[{"number":1,"diameter_mm":0.8}],"limits":{"max_height_mm":{"value":10}}}"#;

    #[test]
    fn cite_and_check_citation_tell_a_changed_profile_apart_from_another() {
        let dir = tempfile::tempdir().unwrap();
        let one = file(&dir, "one.json", ONE);
        let two = file(&dir, "two.json", &ONE.replace("10", "12"));
        let other = file(&dir, "other.json", &ONE.replace("\"m\"", "\"n\""));
        let (code, text, err) = call(&["cite", &one]);
        assert_eq!(code, 0, "{err}");
        let citation = file(&dir, "c.json", &text);
        assert_eq!(call(&["check-citation", &citation, &one]).0, 0);
        let (code, text, _) = call(&["check-citation", &citation, &two]);
        assert_eq!(code, 1);
        assert!(text.starts_with("changed:"), "{text}");
        let (code, text, _) = call(&["check-citation", &citation, &other]);
        assert_eq!(code, 1);
        assert!(text.starts_with("other:"), "{text}");
        assert_eq!(call(&["check-citation", &one, &one]).0, 2);
        let bad = file(
            &dir,
            "bad.json",
            &ONE.replace("max_height_mm", "max_height"),
        );
        let (code, text, _) = call(&["cite", &bad]);
        assert_eq!(code, 1);
        assert!(text.contains("it is not cited"), "{text}");
    }

    #[test]
    fn check_citation_reads_the_citations_that_a_record_or_a_passport_keeps() {
        let dir = tempfile::tempdir().unwrap();
        let one = file(&dir, "one.json", ONE);
        let two = file(&dir, "two.json", &ONE.replace("10", "12"));
        let other = file(&dir, "other.json", &ONE.replace("\"m\"", "\"n\""));
        let (code, citation, err) = call(&["cite", &other]);
        assert_eq!(code, 0, "{err}");
        let (_, mine, _) = call(&["cite", &one]);
        // the closest citation of the list counts, and the other fields of the file are not read
        let kept = file(
            &dir,
            "record.json",
            &format!(r#"{{"instrument":"scope","profiles":[{citation},{mine}]}}"#),
        );
        assert_eq!(call(&["check-citation", &kept, &one]).0, 0);
        let (code, text, _) = call(&["check-citation", &kept, &two]);
        assert_eq!(code, 1);
        assert!(text.starts_with("changed:"), "{text}");
        let none = file(&dir, "none.json", r#"{"profiles":[]}"#);
        let (code, text, _) = call(&["check-citation", &none, &one]);
        assert_eq!(code, 1);
        assert!(text.starts_with("other:"), "{text}");
        for bad in [
            r#"{"profiles":1}"#,
            r#"{"profiles":[{"profile":"m","kind":"machine","sha256":"AB"}]}"#,
            r#"{"profiles":[],"profiles":[]}"#,
        ] {
            let path = file(&dir, "bad.json", bad);
            assert_eq!(call(&["check-citation", &path, &one]).0, 2, "{bad}");
        }
    }

    #[test]
    fn diff_says_when_the_content_changed_under_the_same_version() {
        let dir = tempfile::tempdir().unwrap();
        let one = file(&dir, "one.json", ONE);
        let same_number = file(&dir, "same.json", &ONE.replace("10", "12"));
        let next = file(
            &dir,
            "next.json",
            &ONE.replace("10", "12")
                .replace("\"version\":1", "\"version\":2"),
        );
        let (_, text, _) = call(&["diff", &one, &same_number]);
        assert!(text.contains("the version is still 1"), "{text}");
        let (_, text, _) = call(&["diff", &one, &next]);
        assert!(text.contains("header [version]: 1 -> 2"), "{text}");
        assert!(!text.contains("still"), "{text}");
    }

    #[test]
    fn check_tools_exit_codes() {
        let dir = tempfile::tempdir().unwrap();
        let one = file(&dir, "one.json", ONE);
        let good = file(
            &dir,
            "good.json",
            r#"{"schema_version":1,"tools":[{"id":1,"name":"d","kind":"drill","diameter_mm":0.8}]}"#,
        );
        let wrong = file(
            &dir,
            "wrong.json",
            r#"{"tools":[{"id":1,"diameter_mm":1}]}"#,
        );
        let empty = file(&dir, "none.json", r#"{"name":"m","kind":"machine"}"#);
        assert_eq!(call(&["check-tools", &one, &good]).0, 0);
        let (code, text, _) = call(&["check-tools", &one, &wrong]);
        assert_eq!(code, 1);
        assert!(text.contains("PHOENIX-MPRO-003"), "{text}");
        let (code, text, _) = call(&["check-tools", &empty, &good]);
        assert_eq!(code, 1);
        assert!(text.contains("nothing was compared"), "{text}");
        assert_eq!(call(&["check-tools", &one, &one]).0, 2);
        assert_eq!(call(&["check-tools", &one]).0, 2);
    }
}

#[cfg(test)]
mod output_and_input_tests {
    use super::*;
    use std::fs;

    const GOOD: &str = r#"{"name":"Board house","kind":"supplier","source":"price list",
        "limits":{"min_track_mm":{"value":0.15,"remedy":"widen the tracks"}}}"#;

    fn call(list: &[&str]) -> (i32, String, String) {
        let args: Vec<String> = list.iter().map(|s| s.to_string()).collect();
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let code = run(&args, &mut out, &mut err);
        (
            code,
            String::from_utf8(out).unwrap(),
            String::from_utf8(err).unwrap(),
        )
    }

    /// A writer whose writes fail, as a full disk or a closed pipe.
    struct Broken;

    impl Write for Broken {
        fn write(&mut self, _: &[u8]) -> std::io::Result<usize> {
            Err(std::io::Error::new(
                std::io::ErrorKind::BrokenPipe,
                "closed",
            ))
        }

        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    /// A writer that takes every byte and fails only when it is flushed.
    struct FailsOnFlush(Vec<u8>);

    impl Write for FailsOnFlush {
        fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
            self.0.extend_from_slice(buf);
            Ok(buf.len())
        }

        fn flush(&mut self) -> std::io::Result<()> {
            Err(std::io::Error::other("no room"))
        }
    }

    #[test]
    fn a_write_that_fails_is_kept_and_the_later_ones_fail_too() {
        let mut sink = Broken;
        let mut out = CheckedOut::new(&mut sink);
        assert!(writeln!(out, "first").is_err());
        assert!(writeln!(out, "second").is_err());
        let error = out.finish().unwrap_err();
        assert_eq!(error.kind(), std::io::ErrorKind::BrokenPipe);
    }

    #[test]
    fn the_flush_at_the_end_is_checked() {
        let mut sink = FailsOnFlush(Vec::new());
        let mut out = CheckedOut::new(&mut sink);
        writeln!(out, "all of it").unwrap();
        assert!(out.finish().is_err());
        let mut fine = Vec::new();
        let mut out = CheckedOut::new(&mut fine);
        writeln!(out, "all of it").unwrap();
        out.finish().unwrap();
        assert_eq!(fine, b"all of it\n");
    }

    #[test]
    fn a_result_that_cannot_be_written_ends_with_the_exit_code_2() {
        // --help and -h are not a wrong use: the usage goes to the normal output
        for flag in ["--help", "-h"] {
            let (mut out, mut err) = (Vec::new(), Vec::new());
            assert_eq!(run(&[flag.to_string()], &mut out, &mut err), 0, "{flag}");
            assert!(!out.is_empty() && err.is_empty(), "{flag}");
        }
        // whatever the command prints, nothing of it can be written: the exit is never 0 or 1 with a result cut short
        let mut err = Vec::new();
        let code = run(
            &["--help".to_string()],
            &mut FailsOnFlush(Vec::new()),
            &mut err,
        );
        assert_eq!(code, 2);
    }

    #[test]
    fn only_a_regular_file_is_read_and_never_more_than_the_limit() {
        let dir = std::env::temp_dir().join(format!("cli-read-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        // a folder is not a regular file
        assert!(read_text(&dir, 1024).is_err());
        let file = dir.join("input.json");
        std::fs::write(&file, "x".repeat(100)).unwrap();
        assert!(read_text(&file, 99).is_err());
        assert_eq!(read_text(&file, 100).unwrap().len(), 100);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    fn two_files(old: &str, new: &str) -> (tempfile::TempDir, String, String) {
        let work = tempfile::tempdir().unwrap();
        let (a, b) = (work.path().join("a.json"), work.path().join("b.json"));
        fs::write(&a, old).unwrap();
        fs::write(&b, new).unwrap();
        let (a, b) = (
            a.to_str().unwrap().to_string(),
            b.to_str().unwrap().to_string(),
        );
        (work, a, b)
    }

    #[test]
    fn diff_tells_the_changes_and_fails_on_any_difference_by_default() {
        let tighter = GOOD.replace("0.15", "0.2");
        let (_work, a, b) = two_files(GOOD, &tighter);
        let (code, text, _) = call(&["diff", &a, &b]);
        assert_eq!(code, 1, "{text}");
        assert!(
            text.contains("tighter [min_track_mm]: 0.15 -> 0.2"),
            "{text}"
        );
        assert!(text.contains("# 1 changes, 0 hold"), "{text}");
        let (code, text, _) = call(&["diff", &a, &a]);
        assert_eq!(code, 0, "{text}");
        assert!(text.contains("# 0 changes"), "{text}");
    }

    #[test]
    fn diff_can_fail_only_when_a_change_loosens() {
        let tighter = GOOD.replace("0.15", "0.2");
        let looser = GOOD.replace("0.15", "0.1");
        let cfg = tempfile::tempdir().unwrap();
        let cfg_path = cfg.path().join("c.cfg");
        fs::write(&cfg_path, "diff_fail_only_on_loosened = on\n").unwrap();
        let cfg_path = cfg_path.to_str().unwrap();
        let (_w1, a, b) = two_files(GOOD, &tighter);
        assert_eq!(call(&["--config", cfg_path, "diff", &a, &b]).0, 0);
        let (_w2, a, b) = two_files(GOOD, &looser);
        let (code, text, _) = call(&["--config", cfg_path, "diff", &a, &b]);
        assert_eq!(code, 1, "{text}");
        assert!(text.contains("looser"), "{text}");
    }

    #[test]
    fn diff_with_a_broken_file_or_missing_argument_exits_2() {
        let (_work, a, b) = two_files(GOOD, "{");
        assert_eq!(call(&["diff", &a, &b]).0, 2);
        assert_eq!(call(&["diff", &a]).0, 2);
        assert_eq!(call(&["diff", &a, "no-such-file.json"]).0, 2);
    }

    #[test]
    fn a_name_with_a_line_break_cannot_forge_a_line_of_the_difference() {
        let forged =
            r#"{"name":"A\nchanged [x]: forged","kind":"supplier","source":"s","limits":{}}"#;
        let plain = r#"{"name":"A","kind":"supplier","source":"s","limits":{}}"#;
        let (_work, a, b) = two_files(plain, forged);
        let (code, text, _) = call(&["diff", &a, &b]);
        assert_eq!(code, 1);
        assert_eq!(text.lines().count(), 2, "{text}");
    }

    #[test]
    fn from_machine_prints_a_profile_that_checks_clean_and_tells_what_is_not_a_limit() {
        let work = tempfile::tempdir().unwrap();
        let file = work.path().join("machine.json");
        fs::write(
            &file,
            r#"{"id":"mill","name":"Mill","plugin":"cnc","settings":{"travel_x_mm":300,"latch_on_stop":true}}"#,
        )
        .unwrap();
        let file = file.to_str().unwrap();
        let (code, text, err) = call(&["from-machine", file]);
        assert_eq!(code, 0, "{err}");
        assert!(err.contains("latch_on_stop"), "{err}");
        let profile = work.path().join("profile.json");
        fs::write(&profile, &text).unwrap();
        let (code, out, _) = call(&["check", profile.to_str().unwrap()]);
        assert_eq!(code, 0, "{out}");
        let (code, out, _) = call(&["verify", profile.to_str().unwrap(), &{
            let m = work.path().join("m.json");
            fs::write(&m, r#"{"travel_x_mm":350}"#).unwrap();
            m.to_str().unwrap().to_string()
        }]);
        assert_eq!(code, 1, "{out}");
        assert!(out.contains("max_travel_x_mm"), "{out}");
    }

    #[test]
    fn from_machine_with_an_unmapped_plugin_or_a_missing_file_exits_2() {
        let work = tempfile::tempdir().unwrap();
        let file = work.path().join("machine.json");
        fs::write(&file, r#"{"name":"P","plugin":"pnp","settings":{}}"#).unwrap();
        let (code, _, err) = call(&["from-machine", file.to_str().unwrap()]);
        assert_eq!(code, 2);
        assert!(err.contains("pnp"), "{err}");
        assert_eq!(call(&["from-machine", "no-such-file.json"]).0, 2);
        assert_eq!(call(&["from-machine"]).0, 2);
    }

    #[test]
    fn a_setting_the_machine_file_lacks_and_a_profile_without_limits_are_told() {
        let work = tempfile::tempdir().unwrap();
        let file = work.path().join("machine.json");
        fs::write(&file, r#"{"name":"Mill","plugin":"cnc","settings":{}}"#).unwrap();
        let (code, text, err) = call(&["from-machine", file.to_str().unwrap()]);
        assert_eq!(code, 0, "{err}");
        assert!(
            err.contains("not in the file") && err.contains("spindle_max_rpm"),
            "{err}"
        );
        let profile = work.path().join("profile.json");
        fs::write(&profile, &text).unwrap();
        let (code, out, _) = call(&["check", profile.to_str().unwrap()]);
        assert_eq!(code, 0, "{out}");
        assert!(out.contains("has no limits"), "{out}");
    }

    #[test]
    fn a_value_that_makes_no_sense_and_a_tool_zero_are_findings() {
        let work = tempfile::tempdir().unwrap();
        let file = work.path().join("p.json");
        fs::write(
            &file,
            r#"{"name":"m","kind":"machine","tools":[{"number":0,"diameter_mm":1}],"limits":{"max_power_percent":{"value":400},"max_spindle_rpm":{"value":-1},"min_temp_c":{"value":-20}}}"#,
        )
        .unwrap();
        let (code, out, _) = call(&["check", file.to_str().unwrap()]);
        assert_eq!(code, 1, "{out}");
        assert!(out.contains("above 100 percent"), "{out}");
        assert!(out.contains("cannot be negative"), "{out}");
        assert!(out.contains("starts at 1"), "{out}");
        assert!(out.contains("# 3 findings"), "{out}");
    }

    #[test]
    fn verify_tells_the_measurements_that_no_limit_mentions() {
        let plain = r#"{"name":"A","kind":"supplier","source":"s","limits":{"min_track_mm":{"value":0.15}}}"#;
        let (_work, profile, measured) = two_files(plain, r#"{"track_mm":0.2,"drill_mm":0.1}"#);
        let (code, out, _) = call(&["verify", &profile, &measured]);
        assert_eq!(code, 0, "{out}");
        assert!(
            out.contains("compared with nothing") && out.contains("drill_mm"),
            "{out}"
        );
    }
}

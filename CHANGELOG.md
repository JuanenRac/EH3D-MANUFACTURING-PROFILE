# Changelog

All notable changes to this project are documented here.

## [Unreleased]

## [0.1.2] - Profiles whose gaps and differences are told

**Fixes:** profiles with another hash never compare as the same, the greatest feed of a CNC machine is a limit, and missing limits are told.

**New:** `check-citation` reads the citations kept by a passport or a test record.

### Fixed

- **Profiles with another hash never compare as the same (fix):** a difference in a field with no line of its own, such as the note of a tool, is told as `content`.
- **A change of documents alone runs the tests that check them (fix).**
- **The rules and the notes for contributors no longer say that there is no code (fix).**

- **Gaps of a profile are told (fix):** `from-machine` names the settings that bound a job and are not in the machine file; `check` says when a profile has no limits and reports as findings a tool number 0, a percentage above 100 and a negative turn, feed, percentage or count (a profile with one of these no longer passes); `verify` names the measurements that no limit mentions, without changing its exit code. 3 new tests.

- **The greatest feed of a CNC machine is a limit (fix):** `from-machine` turns `feed_max_mm_min` into `max_feed_mm_min`; before, the profile did not bound the feed. The other settings are now reported as not translated.

### Added

- A zizmor check of the GitHub workflows runs on every pull request and push that changes them; it is advice, only findings of high severity or above fail the run.

- **`check-citation` reads the citations that another record keeps:** a technical passport or a test record with a list `profiles` can be given in place of a citation; the closest citation of the list counts (cited, changed, or none of this profile). Only that list is read. 1 new test.

## [0.1.1] - Fixes and improvements

- **`--help` and `-h` print the usage and end with 0 (fix).** They printed it on the error output as a wrong use (exit code 2), although the convention of the suite says that `--help` ends with 0.

### Changed

- **One word for one thing in the translations:** Spanish says "archivo" (it said "fichero" in places); Japanese says "機械" for the machine; Chinese says "机器" for the machine. The term the suite already used most was taken; no native speaker reviewed it.

## [0.1.0] - Profile citations and a check against the tool inventory

### Added

- **A version of a profile can be cited:** a profile may number its versions (`version`, a whole number from 1; a profile without it keeps the same hash), `cite` prints the citation (name, kind, version and SHA-256), `check-citation` says whether a citation is of this content, of the profile before it changed, or of another profile (exit 1 when it is not of this content), and `diff` shows a change of version and says when the content changed under the same number. 7 new tests.

- **The tool table is compared with the crib of the tool manager:** `check-tools` reads a crib in the format of the tool manager and tells the tool numbers of the profile that it lacks or has with another diameter (the setting `tool_diameter_tolerance_mm`, 0 by default); the crib is only read, and no crib of a real workshop has been tried. 3 new tests.

### Changed

- Documentation: the At a glance table and the tests badge count the Rust tests together with the base tests, the stack names Rust, and the quick start, testing and build sections describe the Rust code (including that EH3D-COMMON must be cloned beside the repository)

- The documents no longer say that the machine files of the server are not read: `from-machine` maps those of a `cnc` or `laser` machine; the summary of the requirements in the eight READMEs gives the numbers of the register.

- The README now starts with the name and e-mail of the author.

## [0.0.9] - The profile of a cnc or laser machine is made from its machine file of the server

- The third-party notices list every dependency of this version again.

- **The lints are the same block in every Rust repository of the suite:** `[workspace.lints.rust]` refuses unsafe code and `[workspace.lints.clippy]` denies the default groups plus `dbg_macro`, `todo` and `unimplemented`; every package takes the block with `[lints] workspace = true`.

- **The checked output, the text of a file printed on one line and the bounded read of an input file come from the shared command kit:** `eh3d-cli-kit` of EH3D-COMMON holds what the command line carried as its own copy; the exit codes are the convention of the whole suite and do not change: 0 done, 1 a check that did not pass, 2 a wrong use or an input that cannot be used.

- **No workflow runs on a timer any more:** the scheduled triggers (and the notice sent to the central dashboard, where there was one) are removed, so GitHub Actions only works on the software of this repository when it changes or when a person starts it.

- **The machine files of the server become profiles (cnc and laser):** the new command `from-machine <machine.json>` reads the body of `POST /work/machines` of a `cnc` or `laser` machine and prints a machine profile whose limits are the settings that bound a job (the travels or the bed, the feeds, the power, the turns of the spindle), each named after its setting with its unit and with the setting as its source; the settings that are not limits (the connection, the latch of an emergency stop) are told on the error output, a plugin without a mapping and a mapped setting that is not a finite number are refused with the exit code 2, and `machine_file::settings_of` gives the settings back. 10 new tests; nothing has been read from a running server.

## [0.0.8] - Files are read with their size limit held, and a result that cannot be written is told, and two versions of a profile can be compared

- **`diff` tells what changed between two versions of a profile:** a limit that became tighter (a minimum that went up, a maximum that went down), looser, added or removed, the changes of the tool table (by tool number, whatever the order) and of the name, kind, sources and remedies. A change that holds a design to less than before (a looser limit, a removed one, or one that cannot be classified because the name is not `min_` or `max_` or a bound is not a finite number) is counted apart. Exit code 1 for any difference, or only for a loosening when the new setting `diff_fail_only_on_loosened` is on (off by default). Written text from the files is printed on one line, so a name cannot forge a line of the result.
- **16 more tests** of the Rust code, among them a seeded campaign that checks that the difference of two random profiles mirrors when they are swapped, and one that checks that a profile that is only tightened never loosens. Written on a branch and run on one computer only (`cargo clippy -D warnings` and `cargo test`); nothing has run with the profile of a real machine.

- **Every code file carries the header of authorship with the mail of the author:** the name of the repository and the path of the file, the author with his mail and the licence; `tools/headers.py` writes it (`--write`) and `tools/ci_validate.py` fails on a code file without it.
- **The validation of the repository refuses the address of a real machine of the workshop:** `tools/ci_validate.py` (the shared copy) fails when a tracked file holds it and asks for an address of the documentation range (192.0.2.0/24).
- **A result that cannot be written ends with the exit code 2:** an error writing the result (a full disk, a closed pipe) was ignored and the program ended with 0 and a JSON cut short; every write and the flush at the end are now checked.
- **An input file is read with its size limit held while it is read:** only a regular file is read (a device or a named pipe is refused) and a file that grows past `max_file_bytes` after its size was looked at is refused instead of being read whole.
- **4 more tests** of the Rust code, for the above.

## [0.0.7] - Files with a byte order mark and non-finite limits are handled safely

- **The test count in the README is the current one:** the README in the eight languages says 74 tests of the Rust code, as the status page does; the translations have no native review.
- **A profile, a measurements file or a settings file saved with a byte order mark is read:** editors of Windows put the mark at the start of a UTF-8 file and it was refused (`a JSON object was expected`, or an unknown key in the settings).
- **A bound of `-0.0` has the hash of `0.0`:** the two are the same bound but were written differently, so two profiles with the same content had different hashes.
- **`verify` refuses a limit that is not a finite number when a measurement answers it:** with the check of the profile switched off such a limit let every measurement pass (an infinite minimum with a tolerance of zero turned into not-a-number). The error names the limit.
- **11 more tests** of the Rust code: the byte order mark, `-0.0`, limits that are not finite, a field written twice in a tool or a limit, input nested very deep, numbers out of range, text after the measurements, a directory or a file that is not text as input, a file over the size limit, and the signs, exponents and spaces of the numbers of the settings.

## [0.0.6] - A verification that compares nothing fails

- **`verify` fails when it compares nothing:** with a profile without limits, or with no measurement that answers one, it said "0 violations" and exit code 0. It now says that nothing was compared and exits with 1. A partly measured profile behaves as before.
- **1 more test** of the Rust code, for the above.
- **A name read from a file can no longer forge a line of the output:** line breaks and control characters in the findings, the violations, the limits not evaluated and the error messages are printed as spaces. What is compared, hashed and the exit codes do not change.
- **1 more test** of the Rust code, for the above.

## [0.0.5] - Duplicated limits and measurements are refused, and many more tests

- **A limit or a measurement written twice is refused:** the last one took the place of the first in silence, so a looser bound or another measurement was compared and could pass. The profile and the measurements file now say which key is repeated.
- **A JSON array is no longer read as a profile:** only an object is.
- **11 more tests** of the Rust code: a profile cut at every place, bad measurement files, the units, the tolerance on both sides and a seeded campaign against the plain comparison of every bound.
- **More tests, for the shared tools of the base and for the profile and the settings:** `tools/test_shared_tools.py` adds 65 tests that run the lessons linter, the workflow check, the CHANGELOG check of a pull request and the banner check on small inputs made by the test itself (findings, baselines, exit codes and the shape of what they print). The Rust code gets 20 more: a text that is not a profile or has a field the format does not know is an error and never a panic, the hash does not depend on the order of the keys and survives writing and reading again, a measurement exactly on a limit passes, the violations and the unmeasured limits come sorted, a limit without a source takes the source of the profile, the most entries is read and one more is not, 20 000 measurements are compared, and the settings file reads comments, the three spellings of a switch, the line of an error and the range of the tolerance.
- **The register of requirements names a test for each row:** `docs/REQUIREMENTS.md` has one row for each capability with an identifier (`MPRO-001` on), its state (planned, prototype, implemented or validated), how far it is (done, partial, pending or blocked), its evidence (simulator, host-test or none), the test that shows it and its limits; a capability that is not written names the test that will show it. `tests/reqs.rs` reads the table and fails when a test does not exist, when a state does not agree with the progress or the evidence, when `docs/STATUS.md` does not say the same numbers, when a README does not link the documents or when a document holds a date or a private reference. `docs/SCOPE.md`, `docs/STATUS.md` and `docs/NOT_YET.md` are rewritten to the same shape and the eight READMEs link the five documents.
- The shared workflow checker (`tools/workflow_hygiene.py`) is the current one of the documentation hub: the filters under a trigger (branches, paths, types) are no longer read as events.

## [0.0.4] - Reversed limits and measures that are not numbers refused

- **A test fixes the known value of the hash of a fixed profile:** until now the tests compared two calculations of the same code, so an accidental change of the order of the fields or of the way the content is written would have changed every hash that was ever quoted without a test failing. The test writes the expected hash of a fixed case.

- **The threat model says what the code already does:** the rows of `docs/THREAT_MODEL.md` that have a mitigation in the code and a test for it are marked `partial` and name the tests and what is still not covered; the rows without either stay `planned`.

- **`verify` checks the profile first:** while the profile has findings it prints them, compares nothing and exits with 1, because a profile with a bad limit gives a verdict that means nothing. The setting `check_before_verify` (on by default) turns it off.
- **`verify` says which limits it could not evaluate:** a limit that no measurement answers (an empty measurements file, a misspelt quantity) was skipped in silence and the run ended with `# 0 violations`. It now also prints how many limits were not evaluated and which, and the new setting `require_all_limits_measured` (off by default, as before) makes that a failure with exit code 1. Tested.
- **The check names a minimum above the maximum of the same quantity:** `min_track_mm` of 0.2 with `max_track_mm` of 0.1 is reported as a bad limit (`PHOENIX-MPRO-002`), because no measurement can meet both; equal bounds are accepted.
- **`verify` refuses a measurement that is not a finite number:** a value that is not a number, or infinite, was below no minimum and above no maximum and so passed every limit; now it ends the run with an error that names the quantity (exit code 2).
- **The settings refuse `max_file_bytes = 0` and a unit written twice:** a limit of zero bytes would refuse every file, and `units = mm, rpm, MM` repeats a unit (the names are compared in lower case).

## [0.0.3] - Shared validation checks, split CI workflows and pinned Rust toolchain

- **The shared validation tools are updated:** the validator also runs the workflow and lessons checks of the suite with their latest rules, including a check to run before every push.
- **The CI validation checks the workflows and the lessons of past CI failures against a baseline:** `tools/workflow_hygiene.py` and `tools/lessons_lint.py` (copies of the shared tools) run in the validation, and only findings that are not in `tools/workflow_hygiene_baseline.json` and `tools/lessons_lint_baseline.json` fail it, so what exists today stays as it is and a new one is caught. `python tools/workflow_hygiene.py --root . --detail` and `python tools/lessons_lint.py --repo .` list the findings.
- **The validation of the CI is the reusable one of the documentation hub:** the job `validate` calls `validate.yml` of EH3D-DOCS (pinned by commit) and the check of the CHANGELOG is a job of its own.
- **The CI is split in two workflows:** the validation of the repository (manifest, documentation, pictures, tools) stays in `ci.yml` and the Rust jobs move to `rust.yml`, which does not run for a change that only touches Markdown files or pictures, so a change of the documentation no longer builds the code on two systems, and they keep a cache of the build. The names of the jobs are the same.
- **The Rust toolchain is pinned:** `rust-toolchain.toml` fixes the version of Rust (the same one in every repository of the suite) with `rustfmt` and `clippy`, the workflows install that version and not `stable`, so a new release of Rust cannot turn the CI red by itself.

## [0.0.2] - First release: the library, the command line, the stable error codes and the tests

- **Brand:** Add the application icon and the logos of the program.
- **Shared checks updated:** the validator also compares the badge and the Version row of the README with the manifest, fails when one of its checks cannot run, and the CHANGELOG step of the workflow reads the base branch from the environment.

- Add the library: profiles of a machine or a supplier with a tool table and limits named `min_<quantity>` or `max_<quantity>` where the quantity ends in its unit; the format refuses a field it does not know.
- Find and report, with stable codes `PHOENIX-MPRO-001` to `PHOENIX-MPRO-006`: numbers without a unit, bad limits, conflicting tool definitions and restrictions without a source.
- Cite a profile by the SHA-256 of its content and compare the measurements of a design with the limits, naming the limit, its source and the remedy.
- Add the command line (`check`, `hash`, `verify`) and a settings file; run format, lints and tests of the Rust code on Linux and Windows in the CI.
- **The workflows are hardened:** every action is pinned by its commit with its version in a comment, and the checkouts keep no credentials.

## [0.0.1] - The base of the repository

- **The base that every repository of the suite has:** the manifest, the README files in eight languages, this changelog, the CI workflow, the issue and pull-request templates, and the shared checks of EH3D-DOCS (the repository check and the drawers of the two README pictures).
- **A planned project, described honestly:** the scope, the requirements (all planned), the relations with other repositories, the threat model, the decisions that apply and the rules for writing code are in `docs/`; there is no code yet.

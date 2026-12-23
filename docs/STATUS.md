# EH3D-MANUFACTURING-PROFILE: status

## Current state

EH3D-MANUFACTURING-PROFILE is early code on a computer: a Rust library and a command line (`check`, `hash`, `verify`, `diff`, `from-machine`) that read a JSON profile whose limits always carry their unit, check it, cite it by the SHA-256 of its content and compare the measurements of a design with its limits. All of it has run only on data made by its own tests. The machine file of a `cnc` or `laser` machine of the server is mapped to a profile (`from-machine`), but nothing was read from a running server and the mapping of the other plugins is not written; the tool table is compared with a crib of the tool manager written by the tests, and a profile can be cited by its version and hash, nothing has been run with the profile of a real machine and no requirement is validated.

## Capabilities

The official state of each capability is in `REQUIREMENTS.md`. The register has 22 requirements: 17 implemented, 5 prototype, 0 planned and 0 validated. By progress: 17 done, 5 partial, 0 pending and 0 blocked. This page never states a state that `REQUIREMENTS.md` does not.

## Open questions

* Which machine file formats the first version maps.
* Which program of the suite keeps the citation of a profile.

## What it needs from other repositories

* EH3D-COMMON: the container and the canonical JSON.
* EH3D-SERVER: the machine files it uses, to be mapped.
* EH3D-TOOL-MANAGER: the tool table to agree with.

## Known technical debt and omitted tests

* 114 tests of the Rust code (nine of them keep this register true) and the 68 of the base (65 of them test the shared tools of the base); the Rust tests build their own profiles and never touch real data.
* Not tested: very large profiles.
* `cargo deny` is not run yet.

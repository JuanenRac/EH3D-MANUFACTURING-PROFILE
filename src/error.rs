// =============================================================================
// EH3D-MANUFACTURING-PROFILE - src/error.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
// SPDX-License-Identifier: GPL-3.0-or-later
//! The typed errors of the library. Nothing panics on bad input: every refusal is one of these.

use std::path::PathBuf;

/// Everything that can go wrong while reading a profile or a configuration.
#[derive(Debug, thiserror::Error)]
pub enum MproError {
    /// The configuration has a line that is not `key = value`.
    #[error("configuration line {line}: expected `key = value`")]
    ConfigSyntax {
        /// 1-based line number.
        line: usize,
    },
    /// The configuration names a key this version does not know.
    #[error("configuration line {line}: unknown key `{key}`")]
    ConfigUnknownKey {
        /// 1-based line number.
        line: usize,
        /// The key as written.
        key: String,
    },
    /// The configuration value cannot be used.
    #[error("configuration line {line}: bad value for `{key}`")]
    ConfigBadValue {
        /// 1-based line number.
        line: usize,
        /// The key as written.
        key: String,
    },
    /// The profile is not valid JSON of the expected shape.
    #[error("the profile cannot be read: {0}")]
    BadJson(String),
    /// A machine file of the server is not the body of `POST /work/machines`, or a setting that is a limit is not a finite number.
    #[error("the machine file cannot be read: {0}")]
    BadMachineFile(String),
    /// A machine file of a plugin that has no mapping to a profile.
    #[error("the plugin `{0}` has no mapping to a profile (only cnc and laser have)")]
    UnsupportedPlugin(String),
    /// A citation of a profile is not one.
    #[error("the citation cannot be read: {0}")]
    BadCitation(String),
    /// The crib of the tool manager is not one, or cannot be trusted.
    #[error("the crib cannot be read: {0}")]
    BadCrib(String),
    /// A measurement is not a finite number, so it cannot be compared with a limit.
    #[error("the measurement `{0}` is not a finite number")]
    NonFiniteMeasurement(String),
    /// A limit that a measurement answers is not a finite number, so the comparison would mean nothing.
    #[error("the limit `{0}` is not a finite number")]
    NonFiniteLimit(String),
    /// A measurement names a quantity that no limit of the profile mentions, and the settings say that is an error.
    #[error("no limit of the profile mentions the measurement `{0}`")]
    UnknownMeasurement(String),
    /// A bound of the configuration was exceeded.
    #[error("limit exceeded: {what}")]
    TooLarge {
        /// Which bound.
        what: &'static str,
    },
    /// A file could not be read.
    #[error("cannot read {path}: {source}")]
    Io {
        /// The path that failed (as given by the caller).
        path: PathBuf,
        /// The operating system error.
        #[source]
        source: std::io::Error,
    },
}

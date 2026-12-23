// =============================================================================
// EH3D-MANUFACTURING-PROFILE - src/crib.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
// SPDX-License-Identifier: GPL-3.0-or-later
//! The tool table of a profile against the crib of the tool manager (the JSON document `{"schema_version":1,"tools":[{"id":1,"diameter_mm":0.8,...}]}`).
//!
//! The number of a tool of the profile is the `id` of a tool of the crib. The crib belongs to the tool manager: only the number and the diameter of its tools are
//! read, its other fields are left alone, and nothing is written to it. A tool of the crib that the profile does not list is not an error.

use crate::config::Config;
use crate::error::MproError;
use crate::profile::{without_bom, Finding, Profile};
use crate::Code;
use serde::Deserialize;
use std::collections::BTreeMap;

/// The highest format of a crib that is read.
pub const CRIB_FORMAT: u64 = 2;

#[derive(Debug, Deserialize)]
struct CribFile {
    #[serde(default)]
    schema_version: u64,
    tools: Vec<CribTool>,
}

#[derive(Debug, Deserialize)]
struct CribTool {
    id: u32,
    diameter_mm: f64,
}

/// The diameters of the tools of a crib by their number.
pub fn read_crib(text: &str, config: &Config) -> Result<BTreeMap<u32, f64>, MproError> {
    let bad = |what: String| MproError::BadCrib(what);
    let text = without_bom(text);
    if !text.trim_start().starts_with('{') {
        return Err(bad("a JSON object was expected".into()));
    }
    let file: CribFile = serde_json::from_str(text).map_err(|e| bad(e.to_string()))?;
    if file.schema_version > CRIB_FORMAT {
        return Err(bad(format!(
            "the crib has format {}; this program reads up to {CRIB_FORMAT}",
            file.schema_version
        )));
    }
    if file.tools.len() > config.max_entries {
        return Err(MproError::TooLarge {
            what: "tools of the crib",
        });
    }
    let mut out = BTreeMap::new();
    for tool in file.tools {
        if tool.id == 0 || !tool.diameter_mm.is_finite() || tool.diameter_mm <= 0.0 {
            return Err(bad(format!(
                "the tool {} has no usable number or diameter",
                tool.id
            )));
        }
        if out.insert(tool.id, tool.diameter_mm).is_some() {
            return Err(bad(format!("the number {} is used twice", tool.id)));
        }
    }
    Ok(out)
}

/// The tools of the profile that the crib does not have, or has with another diameter (beyond `tool_diameter_tolerance_mm`), by tool number.
pub fn compare_tools(
    profile: &Profile,
    crib: &BTreeMap<u32, f64>,
    config: &Config,
) -> Vec<Finding> {
    let mut out: Vec<Finding> = Vec::new();
    let mut tools: Vec<_> = profile.tools.iter().collect();
    tools.sort_by(|a, b| {
        a.number
            .cmp(&b.number)
            .then(a.diameter_mm.total_cmp(&b.diameter_mm))
    });
    tools.dedup_by(|a, b| a.number == b.number && a.diameter_mm == b.diameter_mm);
    for tool in tools {
        let message = match crib.get(&tool.number) {
            None => "the crib has no tool with this number".to_string(),
            // written so that a diameter that is not a number is never taken as the same
            Some(d) if (tool.diameter_mm - d).abs() <= config.tool_diameter_tolerance_mm => {
                continue
            }
            Some(d) => format!(
                "the diameter is {} in the profile and {d} in the crib",
                tool.diameter_mm
            ),
        };
        out.push(Finding {
            code: Code::ConflictingTool,
            subject: format!("tool {}", tool.number),
            message,
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const CRIB: &str = r#"{"schema_version":1,"next_id":4,"tools":[
        {"id":1,"name":"drill","kind":"drill","diameter_mm":0.8,"holes":12},
        {"id":2,"name":"mill","kind":"end-mill","diameter_mm":3.175},
        {"id":3,"name":"spare","kind":"drill","diameter_mm":1.0}]}"#;

    fn profile(tools: &str) -> Profile {
        let text = format!(r#"{{"name":"m","kind":"machine","tools":[{tools}]}}"#);
        Profile::from_json(&text, &Config::default()).unwrap()
    }

    #[test]
    fn the_tool_table_is_compared_with_the_crib_of_the_tool_manager() {
        let config = Config::default();
        let crib = read_crib(CRIB, &config).unwrap();
        let same = profile(r#"{"number":1,"diameter_mm":0.8},{"number":2,"diameter_mm":3.175}"#);
        assert!(compare_tools(&same, &crib, &config).is_empty());
        let other = profile(r#"{"number":7,"diameter_mm":2.0},{"number":1,"diameter_mm":0.9}"#);
        let findings = compare_tools(&other, &crib, &config);
        assert_eq!(findings.len(), 2, "{findings:?}");
        assert_eq!(findings[0].subject, "tool 1");
        assert!(findings[0].message.contains("0.9") && findings[0].message.contains("0.8"));
        assert_eq!(findings[1].subject, "tool 7");
        assert!(findings.iter().all(|f| f.code == Code::ConflictingTool));
    }

    #[test]
    fn a_tolerance_of_diameter_is_a_setting_and_is_zero_by_default() {
        let crib = read_crib(CRIB, &Config::default()).unwrap();
        let near = profile(r#"{"number":1,"diameter_mm":0.801}"#);
        assert_eq!(compare_tools(&near, &crib, &Config::default()).len(), 1);
        let loose = Config::parse("tool_diameter_tolerance_mm = 0.01\n").unwrap();
        assert!(compare_tools(&near, &crib, &loose).is_empty());
    }

    #[test]
    fn a_crib_that_cannot_be_trusted_is_refused() {
        let config = Config::default();
        for text in [
            "",
            "[]",
            "{}",
            r#"{"tools":{}}"#,
            r#"{"schema_version":3,"tools":[]}"#,
            r#"{"tools":[{"id":1,"diameter_mm":1},{"id":1,"diameter_mm":2}]}"#,
            r#"{"tools":[{"id":0,"diameter_mm":1}]}"#,
            r#"{"tools":[{"id":1,"diameter_mm":0}]}"#,
            r#"{"tools":[{"id":1,"diameter_mm":1e999}]}"#,
            r#"{"tools":[{"id":1,"id":2,"diameter_mm":1}]}"#,
            r#"{"tools":[{"diameter_mm":1}]}"#,
        ] {
            assert!(
                matches!(read_crib(text, &config), Err(MproError::BadCrib(_))),
                "{text}"
            );
        }
        let small = Config {
            max_entries: 2,
            ..Config::default()
        };
        assert!(matches!(
            read_crib(CRIB, &small),
            Err(MproError::TooLarge { .. })
        ));
        assert_eq!(
            read_crib(&format!("\u{feff}{CRIB}"), &config)
                .unwrap()
                .len(),
            3
        );
    }
}

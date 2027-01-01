// =============================================================================
// EH3D-MANUFACTURING-PROFILE - src/machine_file.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
// SPDX-License-Identifier: GPL-3.0-or-later
//! The machine files of the server as profiles.
//!
//! A machine of the server is made with `POST /work/machines`: an id, a name, a plugin and its settings. For the plugins `laser` and `cnc` the settings that bound what a job may
//! ask (the bed or the travels, the feeds, the power, the turns of the spindle) become the limits of a machine profile, each named after the setting with its unit; the settings
//! that are not limits (the connection, the latch of an emergency stop, switches) are listed as not mapped, never dropped without a word. The server stays the one that decides
//! what a setting may be: nothing here widens a bound, and the profile is a copy that a design can be checked against.

use crate::error::MproError;
use crate::profile::{unique_map, without_bom, Kind, Limit, Profile};
use serde::Deserialize;
use serde_json::{Map, Value};
use std::collections::BTreeMap;

/// A setting of the server and the limit of the profile it becomes.
type Mapping = (&'static str, &'static str);

/// The settings of a `laser` machine that are limits.
const LASER: &[Mapping] = &[
    ("bed_x_mm", "max_bed_x_mm"),
    ("bed_y_mm", "max_bed_y_mm"),
    ("power_limit_pct", "max_power_percent"),
    ("max_feed_mm_min", "max_feed_mm_min"),
    ("rapid_mm_min", "max_rapid_mm_min"),
];

/// The settings of a `cnc` machine that are limits.
const CNC: &[Mapping] = &[
    ("travel_x_mm", "max_travel_x_mm"),
    ("travel_y_mm", "max_travel_y_mm"),
    ("travel_z_mm", "max_travel_z_mm"),
    ("jog_max_mm", "max_jog_mm"),
    ("jog_max_feed", "max_jog_feed_mm_min"),
    ("spindle_max_rpm", "max_spindle_rpm"),
    ("feed_max_mm_min", "max_feed_mm_min"),
    ("rapid_mm_min", "max_rapid_mm_min"),
];

/// The plugins that have a mapping.
pub const PLUGINS: [&str; 2] = ["cnc", "laser"];

fn mapping(plugin: &str) -> Option<&'static [Mapping]> {
    match plugin {
        "laser" => Some(LASER),
        "cnc" => Some(CNC),
        _ => None,
    }
}

/// The body of `POST /work/machines`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct MachineFile {
    #[serde(default)]
    id: String,
    name: String,
    plugin: String,
    #[serde(default, deserialize_with = "unique_map")]
    settings: BTreeMap<String, Value>,
}

/// A profile made from a machine file, and what could not be mapped.
#[derive(Debug, Clone, PartialEq)]
pub struct FromMachine {
    /// The machine profile.
    pub profile: Profile,
    /// The settings of the file that are not limits and so are not in the profile, sorted.
    pub not_mapped: Vec<String>,
    /// The settings that bound a job and are not in the file: the profile does not limit them, whatever the server fills in.
    pub absent: Vec<String>,
}

/// Read a machine file of the server and make its profile. A plugin without a mapping, a mapped setting that is not a finite number and a file that is not the body of
/// `POST /work/machines` are refused.
pub fn from_machine_file(text: &str) -> Result<FromMachine, MproError> {
    let bad = |what: String| MproError::BadMachineFile(what);
    let mut reader = serde_json::Deserializer::from_str(without_bom(text));
    let file = MachineFile::deserialize(&mut reader).map_err(|e| bad(e.to_string()))?;
    reader.end().map_err(|e| bad(e.to_string()))?;
    let Some(table) = mapping(&file.plugin) else {
        return Err(MproError::UnsupportedPlugin(file.plugin));
    };
    let mut limits = BTreeMap::new();
    let mut not_mapped = Vec::new();
    for (key, value) in &file.settings {
        let Some((_, limit)) = table.iter().find(|(setting, _)| *setting == key.as_str()) else {
            not_mapped.push(key.clone());
            continue;
        };
        let number = value
            .as_f64()
            .filter(|n| n.is_finite())
            .ok_or_else(|| bad(format!("the setting `{key}` is not a finite number")))?;
        limits.insert(
            (*limit).to_string(),
            Limit {
                value: number,
                source: format!("the setting `{key}` of the machine file of the server"),
                remedy: format!(
                    "keep the design inside what the setting `{key}` of the machine allows, or change the setting on the server"
                ),
            },
        );
    }
    let mut absent: Vec<String> = table
        .iter()
        .filter(|(setting, _)| !file.settings.contains_key(*setting))
        .map(|(setting, _)| (*setting).to_string())
        .collect();
    absent.sort();
    let profile = Profile {
        name: file.name,
        kind: Kind::Machine,
        source: if file.id.is_empty() {
            format!("a machine file of the server, plugin {}", file.plugin)
        } else {
            format!(
                "the machine file `{}` of the server, plugin {}",
                file.id, file.plugin
            )
        },
        version: None,
        tools: Vec::new(),
        limits,
    };
    Ok(FromMachine {
        profile,
        not_mapped,
        absent,
    })
}

/// The settings of a machine of the plugin that a profile holds, as the `settings` object of the body of `POST /work/machines`. A limit that is not one of the plugin is
/// listed in the second part, and nothing is invented for a setting the profile does not have.
pub fn settings_of(
    profile: &Profile,
    plugin: &str,
) -> Result<(Map<String, Value>, Vec<String>), MproError> {
    let Some(table) = mapping(plugin) else {
        return Err(MproError::UnsupportedPlugin(plugin.to_string()));
    };
    let mut settings = Map::new();
    let mut left = Vec::new();
    for (name, limit) in &profile.limits {
        match table
            .iter()
            .find(|(_, limit_name)| *limit_name == name.as_str())
        {
            Some((setting, _)) => {
                let number = serde_json::Number::from_f64(limit.value)
                    .ok_or_else(|| MproError::NonFiniteLimit(name.clone()))?;
                settings.insert((*setting).to_string(), Value::Number(number));
            }
            None => left.push(name.clone()),
        }
    }
    Ok((settings, left))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Config;

    const CNC_FILE: &str = r#"{"id":"mill-1","name":"Workshop mill","plugin":"cnc","settings":{"travel_x_mm":300.0,"travel_y_mm":200.0,"travel_z_mm":60.0,"jog_max_mm":50.0,"jog_max_feed":1000.0,"spindle_max_rpm":12000.0,"rapid_mm_min":3000.0,"latch_on_stop":true,"connection":{"kind":"demo"}}}"#;
    const LASER_FILE: &str = r#"{"id":"laser-1","name":"Diode laser","plugin":"laser","settings":{"bed_x_mm":400.0,"bed_y_mm":300.0,"power_limit_pct":40.0,"max_feed_mm_min":6000.0,"rapid_mm_min":12000.0,"max_s":1000,"over_limit":"reject"}}"#;

    #[test]
    fn a_machine_file_of_the_server_round_trips_through_a_profile() {
        for (text, plugin) in [(CNC_FILE, "cnc"), (LASER_FILE, "laser")] {
            let made = from_machine_file(text).unwrap();
            assert!(made.profile.check(&Config::default()).is_empty());
            let (settings, left) = settings_of(&made.profile, plugin).unwrap();
            assert!(left.is_empty());
            let original: Value = serde_json::from_str(text).unwrap();
            for (key, value) in &settings {
                assert_eq!(original["settings"][key].as_f64(), value.as_f64(), "{key}");
            }
            // every mapped setting of the file came back
            let mapped = original["settings"]
                .as_object()
                .unwrap()
                .keys()
                .filter(|k| {
                    mapping(plugin)
                        .unwrap()
                        .iter()
                        .any(|(s, _)| *s == k.as_str())
                })
                .count();
            assert_eq!(settings.len(), mapped);
        }
    }

    #[test]
    fn the_limits_are_named_after_the_settings_with_their_unit_and_say_where_they_come_from() {
        let made = from_machine_file(CNC_FILE).unwrap();
        let p = &made.profile;
        assert_eq!(p.name, "Workshop mill");
        assert_eq!(p.kind, Kind::Machine);
        assert_eq!(p.limits["max_travel_x_mm"].value, 300.0);
        assert_eq!(p.limits["max_spindle_rpm"].value, 12000.0);
        assert_eq!(p.limits["max_jog_feed_mm_min"].value, 1000.0);
        assert!(p.limits["max_travel_z_mm"].source.contains("travel_z_mm"));
        assert!(p.limits.values().all(|l| !l.remedy.is_empty()));
        assert!(p.source.contains("mill-1"));
    }

    #[test]
    fn a_setting_that_is_not_a_limit_is_listed_and_never_dropped_without_a_word() {
        let made = from_machine_file(CNC_FILE).unwrap();
        assert_eq!(made.not_mapped, vec!["connection", "latch_on_stop"]);
        let made = from_machine_file(LASER_FILE).unwrap();
        assert_eq!(made.not_mapped, vec!["max_s", "over_limit"]);
    }

    #[test]
    fn the_greatest_feed_of_a_cnc_machine_is_a_limit_and_comes_back_under_its_name() {
        let text = r#"{"name":"m","plugin":"cnc","settings":{"feed_max_mm_min":2000}}"#;
        let made = from_machine_file(text).unwrap();
        assert_eq!(made.profile.limits["max_feed_mm_min"].value, 2000.0);
        assert!(made.not_mapped.is_empty());
        let (settings, left) = settings_of(&made.profile, "cnc").unwrap();
        assert_eq!(settings["feed_max_mm_min"].as_f64(), Some(2000.0));
        assert!(left.is_empty());
    }

    #[test]
    fn a_plugin_without_a_mapping_is_refused_and_named() {
        let text = r#"{"name":"A printer","plugin":"printer3d","settings":{}}"#;
        match from_machine_file(text) {
            Err(MproError::UnsupportedPlugin(name)) => assert_eq!(name, "printer3d"),
            other => panic!("{other:?}"),
        }
        assert!(matches!(
            settings_of(&from_machine_file(CNC_FILE).unwrap().profile, "pnp"),
            Err(MproError::UnsupportedPlugin(_))
        ));
    }

    #[test]
    fn a_mapped_setting_that_is_not_a_finite_number_is_refused() {
        for value in ["\"300\"", "null", "true", "[1]", "1e999"] {
            let text =
                format!(r#"{{"name":"m","plugin":"cnc","settings":{{"travel_x_mm":{value}}}}}"#);
            assert!(
                matches!(from_machine_file(&text), Err(MproError::BadMachineFile(_))),
                "{value}"
            );
        }
    }

    #[test]
    fn a_file_that_is_not_the_body_of_a_machine_is_refused() {
        for text in [
            "",
            "[]",
            r#"{"plugin":"cnc"}"#,
            r#"{"name":"m"}"#,
            r#"{"name":"m","plugin":"cnc","settings":{},"extra":1}"#,
            r#"{"name":"m","plugin":"cnc","settings":{"travel_x_mm":1,"travel_x_mm":2}}"#,
            r#"{"name":"m","plugin":"cnc","settings":{}} {}"#,
        ] {
            assert!(
                matches!(from_machine_file(text), Err(MproError::BadMachineFile(_))),
                "{text}"
            );
        }
    }

    #[test]
    fn a_byte_order_mark_and_a_machine_without_settings_are_read() {
        let text = "\u{feff}{\"name\":\"m\",\"plugin\":\"laser\"}";
        let made = from_machine_file(text).unwrap();
        assert!(made.profile.limits.is_empty());
        assert!(made.profile.source.contains("laser"));
    }

    #[test]
    fn a_limit_that_the_plugin_has_no_setting_for_is_listed_when_going_back() {
        let mut profile = from_machine_file(CNC_FILE).unwrap().profile;
        profile.limits.insert(
            "min_track_mm".to_string(),
            Limit {
                value: 0.15,
                source: "a supplier".to_string(),
                remedy: "widen it".to_string(),
            },
        );
        let (settings, left) = settings_of(&profile, "cnc").unwrap();
        assert_eq!(left, vec!["min_track_mm"]);
        assert!(!settings.contains_key("min_track_mm"));
    }
}

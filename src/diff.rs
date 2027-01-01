// =============================================================================
// EH3D-MANUFACTURING-PROFILE - src/diff.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
// SPDX-License-Identifier: GPL-3.0-or-later
//! The difference between two versions of a profile, told as what a person must look at: which limits became tighter, which became looser (the dangerous change,
//! because a design that passed before may pass now for the wrong reason), which were added or removed, and what changed in the tool table and in the sources.
//!
//! The rule about what a new version may change is this: a version that only tightens, adds limits or changes sources and remedies loosens nothing; a version that
//! loosens, removes or cannot classify a limit must be read by a person before it is cited. Nothing here decides that a change is allowed.

use crate::profile::{split_limit, Kind, Profile};
use std::collections::{BTreeMap, BTreeSet};

/// What kind of change one line of the difference is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ChangeKind {
    /// The name, the kind or the source of the profile as a whole changed.
    Header,
    /// A limit that the old version did not have.
    Added,
    /// A limit that the new version no longer has: the design is held to less.
    Removed,
    /// A minimum that went up or a maximum that went down: the design is held to more.
    Tighter,
    /// A minimum that went down or a maximum that went up: the design is held to less.
    Looser,
    /// The bound of a limit changed and the direction cannot be told (the name is not `min_` or `max_`, or a bound is not a finite number).
    Changed,
    /// The source of a limit changed.
    Source,
    /// The remedy of a limit changed.
    Remedy,
    /// A tool number that the old version did not have.
    ToolAdded,
    /// A tool number that the new version no longer has.
    ToolRemoved,
    /// The diameters of a tool number changed.
    ToolChanged,
}

impl ChangeKind {
    /// The word that is printed for the kind.
    pub fn as_str(self) -> &'static str {
        match self {
            ChangeKind::Header => "header",
            ChangeKind::Added => "added",
            ChangeKind::Removed => "removed",
            ChangeKind::Tighter => "tighter",
            ChangeKind::Looser => "looser",
            ChangeKind::Changed => "changed",
            ChangeKind::Source => "source",
            ChangeKind::Remedy => "remedy",
            ChangeKind::ToolAdded => "tool-added",
            ChangeKind::ToolRemoved => "tool-removed",
            ChangeKind::ToolChanged => "tool-changed",
        }
    }

    /// Whether the change holds a design to less than before, or may do so. A change that cannot be classified counts, because a person has to look at it.
    pub fn loosens(self) -> bool {
        matches!(
            self,
            ChangeKind::Removed | ChangeKind::Looser | ChangeKind::Changed
        )
    }
}

/// One line of the difference.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Change {
    /// What kind of change.
    pub kind: ChangeKind,
    /// The limit name, `tool <number>`, or the field of the header.
    pub subject: String,
    /// The old and the new value, in English.
    pub detail: String,
}

impl Change {
    /// The sentence of the change.
    pub fn explanation(&self) -> String {
        format!("{} [{}]: {}", self.kind.as_str(), self.subject, self.detail)
    }
}

fn change(kind: ChangeKind, subject: &str, detail: String) -> Change {
    Change {
        kind,
        subject: subject.to_string(),
        detail,
    }
}

/// Two numbers are the same when they are equal (`-0.0` and `0.0` are) or when both are not-a-number.
fn same(a: f64, b: f64) -> bool {
    a == b || (a.is_nan() && b.is_nan())
}

fn kind_text(kind: Kind) -> &'static str {
    match kind {
        Kind::Machine => "machine",
        Kind::Supplier => "supplier",
    }
}

fn tool_map(profile: &Profile) -> BTreeMap<u32, Vec<f64>> {
    let mut map: BTreeMap<u32, Vec<f64>> = BTreeMap::new();
    for tool in &profile.tools {
        map.entry(tool.number)
            .or_default()
            .push(tool.diameter_mm + 0.0);
    }
    for list in map.values_mut() {
        list.sort_by(f64::total_cmp);
    }
    map
}

fn list_text(list: &[f64]) -> String {
    list.iter()
        .map(|d| format!("{d}"))
        .collect::<Vec<_>>()
        .join(", ")
}

/// The differences between the old and the new version of a profile, in a fixed order: the header, then the limits by name, then the tools by number.
/// Two profiles with the same content give an empty list.
pub fn diff(old: &Profile, new: &Profile) -> Vec<Change> {
    let mut out = Vec::new();
    if old.name != new.name {
        out.push(change(
            ChangeKind::Header,
            "name",
            format!("`{}` -> `{}`", old.name, new.name),
        ));
    }
    if old.kind != new.kind {
        out.push(change(
            ChangeKind::Header,
            "kind",
            format!("{} -> {}", kind_text(old.kind), kind_text(new.kind)),
        ));
    }
    if old.source != new.source {
        out.push(change(
            ChangeKind::Header,
            "source",
            format!("`{}` -> `{}`", old.source, new.source),
        ));
    }
    if old.version != new.version {
        let text = |v: Option<std::num::NonZeroU32>| match v {
            Some(n) => n.to_string(),
            None => "none".to_string(),
        };
        out.push(change(
            ChangeKind::Header,
            "version",
            format!("{} -> {}", text(old.version), text(new.version)),
        ));
    }
    let names: BTreeSet<&String> = old.limits.keys().chain(new.limits.keys()).collect();
    for name in names {
        match (old.limits.get(name), new.limits.get(name)) {
            (None, Some(n)) => out.push(change(
                ChangeKind::Added,
                name,
                format!("a new limit of {}", n.value),
            )),
            (Some(o), None) => out.push(change(
                ChangeKind::Removed,
                name,
                format!("the limit of {} is gone", o.value),
            )),
            (Some(o), Some(n)) => {
                if !same(o.value, n.value) {
                    let kind = match split_limit(name) {
                        Some((is_min, _)) if o.value.is_finite() && n.value.is_finite() => {
                            let went_up = n.value > o.value;
                            if went_up == is_min {
                                ChangeKind::Tighter
                            } else {
                                ChangeKind::Looser
                            }
                        }
                        _ => ChangeKind::Changed,
                    };
                    out.push(change(kind, name, format!("{} -> {}", o.value, n.value)));
                }
                if o.source != n.source {
                    out.push(change(
                        ChangeKind::Source,
                        name,
                        format!("`{}` -> `{}`", o.source, n.source),
                    ));
                }
                if o.remedy != n.remedy {
                    out.push(change(
                        ChangeKind::Remedy,
                        name,
                        format!("`{}` -> `{}`", o.remedy, n.remedy),
                    ));
                }
            }
            (None, None) => {}
        }
    }
    let (old_tools, new_tools) = (tool_map(old), tool_map(new));
    let numbers: BTreeSet<&u32> = old_tools.keys().chain(new_tools.keys()).collect();
    for number in numbers {
        let subject = format!("tool {number}");
        match (old_tools.get(number), new_tools.get(number)) {
            (None, Some(n)) => out.push(change(
                ChangeKind::ToolAdded,
                &subject,
                format!("diameter {} mm", list_text(n)),
            )),
            (Some(o), None) => out.push(change(
                ChangeKind::ToolRemoved,
                &subject,
                format!("diameter {} mm", list_text(o)),
            )),
            (Some(o), Some(n)) => {
                let equal = o.len() == n.len() && o.iter().zip(n).all(|(a, b)| same(*a, *b));
                if !equal {
                    out.push(change(
                        ChangeKind::ToolChanged,
                        &subject,
                        format!("{} -> {} mm", list_text(o), list_text(n)),
                    ));
                }
            }
            (None, None) => {}
        }
    }
    // two profiles with another hash never compare as the same: a field with no line of its own is still told
    if out.is_empty() && content(old) != content(new) {
        out.push(change(
            ChangeKind::Changed,
            "content",
            "the profiles differ in a field that the comparison does not list, such as the note of a tool"
                .to_string(),
        ));
    }
    out
}

/// The hash of the profile without regard to the order of its tool table.
fn content(profile: &Profile) -> String {
    let mut sorted = profile.clone();
    sorted.tools.sort_by(|a, b| {
        a.number
            .cmp(&b.number)
            .then(a.diameter_mm.total_cmp(&b.diameter_mm))
            .then(a.note.cmp(&b.note))
    });
    sorted.hash()
}

/// How many of the changes hold a design to less than before (or cannot be classified).
pub fn loosened(changes: &[Change]) -> usize {
    changes.iter().filter(|c| c.kind.loosens()).count()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::profile::{Limit, Tool};

    fn limit(value: f64, source: &str, remedy: &str) -> Limit {
        Limit {
            value,
            source: source.to_string(),
            remedy: remedy.to_string(),
        }
    }

    fn profile(limits: &[(&str, f64)]) -> Profile {
        Profile {
            name: "Board house".to_string(),
            kind: Kind::Supplier,
            source: "price list".to_string(),
            version: None,
            tools: Vec::new(),
            limits: limits
                .iter()
                .map(|(n, v)| (n.to_string(), limit(*v, "", "")))
                .collect(),
        }
    }

    fn kinds(changes: &[Change]) -> Vec<ChangeKind> {
        changes.iter().map(|c| c.kind).collect()
    }

    #[test]
    fn a_field_without_a_line_of_its_own_is_still_a_difference() {
        let mut old = profile(&[("min_track_mm", 0.15)]);
        old.tools.push(Tool {
            number: 1,
            diameter_mm: 3.0,
            note: String::new(),
        });
        let mut new = old.clone();
        new.tools[0].note = "worn".to_string();
        let changes = diff(&old, &new);
        assert_eq!(kinds(&changes), vec![ChangeKind::Changed]);
        assert_eq!(changes[0].subject, "content");
    }

    #[test]
    fn the_same_profile_has_no_difference() {
        let p = profile(&[("min_track_mm", 0.15), ("max_spindle_rpm", 24000.0)]);
        assert!(diff(&p, &p.clone()).is_empty());
    }

    #[test]
    fn a_minimum_that_goes_up_and_a_maximum_that_goes_down_are_tighter() {
        let old = profile(&[("min_track_mm", 0.15), ("max_spindle_rpm", 24000.0)]);
        let new = profile(&[("min_track_mm", 0.20), ("max_spindle_rpm", 20000.0)]);
        let changes = diff(&old, &new);
        assert_eq!(
            kinds(&changes),
            vec![ChangeKind::Tighter, ChangeKind::Tighter]
        );
        assert_eq!(loosened(&changes), 0);
    }

    #[test]
    fn a_minimum_that_goes_down_and_a_maximum_that_goes_up_are_looser() {
        let old = profile(&[("min_track_mm", 0.15), ("max_spindle_rpm", 24000.0)]);
        let new = profile(&[("min_track_mm", 0.10), ("max_spindle_rpm", 30000.0)]);
        let changes = diff(&old, &new);
        assert_eq!(
            kinds(&changes),
            vec![ChangeKind::Looser, ChangeKind::Looser]
        );
        assert_eq!(loosened(&changes), 2);
        // the limits come sorted by name, so the maximum is first
        assert_eq!(changes[0].subject, "max_spindle_rpm");
        assert!(changes[1].explanation().contains("0.15 -> 0.1"));
    }

    #[test]
    fn a_removed_limit_loosens_and_an_added_one_does_not() {
        let old = profile(&[("min_track_mm", 0.15)]);
        let new = profile(&[("max_spindle_rpm", 24000.0)]);
        let changes = diff(&old, &new);
        assert_eq!(
            kinds(&changes),
            vec![ChangeKind::Added, ChangeKind::Removed]
        );
        assert_eq!(loosened(&changes), 1);
    }

    #[test]
    fn a_limit_that_cannot_be_classified_counts_as_loosening() {
        // a name without min_ or max_
        let changes = diff(
            &profile(&[("track_mm", 1.0)]),
            &profile(&[("track_mm", 2.0)]),
        );
        assert_eq!(kinds(&changes), vec![ChangeKind::Changed]);
        assert_eq!(loosened(&changes), 1);
        // a bound that is not a finite number
        let changes = diff(
            &profile(&[("min_track_mm", f64::NAN)]),
            &profile(&[("min_track_mm", 0.1)]),
        );
        assert_eq!(kinds(&changes), vec![ChangeKind::Changed]);
        let changes = diff(
            &profile(&[("max_track_mm", f64::INFINITY)]),
            &profile(&[("max_track_mm", 0.1)]),
        );
        assert_eq!(kinds(&changes), vec![ChangeKind::Changed]);
    }

    #[test]
    fn not_a_number_equals_not_a_number_and_minus_zero_equals_zero() {
        let a = profile(&[("min_x_mm", f64::NAN), ("max_y_mm", 0.0)]);
        let b = profile(&[("min_x_mm", f64::NAN), ("max_y_mm", -0.0)]);
        assert!(diff(&a, &b).is_empty());
    }

    #[test]
    fn the_source_and_the_remedy_of_a_limit_and_the_header_are_told() {
        let mut old = profile(&[("min_track_mm", 0.15)]);
        let mut new = old.clone();
        new.limits.insert(
            "min_track_mm".to_string(),
            limit(0.15, "new price list", "widen the tracks"),
        );
        new.name = "Other house".to_string();
        new.kind = Kind::Machine;
        new.source = String::new();
        let changes = diff(&old, &new);
        assert_eq!(
            kinds(&changes),
            vec![
                ChangeKind::Header,
                ChangeKind::Header,
                ChangeKind::Header,
                ChangeKind::Source,
                ChangeKind::Remedy
            ]
        );
        assert_eq!(loosened(&changes), 0);
        old.kind = Kind::Machine;
        old.name = new.name.clone();
        assert_eq!(diff(&old, &new).len(), 3);
    }

    #[test]
    fn tools_added_removed_and_changed_are_told_by_number() {
        let tool = |number, diameter_mm| Tool {
            number,
            diameter_mm,
            note: String::new(),
        };
        let mut old = profile(&[]);
        let mut new = profile(&[]);
        old.tools = vec![tool(1, 3.0), tool(2, 2.0), tool(4, 1.0)];
        new.tools = vec![tool(1, 3.0), tool(2, 2.5), tool(3, 6.0)];
        let changes = diff(&old, &new);
        assert_eq!(
            kinds(&changes),
            vec![
                ChangeKind::ToolChanged,
                ChangeKind::ToolAdded,
                ChangeKind::ToolRemoved
            ]
        );
        assert_eq!(changes[0].subject, "tool 2");
        assert_eq!(changes[0].detail, "2 -> 2.5 mm");
        assert_eq!(loosened(&changes), 0);
    }

    #[test]
    fn the_order_of_the_tools_does_not_make_a_difference() {
        let tool = |number, diameter_mm| Tool {
            number,
            diameter_mm,
            note: String::new(),
        };
        let mut a = profile(&[]);
        let mut b = profile(&[]);
        a.tools = vec![tool(1, 3.0), tool(2, 2.0), tool(1, 3.5)];
        b.tools = vec![tool(2, 2.0), tool(1, 3.5), tool(1, 3.0)];
        assert!(diff(&a, &b).is_empty());
    }

    /// A small generator with a fixed seed, so a failure can be repeated.
    struct Seeded(u64);

    impl Seeded {
        fn next(&mut self) -> u64 {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            self.0
        }

        fn below(&mut self, n: u64) -> u64 {
            self.next() % n
        }
    }

    fn random_profile(rng: &mut Seeded) -> Profile {
        const NAMES: [&str; 7] = [
            "min_track_mm",
            "max_track_mm",
            "min_drill_mm",
            "max_spindle_rpm",
            "min_spindle_rpm",
            "max_temp_c",
            "track_mm",
        ];
        const VALUES: [f64; 6] = [0.0, 0.1, 0.15, 3.0, 24000.0, f64::NAN];
        let mut p = profile(&[]);
        for name in NAMES {
            if rng.below(2) == 0 {
                let value = VALUES[rng.below(VALUES.len() as u64) as usize];
                p.limits.insert(name.to_string(), limit(value, "s", ""));
            }
        }
        for number in 1..5u32 {
            if rng.below(2) == 0 {
                p.tools.push(Tool {
                    number,
                    diameter_mm: 1.0 + rng.below(3) as f64,
                    note: String::new(),
                });
            }
        }
        p
    }

    fn count(changes: &[Change], kind: ChangeKind) -> usize {
        changes.iter().filter(|c| c.kind == kind).count()
    }

    #[test]
    fn the_difference_of_random_profiles_mirrors_when_the_two_are_swapped() {
        let mut rng = Seeded(0x9E37_79B9_7F4A_7C15);
        for round in 0..400 {
            let (a, b) = (random_profile(&mut rng), random_profile(&mut rng));
            let (ab, ba) = (diff(&a, &b), diff(&b, &a));
            assert_eq!(ab.len(), ba.len(), "round {round}");
            assert_eq!(
                count(&ab, ChangeKind::Tighter),
                count(&ba, ChangeKind::Looser),
                "round {round}"
            );
            assert_eq!(
                count(&ab, ChangeKind::Added),
                count(&ba, ChangeKind::Removed),
                "round {round}"
            );
            assert_eq!(
                count(&ab, ChangeKind::ToolAdded),
                count(&ba, ChangeKind::ToolRemoved),
                "round {round}"
            );
            assert_eq!(
                count(&ab, ChangeKind::Changed),
                count(&ba, ChangeKind::Changed),
                "round {round}"
            );
            assert!(diff(&a, &a).is_empty(), "round {round}");
        }
    }

    #[test]
    fn a_profile_only_tightened_never_loosens_by_construction() {
        let mut rng = Seeded(42);
        for round in 0..200 {
            let old = profile(&[("min_track_mm", 0.15), ("max_spindle_rpm", 24000.0)]);
            let up = 0.001 * (1 + rng.below(1000)) as f64;
            let down = 1.0 + rng.below(20000) as f64;
            let new = profile(&[
                ("min_track_mm", 0.15 + up),
                ("max_spindle_rpm", 24000.0 - down),
                ("max_temp_c", 80.0),
            ]);
            let changes = diff(&old, &new);
            assert_eq!(loosened(&changes), 0, "round {round}: {changes:?}");
            assert_eq!(count(&changes, ChangeKind::Added), 1, "round {round}");
        }
    }
}

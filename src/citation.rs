// =============================================================================
// EH3D-MANUFACTURING-PROFILE - src/citation.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
// SPDX-License-Identifier: GPL-3.0-or-later
//! The way another record cites a version of a profile: the name, the kind, the version when the profile says one, and the SHA-256 of the content.
//!
//! The hash is what is cited. The name and the version are there so that a person can tell which profile it was and whether the one at hand is a later version of
//! it. A citation is not a signature: it says which content was looked at, not who looked at it.

use crate::error::MproError;
use crate::profile::{without_bom, Kind, Profile};
use serde::{Deserialize, Serialize};
use std::num::NonZeroU32;

/// A citation of one content of a profile.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Citation {
    /// The name of the profile.
    pub profile: String,
    /// Machine or supplier.
    pub kind: Kind,
    /// The version the profile says it is, when it says one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<NonZeroU32>,
    /// The SHA-256 of the content of the profile.
    pub sha256: String,
}

/// What a citation says about a profile.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cited {
    /// The citation is of this content.
    Same,
    /// The citation is of the same name and kind with another content: the profile changed after it was cited.
    Changed,
    /// The citation is of a profile with another name or kind.
    Other,
}

/// Only the list of citations of a test record or of a technical passport; the other fields of those files are not read here.
#[derive(Deserialize)]
struct Holder {
    profiles: Vec<Citation>,
}

/// The citations in a text: one citation as `cite` writes it, or the list `profiles` of a test record or of a technical passport that keeps them.
pub fn citations_in(text: &str) -> Result<Vec<Citation>, MproError> {
    let text = without_bom(text);
    let keeps_a_list = serde_json::from_str::<serde_json::Value>(text)
        .is_ok_and(|value| value.get("profiles").is_some());
    if !keeps_a_list {
        return Ok(vec![Citation::from_json(text)?]);
    }
    let holder: Holder =
        serde_json::from_str(text).map_err(|e| MproError::BadCitation(e.to_string()))?;
    for citation in &holder.profiles {
        citation.check_hash()?;
    }
    Ok(holder.profiles)
}

/// What a list of citations says about a profile: the closest of them. An empty list cites another profile, that is, not this one.
pub fn judge(citations: &[Citation], profile: &Profile) -> Cited {
    let mut best = Cited::Other;
    for citation in citations {
        match citation.check(profile) {
            Cited::Same => return Cited::Same,
            Cited::Changed => best = Cited::Changed,
            Cited::Other => {}
        }
    }
    best
}

/// The citation of the content of a profile as it is now.
pub fn cite(profile: &Profile) -> Citation {
    Citation {
        profile: profile.name.clone(),
        kind: profile.kind,
        version: profile.version,
        sha256: profile.hash(),
    }
}

impl Citation {
    /// Read a citation from JSON. A field the format does not know, a field written twice and a hash that is not 64 lower-case hexadecimal digits are refused.
    pub fn from_json(text: &str) -> Result<Citation, MproError> {
        let bad = |what: String| MproError::BadCitation(what);
        let text = without_bom(text);
        // a JSON array would be read as a list of the fields in order, so only an object is a citation
        if !text.trim_start().starts_with('{') {
            return Err(bad("a JSON object was expected".into()));
        }
        let citation: Citation = serde_json::from_str(text).map_err(|e| bad(e.to_string()))?;
        citation.check_hash()?;
        Ok(citation)
    }

    fn check_hash(&self) -> Result<(), MproError> {
        let hex = self.sha256.len() == 64
            && self
                .sha256
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b));
        if hex {
            Ok(())
        } else {
            Err(MproError::BadCitation(
                "the sha256 is not 64 lower-case hexadecimal digits".into(),
            ))
        }
    }

    /// Whether the citation is of this profile. The hash alone decides that the content is the cited one; a name, kind or version that does not go with that hash
    /// means the citation was written by hand and is not trusted.
    pub fn check(&self, profile: &Profile) -> Cited {
        let now = cite(profile);
        if *self == now {
            Cited::Same
        } else if self.profile == now.profile && self.kind == now.kind {
            Cited::Changed
        } else {
            Cited::Other
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Config;

    fn profile(version: &str, bound: &str) -> Profile {
        let text = format!(
            r#"{{"name":"House","kind":"supplier",{version}"source":"list","limits":{{"min_track_mm":{{"value":{bound}}}}}}}"#
        );
        Profile::from_json(&text, &Config::default()).unwrap()
    }

    #[test]
    fn a_record_cites_a_version_of_a_profile_by_its_hash() {
        let old = profile(r#""version":1,"#, "0.15");
        let citation = cite(&old);
        assert_eq!(citation.version.map(NonZeroU32::get), Some(1));
        assert_eq!(citation.sha256, old.hash());
        let text = serde_json::to_string(&citation).unwrap();
        let read = Citation::from_json(&text).unwrap();
        assert_eq!(read.check(&old), Cited::Same);
        assert_eq!(
            read.check(&profile(r#""version":2,"#, "0.2")),
            Cited::Changed
        );
        // the version is part of the content: another version with the same limits is another content
        assert_eq!(
            read.check(&profile(r#""version":2,"#, "0.15")),
            Cited::Changed
        );
        let mut other = old.clone();
        other.name = "Another house".into();
        assert_eq!(read.check(&other), Cited::Other);
    }

    #[test]
    fn a_profile_without_a_version_keeps_the_hash_it_had() {
        let plain = profile("", "0.15");
        assert!(plain.version.is_none());
        let written = serde_json::to_string(&plain).unwrap();
        assert!(!written.contains("version"), "{written}");
        assert!(!serde_json::to_string(&cite(&plain))
            .unwrap()
            .contains("version"));
    }

    #[test]
    fn a_citation_with_a_version_that_does_not_go_with_its_hash_is_not_trusted() {
        let p = profile(r#""version":3,"#, "0.15");
        let mut forged = cite(&p);
        forged.version = NonZeroU32::new(9);
        assert_eq!(forged.check(&p), Cited::Changed);
    }

    #[test]
    fn what_is_not_a_citation_is_refused() {
        let good = serde_json::to_string(&cite(&profile("", "0.15"))).unwrap();
        for text in [
            String::new(),
            "[]".to_string(),
            "{}".to_string(),
            good.replace("\"sha256\"", "\"hash\""),
            good.replacen('{', "{\"profile\":\"x\",", 1),
            good.replacen('{', "{\"version\":0,", 1),
            r#"{"profile":"p","kind":"machine","sha256":"AB"}"#.to_string(),
        ] {
            assert!(
                matches!(Citation::from_json(&text), Err(MproError::BadCitation(_))),
                "{text}"
            );
        }
        assert!(Citation::from_json(&format!("\u{feff}{good}")).is_ok());
    }
}

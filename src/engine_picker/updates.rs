//! Release comparison for immutable installed ZIP packages.
//! A newer tag is an update candidate only for the same repository and
//! artifact variant. Unordered tags and unverified checksums are not updates.
use super::*;

fn stable_version(tag: &str) -> Option<(u64, u64, u64)> {
    let v = tag.trim().strip_prefix('v').unwrap_or(tag.trim());
    let fields = v.split('.').collect::<Vec<_>>();
    if fields.len() != 3
        || fields
            .iter()
            .any(|f| f.is_empty() || !f.bytes().all(|b| b.is_ascii_digit()))
    {
        return None;
    }
    Some((
        fields[0].parse().ok()?,
        fields[1].parse().ok()?,
        fields[2].parse().ok()?,
    ))
}

fn variant(name: &str, tag: &str) -> String {
    // Replace a version token only at a filename boundary. "amd" and "nvidia"
    // remain distinct, as do different ZIP names at the same release.
    let name = name.to_ascii_lowercase();
    let version = tag.trim().trim_start_matches('v').to_ascii_lowercase();
    if version.is_empty() {
        return name;
    }
    for needle in [format!("v{version}"), version] {
        if let Some((i, _)) = name.match_indices(&needle).find(|(i, m)| {
            let start = *i;
            let end = start + m.len();
            (start == 0 || !name.as_bytes()[start - 1].is_ascii_alphanumeric())
                && (end == name.len() || !name.as_bytes()[end].is_ascii_alphanumeric())
        }) {
            return format!("{}@version{}", &name[..i], &name[i + needle.len()..]);
        }
    }
    name
}

pub(super) fn newer_package(entry: &manager::Installed, asset: &manager::Asset) -> bool {
    if !entry.source.eq_ignore_ascii_case(&asset.source)
        || asset.prerelease
        || !manager::checksum_ready(asset, "")
        || variant(&entry.name, &entry.tag) != variant(&asset.name, &asset.tag)
    {
        return false;
    }
    matches!((stable_version(&entry.tag),stable_version(&asset.tag)),(Some(old),Some(new)) if new>old)
}

impl Picker {
    /// Compare only fresh, verified release metadata. Already installed builds
    /// are never offered for download a second time.
    pub(super) fn update_for(&self, entry: &manager::Installed) -> Option<(String, usize)> {
        self.verified_repos()
            .into_iter()
            .filter(|repo| !self.lookup_errors.contains_key(repo))
            .filter_map(|repo| {
                let m = &self.metadata[&repo];
                if m.archived || m.release_error.is_some() {
                    return None;
                }
                let index = m
                    .assets
                    .iter()
                    .enumerate()
                    .filter(|(_, a)| {
                        newer_package(entry, a) && self.installed_for_asset(a).is_none()
                    })
                    .max_by_key(|(_, a)| stable_version(&a.tag))
                    .map(|(i, _)| i)?;
                Some((repo, index))
            })
            .max_by_key(|(repo, i)| stable_version(&self.metadata[repo].assets[*i].tag))
    }

    pub(super) fn asset_is_update(&self, asset: &manager::Asset) -> bool {
        self.installed
            .iter()
            .any(|entry| newer_package(entry, asset))
            && self.installed_for_asset(asset).is_none()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn updates_require_matching_source_variant_stable_tag_and_checksum() {
        let entry = manager::Installed {
            id: "old".into(),
            source: "owner/engine".into(),
            tag: "v1.2.0".into(),
            name: "engine-v1.2.0-amd.zip".into(),
            executable: "payload/engine.exe".into(),
        };
        let mut asset = manager::Asset {
            source: "Owner/Engine".into(),
            tag: "1.3.0".into(),
            name: "engine-1.3.0-amd.zip".into(),
            url: "https://example.com/engine.zip".into(),
            digest: Some("a".repeat(64)),
            sums: None,
            size: 100,
            published: String::new(),
            prerelease: false,
        };
        assert!(newer_package(&entry, &asset));
        asset.name = "engine-1.3.0-nvidia.zip".into();
        assert!(!newer_package(&entry, &asset));
        asset.name = "engine-1.3.0-amd.zip".into();
        asset.source = "other/engine".into();
        assert!(!newer_package(&entry, &asset));
        asset.source = entry.source.clone();
        asset.prerelease = true;
        assert!(!newer_package(&entry, &asset));
        asset.prerelease = false;
        asset.digest = None;
        assert!(!newer_package(&entry, &asset));
        asset.digest = Some("a".repeat(64));
        asset.tag = "1.1.0".into();
        asset.name = "engine-1.1.0-amd.zip".into();
        assert!(!newer_package(&entry, &asset));
        asset.tag = "nightly".into();
        assert!(!newer_package(&entry, &asset));
    }
}

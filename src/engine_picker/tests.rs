use super::selection::ready_choices;
use super::*;
fn metadata(repo: &str) -> registry::Metadata {
    registry::Metadata {
        repo: repo.into(),
        description: String::new(),
        branch: "main".into(),
        pushed: String::new(),
        license: String::new(),
        archived: false,
        latest: None,
        source_tag: None,
        head_commit: None,
        assets: Vec::new(),
        release_error: None,
    }
}
fn error(status: Option<u16>) -> registry::LookupError {
    registry::LookupError {
        status,
        message: "lookup failed".into(),
    }
}

#[test]
fn home_choices_exclude_uninstalled_and_preserve_distinct_versions() {
    let package = |id: &str| manager::Installed {
        id: id.into(),
        source: "owner/engine".into(),
        tag: "v1".into(),
        name: "win.zip".into(),
        executable: "payload/engine.exe".into(),
    };
    let packages = vec![package("a"), package("b"), package("c")];
    let found = ready_choices(&packages, |choice| {
        matches!(choice, Choice::Bundled | Choice::Managed(_))
            && *choice != Choice::Managed("b".into())
    });
    assert_eq!(
        found,
        vec![
            Choice::Bundled,
            Choice::Managed("a".into()),
            Choice::Managed("c".into())
        ]
    );
    assert!(ready_choices(&packages, |_| false).is_empty());
    assert_eq!(
        ready_choices(&[], |choice| *choice == Choice::Classic),
        vec![Choice::Classic]
    );
}

#[test]
fn search_lists_only_verified_repositories() {
    let mut p = Picker::default();
    let official = registry::SOURCES[0].repo;
    let absent = registry::SOURCES[1].repo;
    assert!(p.verified_repos().is_empty());
    assert!(p.repo.is_empty());
    let _ = p.received(absent.into(), Err(error(Some(404))));
    assert!(p.verified_repos().is_empty());
    let _ = p.received(official.into(), Ok(metadata(official)));
    // A repository without binary releases still exists.
    assert_eq!(p.verified_repos(), vec![official]);
    assert_eq!(p.repo, official);
    let _ = p.received(official.into(), Err(error(Some(410))));
    assert!(p.verified_repos().is_empty());
    assert!(p.repo.is_empty());
    let _ = p.received(absent.into(), Ok(metadata(absent)));
    assert_eq!(p.verified_repos(), vec![absent]);
    assert_eq!(p.repo, absent);
}

#[test]
fn temporary_lookup_failure_preserves_only_previously_verified_sources() {
    let mut p = Picker::default();
    let a = registry::SOURCES[0].repo;
    let b = registry::SOURCES[1].repo;
    let _ = p.received(a.into(), Ok(metadata(a)));
    let _ = p.received(a.into(), Err(error(Some(429))));
    let _ = p.received(b.into(), Err(error(None)));
    assert_eq!(p.verified_repos(), vec![a]);
    assert_eq!(p.repo, a);
    assert!(p.lookup_errors.contains_key(a));
    let _ = p.received(a.into(), Ok(metadata(a)));
    assert!(!p.lookup_errors.contains_key(a));
}

#[test]
fn failed_custom_search_does_not_replace_current_selection() {
    let mut p = Picker::default();
    let a = registry::SOURCES[0].repo;
    let _ = p.received(a.into(), Ok(metadata(a)));
    let b = "owner/missing";
    p.requested_repo = Some(b.into());
    let _ = p.received(b.into(), Err(error(Some(404))));
    assert_eq!(p.repo, a);
    assert_eq!(p.verified_repos(), vec![a]);
    assert!(p.note.contains(b));
    assert!(p.requested_repo.is_none());
    let c = "owner/exists";
    p.requested_repo = Some(c.into());
    let _ = p.received(c.into(), Ok(metadata(c)));
    assert_eq!(p.repo, c);
    assert_eq!(p.verified_repos(), vec![a, c]);
    assert!(p.note.is_empty());
}

#[test]
fn removed_selected_source_falls_back_to_verified_source_and_resets_package() {
    let mut p = Picker::default();
    let a = registry::SOURCES[0].repo;
    let b = registry::SOURCES[1].repo;
    let _ = p.received(a.into(), Ok(metadata(a)));
    let _ = p.received(b.into(), Ok(metadata(b)));
    p.set_repo(b.into());
    p.asset = 7;
    p.checksum = "previous".into();
    let _ = p.received(b.into(), Err(error(Some(451))));
    assert_eq!(p.repo, a);
    assert_eq!(p.asset, 0);
    assert!(p.checksum.is_empty());
}

#[test]
fn redirected_alias_is_not_duplicated() {
    let mut p = Picker::default();
    let a = registry::SOURCES[0].repo;
    let _ = p.received(a.into(), Ok(metadata(a)));
    let alias = "owner/old-name";
    p.requested_repo = Some(alias.into());
    let _ = p.received(alias.into(), Ok(metadata(a)));
    assert_eq!(p.verified_repos(), vec![a]);
    assert_eq!(p.repo, a);
    assert_eq!(p.normalize_repo(&a.to_ascii_uppercase()), a);
}

#[test]
fn catalog_search_matches_verified_names_versions_and_zip_filter() {
    let mut p = Picker::default();
    let a = registry::SOURCES[0].repo;
    let b = "owner/SourceOnly";
    let c = "owner/missing";
    let mut m = metadata(a);
    m.description = "World runtime".into();
    m.latest = Some(registry::Release {
        tag: "v2".into(),
        published: String::new(),
        prerelease: false,
    });
    m.assets.push(manager::Asset {
        source: a.into(),
        tag: "v1.2.3".into(),
        name: "win64.zip".into(),
        url: "https://example.com/win64.zip".into(),
        digest: Some("a".repeat(64)),
        sums: None,
        size: 100,
        published: String::new(),
        prerelease: false,
    });
    let _ = p.received(a.into(), Ok(m));
    let _ = p.received(b.into(), Ok(metadata(b)));
    let _ = p.received(c.into(), Err(error(Some(404))));
    p.query = "sUnWaRd V1.2.3".into();
    assert_eq!(p.filtered_repos(), vec![a]);
    p.query = "sourceonly".into();
    assert_eq!(p.filtered_repos(), vec![b]);
    p.zip_only = true;
    assert!(p.filtered_repos().is_empty());
    p.query.clear();
    assert_eq!(p.filtered_repos(), vec![a]);
    p.zip_only = false;
    assert_eq!(p.filtered_repos(), vec![a, b]);
    p.query = "missing".into();
    assert!(p.filtered_repos().is_empty());
}

#[test]
fn catalog_cache_updates_after_metadata_refresh_and_removal() {
    let mut p = Picker::default();
    let repo = "owner/custom";
    p.query = "fast".into();
    assert!(p.filtered_repos().is_empty());
    let mut m = metadata(repo);
    m.description = "fast runtime".into();
    p.received(repo.into(), Ok(m));
    assert_eq!(p.filtered_repos(), vec![repo]);
    assert_eq!(p.filtered_repos(), vec![repo]);
    p.received(repo.into(), Ok(metadata(repo)));
    assert!(p.filtered_repos().is_empty());
    p.query.clear();
    assert_eq!(p.filtered_repos(), vec![repo]);
    p.forget_repo(repo);
    assert!(p.filtered_repos().is_empty());
}

#[test]
fn only_successful_custom_lookup_requests_persistence() {
    let mut p = Picker::default();
    let a = registry::SOURCES[0].repo;
    assert_eq!(p.received(a.into(), Ok(metadata(a))), None);
    p.requested_repo = Some("owner/bad".into());
    assert_eq!(p.received("owner/bad".into(), Err(error(Some(404)))), None);
    p.requested_repo = Some("owner/good".into());
    p.query = "old filter".into();
    p.zip_only = true;
    assert_eq!(
        p.received("owner/good".into(), Ok(metadata("owner/good"))),
        Some("owner/good".into())
    );
    assert_eq!(p.repo, "owner/good");
    assert!(p.query.is_empty() && !p.zip_only);
    assert_eq!(
        p.received("owner/good".into(), Ok(metadata("owner/good"))),
        None
    );
}

#[test]
fn saved_sources_are_validated_deduplicated_and_rechecked() {
    let p = Picker::default();
    let builtin = registry::SOURCES[0].repo;
    let saved = vec![
        builtin.to_ascii_uppercase(),
        "owner/custom".into(),
        "OWNER/CUSTOM".into(),
        "../unsafe".into(),
    ];
    let scan = p.scan_sources(&saved);
    assert_eq!(scan.len(), registry::SOURCES.len() + 1);
    assert_eq!(scan.last().unwrap(), "owner/custom");
    assert!(p.filtered_repos().is_empty());
}

#[test]
fn forgetting_custom_source_does_not_remove_local_packages() {
    let mut p = Picker::default();
    let repo = "owner/custom";
    let _ = p.received(repo.into(), Ok(metadata(repo)));
    p.installed.push(manager::Installed {
        id: "c".repeat(64),
        source: repo.into(),
        tag: "v1".into(),
        name: "win.zip".into(),
        executable: "payload/engine.exe".into(),
    });
    p.forget_repo(repo);
    assert!(p.verified_repos().is_empty());
    assert_eq!(p.installed.len(), 1);
    assert_eq!(p.installed[0].source, repo);
}

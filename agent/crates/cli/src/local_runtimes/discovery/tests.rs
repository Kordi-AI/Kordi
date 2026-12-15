use super::*;
use crate::local_runtimes::catalog::spec;

#[cfg(unix)]
fn executable(path: &Path) {
    use std::os::unix::fs::PermissionsExt;
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, "#!/bin/sh\n").unwrap();
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).unwrap();
}

#[cfg(unix)]
#[test]
fn path_wins_over_install_folders_and_non_executables_are_skipped() {
    let root = tempfile::tempdir().unwrap();
    let on_path = root.path().join("path-bin/claude");
    let installed = root.path().join("home/.local/bin/claude");
    let plain_file = root.path().join("plain/codex");
    executable(&on_path);
    executable(&installed);
    std::fs::create_dir_all(plain_file.parent().unwrap()).unwrap();
    std::fs::write(&plain_file, "not executable").unwrap();

    // Only the temporary home's folders, not this machine's own installs.
    let home_dirs = install_dirs(&root.path().join("home"), "macos")
        .into_iter()
        .filter(|dir| dir.starts_with(root.path()))
        .collect::<Vec<_>>();
    let search = SearchPath {
        path_dirs: vec![
            PathBuf::from("relative-dir"),
            plain_file.parent().unwrap().into(),
            on_path.parent().unwrap().into(),
        ],
        install_dirs: home_dirs.clone(),
    };
    assert_eq!(search.find("claude"), Some(on_path));
    assert_eq!(search.find("codex"), None);

    let search = SearchPath {
        path_dirs: Vec::new(),
        install_dirs: home_dirs,
    };
    assert_eq!(search.find("claude"), Some(installed));
}

#[test]
fn nvm_versions_are_searched_newest_first_before_system_folders() {
    let root = tempfile::tempdir().unwrap();
    for version in ["v9.11.2", "v22.3.0", "v18.20.1"] {
        std::fs::create_dir_all(root.path().join(".nvm/versions/node").join(version)).unwrap();
    }
    let dirs = install_dirs(root.path(), "macos");
    let nvm = root.path().join(".nvm/versions/node");
    assert_eq!(
        &dirs[..3],
        &[
            nvm.join("v22.3.0/bin"),
            nvm.join("v18.20.1/bin"),
            nvm.join("v9.11.2/bin")
        ]
    );
    let homebrew = dirs
        .iter()
        .position(|dir| dir == Path::new("/opt/homebrew/bin"))
        .unwrap();
    let local_bin = dirs
        .iter()
        .position(|dir| dir == &root.path().join(".local/bin"))
        .unwrap();
    assert!(local_bin < homebrew);
    assert!(!install_dirs(root.path(), "linux").contains(&PathBuf::from("/opt/homebrew/bin")));
}

#[test]
fn version_lines_are_reduced_to_their_version_number() {
    for (line, version) in [
        ("2.1.332 (Claude Code)\n", Some("2.1.332")),
        ("codex-cli 0.177.4", Some("0.177.4")),
        ("omp/19.6.0", Some("19.6.0")),
        ("v0.72.1-nightly", Some("0.72.1-nightly")),
        ("no version here", None),
    ] {
        assert_eq!(version_number(line).as_deref(), version, "{line}");
    }
}

#[test]
fn login_shell_output_is_read_between_markers_only() {
    let output = "motd noise\n__M__/opt/homebrew/bin:relative:/usr/bin__M__trailing";
    assert_eq!(
        parse_marked_path(output, "__M__"),
        vec![
            PathBuf::from("/opt/homebrew/bin"),
            PathBuf::from("/usr/bin")
        ]
    );
    assert!(parse_marked_path("no markers", "__M__").is_empty());
}

#[cfg(unix)]
#[test]
fn a_set_command_replaces_the_search_and_a_missing_one_counts_as_not_installed() {
    let root = tempfile::tempdir().unwrap();
    let home = root.path().join("home");
    let custom = home.join("tools/claude-dev");
    let on_path = root.path().join("bin/claude");
    executable(&custom);
    executable(&on_path);
    let search = SearchPath {
        path_dirs: vec![
            on_path.parent().unwrap().into(),
            custom.parent().unwrap().into(),
        ],
        install_dirs: Vec::new(),
    };
    let claude = spec("claude").unwrap();
    let locate = |custom: Option<&str>| locate(claude, &search, custom, Some(&home));
    assert_eq!(locate(None), Some(on_path.clone()));
    assert_eq!(locate(Some("  ")), Some(on_path));
    assert_eq!(locate(Some("~/tools/claude-dev")), Some(custom.clone()));
    assert_eq!(locate(Some(custom.to_str().unwrap())), Some(custom.clone()));
    assert_eq!(locate(Some("claude-dev")), Some(custom));
    assert_eq!(locate(Some("~/tools/missing")), None);
    assert_eq!(locate(Some("tools/claude-dev")), None);
}

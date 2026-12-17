//! The files and folders presto keeps in the shared temp folder are private to the user and are
//! never a file or link someone else planted.
#![cfg(unix)]

use presto::secure::{private_dir, write_private};
use std::os::unix::fs::{symlink, PermissionsExt};

fn mode(p: &std::path::Path) -> u32 {
    std::fs::metadata(p).unwrap().permissions().mode() & 0o777
}

#[test]
fn a_private_file_is_readable_by_its_owner_only() {
    let d = tempfile::tempdir().unwrap();
    let f = d.path().join("session.json");
    write_private(&f, b"{}").unwrap();
    assert_eq!(mode(&f), 0o600);
    assert_eq!(std::fs::read(&f).unwrap(), b"{}");
}

#[test]
fn a_private_file_replaces_an_older_one_with_its_own_mode() {
    let d = tempfile::tempdir().unwrap();
    let f = d.path().join("session.json");
    std::fs::write(&f, "old").unwrap();
    std::fs::set_permissions(&f, std::fs::Permissions::from_mode(0o666)).unwrap();
    write_private(&f, b"new").unwrap();
    assert_eq!((mode(&f), std::fs::read(&f).unwrap()), (0o600, b"new".to_vec()));
}

#[test]
fn a_private_file_is_never_written_through_a_planted_link() {
    let d = tempfile::tempdir().unwrap();
    let victim = d.path().join("victim");
    std::fs::write(&victim, "precious").unwrap();
    let f = d.path().join("session.json");
    symlink(&victim, &f).unwrap();
    write_private(&f, b"token").unwrap();
    assert_eq!(std::fs::read_to_string(&victim).unwrap(), "precious");
    assert_eq!(std::fs::read(&f).unwrap(), b"token");
}

#[test]
fn a_private_folder_is_made_for_its_owner_only() {
    let d = tempfile::tempdir().unwrap();
    let f = d.path().join("presto-update-1");
    private_dir(&f).unwrap();
    assert_eq!(mode(&f), 0o700);
}

#[test]
fn a_private_folder_that_already_exists_is_refused() {
    let d = tempfile::tempdir().unwrap();
    let f = d.path().join("presto-update-1");
    std::fs::create_dir(&f).unwrap();
    assert!(private_dir(&f).is_err());
    let link = d.path().join("presto-update-2");
    symlink(&f, &link).unwrap();
    assert!(private_dir(&link).is_err());
}

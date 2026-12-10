use super::*;

fn library(dir: &tempfile::TempDir) -> Library {
  Library::new(dir.path().join("data"), dir.path().join("Müsic")).unwrap()
}

/// Contents differ between recordings; sizes may not.
fn add(library: &Library, dir: &tempfile::TempDir, title: &str, bytes: usize) -> Recording {
  let source = dir.path().join("take.wav");
  fs::write(&source, vec![title.as_bytes()[0]; bytes]).unwrap();
  let new = NewRecording { kind: Kind::Voice, title, source: &source, duration_ms: 1000, peaks: vec![0.5], cloned: false, designed: false, model: Some("voice".into()), project: None };
  let recording = library.add(new).unwrap();
  assert!(!source.exists());
  recording
}

#[test]
fn survives_restart() {
  let dir = tempfile::tempdir().unwrap();
  let first = add(&library(&dir), &dir, "First", 10);
  let second = add(&library(&dir), &dir, "Second", 11);
  let list = library(&dir).list().unwrap();
  assert_eq!(list.iter().map(|item| item.id).collect::<Vec<_>>(), [second.id, first.id]);
  assert!(list.iter().all(|item| item.available));
  assert_eq!(list[1].title, "First");
}

#[test]
fn renames_and_deletes() {
  let dir = tempfile::tempdir().unwrap();
  let library = library(&dir);
  let id = add(&library, &dir, "Old", 10).id;
  library.rename(id, "  New\nname ").unwrap();
  let (path, title) = library.open(id).unwrap();
  assert_eq!(title, "New name");
  assert!(library.open_kind(id, Kind::Voice).is_ok());
  assert_eq!(library.open_kind(id, Kind::Music), Err(LibraryError::Missing));
  assert!(library.rename(id, "  ").is_err());
  library.delete_many(&[id]).unwrap();
  assert!(!path.exists() && library.list().unwrap().is_empty());
  assert_eq!(library.open(id), Err(LibraryError::Missing));
  // Ids are never reused.
  assert!(add(&library, &dir, "Next", 10).id > id);
}

#[test]
fn renames_only_made_names() {
  let dir = tempfile::tempdir().unwrap();
  let library = library(&dir);
  let ids = ["Long old name", "Long old name · Take 02", "Chosen"].map(|title| add(&library, &dir, title, 10).id);
  library.rename_made(&ids, "Long old name", "Long").unwrap();
  let titles: Vec<_> = library.find_many(&ids).unwrap().into_iter().map(|recording| recording.title).collect();
  assert_eq!(titles, ["Long", "Long · Take 02", "Chosen"]);
}

#[test]
fn exports_several_without_overwriting() {
  let dir = tempfile::tempdir().unwrap();
  let library = library(&dir);
  let first = add(&library, &dir, "Take", 10).id;
  let second = add(&library, &dir, "Take", 20).id;
  let gone = add(&library, &dir, "Gone", 5).id;
  fs::remove_file(library.open(gone).unwrap().0).unwrap();
  let folder = dir.path().join("out");
  // The missing one is reported, and the others are still copied.
  assert_eq!(library.export_many(&[gone, first, second], &folder), Err(LibraryError::Missing));
  assert_eq!(fs::metadata(folder.join("Take.wav")).unwrap().len(), 10);
  assert_eq!(fs::metadata(folder.join("Take 2.wav")).unwrap().len(), 20);
  assert_eq!(fs::read_dir(&folder).unwrap().count(), 2);
}

#[test]
fn relinks_moved_files_together() {
  let dir = tempfile::tempdir().unwrap();
  let library = library(&dir);
  let ids = [("A", 10), ("B", 11)].map(|(title, bytes)| add(&library, &dir, title, bytes).id);
  let moved = dir.path().join("moved");
  fs::create_dir(&moved).unwrap();
  for id in ids {
    let (path, _) = library.open(id).unwrap();
    fs::rename(&path, moved.join(path.file_name().unwrap())).unwrap();
  }
  assert!(library.list().unwrap().iter().all(|item| !item.available));
  assert_eq!(library.open(ids[0]), Err(LibraryError::Missing));

  let wrong = dir.path().join("other.wav");
  fs::write(&wrong, "x").unwrap();
  assert_eq!(library.relink(ids[0], &wrong), Err(LibraryError::Mismatch));
  library.relink(ids[0], &moved.join("A.wav")).unwrap();
  assert!(library.list().unwrap().iter().all(|item| item.available));
}

#[test]
fn finds_files_put_back_and_deletes_missing_entries() {
  let dir = tempfile::tempdir().unwrap();
  let library = library(&dir);
  let id = add(&library, &dir, "A", 10).id;
  let (path, _) = library.open(id).unwrap();
  // A different file under the same name is not this recording, and is never deleted.
  fs::write(&path, "someone else's").unwrap();
  assert!(!library.list().unwrap()[0].available);
  library.delete_many(&[id]).unwrap();
  assert!(path.exists());
}

#[test]
fn tells_same_sized_tracks_apart() {
  let dir = tempfile::tempdir().unwrap();
  let library = library(&dir);
  let old = add(&library, &dir, "Alpha", 10).id;
  let (path, _) = library.open(old).unwrap();
  fs::rename(&path, dir.path().join("elsewhere.wav")).unwrap();
  // A new recording takes the freed file name.
  let source = dir.path().join("take.wav");
  fs::write(&source, vec![9; 10]).unwrap();
  let new = NewRecording { kind: Kind::Music, title: "Alpha", source: &source, duration_ms: 1, peaks: vec![], cloned: false, designed: false, model: None, project: None };
  let new = library.add(new).unwrap().id;
  assert_eq!(library.open(new).unwrap().0, path);
  assert_eq!(library.open(old), Err(LibraryError::Missing));
  assert_eq!(library.relink(old, &path), Err(LibraryError::Mismatch));
  library.delete_many(&[old]).unwrap();
  assert!(path.exists());
}

#[test]
fn recovers_from_a_damaged_index() {
  let dir = tempfile::tempdir().unwrap();
  let library = library(&dir);
  add(&library, &dir, "A", 10);
  add(&library, &dir, "B", 11);
  fs::write(dir.path().join("data/library.json"), "{broken").unwrap();
  let titles: Vec<_> = library.list().unwrap().into_iter().map(|item| item.title).collect();
  assert_eq!(titles, ["A"]);
  assert!(dir.path().join("data/library.damaged").exists());
  add(&library, &dir, "C", 12);
  assert_eq!(library.list().unwrap().len(), 2);
}

#[test]
fn uses_the_fallback_folder() {
  let dir = tempfile::tempdir().unwrap();
  // A file where the folder should be.
  fs::write(dir.path().join("Müsic"), "x").unwrap();
  let library = library(&dir);
  let id = add(&library, &dir, "A", 10).id;
  assert!(library.open(id).unwrap().0.starts_with(dir.path().join("data")));
}

#[test]
fn windows_can_add_at_the_same_time() {
  let dir = tempfile::tempdir().unwrap();
  let library = library(&dir);
  std::thread::scope(|scope| {
    for window in 0..4 {
      let (library, dir) = (library.clone(), &dir);
      scope.spawn(move || {
        for number in 0..5 {
          let source = dir.path().join(format!("{window}.wav"));
          fs::write(&source, vec![1; 10 + number]).unwrap();
          let new = NewRecording { kind: Kind::Music, title: "Same", source: &source, duration_ms: 1, peaks: vec![], cloned: false, designed: false, model: None, project: None };
          library.add(new).unwrap();
        }
      });
    }
  });
  let mut ids: Vec<_> = library.list().unwrap().iter().map(|item| item.id).collect();
  ids.sort_unstable();
  ids.dedup();
  assert_eq!(ids.len(), 20);
}

#[test]
fn saves_in_the_chosen_folder_and_restores_the_default() {
  let dir = tempfile::tempdir().unwrap();
  let library = library(&dir);
  assert!(library.save_folder().is_default);
  let before = add(&library, &dir, "Before", 10);

  let chosen = dir.path().join("Chosen");
  library.set_save_folder(Some(&chosen)).unwrap();
  // Another window reads the same choice.
  let other = super::tests::library(&dir);
  assert_eq!(other.save_folder(), SaveFolder { path: chosen.clone(), is_default: false, available: true });
  let after = add(&other, &dir, "After", 12);
  assert_eq!(fs::read_dir(&chosen).unwrap().count(), 1);
  assert!(!chosen.join(PROBE).exists());

  // Earlier recordings stay where they were and both still play.
  assert!(library.open(before.id).is_ok() && library.open(after.id).is_ok());

  library.set_save_folder(None).unwrap();
  library.set_save_folder(None).unwrap();
  assert!(library.save_folder().is_default);
  assert!(library.open(after.id).is_ok());
}

#[test]
fn an_unreachable_folder_falls_back() {
  let dir = tempfile::tempdir().unwrap();
  let library = library(&dir);
  let chosen = dir.path().join("Drive");
  library.set_save_folder(Some(&chosen)).unwrap();
  fs::remove_dir(&chosen).unwrap();
  // A file where the folder was stops it from being created again.
  fs::write(&chosen, b"").unwrap();
  assert!(!library.save_folder().available);
  let recording = add(&library, &dir, "Kept", 10);
  assert!(library.open(recording.id).is_ok());
}

#[test]
fn deletes_several_and_keeps_the_rest() {
  let dir = tempfile::tempdir().unwrap();
  let library = library(&dir);
  let ids: Vec<u64> = ["One", "Two", "Three"].iter().enumerate().map(|(n, title)| add(&library, &dir, title, 10 + n).id).collect();
  library.delete_many(&[ids[0], ids[2], 999]).unwrap();
  let left = library.list().unwrap();
  assert_eq!(left.iter().map(|item| item.id).collect::<Vec<_>>(), [ids[1]]);
  assert_eq!(fs::read_dir(dir.path().join("Müsic")).unwrap().count(), 1);
}

#[test]
fn remembers_the_model() {
  let dir = tempfile::tempdir().unwrap();
  let library = library(&dir);
  let recording = add(&library, &dir, "Model", 10);
  assert_eq!(recording.model.as_deref(), Some("voice"));
  // Entries written before models were kept still load, with no model.
  let index = dir.path().join("data").join(INDEX);
  let old = fs::read_to_string(&index).unwrap().replace(r#","model":"voice""#, "");
  fs::write(&index, old).unwrap();
  assert_eq!(library.list().unwrap()[0].model, None);
}

#[test]
fn replaces_a_current_render_in_place() {
  let dir = tempfile::tempdir().unwrap();
  let library = library(&dir);
  let first = add(&library, &dir, "Project", 10);
  let source = dir.path().join("joined.wav");
  fs::write(&source, vec![b'z'; 20]).unwrap();
  let new = NewRecording {
    kind: Kind::Voice,
    title: "Project renamed",
    source: &source,
    duration_ms: 2000,
    peaks: vec![],
    cloned: false,
    designed: false,
    model: Some("voice".into()),
    project: Some("123".into()),
  };
  let replaced = library.replace(first.id, new).unwrap();
  assert_eq!((replaced.id, replaced.duration_ms, replaced.title.as_str()), (first.id, 2000, "Project renamed"));
  assert_eq!(library.list().unwrap().len(), 1);
  let (path, _) = library.open(first.id).unwrap();
  assert_eq!(fs::read(path).unwrap(), vec![b'z'; 20]);
  assert_eq!(library.projects_of(&[first.id]).unwrap(), ["123"]);
  library.delete_many(&[first.id]).unwrap();
  fs::write(&source, "x").unwrap();
  let again = NewRecording { kind: Kind::Voice, title: "x", source: &source, duration_ms: 1, peaks: vec![], cloned: false, designed: false, model: None, project: None };
  assert!(matches!(library.replace(first.id, again), Err(LibraryError::Missing)));
}

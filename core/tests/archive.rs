use chronos_core::{check_ocr, recognize, Archive};
const DOC: &[u8] = include_bytes!("fixtures/document.png");

#[test]
fn ocr_retrieve_restart_and_erase() {
    check_ocr().unwrap();
    let body = recognize(DOC).unwrap();
    assert!(body.to_lowercase().contains("marigold telescope"), "{body}");
    let dir = tempfile::tempdir().unwrap();
    let mut a = Archive::open(dir.path()).unwrap();
    let id = a
        .save(DOC, b"thumbnail bytes", 100, "Synthetic document", &body)
        .unwrap();
    drop(a);
    let mut a = Archive::open(dir.path()).unwrap();
    let hits = a
        .search("marigold telescope", Some(100), Some(101), 0)
        .unwrap();
    assert_eq!(hits.len(), 1);
    assert!(hits[0].snippet.to_lowercase().contains("telescope"));
    assert_eq!(hits[0].id, id);
    assert_eq!(a.image(&id, false).unwrap(), DOC);
    assert_eq!(a.image(&id, true).unwrap(), b"thumbnail bytes");
    assert!(a
        .search("telescope", None, Some(100), 0)
        .unwrap()
        .is_empty());
    a.delete(Some(&id)).unwrap();
    assert!(a.search("telescope", None, None, 0).unwrap().is_empty());
    assert!(a.image(&id, false).is_err());
    assert_eq!(dir.path().join("captures").read_dir().unwrap().count(), 0);
}

#[test]
fn ranking_paging_literal_input_and_purge() {
    let dir = tempfile::tempdir().unwrap();
    let mut a = Archive::open(dir.path()).unwrap();
    for i in 0..26 {
        a.save(DOC, b"", i, "Example", "notes about cedar and spruce")
            .unwrap();
    }
    let id = a
        .save(DOC, b"", 0, "Example", "cedar cedar cedar cedar")
        .unwrap();
    assert_eq!(a.search("cedar", None, None, 0).unwrap()[0].id, id);
    assert_eq!(a.search("", None, None, 0).unwrap()[0].stamp, 25);
    assert_eq!(a.search("", None, None, 24).unwrap().len(), 3);
    for q in ["OR", "missing*", "\"", "word:(", "NEAR("] {
        assert!(a.search(q, None, None, 0).unwrap().is_empty());
    }
    a.delete(None).unwrap();
    assert_eq!(a.count().unwrap(), 0);
    assert!(a.search("cedar", None, None, 0).unwrap().is_empty());
    assert_eq!(dir.path().join("captures").read_dir().unwrap().count(), 0);
}

#[test]
fn reconcile_interrupted_write() {
    let dir = tempfile::tempdir().unwrap();
    drop(Archive::open(dir.path()).unwrap());
    let file = dir
        .path()
        .join("captures/9b630eb7-6434-40ff-aeb0-aaef29d254e1.png");
    std::fs::write(&file, DOC).unwrap();
    drop(Archive::open(dir.path()).unwrap());
    assert!(!file.exists());
}

#[test]
fn archive_lock_prevents_overlapping_writers() {
    let dir = tempfile::tempdir().unwrap();
    let first = Archive::open(dir.path()).unwrap();
    assert!(Archive::open(dir.path()).is_err());
    drop(first);
    assert!(Archive::open(dir.path()).is_ok());
}

//! ADR-0087: the library's lists kept by a build whose cache is at another version count as
//! nothing kept.

use desktop::cache;

#[test]
fn a_list_of_another_version_counts_as_nothing_kept() {
    let dir = std::env::temp_dir().join(format!("cache-version-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    // SAFETY: this binary holds this one test, so no other thread reads or
    // writes the environment meanwhile.
    unsafe { std::env::set_var("XDG_CACHE_HOME", &dir) };
    cache::write("songs", &vec![1, 2]);
    let file = dir.join("opium/library/songs.json");
    let written = std::fs::read_to_string(&file).unwrap();
    let read = cache::read::<Vec<u32>>("songs");
    std::fs::write(&file, written.replacen("1", "2", 1)).unwrap();
    let of_another = cache::read::<Vec<u32>>("songs");
    std::fs::write(&file, "[1,2]").unwrap();
    let from_before = cache::read::<Vec<u32>>("songs");
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(written, r#"{"version":1,"value":[1,2]}"#);
    assert_eq!(read, Some(vec![1, 2]));
    assert_eq!((of_another, from_before), (None, None));
}

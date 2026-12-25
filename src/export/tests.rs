use super::*;

#[test]
fn writes_every_line_with_its_source_and_replaces_nothing() {
    let path = std::env::temp_dir().join(format!("river-logs-export-{}", std::process::id()));
    let _ = std::fs::remove_file(&path);
    let mut record = LogEntry::from_line(0, b"ERROR failed");
    record.join(LogEntry::from_line(0, b"  at run"));
    let records = [record_text(&record, "api"), "web | ok".into()];
    assert_eq!(write_file(&path, records.clone().into_iter(), Existing::Refuse), Ok(2));
    let written = std::fs::read_to_string(&path).unwrap();
    let error = write_file(&path, records.into_iter(), Existing::Refuse).unwrap_err();
    std::fs::remove_file(&path).unwrap();
    assert_eq!(written, "api | ERROR failed\napi |   at run\nweb | ok\n");
    assert!(error.contains("exists"), "{error}");
}

#[test]
fn the_suggested_name_has_date_and_time() {
    let name = suggested_name();
    assert_eq!(name.len(), "river-logs-20260304-120001.log".len(), "{name}");
}

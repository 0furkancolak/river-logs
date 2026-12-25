use super::*;

#[test]
fn numbers_and_identifiers_become_placeholders() {
    let cases = [
        ("request req-81 took 35ms", "request req-# took #"),
        ("2026-03-04T12:00:01.120Z INFO ready", "# INFO ready"),
        ("connect 10.0.0.7:5432 failed", "connect # failed"),
        ("id=7f3a-11ab-9c2d done", "id=# done"),
        ("no numbers here", "no numbers here"),
        ("", ""),
    ];
    for (text, template) in cases {
        assert_eq!(template_of(text), template, "{text:?}");
    }
}

#[test]
fn groups_are_counted_and_sorted_by_size() {
    let mut entries: Vec<LogEntry> = ["INFO a 1", "WARN b", "INFO a 2", "INFO a 3"]
        .iter()
        .zip(1..)
        .map(|(line, moment)| {
            let mut entry = LogEntry::from_line(0, line.as_bytes());
            entry.moment = moment;
            entry
        })
        .collect();
    entries.push(LogEntry::notice(0, "command ended"));
    let groups = group(entries.iter());
    assert_eq!(groups.len(), 2);
    assert_eq!((groups[0].template.as_str(), groups[0].count, groups[0].latest), ("INFO a #", 3, 4));
    assert_eq!(groups[1].worst_level, Some(Level::Warn));
}

#[test]
fn a_title_leaves_the_time_out() {
    let template = template_of("2026-03-04 12:00:01 INFO job 7 done");
    assert_eq!(title_of(&template), "INFO job # done");
    assert_eq!(title_of("#"), "#");
}

use super::*;

fn names(specs: &[SourceSpec]) -> Vec<&str> {
    specs.iter().map(|spec| spec.name.as_str()).collect()
}

#[test]
fn reads_files_and_commands() {
    let text = r#"
        [[source]]
        name = "api"
        file = "logs/api.log"

        [[source]]
        name = "web"
        command = ["ssh", "host", "journalctl", "-f"]
    "#;
    let specs = parse(text, Path::new("/etc/viewer")).unwrap().sources;
    assert_eq!(names(&specs), ["api", "web"]);
    assert_eq!(specs[0].kind, SourceKind::File("/etc/viewer/logs/api.log".into()));
    let command = ["ssh", "host", "journalctl", "-f"].map(String::from).to_vec();
    assert_eq!(specs[1].kind, SourceKind::Command(command));
}

#[test]
fn rejects_broken_sources() {
    let cases = [
        ("[[source]]\nname = 'a'", "either file or command"),
        ("[[source]]\nname = 'a'\nfile = 'x'\ncommand = ['y']", "has both file and command"),
        ("[[source]]\nname = 'a'\ncommand = []", "empty command"),
        ("[[source]]\nname = ' '\nfile = 'x'", "source name"),
        ("[[source]]\nname = \"a\\u001b[2J\"\nfile = 'x'", "source name"),
        ("[[source]]\nname = 'a'\nfiel = 'x'", "unknown field"),
        ("[[source", "TOML parse error"),
    ];
    for (text, reason) in cases {
        let error = parse(text, Path::new("")).unwrap_err();
        assert!(error.contains(reason), "{text:?} gave {error:?}");
    }
}

#[test]
fn shortens_file_names_only_while_they_stay_distinct() {
    let files = ["a/app.log", "b/app.log", "b/web.log"].map(PathBuf::from);
    let specs = collect_sources(Vec::new(), &files).unwrap();
    assert_eq!(names(&specs), ["a/app.log", "b/app.log", "web.log"]);
}

#[test]
fn rejects_repeated_too_many_and_missing_sources() {
    let repeated = ["app.log", "app.log"].map(PathBuf::from);
    assert!(collect_sources(Vec::new(), &repeated).unwrap_err().contains("twice"));
    let many: Vec<PathBuf> = (0..=MAX_SOURCES).map(|index| format!("{index}.log").into()).collect();
    assert!(collect_sources(Vec::new(), &many).unwrap_err().contains("at most"));
    assert!(collect_sources(Vec::new(), &[]).unwrap_err().contains("no [[source]]"));
}

#[test]
fn a_dash_stands_for_the_standard_input() {
    let specs = collect_sources(Vec::new(), &["-".into(), "./-".into()]).unwrap();
    assert_eq!(names(&specs), ["stdin", "-"]);
    assert_eq!(specs[0].kind, SourceKind::StandardInput);
    assert_eq!(specs[1].kind, SourceKind::File("./-".into()));
    assert!(collect_sources(Vec::new(), &["-".into(), "-".into()]).unwrap_err().contains("twice"));
}

#[test]
fn reads_highlights_and_alerts() {
    let text = r#"
        [[highlight]]
        pattern = "order-\\d+"
        regex = true
        color = "green"

        [[highlight]]
        pattern = "slow"

        [[alert]]
        pattern = "panic"
    "#;
    let config = parse(text, Path::new("")).unwrap();
    let first =
        RuleSpec { pattern: r"order-\d+".into(), syntax: Syntax::Regex, color: Some(MarkColor::Green) };
    assert_eq!(config.highlights[0], first);
    assert_eq!((config.highlights[1].syntax, config.highlights[1].color), (Syntax::Text, None));
    assert_eq!(config.alerts[0].pattern, "panic");
    for (text, reason) in [
        ("[[highlight]]\npattern = 'a'\ncolor = 'pink'", "unknown variant"),
        ("[[alert]]\npattern = 'a'\ncolor = 'red'", "no color"),
        ("[[alert]]", "missing field"),
    ] {
        let error = parse(text, Path::new("")).unwrap_err();
        assert!(error.contains(reason), "{text:?} gave {error:?}");
    }
}

#[test]
fn opens_more_files_and_config_files_with_distinct_names() {
    let dir = std::env::temp_dir().join(format!("river-logs-open-{}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    let write = |name: &str, text: &str| {
        std::fs::write(dir.join(name), text).unwrap();
        dir.join(name)
    };
    let (log, other) = (write("a.log", ""), write("b.log", ""));
    let config = write("s.toml", "[[source]]\nname = 'b.log'\nfile = 'c'\n[[alert]]\npattern = 'x'\n");
    let result = open_more(&["a.log".into()], &[log.clone(), other.clone(), config.clone()]);
    let twice = open_more(&["b.log".into()], &[config]).unwrap_err();
    let missing = open_more(&[], &[dir.join("missing")]).unwrap_err();
    let directory = open_more(&[], std::slice::from_ref(&dir)).unwrap_err();
    std::fs::remove_dir_all(&dir).unwrap();

    let opened = result.unwrap();
    let names: Vec<&str> = opened.sources.iter().map(|spec| spec.name.as_str()).collect();
    assert_eq!(names, ["b.log", log.to_str().unwrap(), other.to_str().unwrap()]);
    assert_eq!(opened.alerts.len(), 1);
    assert!(twice.contains("twice"));
    assert!(missing.contains("is not a file") && directory.contains("is not a file"));
}

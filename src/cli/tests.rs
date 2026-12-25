use super::*;

fn parse_words(words: &[&str]) -> Result<Command, String> {
    parse(words.iter().map(OsString::from))
}

#[test]
fn reads_every_option() {
    let words = "-c a.toml -f Time -x b -r --fields -l warn -n 5 --max-lines 50 --plain x.log - -- -odd.log"
        .split(' ')
        .collect::<Vec<_>>();
    let expected = Options {
        files: vec!["x.log".into(), "-".into(), "-odd.log".into()],
        config: Some("a.toml".into()),
        filter: FilterSpec {
            include: "Time".into(),
            exclude: "b".into(),
            syntax: Syntax::Regex,
            scope: Scope::AllFields,
            min_level: Some(Level::Warn),
            ..FilterSpec::default()
        },
        initial_lines: 5,
        max_lines: 50,
        output: OutputMode::Plain,
        ..Options::default()
    };
    assert_eq!(parse_words(&words), Ok(Command::Follow(Box::new(expected))));
}

#[test]
fn help_and_version_need_no_sources() {
    assert_eq!(parse_words(&["--help"]), Ok(Command::Help));
    assert_eq!(parse_words(&["-V"]), Ok(Command::Version));
}

#[test]
fn rejects_bad_input_with_a_reason() {
    let cases: [(&[&str], &str); 11] = [
        (&[], "no sources"),
        (&["--wat"], "unknown option"),
        (&["a.log", "--level"], "needs a value"),
        (&["a.log", "--level", "loud"], "unknown level"),
        (&["a.log", "--level=loud"], "unknown level"),
        (&["a.log", "--level="], "unknown level"),
        (&["a.log", "--plain=yes"], "takes no value"),
        (&["a.log", "--wat=1"], "unknown option"),
        (&["a.log", "--lines", "many"], "must be between"),
        (&["a.log", "--max-lines", "0"], "must be between"),
        (&["a.log", "--max-lines", "100001"], "must be between"),
    ];
    for (words, reason) in cases {
        let error = parse_words(words).unwrap_err();
        assert!(error.contains(reason), "{words:?} gave {error:?}");
    }
}

#[test]
fn long_options_accept_an_equals_sign() {
    let joined = ["--config=a=b.toml", "--level=warn", "--filter=x=y", "--lines=5", "c=d.log", "--", "--e=f"];
    let separate = [
        "--config", "a=b.toml", "--level", "warn", "--filter", "x=y", "--lines", "5", "c=d.log", "--",
        "--e=f",
    ];
    let parsed = parse_words(&joined);
    assert!(parsed.is_ok(), "{parsed:?}");
    assert_eq!(parsed, parse_words(&separate));
}

#[test]
fn reads_the_options_of_the_view() {
    let words = "a.log -w status=500 --where user!=x --saved mine --split-lines --sort \
                 --columns=status,ms --highlight a --highlight b --alert c";
    let words: Vec<&str> = words.split(' ').filter(|word| !word.is_empty()).collect();
    let Ok(Command::Follow(options)) = parse_words(&words) else { panic!("{words:?} was refused") };
    let rules: Vec<String> = options.filter.fields.iter().map(ToString::to_string).collect();
    assert_eq!(rules, ["status=500", "user!=x"]);
    assert_eq!(options.saved_filter.as_deref(), Some("mine"));
    assert_eq!((options.joining, options.order), (Joining::SingleLines, Order::Time));
    assert_eq!((options.highlights.len(), options.alerts.len()), (2, 1));
    assert_eq!(split_columns("status,, ms,status"), ["status", "ms"]);
    assert!(parse_words(&["a.log", "--where", "status"]).unwrap_err().contains("NAME=VALUE"));
}

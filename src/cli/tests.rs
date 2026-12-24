use super::*;

fn parse_words(words: &[&str]) -> Result<Command, String> {
    parse(words.iter().map(OsString::from))
}

#[test]
fn reads_every_option() {
    let words = "-c a.toml -f Time -l warn -n 5 --max-lines 50 --plain x.log -- -odd.log"
        .split(' ')
        .collect::<Vec<_>>();
    let expected = Options {
        files: vec!["x.log".into(), "-odd.log".into()],
        config: Some("a.toml".into()),
        filter: "Time".into(),
        min_level: Some(Level::Warn),
        initial_lines: 5,
        max_lines: 50,
        output: OutputMode::Plain,
    };
    assert_eq!(parse_words(&words), Ok(Command::Follow(expected)));
}

#[test]
fn help_and_version_need_no_sources() {
    assert_eq!(parse_words(&["--help"]), Ok(Command::Help));
    assert_eq!(parse_words(&["-V"]), Ok(Command::Version));
}

#[test]
fn rejects_bad_input_with_a_reason() {
    let cases: [(&[&str], &str); 7] = [
        (&[], "no sources"),
        (&["--wat"], "unknown option"),
        (&["a.log", "--level"], "needs a value"),
        (&["a.log", "--level", "loud"], "unknown level"),
        (&["a.log", "--lines", "many"], "must be between"),
        (&["a.log", "--max-lines", "0"], "must be between"),
        (&["a.log", "--max-lines", "100001"], "must be between"),
    ];
    for (words, reason) in cases {
        let error = parse_words(words).unwrap_err();
        assert!(error.contains(reason), "{words:?} gave {error:?}");
    }
}

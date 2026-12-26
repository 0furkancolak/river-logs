use super::*;
use crate::entry::Level;
use crate::filter::{FieldRule, FilterSpec, Others, Scope, Syntax};

/// Settings in a directory of their own, which is removed at the end of the test.
struct TestSettings(PathBuf, SettingsFile);

impl TestSettings {
    fn new(name: &str) -> Self {
        let directory = std::env::temp_dir().join(format!("river-logs-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&directory);
        let file = SettingsFile::below(Some(directory.clone().into()), None);
        Self(directory, file)
    }
}

impl Drop for TestSettings {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn names(names: &[&str]) -> Vec<String> {
    names.iter().map(ToString::to_string).collect()
}

#[test]
fn a_filter_survives_saving_with_sources_in_another_order() {
    let settings = TestSettings::new("filters");
    let spec = FilterSpec {
        include: "a|b".into(),
        others: Others::Keep,
        exclude: "c".into(),
        syntax: Syntax::Regex,
        scope: Scope::AllFields,
        min_level: Some(Level::Warn),
        hidden_sources: [1].into(),
        fields: vec![FieldRule::parse("status!=200").unwrap()],
        template: Some("took #".into()),
        time_range: None,
    };
    let saved = SavedFilter::of(&spec, &names(&["api", "web"]));
    settings.1.save_filter(" mine ", saved).unwrap();
    let read = settings.1.saved_filter("mine").unwrap();
    let expected = FilterSpec { hidden_sources: [0].into(), ..spec.clone() };
    assert_eq!(read.to_spec(&names(&["web", "new"])), expected);
    let without_web = FilterSpec { hidden_sources: [].into(), ..spec };
    assert_eq!(read.to_spec(&names(&["api"])), without_web);
}

#[test]
fn unknown_and_unnamed_filters_are_explained() {
    let settings = TestSettings::new("names");
    assert!(settings.1.saved_filter("x").unwrap_err().contains("none was saved"));
    assert!(settings.1.save_filter(" ", SavedFilter::default()).unwrap_err().contains("needs a name"));
    settings.1.save_filter("errors", SavedFilter::default()).unwrap();
    assert!(settings.1.saved_filter("x").unwrap_err().contains("saved are: errors"));
}

#[test]
fn a_damaged_file_is_reported_and_left_alone() {
    let settings = TestSettings::new("damaged");
    settings.1.change(|settings| settings.window.is_dark = Some(true)).unwrap();
    let path = settings.1.path.clone().unwrap();
    assert_eq!(settings.1.read().unwrap().window.is_dark, Some(true));
    fs::write(&path, "{oops").unwrap();
    assert!(settings.1.read().unwrap_err().contains("cannot read"));
    assert!(settings.1.change(|_| {}).is_err());
    assert_eq!(fs::read_to_string(path).unwrap(), "{oops");
}

#[test]
fn the_place_follows_the_usual_variables() {
    let path = |config: Option<&str>, home: Option<&str>| {
        SettingsFile::below(config.map(Into::into), home.map(Into::into)).path
    };
    let (config, user, default) = match cfg!(windows) {
        true => (r"C:\c", r"C:\u", r"C:\u\river-logs\settings.json"),
        false => ("/c", "/h", "/h/.config/river-logs/settings.json"),
    };
    let chosen = PathBuf::from(config).join("river-logs").join("settings.json");
    assert_eq!(path(Some(config), Some(user)), Some(chosen));
    assert_eq!(path(Some("relative"), Some(user)), Some(default.into()));
    assert_eq!(path(None, None), None);
    assert_eq!(SettingsFile::default().read(), Ok(Settings::default()));
}

use super::*;

#[cfg(unix)]
#[test]
fn recognises_a_program_inside_an_application_bundle() {
    let is_bundle = |path: &str| is_in_bundle(Path::new(path));
    assert!(is_bundle("/Applications/river-logs.app/Contents/MacOS/river-logs"));
    assert!(!is_bundle("/usr/local/bin/river-logs"));
    assert!(!is_bundle("/tmp/river-logs/Contents/MacOS/river-logs"));
    assert!(!is_bundle("/river-logs.app/river-logs"));
    assert!(!is_bundle("river-logs"));
}

#[cfg(unix)]
#[test]
fn commands_are_also_searched_where_users_install_them() {
    let extended = |path: &str| with_usual_directories(OsStr::new(path)).into_string().unwrap();
    assert_eq!(extended("/usr/bin:/bin"), "/usr/bin:/bin:/opt/homebrew/bin:/usr/local/bin");
    assert_eq!(
        extended("/usr/local/bin:/usr/bin:/opt/homebrew/bin"),
        "/usr/local/bin:/usr/bin:/opt/homebrew/bin"
    );
    assert_eq!(extended(""), "/opt/homebrew/bin:/usr/local/bin:/usr/bin");
}

#[cfg(windows)]
#[test]
fn the_path_stays_as_it_is() {
    let path = r"C:\Windows\system32;C:\Tools";
    assert_eq!(with_usual_directories(OsStr::new(path)), path);
}

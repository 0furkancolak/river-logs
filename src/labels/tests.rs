use super::*;

#[test]
fn pads_to_the_longest_name() {
    assert_eq!(align(&["a".into(), "web".into()]), ["a  ", "web"]);
}

#[test]
fn keeps_the_end_of_long_names() {
    let labels = align(&["/var/log/some/service/app.log".into(), "x".into()]);
    assert_eq!(labels[0], "…ome/service/app.log");
    assert_eq!(labels[1].chars().count(), MAX_WIDTH);
}

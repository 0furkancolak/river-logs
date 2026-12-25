use super::*;

const SMALLEST_TEXT_CONTRAST: f32 = 4.5;
/// For areas without text, such as the squares of the sources.
const SMALLEST_SHAPE_CONTRAST: f32 = 3.0;

/// The ratio as WCAG defines it, from 1 to 21.
fn contrast(first: Hsla, second: Hsla) -> f32 {
    let (first, second) = (luminance(first), luminance(second));
    (first.max(second) + 0.05) / (first.min(second) + 0.05)
}

fn luminance(color: Hsla) -> f32 {
    let gpui::Rgba { r, g, b, .. } = color.into();
    let linear = |c: f32| if c <= 0.040_45 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) };
    0.2126 * linear(r) + 0.7152 * linear(g) + 0.0722 * linear(b)
}

#[test]
fn text_is_readable_in_both_versions() {
    for palette in [Palette::light(), Palette::dark()] {
        let marks = [MarkColor::Magenta, MarkColor::Cyan, MarkColor::Green].map(|mark| palette.mark(mark));
        let texts = [palette.text, palette.muted, palette.accent, palette.warning, palette.error];
        for text in texts.into_iter().chain(marks) {
            for area in [palette.window, palette.panel, palette.hover] {
                assert!(contrast(text, area) >= SMALLEST_TEXT_CONTRAST, "{text:?} on {area:?}");
            }
        }
        assert!(contrast(palette.on_accent, palette.accent) >= SMALLEST_TEXT_CONTRAST);
        assert!(contrast(palette.text, palette.panel.blend(palette.found())) >= SMALLEST_TEXT_CONTRAST);
    }
}

#[test]
fn the_colors_of_the_sources_can_be_seen_in_both_versions() {
    for palette in [Palette::light(), Palette::dark()] {
        for source in 0..SOURCES.len() {
            assert!(contrast(palette.source(source), palette.panel) >= SMALLEST_SHAPE_CONTRAST, "{source}");
        }
    }
}

#[test]
fn changing_the_appearance_comes_back_to_the_system() {
    let (light, _) = next_choice(None);
    let (dark, _) = next_choice(light);
    assert_eq!((light, dark, next_choice(dark).0), (Some(false), Some(true), None));
}

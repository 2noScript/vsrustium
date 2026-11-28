use gpui::{Div, div, prelude::*, px};

/// iconlabel.css `.label-description` after a 13px name: `font-size: 0.9em`, `margin-left: 0.5em` of its own size.
/// Chromium puts its baseline on the name's; centered, the smaller text sits (13 - 11.7) * (ascent - descent) / 2,
/// about 0.46px, higher, so it moves down half a point.
pub(super) fn label_description() -> Div {
    div().ml(px(5.85)).text_size(px(11.7)).relative().top(px(0.5))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_description_is_0_9em_and_sits_0_5em_of_itself_after_the_name() {
        let mut description = label_description();
        let style = description.style();
        assert_eq!(style.margin.left, Some(px(5.85).into()));
        assert_eq!(style.text.font_size, Some(px(11.7).into()));
        assert_eq!(style.inset.top, Some(px(0.5).into()), "on the name's baseline");
    }
}

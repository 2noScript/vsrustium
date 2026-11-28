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

    struct Row;

    impl gpui::Render for Row {
        fn render(&mut self, _: &mut gpui::Window, _: &mut gpui::Context<Self>) -> impl gpui::IntoElement {
            div().flex().child(div().w(px(10.3)).h(px(1.))).child(label_description().debug_selector(|| "description".into()).w(px(1.)).h(px(1.)))
        }
    }

    #[gpui::test]
    fn the_description_sits_at_the_exact_sum_of_name_and_margin(cx: &mut gpui::TestAppContext) {
        let (_, cx) = cx.add_window_view(|_, _| Row);
        cx.run_until_parked();
        // 10.3 + 5.85 = 16.15px snaps to 32 device px at 2x; rounding each length first gave 21 + 12 = 33.
        assert_eq!(f32::from(cx.debug_bounds("description").unwrap().origin.x), 16.);
    }
}

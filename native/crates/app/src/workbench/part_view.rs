//! A workbench part drawn as its own cached view (upstream's parts are DOM subtrees the browser lays out apart):
//! the part's state stays in the Workbench, which the view draws; a notify of the Workbench redraws every part, a
//! notify of the part view (a scroll in it) redraws that part and reuses the other cached parts.

use gpui::{AnyElement, AnyView, AppContext, Context, EntityId, IntoElement, ParentElement, Render, StyleRefinement, Styled, Subscription, WeakEntity, Window, div};

use super::Workbench;
use super::layout::Part;

#[cfg(test)]
mod tests;

pub(super) struct PartView {
    part: Part,
    workbench: WeakEntity<Workbench>,
    pub(super) renders: usize,
    _workbench_changed: Subscription,
}

impl Render for PartView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.renders += 1;
        let part = self.part;
        let content = self.workbench.update(cx, |workbench, cx| workbench.part_content(part, window, cx)).expect("the workbench draws its parts");
        div().size_full().flex().child(content)
    }
}

impl Workbench {
    /// The cached view of `part`, made on its first draw.
    pub(super) fn part_view(&mut self, part: Part, cx: &mut Context<Self>) -> AnyElement {
        let workbench = cx.entity();
        let view = self.part_views.entry(part).or_insert_with(|| {
            cx.new(|cx| PartView { part, workbench: workbench.downgrade(), renders: 0, _workbench_changed: cx.observe(&workbench, |_, _, cx| cx.notify()) })
        });
        AnyView::from(view.clone()).cached(StyleRefinement::default().flex_1().min_w_0()).into_any_element()
    }

    /// The hover targets of every view but the shown part views, which keep theirs while cached.
    pub(super) fn forget_painted_hover_targets(&self) {
        let cached: Vec<EntityId> = self.part_views.iter().filter(|(part, _)| self.is_part_visible(**part)).map(|(_, view)| view.entity_id()).collect();
        self.hovers.forget_painted_targets(|view| !cached.contains(&view));
    }

    #[cfg(test)]
    pub(super) fn part_view_entity(&self, part: Part) -> Option<&gpui::Entity<PartView>> {
        self.part_views.get(&part)
    }

    fn part_content(&mut self, part: Part, window: &mut Window, cx: &mut Context<Self>) -> gpui::Div {
        let view = window.current_view();
        self.hovers.forget_painted_targets(|painted_in| painted_in == view);
        let content = match part {
            Part::SideBar => {
                self.prepare_moved_view_panes(window, cx);
                self.side_bar(window, cx)
            }
            _ => unreachable!("{part:?} is drawn by the workbench"),
        };
        // The labels drawn above asked for the decorations they lack.
        self.send_decoration_requests(cx);
        content
    }
}

//! The Repositories view (scmRepositoriesViewPane.ts with scmRepositoryRenderer.ts): a row per repository whose
//! selection is scmViewService.ts `visibleRepositories`, the repository menus, and the `scm/repositories/title`
//! actions with the sort and selection mode toggles.

use std::collections::HashSet;

use gpui::{App, ClickEvent, Context, Div, FocusHandle, MouseButton, MouseDownEvent, Window, div, prelude::*, px};
use serde_json::json;

use super::Workbench;
use super::scm_view::{INDENT, ROW_HEIGHT, TWISTIE};
use super::view_panes::{PaneContainer, SCM_REPOSITORIES_VIEW, ViewPane};
use crate::commands::Outcome;
use crate::menus::MenuId;
use crate::scm::Provider;

pub struct RepositoriesView {
    pub(super) focus: FocusHandle,
    /// Rows whose expansion differs from `collapseByDefault`: top-level repositories start expanded, nested ones collapsed.
    toggled: HashSet<u64>,
}

impl RepositoriesView {
    pub fn new(cx: &mut App) -> Self {
        Self { focus: cx.focus_handle(), toggled: HashSet::new() }
    }
}

impl Workbench {
    pub(super) fn register_scm_repositories_commands(&mut self) {
        for key in ["discoveryTime", "name", "path"] {
            // `toggleSortKey`
            self.commands.register(format!("workbench.scm.action.repositories.setSortKey.{key}"), move |workbench, _, _, cx| {
                workbench.scm.sort_key = Some(key);
                cx.notify();
                Outcome::done()
            });
        }
        for mode in ["single", "multiple"] {
            // `toggleSelectionMode`
            self.commands.register(format!("workbench.scm.action.repositories.setSelectionMode.{mode}"), move |workbench, _, _, cx| {
                workbench.update_setting("scm.repositories.selectionMode", json!(mode));
                workbench.scm_selection_mode_changed();
                cx.notify();
                Outcome::done()
            });
        }
        self.commands.register("workbench.scm.repositories.focus", |workbench, _, window, cx| {
            if workbench.view_hidden("scm", SCM_REPOSITORIES_VIEW) {
                workbench.toggle_view_visibility("scm", SCM_REPOSITORIES_VIEW, cx);
            }
            if workbench.open_moved_view(SCM_REPOSITORIES_VIEW, cx) {
                return Outcome::done();
            }
            workbench.side_bar_view = super::search_view::SideBarView::Scm;
            workbench.set_part_hidden(super::layout::Part::SideBar, false, cx);
            workbench.expand_pane(PaneContainer::Scm, SCM_REPOSITORIES_VIEW, cx);
            window.focus(&workbench.scm.repositories.focus.clone(), cx);
            Outcome::done()
        });
    }

    /// scmViewPane.ts `RepositoryVisibilityAction` per repository in `Menus.Repositories`, rebuilt as repositories come
    /// and go; `scmRepositoryVisible:<provider id>` keys come from `scm_view_context`.
    pub(super) fn sync_scm_repository_menus(&mut self) {
        let prefix = "workbench.scm.action.toggleRepositoryVisibility.";
        self.menus.retain(|item| item.menu != MenuId::ScmRepositories || !matches!(&item.entry, crate::menus::Entry::Command { id, .. } if id.starts_with(prefix)));
        let repositories: Vec<(u64, String)> = self.scm.model.providers.iter().filter(|provider| !provider.hidden).map(|provider| (provider.handle, self.scm_repository_name(provider))).collect();
        for (handle, name) in repositories {
            let id = format!("{prefix}scm{handle}");
            if self.commands.get(&id).is_none() {
                self.commands.register(id.clone(), move |workbench, _, _, cx| {
                    workbench.toggle_scm_repository_visibility(handle);
                    cx.notify();
                    Outcome::done()
                });
            }
            let precondition = crate::contextkey::Expr::deserialize(&format!("scmRepositoryVisibleCount != 1 || scmRepositoryVisible:scm{handle} == false"));
            let toggled = crate::contextkey::Expr::deserialize(&format!("scmRepositoryVisible:scm{handle} == true"));
            let entry = crate::menus::Entry::Command { id, precondition, toggled: crate::menus::Toggled::when(toggled), alt: None };
            self.menus.push(crate::menus::MenuItem { menu: MenuId::ScmRepositories, entry, title: name, group: "0_repositories".into(), order: 0., when: None });
        }
    }

    /// scmViewService.ts `toggleVisibility`.
    fn toggle_scm_repository_visibility(&mut self, handle: u64) {
        let mut visible = self.scm.visible.clone();
        match visible.iter().position(|shown| *shown == handle) {
            Some(index) => drop(visible.remove(index)),
            None if self.scm_single_selection() => visible = vec![handle],
            None => visible.push(handle),
        }
        self.set_visible_scm_repositories(visible);
    }

    pub(super) fn scm_repositories_pane(&self, window: &Window, cx: &mut Context<Self>) -> ViewPane {
        let foreground = self.foreground_or("sideBarSectionHeader.foreground");
        let mut context = self.key_context(window);
        self.scm_view_context(&mut context);
        context.insert("view".into(), json!(SCM_REPOSITORIES_VIEW));
        let inline = self.inline_actions(MenuId::ScmSourceControlTitle, Some(SCM_REPOSITORIES_VIEW), &context, Vec::new(), foreground, cx).gap(px(2.));
        let more = self.more_actions_button("scm-repositories-title-more", SCM_REPOSITORIES_VIEW, MenuId::ScmSourceControlTitle, context, Vec::new(), foreground, cx);
        let actions = div().flex().items_center().gap(px(2.)).child(inline).child(self.action_bar_item(SCM_REPOSITORIES_VIEW, "more", more, cx));
        let focused = self.scm.repositories.focus.is_focused(window);
        let mut rows = Vec::new();
        for (provider, depth, expandable) in self.scm_repository_tree() {
            rows.push(self.scm_repositories_row(provider, depth, expandable, focused, window, cx).into_any_element());
        }
        let body = div().id("scm-repositories").flex_1().min_h_0().overflow_y_scroll().track_focus(&self.scm.repositories.focus).children(rows).into_any_element();
        ViewPane { id: SCM_REPOSITORIES_VIEW, title: "Repositories".into(), description: None, actions: Some(actions.into_any_element()), draws_more: true, show_actions: focused, body }
    }

    /// `updateBodySize`: `scm.repositories.visible` rows (0: no limit), 120 and up in explorer mode.
    pub(super) fn limit_scm_repositories_pane(&mut self) {
        let rows = self.scm_repository_tree().len() as f32;
        let visible = self.setting("scm.repositories.visible").as_u64().unwrap_or(10) as f32;
        let empty = self.scm_repositories().is_empty();
        let (minimum, maximum) = match self.scm_explorer_enabled() {
            true => (120., f32::INFINITY),
            false if visible == 0. => (ROW_HEIGHT, f32::INFINITY),
            false => {
                let size = rows.min(visible) * ROW_HEIGHT;
                (size, if empty { f32::INFINITY } else { size })
            }
        };
        let Some(view) = self.panes_mut(PaneContainer::Scm).view.as_mut() else { return };
        let Some(index) = view.ids().iter().position(|&id| id == SCM_REPOSITORIES_VIEW) else { return };
        view.set_body_limits(index, minimum, maximum);
    }

    /// `RepositoryTreeDataSource`: each repository under its parent, expanded per `collapseByDefault`; in explorer mode
    /// the top-level repositories, then the nested ones.
    // shortcut: explorer mode lists no artifact groups, they come with MainThreadSCM `$onDidChangeArtifacts`.
    pub(super) fn scm_repository_tree(&self) -> Vec<(&Provider, usize, bool)> {
        let repositories = self.scm_repositories();
        let top_level = |provider: &&&Provider| provider.parent.is_none_or(|parent| !repositories.iter().any(|other| other.handle == parent));
        if self.scm_explorer_enabled() {
            let (top, nested): (Vec<&Provider>, Vec<&Provider>) = repositories.iter().copied().partition(|provider| top_level(&provider));
            return top.into_iter().chain(nested).map(|provider| (provider, 0, false)).collect();
        }
        let mut rows = Vec::new();
        let mut stack: Vec<(&Provider, usize)> = repositories.iter().filter(top_level).rev().map(|provider| (*provider, 0)).collect();
        while let Some((provider, depth)) = stack.pop() {
            let children: Vec<&Provider> = repositories.iter().filter(|child| child.parent == Some(provider.handle)).copied().collect();
            rows.push((provider, depth, !children.is_empty()));
            if self.scm_repository_expanded(provider.handle, depth) {
                stack.extend(children.into_iter().rev().map(|child| (child, depth + 1)));
            }
        }
        rows
    }

    fn scm_repository_expanded(&self, handle: u64, depth: usize) -> bool {
        (depth == 0) != self.scm.repositories.toggled.contains(&handle)
    }

    /// `RepositoryRenderer` with `MenuId.SCMSourceControlInline`: selected while shown in the Changes view.
    fn scm_repositories_row(&self, provider: &Provider, depth: usize, expandable: bool, list_focused: bool, window: &Window, cx: &mut Context<Self>) -> gpui::Stateful<Div> {
        let handle = provider.handle;
        let selected = self.scm.visible.contains(&handle);
        let (selection, selection_foreground) = match list_focused {
            true => (self.color("list.activeSelectionBackground"), self.theme.color("list.activeSelectionForeground")),
            false => (self.color("list.inactiveSelectionBackground"), self.theme.color("list.inactiveSelectionForeground")),
        };
        let foreground = match selected {
            true => selection_foreground.unwrap_or(self.foreground_or("sideBar.foreground")),
            false => self.foreground_or("sideBar.foreground"),
        };
        let outline = self.theme.color("list.focusOutline").or(self.theme.color("focusBorder")).filter(|_| list_focused && self.scm.focused == Some(handle));
        let twistie = match expandable {
            true => self.icon(if self.scm_repository_expanded(handle, depth) { "chevron-down" } else { "chevron-right" }, TWISTIE, 16., foreground),
            false => div().w(px(TWISTIE)).flex_none(),
        };
        div()
            .id(gpui::SharedString::from(format!("scm-repositories-row-{handle}")))
            .relative()
            .h(px(ROW_HEIGHT))
            .pl(px(depth as f32 * INDENT))
            .pr(px(12.))
            .flex()
            .items_center()
            .cursor_pointer()
            .text_color(foreground)
            .when(selected, |row| row.bg(selection))
            .when(!selected, |row| row.hover(|row| row.bg(self.color("list.hoverBackground"))))
            .children(outline.map(|outline| div().absolute().inset_0().border_1().border_color(outline)))
            .child(twistie.id(("scm-repositories-twistie", handle)).on_click(cx.listener(move |workbench, _: &ClickEvent, _, cx| {
                cx.stop_propagation();
                if !workbench.scm.repositories.toggled.remove(&handle) {
                    workbench.scm.repositories.toggled.insert(handle);
                }
                cx.notify();
            })))
            .children(self.scm_repository_parts(provider, MenuId::ScmSourceControlInline, foreground, window, cx))
            .on_click(cx.listener(move |workbench, event: &ClickEvent, window, cx| {
                window.focus(&workbench.scm.repositories.focus.clone(), cx);
                workbench.select_scm_repository(handle, event.modifiers().platform);
                cx.notify();
            }))
            .on_mouse_down(MouseButton::Right, cx.listener(move |workbench, event: &MouseDownEvent, window, cx| {
                let selection = workbench.scm.visible.clone();
                workbench.show_scm_source_control_menu(handle, selection, event.position, window, cx);
            }))
    }

    /// `onTreeSelectionChange` then `onTreeDidChangeFocus`: a click selects the row alone, Cmd+click in `multiple`
    /// selection mode adds or removes it.
    // shortcut: no Shift+click range and no keyboard navigation; port them with the list widget's selection model.
    pub(super) fn select_scm_repository(&mut self, handle: u64, toggle: bool) {
        let mut visible = vec![handle];
        if toggle && !self.scm_single_selection() {
            visible = self.scm.visible.clone();
            match visible.iter().position(|shown| *shown == handle) {
                Some(index) if visible.len() > 1 => drop(visible.remove(index)),
                Some(_) => {}
                None => visible.push(handle),
            }
        }
        self.set_visible_scm_repositories(visible);
        if self.scm.visible.contains(&handle) {
            self.focus_scm_repository(Some(handle));
        }
    }
}


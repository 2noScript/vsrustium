//! The Repositories view (scmRepositoriesViewPane.ts with scmRepositoryRenderer.ts): a row per repository whose
//! selection is scmViewService.ts `visibleRepositories`, the repository menus, and the `scm/repositories/title`
//! actions with the sort and selection mode toggles. In explorer mode each repository lists its artifact groups and
//! artifacts (`RepositoryTreeDataSource`, `ArtifactGroupRenderer`, `ArtifactRenderer`).

use std::collections::{HashMap, HashSet};

use gpui::{App, Bounds, ClickEvent, Context, Div, FocusHandle, MouseButton, MouseDownEvent, SharedString, Window, div, prelude::*, px};
use serde_json::json;

use super::Workbench;
use super::scm_view::{INDENT, ROW_HEIGHT, TWISTIE};
use super::view_panes::{PaneContainer, SCM_REPOSITORIES_VIEW, ViewPane};
use crate::commands::Outcome;
use crate::menus::MenuId;
use crate::scm::{Artifact, ArtifactGroup, Provider};

pub struct RepositoriesView {
    pub(super) focus: FocusHandle,
    /// Rows whose expansion differs from `collapseByDefault`: top-level repositories start expanded, nested ones collapsed.
    toggled: HashSet<u64>,
    /// The same in explorer mode, by `RepositoryTreeIdentityProvider` id: repositories and artifact groups start
    /// collapsed, artifact folders per `collapseByDefault`.
    explorer_toggled: HashSet<String>,
    /// The last answers of `provideArtifactGroups` per repository and `provideArtifacts` per repository and group.
    artifact_groups: HashMap<u64, Vec<ArtifactGroup>>,
    artifacts: HashMap<(u64, String), Vec<Artifact>>,
    /// Requests in flight by tree id, with their number: an answer to an older request is dropped.
    requests: HashMap<String, u64>,
    last_request: u64,
    /// The clicked artifact group, folder or artifact by repository and tree id; its repository is the one shown.
    selected: Option<(u64, String)>,
}

impl RepositoriesView {
    pub fn new(cx: &mut App) -> Self {
        Self { focus: cx.focus_handle(), toggled: HashSet::new(), explorer_toggled: HashSet::new(), artifact_groups: HashMap::new(), artifacts: HashMap::new(), requests: HashMap::new(), last_request: 0, selected: None }
    }
}

/// A row of the Repositories tree.
pub(super) enum RepositoryRow<'a> {
    Repository { provider: &'a Provider, depth: usize, expandable: bool },
    ArtifactGroup { provider: &'a Provider, group: &'a ArtifactGroup, expandable: bool },
    /// A `ResourceTree` folder of a group that `supportsFolders`, with the compressed folders below it in `label`.
    ArtifactFolder { provider: &'a Provider, group: &'a ArtifactGroup, path: String, label: String, depth: usize, expanded: bool },
    Artifact { provider: &'a Provider, group: &'a ArtifactGroup, artifact: &'a Artifact, label: String, hide_timestamp: bool, depth: usize },
}

fn repository_id(handle: u64) -> String {
    format!("repo:{handle}")
}

fn group_id(handle: u64, group: &str) -> String {
    format!("artifactGroup:{handle}/{group}")
}

fn folder_id(handle: u64, group: &str, path: &str) -> String {
    format!("artifactFolder:{handle}/{group}/{path}")
}

/// A `ResourceTree` node of an artifact name split at `/`: children in insertion order.
#[derive(Default)]
struct ArtifactNode<'a> {
    name: &'a str,
    artifact: Option<usize>,
    children: Vec<ArtifactNode<'a>>,
}

impl ArtifactNode<'_> {
    /// `getChildren` of a folder: a node with an artifact and no children is the artifact.
    fn is_folder(&self) -> bool {
        self.artifact.is_none() || !self.children.is_empty()
    }
}

/// One artifact group's answer while its rows are built.
struct ArtifactTree<'a> {
    provider: &'a Provider,
    group: &'a ArtifactGroup,
    artifacts: &'a [Artifact],
    hidden_timestamps: Vec<bool>,
}

/// `hideTimestamp`: an artifact whose `fromNow` is the one before it, in a group with folders only when both are
/// in the same folder (the id up to its last `/`).
fn hidden_timestamps(artifacts: &[Artifact], supports_folders: bool) -> Vec<bool> {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |now| now.as_millis() as i64);
    let folder = |id: &str| id.rfind('/').filter(|&slash| slash > 0).map_or(id, |slash| &id[..slash]).to_string();
    let mut hidden = vec![false];
    for pair in artifacts.windows(2) {
        let [previous, artifact] = pair else { unreachable!() };
        let same_time = match (previous.timestamp, artifact.timestamp) {
            (Some(previous), Some(timestamp)) => crate::timeline::from_now(previous, now) == crate::timeline::from_now(timestamp, now),
            _ => false,
        };
        hidden.push(same_time && (!supports_folders || folder(&previous.id) == folder(&artifact.id)));
    }
    hidden.truncate(artifacts.len());
    hidden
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
        for row in self.scm_repository_tree() {
            rows.push(match row {
                RepositoryRow::Repository { provider, depth, expandable } => self.scm_repositories_row(provider, depth, expandable, focused, window, cx).into_any_element(),
                row => self.scm_artifact_row(row, focused, window, cx).into_any_element(),
            });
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
    /// the top-level repositories each followed by its children, with their artifact groups and artifacts.
    pub(super) fn scm_repository_tree(&self) -> Vec<RepositoryRow<'_>> {
        let repositories = self.scm_repositories();
        let top_level = |provider: &&&Provider| provider.parent.is_none_or(|parent| !repositories.iter().any(|other| other.handle == parent));
        let mut rows = Vec::new();
        if self.scm_explorer_enabled() {
            for parent in repositories.iter().filter(top_level) {
                self.push_explorer_rows(parent, &mut rows);
                for child in repositories.iter().filter(|child| child.parent == Some(parent.handle)) {
                    self.push_explorer_rows(child, &mut rows);
                }
            }
            return rows;
        }
        let mut stack: Vec<(&Provider, usize)> = repositories.iter().filter(top_level).rev().map(|provider| (*provider, 0)).collect();
        while let Some((provider, depth)) = stack.pop() {
            let children: Vec<&Provider> = repositories.iter().filter(|child| child.parent == Some(provider.handle)).copied().collect();
            rows.push(RepositoryRow::Repository { provider, depth, expandable: !children.is_empty() });
            if self.scm_repository_expanded(provider.handle, depth) {
                stack.extend(children.into_iter().rev().map(|child| (child, depth + 1)));
            }
        }
        rows
    }

    /// A repository in explorer mode, its artifact groups once loaded and expanded, and their artifacts.
    // shortcut: a lone repository does not expand on the setting change and expanded rows are not restored from
    // `scm.repositoriesViewState`; port them with a workspace storage key for the tree's view state.
    fn push_explorer_rows<'a>(&'a self, provider: &'a Provider, rows: &mut Vec<RepositoryRow<'a>>) {
        let view = &self.scm.repositories;
        let groups = view.artifact_groups.get(&provider.handle);
        let expandable = provider.has_artifact_provider && groups.is_none_or(|groups| !groups.is_empty());
        rows.push(RepositoryRow::Repository { provider, depth: 0, expandable });
        if !expandable || !view.explorer_toggled.contains(&repository_id(provider.handle)) {
            return;
        }
        for group in groups.into_iter().flatten() {
            let artifacts = view.artifacts.get(&(provider.handle, group.id.clone()));
            let expandable = artifacts.is_none_or(|artifacts| !artifacts.is_empty());
            rows.push(RepositoryRow::ArtifactGroup { provider, group, expandable });
            if !expandable || !view.explorer_toggled.contains(&group_id(provider.handle, &group.id)) {
                continue;
            }
            let Some(artifacts) = artifacts else { continue };
            let hidden_timestamps = hidden_timestamps(artifacts, group.supports_folders);
            if !group.supports_folders {
                for (artifact, &hide_timestamp) in artifacts.iter().zip(&hidden_timestamps) {
                    rows.push(RepositoryRow::Artifact { provider, group, artifact, label: artifact.name.clone(), hide_timestamp, depth: 2 });
                }
                continue;
            }
            let mut root = ArtifactNode::default();
            for (index, artifact) in artifacts.iter().enumerate() {
                let mut node = &mut root;
                for name in artifact.name.split('/').filter(|name| !name.is_empty()) {
                    let position = match node.children.iter().position(|child| child.name == name) {
                        Some(position) => position,
                        None => {
                            node.children.push(ArtifactNode { name, ..Default::default() });
                            node.children.len() - 1
                        }
                    };
                    node = &mut node.children[position];
                }
                node.artifact = Some(index);
            }
            let tree = ArtifactTree { provider, group, artifacts, hidden_timestamps };
            self.push_artifact_nodes(&tree, &root.children, "", 2, true, rows);
        }
    }

    /// The children of an artifact folder; a folder takes in a single folder child of one child
    /// (compressedObjectTreeModel.ts `compress` with `RepositoriesTreeCompressionDelegate`).
    fn push_artifact_nodes<'a>(&self, tree: &ArtifactTree<'a>, nodes: &[ArtifactNode], parent: &str, depth: usize, top: bool, rows: &mut Vec<RepositoryRow<'a>>) {
        let (provider, group) = (tree.provider, tree.group);
        for node in nodes {
            // `getChildren`: the group's own children are `node.element ?? node`, a folder's an artifact without children.
            let artifact = match top {
                true => node.artifact,
                false => node.artifact.filter(|_| !node.is_folder()),
            };
            if let Some(index) = artifact {
                let artifact = &tree.artifacts[index];
                let label = artifact.name.rsplit('/').next().unwrap_or(&artifact.name).to_string();
                rows.push(RepositoryRow::Artifact { provider, group, artifact, label, hide_timestamp: tree.hidden_timestamps[index], depth });
                continue;
            }
            let mut last = node;
            let mut path = format!("{parent}{}", node.name);
            while let [child] = last.children.as_slice()
                && child.is_folder()
                && child.children.len() == 1
            {
                last = child;
                path = format!("{path}/{}", child.name);
            }
            // `renderCompressedElements` labels a compressed folder with its whole path.
            let label = if std::ptr::eq(last, node) { node.name.to_string() } else { path.clone() };
            // `collapseByDefault`: a folder whose one child is a folder without an artifact starts expanded.
            let folder_child = matches!(last.children.as_slice(), [child] if child.artifact.is_none());
            let expanded = folder_child != self.scm.repositories.explorer_toggled.contains(&folder_id(provider.handle, &group.id, &path));
            rows.push(RepositoryRow::ArtifactFolder { provider, group, path: path.clone(), label, depth, expanded });
            if expanded {
                self.push_artifact_nodes(tree, &last.children, &format!("{path}/"), depth + 1, false, rows);
            }
        }
    }

    fn scm_repository_expanded(&self, handle: u64, depth: usize) -> bool {
        match self.scm_explorer_enabled() {
            true => self.scm.repositories.explorer_toggled.contains(&repository_id(handle)),
            false => (depth == 0) != self.scm.repositories.toggled.contains(&handle),
        }
    }

    /// `RepositoryRenderer` with `MenuId.SCMSourceControlInline`: selected while shown in the Changes view.
    fn scm_repositories_row(&self, provider: &Provider, depth: usize, expandable: bool, list_focused: bool, window: &Window, cx: &mut Context<Self>) -> gpui::Stateful<Div> {
        let handle = provider.handle;
        let selected = self.scm.visible.contains(&handle) && self.scm_selected_artifact_row().is_none_or(|(owner, _)| *owner != handle);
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
            // abstractTree.ts: `DefaultIndent` (8) + (depth - 1) * indent, its depth counting from 1.
            .pl(px((depth + 1) as f32 * INDENT))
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
                if workbench.scm_explorer_enabled() {
                    workbench.toggle_scm_artifact_row(handle, None, repository_id(handle), cx);
                } else if !workbench.scm.repositories.toggled.remove(&handle) {
                    workbench.scm.repositories.toggled.insert(handle);
                }
                cx.notify();
            })))
            .children(self.scm_repository_parts(provider, MenuId::ScmSourceControlInline, gpui::FontWeight::NORMAL, foreground, window, cx))
            .on_click(cx.listener(move |workbench, event: &ClickEvent, window, cx| {
                window.focus(&workbench.scm.repositories.focus.clone(), cx);
                workbench.scm.repositories.selected = None;
                workbench.select_scm_repository(handle, event.modifiers().platform);
                cx.notify();
            }))
            .on_mouse_down(MouseButton::Right, cx.listener(move |workbench, event: &MouseDownEvent, window, cx| {
                let selection = workbench.scm.visible.clone();
                workbench.show_scm_source_control_menu(handle, selection, event.position, window, cx);
            }))
    }

    /// `ArtifactGroupRenderer` and `ArtifactRenderer`: the icon, the name and description, the artifact's time since
    /// (a line in place of one equal to the row above's until hovered), and the inline actions on hover or selection.
    fn scm_artifact_row(&self, row: RepositoryRow, list_focused: bool, window: &Window, cx: &mut Context<Self>) -> gpui::Stateful<Div> {
        let (provider, group, id, depth) = match &row {
            RepositoryRow::Repository { .. } => unreachable!("repository rows are `scm_repositories_row`"),
            RepositoryRow::ArtifactGroup { provider, group, .. } => (*provider, *group, group_id(provider.handle, &group.id), 1),
            RepositoryRow::ArtifactFolder { provider, group, path, depth, .. } => (*provider, *group, folder_id(provider.handle, &group.id, path), *depth),
            RepositoryRow::Artifact { provider, group, artifact, depth, .. } => (*provider, *group, format!("artifact:{}/{}/{}", provider.handle, group.id, artifact.id), *depth),
        };
        let handle = provider.handle;
        let selected = self.scm_selected_artifact_row().is_some_and(|(_, selected)| *selected == id);
        let (selection, selection_foreground) = match list_focused {
            true => (self.color("list.activeSelectionBackground"), self.theme.color("list.activeSelectionForeground")),
            false => (self.color("list.inactiveSelectionBackground"), self.theme.color("list.inactiveSelectionForeground")),
        };
        let foreground = match selected {
            true => selection_foreground.unwrap_or(self.foreground_or("sideBar.foreground")),
            false => self.foreground_or("sideBar.foreground"),
        };
        let (expandable, expanded) = match &row {
            RepositoryRow::ArtifactGroup { expandable, .. } => (*expandable, self.scm.repositories.explorer_toggled.contains(&id)),
            RepositoryRow::ArtifactFolder { expanded, .. } => (true, *expanded),
            _ => (false, false),
        };
        let twistie = match expandable {
            true => self.icon(if expanded { "chevron-down" } else { "chevron-right" }, TWISTIE, 16., foreground),
            false => div().w(px(TWISTIE)).flex_none(),
        };
        let mut context = self.scm_context(provider, None, None, window);
        let (icon, label, description, timestamp, menu, args) = match &row {
            RepositoryRow::ArtifactGroup { group, .. } => {
                context.insert("scmArtifactGroup".into(), json!(group.id));
                (group.icon.clone(), group.name.clone(), None, None, Some(MenuId::ScmArtifactGroupContext), vec![Self::provider_arg(provider), group.dto.clone()])
            }
            RepositoryRow::ArtifactFolder { label, .. } => (Some("folder".to_string()), label.clone(), None, None, None, Vec::new()),
            RepositoryRow::Artifact { artifact, label, hide_timestamp, .. } => {
                context.insert("scmArtifactGroupId".into(), json!(group.id));
                context.insert("scmArtifactIsHistoryItemRef".into(), json!(provider.history_item_ref.as_ref().is_some_and(|reference| reference["id"].as_str() == Some(&artifact.id))));
                let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |now| now.as_millis() as i64);
                let timestamp = artifact.timestamp.map(|timestamp| crate::timeline::from_now(timestamp, now)).unwrap_or_default();
                let icon = artifact.icon.clone().or(group.icon.clone());
                (icon, label.clone(), artifact.description.clone(), Some((timestamp, *hide_timestamp)), Some(MenuId::ScmArtifactContext), vec![Self::provider_arg(provider), artifact.dto.clone()])
            }
            RepositoryRow::Repository { .. } => unreachable!(),
        };
        let row_id = SharedString::from(format!("scm-repositories-{id}"));
        let actions = menu.map(|menu| self.inline_actions(menu, None, &context, args.clone(), foreground, cx).flex_none().invisible().when(selected && list_focused, |actions| actions.visible()).group_hover(row_id.clone(), |actions| actions.visible()));
        let timestamp = timestamp.map(|(timestamp, duplicate)| {
            let container = div().flex_none().ml(px(2.)).mr(px(4.));
            match duplicate {
                // scm.css `.timestamp-container.duplicate`: a 6px wide line at a quarter opacity, the time on hover.
                true => container.min_w(px(6.)).h(px(ROW_HEIGHT)).border_l_1().border_color(foreground).opacity(0.25).group_hover(row_id.clone(), |line| line.border_l_0().opacity(0.5)).child(div().invisible().group_hover(row_id.clone(), |time| time.visible()).child(timestamp)),
                false => container.opacity(0.5).child(timestamp),
            }
        });
        let toggle_id = id.clone();
        let toggle_group = matches!(row, RepositoryRow::ArtifactGroup { .. }).then(|| group.id.clone());
        // `onTreeDidOpen` runs the command with the repository and the artifact, not the command's own arguments.
        let command = match &row {
            RepositoryRow::Artifact { artifact, .. } => artifact.command.as_ref().and_then(|command| command["id"].as_str()).map(str::to_string),
            _ => None,
        };
        let select_id = id.clone();
        let menu_context = context.clone();
        let menu_args = args.clone();
        div()
            .id(row_id.clone())
            .group(row_id.clone())
            .h(px(ROW_HEIGHT))
            // abstractTree.ts: `DefaultIndent` (8) + (depth - 1) * indent, its depth counting from 1.
            .pl(px((depth + 1) as f32 * INDENT))
            .pr(px(12.))
            .flex()
            .items_center()
            .cursor_pointer()
            .text_color(foreground)
            .when(selected, |row| row.bg(selection))
            .when(!selected, |row| row.hover(|row| row.bg(self.color("list.hoverBackground"))))
            .child(twistie.id(SharedString::from(format!("scm-repositories-twistie-{id}"))).when(expandable, |twistie| {
                twistie.on_click(cx.listener(move |workbench, _: &ClickEvent, _, cx| {
                    cx.stop_propagation();
                    workbench.toggle_scm_artifact_row(handle, toggle_group.clone(), toggle_id.clone(), cx);
                    cx.notify();
                }))
            }))
            .children(icon.map(|icon| self.icon(&icon, 16., 16., foreground).mr(px(2.))))
            .child(div().flex_1().min_w_0().flex().items_center().overflow_hidden().whitespace_nowrap().child(div().flex_none().child(label)).children(description.map(|description| div().min_w_0().ml(px(6.)).overflow_hidden().text_ellipsis().text_size(px(12.)).opacity(0.7).child(description))))
            .children(timestamp)
            .children(actions)
            .on_click(cx.listener(move |workbench, _: &ClickEvent, window, cx| {
                window.focus(&workbench.scm.repositories.focus.clone(), cx);
                // `onTreeSelectionChange`: the row's repository is the one shown.
                workbench.scm.repositories.selected = Some((handle, select_id.clone()));
                workbench.select_scm_repository(handle, false);
                if let Some(command) = &command {
                    drop(workbench.execute_command(command, args.clone(), window, cx));
                }
                cx.notify();
            }))
            .when(matches!(menu, Some(MenuId::ScmArtifactContext)), |row| {
                row.on_mouse_down(MouseButton::Right, cx.listener(move |workbench, event: &MouseDownEvent, window, cx| {
                    // `collectContextMenuActions`: the menu without its `inline` group.
                    let actions = crate::menus::menu_group_actions(&workbench.menus, MenuId::ScmArtifactContext, &menu_context, |group| group != "inline");
                    workbench.show_context_menu_actions(actions, &menu_context, Bounds::new(event.position, Default::default()), menu_args.clone(), window, cx);
                }))
            })
    }

    /// The artifact row the selection is on while its repository is shown.
    fn scm_selected_artifact_row(&self) -> Option<&(u64, String)> {
        self.scm.repositories.selected.as_ref().filter(|(handle, _)| self.scm.visible.contains(handle))
    }

    /// Expands or collapses a repository, artifact group (`group`) or folder row; a repository or group asks for its
    /// children the first time it expands.
    pub(super) fn toggle_scm_artifact_row(&mut self, handle: u64, group: Option<String>, id: String, cx: &mut Context<Self>) {
        let view = &mut self.scm.repositories;
        if view.explorer_toggled.remove(&id) {
            return;
        }
        let folder = id.starts_with("artifactFolder:");
        view.explorer_toggled.insert(id);
        let loaded = match &group {
            _ if folder => true,
            Some(group) => view.artifacts.contains_key(&(handle, group.clone())),
            None => view.artifact_groups.contains_key(&handle),
        };
        if !loaded {
            self.load_scm_artifacts(handle, group, cx);
        }
    }

    /// `RepositoryTreeDataSource.getChildren` of a repository (no `group`) or of one of its artifact groups; a
    /// repository without an artifact provider has none.
    fn load_scm_artifacts(&mut self, handle: u64, group: Option<String>, cx: &mut Context<Self>) {
        let has_provider = self.scm.model.provider(handle).is_some_and(|provider| provider.has_artifact_provider);
        let view = &mut self.scm.repositories;
        if !has_provider {
            view.artifact_groups.insert(handle, Vec::new());
            return;
        }
        let id = match &group {
            Some(group) => group_id(handle, group),
            None => repository_id(handle),
        };
        view.last_request += 1;
        let request = view.last_request;
        view.requests.insert(id.clone(), request);
        let call = match &group {
            Some(group) => self.host.call_cancellable("ExtHostSCM", "$provideArtifacts", vec![json!(handle), json!(group)]),
            None => self.host.call_cancellable("ExtHostSCM", "$provideArtifactGroups", vec![json!(handle)]),
        };
        cx.spawn(async move |workbench, cx| {
            let answer = call.await.ok().and_then(Result::ok).unwrap_or_default();
            let _ = workbench.update(cx, |workbench, cx| {
                let view = &mut workbench.scm.repositories;
                if view.requests.get(&id) != Some(&request) {
                    return;
                }
                view.requests.remove(&id);
                let list = answer.as_array().into_iter().flatten();
                match group {
                    Some(group) => drop(view.artifacts.insert((handle, group), list.filter_map(Artifact::from_dto).collect())),
                    None => drop(view.artifact_groups.insert(handle, list.filter_map(ArtifactGroup::from_dto).collect())),
                }
                workbench.limit_scm_repositories_pane();
                cx.notify();
            });
        })
        .detach();
    }

    /// `updateRepository` in explorer mode on `onDidChangeArtifacts` or a new current history item ref: the expanded
    /// repository and groups ask again, the collapsed ones when they next expand.
    pub(super) fn refresh_scm_artifacts(&mut self, handle: u64, cx: &mut Context<Self>) {
        if !self.scm_explorer_enabled() {
            return;
        }
        let view = &mut self.scm.repositories;
        let expanded = |id: String| view.explorer_toggled.contains(&id);
        let groups: Vec<String> = view.artifacts.keys().filter(|(owner, group)| *owner == handle && expanded(group_id(handle, group))).map(|(_, group)| group.clone()).collect();
        let reload_groups = view.artifact_groups.contains_key(&handle) && expanded(repository_id(handle));
        view.artifacts.retain(|(owner, group), _| *owner != handle || groups.contains(group));
        if !reload_groups {
            view.artifact_groups.remove(&handle);
            return;
        }
        self.load_scm_artifacts(handle, None, cx);
        for group in groups {
            self.load_scm_artifacts(handle, Some(group), cx);
        }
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


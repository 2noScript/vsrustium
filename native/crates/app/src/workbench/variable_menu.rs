//! variablesView.ts `openContextMenuForVariableTreeElement` (`MenuId.DebugVariablesContext`, debugHover.ts's
//! `MenuId.DebugHoverContext`) and watchExpressionsView.ts `onContextMenu` (`MenuId.DebugWatchContext`), and the
//! commands those menus run on their row's context.

use std::collections::HashMap;

use gpui::{Bounds, ClipboardItem, Context, Pixels, Window};
use serde_json::{Value, json};

use super::Workbench;
use crate::commands::Outcome;
use crate::debug::session::Variable;
use crate::menus::{MenuId, menu_group_actions};

/// A row a variable menu opens on.
pub(super) enum VariableMenuRow {
    /// A Variables view or hover row: its session, the parent's `variablesReference` and the variable.
    Variable { menu: MenuId, session: String, parent_reference: i64, variable: Variable },
    /// A Watch view root: the watch expression's id and name.
    WatchExpression { id: String, name: String },
    /// A Watch view row under an expression.
    WatchVariable(Variable),
}

impl Workbench {
    pub(super) fn show_variable_menu(&mut self, row: VariableMenuRow, anchor: Bounds<Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        let mut context = self.key_context(window);
        let Some((menu, args)) = self.variable_menu_context(&row, &mut context) else { return };
        let actions = menu_group_actions(&self.menus, menu, &context, |group| group != "inline");
        self.show_context_menu_actions(actions, &context, anchor, args, window, cx);
    }

    /// debugContext.ts `getContextForVariable` or watchExpressionsView.ts `getContextForWatchExpressionMenu` into
    /// `context`, and the menu with its command argument.
    // shortcut: no `dataBreakpointInfo` request, so the Break on Value items' keys stay unset (ledger debug row).
    pub(super) fn variable_menu_context(&self, row: &VariableMenuRow, context: &mut HashMap<String, Value>) -> Option<(MenuId, Vec<Value>)> {
        let session = match row {
            VariableMenuRow::Variable { session, .. } => self.debug.session(session),
            _ => self.debug.focused_session(),
        };
        context.insert("debugType".into(), session.map_or(Value::Null, |session| session.configuration["type"].clone()));
        // shortcut: variables keep no `memoryReference`, so View Binary Data never shows (ledger debug row).
        context.insert("canViewMemory".into(), json!(false));
        let (variable, evaluate_name_present) = match row {
            VariableMenuRow::Variable { variable, .. } => (Some(variable), variable.evaluate_name.is_some()),
            // `'evaluateName' in expression`: a Variable always declares the field, an Expression never.
            VariableMenuRow::WatchVariable(variable) => (Some(variable), true),
            VariableMenuRow::WatchExpression { .. } => (None, false),
        };
        context.insert("variableEvaluateNamePresent".into(), json!(evaluate_name_present));
        if let Some(variable) = variable {
            let hint = &variable.presentation_hint;
            let read_only = hint["attributes"].as_array().is_some_and(|attributes| attributes.iter().any(|attribute| attribute == "readOnly")) || hint["lazy"] == true;
            context.insert("variableIsReadonly".into(), json!(read_only));
            context.insert("variableType".into(), json!(variable.type_name));
        }
        match row {
            VariableMenuRow::Variable { menu, session, parent_reference, variable } => {
                // `openContextMenuForVariableTreeElement` skips a variable without a value.
                if variable.value.is_empty() {
                    return None;
                }
                context.insert("debugProtocolVariableMenuContext".into(), json!(""));
                // `getVariablesContext`; shortcut: the container is its `variablesReference` only, not the scope's or variable's protocol object.
                let args = json!({ "sessionId": session, "container": { "variablesReference": parent_reference }, "variable": protocol_variable(variable) });
                Some((*menu, vec![args]))
            }
            VariableMenuRow::WatchExpression { id, name } => {
                context.insert("watchItemType".into(), json!("expression"));
                Some((MenuId::DebugWatchContext, vec![json!({ "watchExpressionId": id, "name": name })]))
            }
            VariableMenuRow::WatchVariable(variable) => {
                context.insert("watchItemType".into(), json!("variable"));
                Some((MenuId::DebugWatchContext, vec![protocol_variable(variable)]))
            }
        }
    }

    pub(super) fn register_variable_menu_commands(&mut self) {
        // variablesView.ts COPY_VALUE_ID: the expression's or variable's value evaluated again, else the shown value.
        // shortcut: without an argument (Cmd+C in the views) it copies nothing; the views keep no tree selection to read.
        self.commands.register("workbench.debug.viewlet.action.copyValue", |workbench, args, window, cx| {
            let Some(arg) = args.first() else { return Outcome::done() };
            let (element_context, expression, value) = match arg.get("variable") {
                Some(variable) => ("variables", evaluate_name_or_value(variable), variable["value"].clone()),
                None if arg.get("watchExpressionId").is_some() => {
                    let id = arg["watchExpressionId"].as_str().unwrap_or_default();
                    let value = workbench.debug.watch_values.get(id).map_or(Value::Null, |variable| json!(variable.value));
                    ("watch", arg["name"].clone(), value)
                }
                None => ("watch", evaluate_name_or_value(arg), arg["value"].clone()),
            };
            let (Some(session), Some(frame)) = (workbench.debug.focused_session(), workbench.debug.focus.frame) else { return Outcome::done() };
            let eval_context = if session.capabilities["supportsClipboardContext"] == true { "clipboard" } else { element_context };
            let session_id = session.id.clone();
            let reply = workbench.dap_request(&session_id, "evaluate", json!({ "expression": expression, "frameId": frame, "context": eval_context }));
            cx.spawn_in(window, async move |_, cx| {
                let text = match reply.await {
                    Ok(Ok(body)) => body["result"].clone(),
                    _ => value,
                };
                let _ = cx.update(|_, cx| cx.write_to_clipboard(ClipboardItem::new_string(text.as_str().unwrap_or_default().to_owned())));
            })
            .detach();
            Outcome::done()
        });
        self.commands.register("debug.copyEvaluatePath", |_, args, _, cx| {
            let Some(arg) = args.first() else { return Outcome::done() };
            let variable = arg.get("variable").unwrap_or(arg);
            cx.write_to_clipboard(ClipboardItem::new_string(variable["evaluateName"].as_str().unwrap_or_default().to_owned()));
            Outcome::done()
        });
        self.commands.register("debug.addToWatchExpressions", |workbench, args, window, cx| {
            let Some(name) = args.first().and_then(|arg| arg["variable"]["evaluateName"].as_str()) else { return Outcome::done() };
            workbench.debug.model.add_watch_expression(name);
            workbench.store_debug_model();
            workbench.refresh_focus(window, cx);
            Outcome::done()
        });
        // watchExpressionsView.ts CopyExpression and CopyAllWatchExpressions.
        self.commands.register("debug.copyWatchExpression", |_, args, _, cx| {
            let Some(name) = args.first().and_then(|arg| arg["name"].as_str()) else { return Outcome::done() };
            cx.write_to_clipboard(ClipboardItem::new_string(name.to_owned()));
            Outcome::done()
        });
        self.commands.register("workbench.debug.viewlet.action.copyAllWatchExpressions", |workbench, _, _, cx| {
            let lines: Vec<String> = workbench.debug.model.watch_expressions.iter().map(|expression| {
                let value = workbench.debug.watch_values.get(&expression.id).map_or("", |variable| variable.value.as_str());
                format!("{}: {value}", expression.name)
            }).collect();
            cx.write_to_clipboard(ClipboardItem::new_string(lines.join("\n")));
            Outcome::done()
        });
        // debugCommands.ts EDIT_EXPRESSION_COMMAND_ID and REMOVE_EXPRESSION_COMMAND_ID on the row's expression.
        // shortcut: without an argument (F2, Enter, Cmd+Backspace) they do nothing; the views keep no list focus.
        self.commands.register("debug.renameWatchExpression", |workbench, args, window, cx| {
            let Some(id) = args.first().and_then(|arg| arg["watchExpressionId"].as_str()) else { return Outcome::done() };
            workbench.start_debug_view_edit(super::debug_view::Editing::Watch(id.to_owned()), window, cx);
            Outcome::done()
        });
        self.commands.register("debug.removeWatchExpression", |workbench, args, window, cx| {
            let Some(id) = args.first().and_then(|arg| arg["watchExpressionId"].as_str()) else { return Outcome::done() };
            workbench.debug.model.remove_watch_expressions(Some(id));
            workbench.store_debug_model();
            workbench.refresh_focus(window, cx);
            Outcome::done()
        });
    }
}

/// debugModel.ts `Variable.toDebugProtocolObject`.
fn protocol_variable(variable: &Variable) -> Value {
    json!({
        "name": variable.name,
        "value": variable.value,
        "type": variable.type_name,
        "variablesReference": variable.variables_reference,
        "evaluateName": variable.evaluate_name,
        "presentationHint": variable.presentation_hint,
        "namedVariables": variable.named_variables,
        "indexedVariables": variable.indexed_variables,
    })
}

/// COPY_VALUE_ID's `element.evaluateName || element.value`.
fn evaluate_name_or_value(variable: &Value) -> Value {
    match variable["evaluateName"].as_str() {
        Some(name) if !name.is_empty() => json!(name),
        _ => variable["value"].clone(),
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use exthost::session::ForwardedRequest;
    use gpui::TestAppContext;

    use super::*;
    use crate::host_sync::HostMessage;
    use crate::menus::MenuAction;

    fn variable(name: &str, value: &str, evaluate_name: Option<&str>) -> Variable {
        Variable { name: name.into(), value: value.into(), evaluate_name: evaluate_name.map(str::to_owned), ..Variable::default() }
    }

    /// debug.contribution.ts's `DebugVariablesContext`, `DebugHoverContext` and `DebugWatchContext` items over
    /// `getContextForVariable` and `getContextForWatchExpressionMenu`, and variablesView.ts's commands on the row.
    #[gpui::test]
    fn a_variable_row_menu_shows_its_items_and_runs_them_on_the_row(cx: &mut TestAppContext) {
        let app_root = Path::new(env!("VSCODE_SRC")).to_path_buf();
        let themes = exthost::scan::scan_extension(&app_root.join("extensions/theme-defaults"), true).unwrap();
        let theme = crate::theme::load_theme(&[themes], "Dark Modern").unwrap();
        let (sender, host) = std::sync::mpsc::channel::<HostMessage>();
        let (workbench, cx) = cx.add_window_view(|_, cx| Workbench::new(theme, app_root.clone(), None, crate::languages::Languages::new(&[]), crate::default_settings(), crate::host_sync::HostSync::new(sender), cx));
        workbench.update_in(cx, |workbench, _, _| {
            let mut session = crate::debug::session::Session::new("s".into(), 1, json!({ "name": "s", "type": "node", "request": "launch" }), json!({}), None, json!({}));
            session.initialized = true;
            session.capabilities = json!({ "supportsClipboardContext": true });
            workbench.debug.sessions.push(session);
            workbench.debug.focus = super::super::debug_service::DebugFocus { session: Some("s".into()), thread: Some(1), frame: Some(9) };
        });
        let titles = |row: VariableMenuRow, cx: &mut gpui::VisualTestContext| {
            workbench.update_in(cx, |workbench, window, cx| {
                workbench.show_variable_menu(row, Bounds::default(), window, cx);
                let Some(menu) = workbench.context_menu.take() else { return Vec::new() };
                menu.levels[0].actions.iter().map(|action| match action {
                    MenuAction::Command { title, .. } => title.clone(),
                    _ => "-".to_owned(),
                }).collect::<Vec<_>>()
            })
        };
        let row = |menu: MenuId, variable: Variable| VariableMenuRow::Variable { menu, session: "s".into(), parent_reference: 4, variable };
        assert_eq!(titles(row(MenuId::DebugVariablesContext, variable("x", "1", Some("obj.x"))), cx), ["Copy Value", "Copy as Expression", "-", "Add to Watch"]);
        assert_eq!(titles(row(MenuId::DebugVariablesContext, variable("x", "1", None)), cx), ["Copy Value"]);
        assert_eq!(titles(row(MenuId::DebugHoverContext, variable("x", "1", Some("obj.x"))), cx), ["Copy Value", "Copy as Expression", "-", "Add to Watch"]);
        assert!(titles(row(MenuId::DebugVariablesContext, variable("x", "", Some("obj.x"))), cx).is_empty(), "a variable without a value has no menu");
        assert_eq!(titles(VariableMenuRow::WatchExpression { id: "w".into(), name: "a + b".into() }, cx), ["Add Expression", "Copy Expression", "Edit Expression", "Copy Value", "Copy All", "-", "Remove All Expressions"]);
        assert_eq!(titles(VariableMenuRow::WatchVariable(variable("x", "1", None)), cx), ["Add Expression", "Copy Value", "Copy All", "Copy as Expression", "-", "Remove All Expressions"]);

        let args = |row: VariableMenuRow, cx: &mut gpui::VisualTestContext| workbench.read_with(cx, |workbench, _| workbench.variable_menu_context(&row, &mut HashMap::new()).unwrap().1);
        let variable_args = args(row(MenuId::DebugVariablesContext, variable("x", "1", Some("obj.x"))), cx);
        workbench.update_in(cx, |workbench, window, cx| drop(workbench.execute_command("debug.copyEvaluatePath", variable_args.clone(), window, cx)));
        assert_eq!(cx.read_from_clipboard().and_then(|item| item.text()).as_deref(), Some("obj.x"));
        workbench.update_in(cx, |workbench, window, cx| drop(workbench.execute_command("debug.addToWatchExpressions", variable_args.clone(), window, cx)));
        assert_eq!(workbench.read_with(cx, |workbench, _| workbench.debug.model.watch_expressions.iter().map(|expression| expression.name.clone()).collect::<Vec<_>>()), ["obj.x"]);
        workbench.update_in(cx, |workbench, window, cx| drop(workbench.execute_command("workbench.debug.viewlet.action.copyAllWatchExpressions", Vec::new(), window, cx)));
        assert_eq!(cx.read_from_clipboard().and_then(|item| item.text()).as_deref(), Some("obj.x: "));
        workbench.update_in(cx, |workbench, window, cx| drop(workbench.execute_command("debug.copyWatchExpression", vec![json!({ "watchExpressionId": "w", "name": "a + b" })], window, cx)));
        assert_eq!(cx.read_from_clipboard().and_then(|item| item.text()).as_deref(), Some("a + b"));

        cx.run_until_parked();
        host.try_iter().for_each(drop);
        workbench.update_in(cx, |workbench, window, cx| drop(workbench.execute_command("workbench.debug.viewlet.action.copyValue", variable_args, window, cx)));
        cx.run_until_parked();
        let request = host.try_iter().filter(|message| message.method == "$sendDAMessage").map(|message| message.args[1].clone()).find(|request| request["command"] == "evaluate").expect("an evaluate request");
        assert_eq!(request["arguments"], json!({ "expression": "obj.x", "frameId": 9, "context": "clipboard" }));
        let response = json!({ "type": "response", "seq": 0, "request_seq": request["seq"], "success": true, "command": "evaluate", "body": { "result": "{ x: 1 }", "variablesReference": 0 } });
        let accept = ForwardedRequest { req: 1, proxy: "MainThreadDebugService", method: "$acceptDAMessage".into(), args: vec![json!(1), response] };
        workbench.update_in(cx, |workbench, window, cx| drop(workbench.handle_debug_request(accept, window, cx)));
        cx.run_until_parked();
        assert_eq!(cx.read_from_clipboard().and_then(|item| item.text()).as_deref(), Some("{ x: 1 }"));

        assert_eq!(args(VariableMenuRow::WatchExpression { id: "w".into(), name: "a + b".into() }, cx), [json!({ "watchExpressionId": "w", "name": "a + b" })]);
        let id = workbench.read_with(cx, |workbench, _| workbench.debug.model.watch_expressions[0].id.clone());
        workbench.update_in(cx, |workbench, window, cx| drop(workbench.execute_command("debug.removeWatchExpression", vec![json!({ "watchExpressionId": id, "name": "obj.x" })], window, cx)));
        assert!(workbench.read_with(cx, |workbench, _| workbench.debug.model.watch_expressions.is_empty()));
    }
}

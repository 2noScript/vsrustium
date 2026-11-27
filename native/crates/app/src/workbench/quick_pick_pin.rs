//! quickPickPin.ts: the pinned items of a quick pick, stored in workspace storage as `{ label, description, detail }`
//! (the run task picker, the terminal's run recent pickers).

use serde_json::{Map, Value, json};

use crate::quick_input::{Button, Entry, Item};

/// The item button handles; a picker using pins keeps its other buttons off these.
pub(super) const PIN_BUTTON: i64 = 2;
pub(super) const PINNED_BUTTON: i64 = 3;

/// `_formatPinnedItems`: a Pin button first on every item (the list shown while the filter has text), and the list
/// shown while it is empty: under a "pinned" separator, a copy of each stored pin found among the items (once each,
/// its pick copied to a new handle) with a Pinned button, then the items.
pub(super) fn format_pinned<P: Clone>(mut entries: Vec<Entry>, picks: &mut Vec<P>, stored: &[Value]) -> (Vec<Entry>, Vec<Entry>) {
    let mut pinned_items: Vec<Item> = Vec::new();
    for stored in stored {
        let wanted = stored_identifier(stored);
        let found = entries.iter().find_map(|entry| match entry {
            Entry::Item(item) if item_identifier(item) == wanted => Some(item.clone()),
            _ => None,
        });
        let Some(mut item) = found else { continue };
        if pinned_items.iter().any(|pinned| item_identifier(pinned) == wanted) {
            continue;
        }
        picks.push(picks[item.handle as usize].clone());
        item.handle = picks.len() as i64 - 1;
        item.buttons.insert(0, pin_button(true));
        pinned_items.push(item);
    }
    for entry in &mut entries {
        if let Entry::Item(item) = entry {
            item.buttons.insert(0, pin_button(false));
        }
    }
    let mut with_pinned = Vec::new();
    if !pinned_items.is_empty() {
        with_pinned.push(Entry::Separator(Some("pinned".into())));
        with_pinned.extend(pinned_items.into_iter().map(Entry::Item));
    }
    with_pinned.extend(entries.iter().cloned());
    (entries, with_pinned)
}

/// `updatePinnedItems`: the Pinned button unpins the item, the Pin button pins it last; `JSON.stringify` leaves out
/// the parts the item lacks.
pub(super) fn toggle_pin(mut stored: Vec<Value>, item: &Item, unpin: bool) -> Vec<Value> {
    let identifier = item_identifier(item);
    if unpin {
        stored.retain(|pin| stored_identifier(pin) != identifier);
        return stored;
    }
    let mut pin = Map::from_iter([("label".to_owned(), json!(item.label))]);
    pin.extend(item.description.clone().map(|description| ("description".to_owned(), json!(description))));
    pin.extend(item.detail.clone().map(|detail| ("detail".to_owned(), json!(detail))));
    stored.push(Value::Object(pin));
    stored
}

fn pin_button(pinned: bool) -> Button {
    let (handle, codicon, tooltip) = if pinned { (PINNED_BUTTON, "pinned", "Pinned command") } else { (PIN_BUTTON, "pin", "Pin command") };
    Button { handle, codicon: Some(codicon.into()), tooltip: Some(tooltip.into()), ..Button::default() }
}

fn stored_identifier(stored: &Value) -> String {
    pin_identifier(stored["label"].as_str().unwrap_or_default(), stored["description"].as_str(), stored["detail"].as_str())
}

/// `getItemIdentifier` of an item without `id`: label, description and detail as a template string joins them,
/// `undefined` included.
/// shortcut: terminal session commands carry an `id` upstream, so their pins never match again after the picker
/// closes; here they match by label like every other item.
fn pin_identifier(label: &str, description: Option<&str>, detail: Option<&str>) -> String {
    format!("{label}{}{}", description.unwrap_or("undefined"), detail.unwrap_or("undefined"))
}

fn item_identifier(item: &Item) -> String {
    pin_identifier(&item.label, item.description.as_deref(), item.detail.as_deref())
}

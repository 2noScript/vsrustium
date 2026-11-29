//! No native keyboard layout on Linux yet: an empty layout and raw mapping, which leave the fallback keyboard mapper
//! dispatching on key codes, and no current key event.

use serde_json::{Map, Value};

use super::KeyEvent;

pub fn current_layout_info() -> Value {
    Value::Object(Map::new())
}

pub fn current_raw_mapping() -> Value {
    Value::Object(Map::new())
}

pub fn current_key_event() -> Option<KeyEvent> {
    None
}

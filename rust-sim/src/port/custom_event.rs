// Ported from packages/core/src/base/custom_event.ts.
#![allow(dead_code)]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CustomEvent { pub name: String, pub inline: bool }
impl CustomEvent {
    pub fn new(name: &str, inline: bool) -> Self { Self { name: name.to_string(), inline } }
}
pub type StandaloneCustomEvent = CustomEvent;
pub type InlineCustomEvent = CustomEvent;
pub fn create_custom_event(name: &str, inline: bool) -> CustomEvent { CustomEvent::new(name, inline) }

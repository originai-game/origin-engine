#![allow(dead_code)]

use og_api::wire::*;

/// Typed retained-tree fixtures, with no test-side byte protocol.
#[derive(Default)]
pub struct Batch(pub Vec<UiOp>);

impl Batch {
    pub fn create(&mut self, id: u32, tag: UiHostTag) {
        self.0.push(UiOp::Create(UiCreateOp { id, tag }));
    }
    pub fn text(&mut self, id: u32, text: &str) {
        self.0.push(UiOp::CreateText(UiTextOp {
            id,
            text: text.into(),
        }));
    }
    pub fn set_text(&mut self, id: u32, text: &str) {
        self.0.push(UiOp::SetText(UiTextOp {
            id,
            text: text.into(),
        }));
    }
    pub fn class(&mut self, id: u32, text: &str) {
        self.0.push(UiOp::SetClass(UiTextOp {
            id,
            text: text.into(),
        }));
    }
    pub fn style(&mut self, id: u32, text: &str) {
        self.0.push(UiOp::SetStyle(UiTextOp {
            id,
            text: text.into(),
        }));
    }
    pub fn prop(&mut self, id: u32, name: &str, value: &str) {
        self.0.push(UiOp::SetProp(UiPropOp {
            id,
            name: name.into(),
            value: value.into(),
        }));
    }
    pub fn listen(&mut self, id: u32, event: UiEventKind) {
        self.0.push(UiOp::Listen(UiListenOp {
            id,
            event,
            on: true,
        }));
    }
    pub fn insert(&mut self, parent: u32, child: u32) {
        self.0.push(UiOp::Insert(UiInsertOp {
            parent,
            child,
            before: u32::MAX,
        }));
    }
    pub fn remove(&mut self, parent: u32, child: u32) {
        self.0.push(UiOp::Remove(UiRemoveOp { parent, child }));
    }
    pub fn release(&mut self, id: u32) {
        self.0.push(UiOp::Release(UiNodeOp { id }));
    }
    pub fn ops(&self) -> &[UiOp] {
        &self.0
    }
}

/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use std::cell::Ref;

use dom_struct::dom_struct;
use js::context::JSContext;
use script_bindings::cell::DomRefCell;
use script_bindings::codegen::GenericBindings::SourceBufferListBinding::SourceBufferListMethods;
use script_bindings::inheritance::Castable;
use script_bindings::reflector::reflect_dom_object;
use stylo_atoms::Atom;

use crate::dom::bindings::reflector::DomGlobal;
use crate::dom::bindings::root::{Dom, DomRoot};
use crate::dom::event::eventtarget::EventTarget;
use crate::dom::media::sourcebuffer::SourceBuffer;
use crate::dom::window::Window;

#[dom_struct]
pub(crate) struct SourceBufferList {
    eventtarget: EventTarget,
    buffers: DomRefCell<Vec<Dom<SourceBuffer>>>,
}

impl SourceBufferList {
    pub(crate) fn new(cx: &mut JSContext, window: &Window) -> DomRoot<Self> {
        reflect_dom_object(
            cx,
            Box::new(Self {
                eventtarget: EventTarget::new_inherited(),
                buffers: Default::default(),
            }),
            window,
        )
    }

    pub(crate) fn buffers(&self) -> Ref<'_, [Dom<SourceBuffer>]> {
        Ref::map(self.buffers.borrow(), Vec::as_slice)
    }

    pub(crate) fn contains(&self, buffer: &SourceBuffer) -> bool {
        self.buffers()
            .iter()
            .any(|item| std::ptr::eq(&**item, buffer))
    }

    pub(crate) fn insert(&self, index: usize, buffer: &SourceBuffer) {
        self.buffers
            .borrow_mut()
            .insert(index, Dom::from_ref(buffer));
        self.queue_event(Atom::from("addsourcebuffer"));
    }

    pub(crate) fn remove(&self, buffer: &SourceBuffer) {
        let mut buffers = self.buffers.borrow_mut();
        if let Some(index) = buffers
            .iter()
            .position(|item| std::ptr::eq(&**item, buffer))
        {
            buffers.remove(index);
            self.queue_event(Atom::from("removesourcebuffer"));
        }
    }

    pub(crate) fn clear(&self) {
        if !self.buffers().is_empty() {
            self.buffers.borrow_mut().clear();
            self.queue_event(Atom::from("removesourcebuffer"));
        }
    }

    fn queue_event(&self, name: Atom) {
        self.global()
            .task_manager()
            .media_element_task_source()
            .queue_simple_event(self.upcast(), name);
    }
}

impl SourceBufferListMethods<crate::DomTypeHolder> for SourceBufferList {
    fn Length(&self) -> u32 {
        self.buffers().len() as u32
    }

    fn IndexedGetter(&self, index: u32) -> Option<DomRoot<SourceBuffer>> {
        self.buffers()
            .get(index as usize)
            .map(|buffer| DomRoot::from_ref(&**buffer))
    }

    event_handler!(addsourcebuffer, GetOnaddsourcebuffer, SetOnaddsourcebuffer);
    event_handler!(
        removesourcebuffer,
        GetOnremovesourcebuffer,
        SetOnremovesourcebuffer
    );
}

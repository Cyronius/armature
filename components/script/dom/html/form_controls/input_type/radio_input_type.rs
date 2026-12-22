/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */
use html5ever::local_name;
use js::context::JSContext;
use script_bindings::cell::DomRefCell;
use script_bindings::codegen::GenericBindings::HTMLInputElementBinding::HTMLInputElementMethods;
use script_bindings::codegen::GenericBindings::NodeBinding::NodeMethods;
use script_bindings::domstring::DOMString;
use script_bindings::root::DomRoot;
use stylo_atoms::Atom;
use stylo_dom::ElementState;

use crate::dom::Element;
use crate::dom::bindings::codegen::Bindings::NodeBinding::GetRootNodeOptions;
use crate::dom::bindings::inheritance::Castable;
use crate::dom::element::AttributeMutation;
use crate::dom::element::attributes::storage::AttrRef;
use crate::dom::event::Event;
use crate::dom::eventtarget::EventTarget;
use crate::dom::html::form_controls::htmlinputelement::{HTMLInputElement, InputActivationState};
use crate::dom::html::form_controls::input_type::text_value_widget::TextValueWidget;
use crate::dom::html::form_controls::input_type::{
    InputType, SpecificInputActivationType, SpecificInputType, ValueChangeEvents,
};
use crate::dom::htmlformelement::{FormControl, HTMLFormElement};
use crate::dom::input_type::text_input_widget::TextInputWidget;
use crate::dom::iterators::ShadowIncluding;
use crate::dom::node::{Node, UnbindContext};
use crate::dom::validation::Validatable;
use crate::dom::validitystate::ValidationFlags;

#[derive(Default, JSTraceable, MallocSizeOf, PartialEq)]
#[cfg_attr(crown, crown::unrooted_must_root_lint::must_root)]
pub(crate) struct RadioInputType {
    text_value_widget: DomRefCell<TextValueWidget>,
}

#[derive(Clone, Copy)]
pub(crate) struct RadioInputActivation;

impl SpecificInputType for RadioInputType {
    fn text_input_widget(&self) -> Option<&DomRefCell<TextInputWidget>> {
        None
    }

    /// <https://html.spec.whatwg.org/multipage/#radio-button-state-(type=radio):suffering-from-being-missing>
    fn suffers_from_being_missing(&self, input: &HTMLInputElement, _value: &DOMString) -> bool {
        if input.radio_group_name().is_none() {
            return false;
        }
        let mut is_required = input.Required();
        let mut is_checked = input.Checked();
        let root = input
            .upcast::<Node>()
            .GetRootNode(&GetRootNodeOptions::empty());
        let form = input.form_owner();
        for other in radio_group_iter(
            input,
            input.radio_group_name().as_ref(),
            form.as_deref(),
            &root,
        ) {
            is_required = is_required || other.Required();
            is_checked = is_checked || other.Checked();
        }
        is_required && !is_checked
    }

    /// <https://html.spec.whatwg.org/multipage/#radio-button-state-(type=radio):signal-a-type-change>
    fn signal_type_change(&self, cx: &mut JSContext, input: &HTMLInputElement) {
        radio_group_updated(cx, input, input.radio_group_name().as_ref());
    }

    /// <https://html.spec.whatwg.org/multipage/#the-input-element:legacy-pre-activation-behavior>
    fn legacy_pre_activation_behavior(
        &self,
        cx: &mut JSContext,
        input: &HTMLInputElement,
    ) -> Option<InputActivationState> {
        let root = input
            .upcast::<Node>()
            .GetRootNode(&GetRootNodeOptions::empty());
        let form_owner = input.form_owner();
        let checked_member = radio_group_iter(
            input,
            input.radio_group_name().as_ref(),
            form_owner.as_deref(),
            &root,
        )
        .find(|r| r.Checked());
        let was_checked = input.Checked();
        input.set_activation_changed_checkedness(!was_checked);
        input.SetChecked(cx, true);
        Some(InputActivationState {
            checked: was_checked,
            indeterminate: false,
            checked_radio: checked_member.as_deref().map(DomRoot::from_ref),
            was_radio: true,
            was_checkbox: false,
        })
    }

    /// <https://html.spec.whatwg.org/multipage/#the-input-element:legacy-canceled-activation-behavior>
    fn legacy_canceled_activation_behavior(
        &self,
        cx: &mut JSContext,
        input: &HTMLInputElement,
        cache: InputActivationState,
    ) {
        if let Some(ref o) = cache.checked_radio {
            let tree_root = input
                .upcast::<Node>()
                .GetRootNode(&GetRootNodeOptions::empty());
            // Avoiding iterating through the whole tree here, instead
            // we can check if the conditions for radio group siblings apply
            if in_same_group(
                o,
                input.form_owner().as_deref(),
                input.radio_group_name().as_ref(),
                Some(&*tree_root),
            ) {
                o.SetChecked(cx, true);
            } else {
                input.SetChecked(cx, false);
            }
        } else {
            input.SetChecked(cx, false);
        }
    }

    fn update_shadow_tree(&self, cx: &mut JSContext, input: &HTMLInputElement) {
        self.text_value_widget
            .borrow()
            .update_shadow_tree(cx, input)
    }

    fn attribute_mutated(
        &self,
        cx: &mut JSContext,
        input: &HTMLInputElement,
        attr: AttrRef<'_>,
        mutation: AttributeMutation,
    ) {
        match *attr.local_name() {
            local_name!("name") => radio_group_updated(
                cx,
                input,
                mutation.new_value(attr).as_ref().map(|name| name.as_atom()),
            ),
            _ => {},
        }
    }

    fn run_shared_bind_to_tree_or_moving_steps(
        &self,
        cx: &mut JSContext,
        input: &HTMLInputElement,
    ) {
        let group = input.radio_group_name();
        // The fragment parser's document is connected but stands in for the fragment that the
        // parsed nodes end up in, so it counts as disconnected, as in Gecko, which parses
        // fragments into a DocumentFragment.
        let node = input.upcast::<Node>();
        if node.is_connected() && !node.owner_doc().is_fragment_parsing_document() {
            radio_group_updated(cx, input, group.as_ref());
            return;
        }
        // Only becoming connected unchecks the other buttons of the group; inserting into a
        // disconnected tree just updates the group's states.
        let root = input
            .upcast::<Node>()
            .GetRootNode(&GetRootNodeOptions::empty());
        let form = input.form_owner();
        let members: Vec<DomRoot<HTMLInputElement>> =
            radio_group_iter(input, group.as_ref(), form.as_deref(), &root).collect();
        for member in members {
            member.update_indeterminate_state(cx.no_gc());
            member
                .validity_state(cx)
                .perform_validation_and_update(cx, ValidationFlags::all());
        }
    }

    fn unbind_from_tree(
        &self,
        cx: &mut JSContext,
        input: &HTMLInputElement,
        form_owner: Option<DomRoot<HTMLFormElement>>,
        context: &UnbindContext,
    ) {
        let root = context.parent.GetRootNode(&GetRootNodeOptions::empty());
        for r in radio_group_iter(
            input,
            input.radio_group_name().as_ref(),
            form_owner.as_deref(),
            &root,
        ) {
            r.validity_state(cx)
                .perform_validation_and_update(cx, ValidationFlags::all());
        }
    }

    fn form_owner_changed(&self, cx: &mut JSContext, input: &HTMLInputElement) {
        radio_group_updated(cx, input, input.radio_group_name().as_ref());
    }

    fn update_checkedness(
        &self,
        cx: &mut JSContext,
        input: &HTMLInputElement,
        checked: bool,
        previously_checked: bool,
    ) {
        let group = input.radio_group_name();
        if checked {
            broadcast_radio_checked(cx, input, group.as_ref());
        } else if previously_checked {
            // Only one radio button in a group is checked and if that one gets unchecked, the group becomes indeterminate
            let form = input.form_owner();
            let root = input
                .upcast::<Node>()
                .GetRootNode(&GetRootNodeOptions::empty());
            for radio in radio_group_iter(input, group.as_ref(), form.as_deref(), &root) {
                radio
                    .upcast::<Element>()
                    .set_state(cx.no_gc(), ElementState::INDETERMINATE, true);
            }
        }
    }
}

impl SpecificInputActivationType for RadioInputActivation {
    /// <https://html.spec.whatwg.org/multipage/#radio-button-state-(type=radio):input-activation-behavior>
    fn activation_behavior(
        &self,
        cx: &mut js::context::JSContext,
        input: &HTMLInputElement,
        _event: &Event,
        _target: &EventTarget,
    ) {
        // Step 1: If the element is not connected, then return.
        if !input.upcast::<Node>().is_connected() {
            return;
        }

        // A radio button that was checked already is not changed by the activation.
        if !input.activation_changed_checkedness() {
            return;
        }

        // Step 2: Fire an event named input at the element with the bubbles and composed
        // attributes initialized to true.
        // Step 3: Fire an event named change at the element with the bubbles attribute
        // initialized to true.
        input.fire_value_change_events(cx, ValueChangeEvents::Input | ValueChangeEvents::Change);
    }
}

pub(crate) fn radio_group_updated(
    cx: &mut JSContext,
    input: &HTMLInputElement,
    group: Option<&Atom>,
) {
    if input.Checked() {
        broadcast_radio_checked(cx, input, group);
    } else {
        input.update_indeterminate_state(cx.no_gc());
    }
}

pub(crate) fn perform_radio_group_validation(
    cx: &mut JSContext,
    elem: &HTMLInputElement,
    group: Option<&Atom>,
) {
    let root = elem
        .upcast::<Node>()
        .GetRootNode(&GetRootNodeOptions::empty());
    let form = elem.form_owner();
    for r in radio_group_iter(elem, group, form.as_deref(), &root) {
        r.validity_state(cx)
            .perform_validation_and_update(cx, ValidationFlags::all());
    }
}

pub(crate) fn radio_group_iter<'a>(
    elem: &'a HTMLInputElement,
    group: Option<&'a Atom>,
    form: Option<&'a HTMLFormElement>,
    root: &'a Node,
) -> impl Iterator<Item = DomRoot<HTMLInputElement>> + 'a {
    root.traverse_preorder(ShadowIncluding::No)
        .filter_map(DomRoot::downcast::<HTMLInputElement>)
        .filter(move |r| &**r == elem || in_same_group(r, form, group, Some(root)))
}

/// A radio button group is one stop of sequential focus navigation: the checked radio button of the
/// group that can be focused, or the first one that can be if none of them is checked.
pub(crate) fn is_skipped_by_sequential_navigation(
    no_gc: &js::context::NoGC,
    element: &Element,
) -> bool {
    let Some(input) = element.downcast::<HTMLInputElement>() else {
        return false;
    };
    if !matches!(*input.input_type(), InputType::Radio(_)) {
        return false;
    }
    let Some(group) = input.radio_group_name() else {
        return false;
    };
    let root = input
        .upcast::<Node>()
        .GetRootNode(&GetRootNodeOptions::empty());
    let form = input.form_owner();
    let focusable: Vec<DomRoot<HTMLInputElement>> =
        radio_group_iter(input, Some(&group), form.as_deref(), &root)
            .filter(|radio| radio.upcast::<Element>().is_sequentially_focusable(no_gc))
            .collect();
    let stop = focusable
        .iter()
        .find(|radio| radio.Checked())
        .or_else(|| focusable.first());
    stop.is_some_and(|stop| &**stop != input)
}

pub(crate) fn broadcast_radio_checked(
    cx: &mut JSContext,
    broadcaster: &HTMLInputElement,
    group: Option<&Atom>,
) {
    let root = broadcaster
        .upcast::<Node>()
        .GetRootNode(&GetRootNodeOptions::empty());
    let form = broadcaster.form_owner();
    for radio in radio_group_iter(broadcaster, group, form.as_deref(), &root) {
        if broadcaster != &*radio && radio.Checked() {
            radio.SetChecked(cx, false);
        }

        // The radio button triggering the broadcast is checked, so the group is not indeterminate
        radio
            .upcast::<Element>()
            .set_state(cx.no_gc(), ElementState::INDETERMINATE, false);
    }
}

/// <https://html.spec.whatwg.org/multipage/#radio-button-group>
pub(crate) fn in_same_group(
    other: &HTMLInputElement,
    owner: Option<&HTMLFormElement>,
    group: Option<&Atom>,
    tree_root: Option<&Node>,
) -> bool {
    if group.is_none() {
        // Radio input elements with a missing or empty name are alone in their own group.
        return false;
    }

    if !matches!(*other.input_type(), InputType::Radio(_)) ||
        other.form_owner().as_deref() != owner ||
        other.radio_group_name().as_ref() != group
    {
        return false;
    }

    match tree_root {
        Some(tree_root) => {
            let other_root = other
                .upcast::<Node>()
                .GetRootNode(&GetRootNodeOptions::empty());
            tree_root == &*other_root
        },
        None => {
            // Skip check if the tree root isn't provided.
            true
        },
    }
}

/// Arrow keys move the focus to the next or previous radio button of the focused radio
/// button's group and check it, skipping disabled and unrendered buttons and wrapping around,
/// as Gecko's `HTMLInputElement::MaybeHandleRadioButtonNavigation` and
/// `RadioGroupContainer::GetNextRadioButton` do. Returns whether the key was used.
pub(crate) fn handle_radio_group_navigation(
    cx: &mut JSContext,
    input: &HTMLInputElement,
    key: &keyboard_types::NamedKey,
) -> bool {
    use keyboard_types::NamedKey;

    if !matches!(*input.input_type(), InputType::Radio(_)) {
        return false;
    }
    let forward = match key {
        NamedKey::ArrowDown => true,
        NamedKey::ArrowUp => false,
        NamedKey::ArrowLeft | NamedKey::ArrowRight => {
            let rtl = input.upcast::<Element>().directionality() == "rtl";
            rtl == (*key == NamedKey::ArrowLeft)
        },
        _ => return false,
    };
    let Some(group) = input.radio_group_name() else {
        return false;
    };
    let root = input
        .upcast::<Node>()
        .GetRootNode(&GetRootNodeOptions::empty());
    let form = input.form_owner();
    let members: Vec<DomRoot<HTMLInputElement>> =
        radio_group_iter(input, Some(&group), form.as_deref(), &root).collect();
    let Some(position) = members.iter().position(|member| &**member == input) else {
        return false;
    };
    let count = members.len();
    let next = (1..count)
        .map(|step| {
            if forward {
                (position + step) % count
            } else {
                (position + count - step) % count
            }
        })
        .map(|index| &members[index])
        .find(|radio| {
            !radio.upcast::<Element>().disabled_state() &&
                radio.upcast::<Node>().is_being_rendered(None)
        });
    let Some(next) = next else {
        return false;
    };
    // Like Tab, arrow navigation must reveal the focused control when
    // clipped, without moving the page for an already visible choice.
    next.upcast::<Node>()
        .owner_doc()
        .event_handler()
        .focus_and_scroll_to_element_for_key_event(cx, next.upcast());
    next.upcast::<Node>()
        .fire_synthetic_pointer_event_not_trusted(cx, atom!("click"));
    true
}

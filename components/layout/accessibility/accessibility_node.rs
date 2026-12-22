/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use std::collections::VecDeque;
use std::fmt::Debug;
use std::sync::LazyLock;

use accesskit::{Action, Affine, Live, NodeId, Role, Toggled};
use app_units::Au;
use bitflags::bitflags;
use euclid::Rect;
use layout_api::{
    ARIA_ROLE_TO_ACCESSKIT_ROLE, AccessibilityDamage, BoxAreaType, LayoutElement, LayoutNode,
    LayoutNodeType, SUPPORTED_ARIA_ROLES,
};
use log::trace;
use num_traits::ToPrimitive;
use rustc_hash::{FxHashMap, FxHashSet};
use script::layout_dom::{ServoLayoutElement, ServoLayoutNode};
use selectors::Element as _;
use servo_base::print_tree::PrintTree;
use servo_config::pref;
use style::dom::{NodeInfo, OpaqueNode, TElement, TNode};
use style::selector_parser::PseudoElement;
use style_traits::CSSPixel;
use web_atoms::{LocalName, local_name, ns};
use webrender_api::units::LayoutVector2D;

use super::accessibility_tree::{AccessibilityTree, AccessibilityUpdate, TreeChange};
use crate::ArcRefCell;
use crate::accessibility::AccessibilityContext;
use crate::cell::WeakRefCell;
use crate::query::{BoxAreaInclusion, process_box_area_request};

/// Convert a rectangle as layout reports it into the one [`accesskit`] wants.
fn au_rect_to_accesskit_rect(rect: Rect<Au, CSSPixel>) -> accesskit::Rect {
    accesskit::Rect::new(
        rect.min_x().to_f64_px(),
        rect.min_y().to_f64_px(),
        rect.max_x().to_f64_px(),
        rect.max_y().to_f64_px(),
    )
}

fn scroll_offset_to_affine(layout_vector: LayoutVector2D) -> Affine {
    Affine::translate((
        -layout_vector.x.to_f64().unwrap_or(0.),
        -layout_vector.y.to_f64().unwrap_or(0.),
    ))
}

bitflags! {
    /// Flags tracking an [`AccessibilityNode`]'s dirty state during an update. All flags which are
    /// set during the update should be unset by the end of the update.
    #[derive(Clone, Copy, Debug, Eq, PartialEq)]
    pub(super) struct DirtyState : u16 {
        /// At least one descendant of this node has unresolved damage from the DOM tree.
        const DescendantHasDamage = 0b0001;
        /// This node has unresolved damage from the DOM tree.
        const HasDamage = 0b0010;
        /// This node's data changed, but it hasn't yet been added to the [`AccessibilityUpdate`].
        const Updated = 0b0100;
    }
}

bitflags! {
    /// Damage which was caused by changes to the accessibility tree. These changes can cause other
    /// properties to need to be re-computed based on the updated values, either on the same node or
    /// on other nodes.
    #[derive(Clone, Copy, Default, Debug, Eq, PartialEq)]
    pub(super) struct LocalAccessibilityDamage: u16 {
        /// This node's children changed, and/or any node in its subtree changed.
        const SubtreeChanged = 0b0001;
        /// This node's computed role changed.
        const RoleChanged = 0b0010;
        /// This node's computed label or text value (for a text node) changed.
        const TextChanged = 0b0100;
        /// This node's visibility changed.
        const VisibilityChanged = 0b1000;
    }
}

pub(super) struct AccessibilityNode {
    /// The unique ID for the node. This is used both as a key in [`AccessibilityTree`]'s cache of
    /// nodes, and as an identifier in [`accesskit`] datastructures: [`accesskit::Node`]s,
    /// [`accesskit::TreeUpdate`]s and [`accesskit::ActionRequest`]s.
    id: NodeId,
    /// The computed [`accesskit::Node`] data. This will be copied and serialized into a
    /// [`accesskit::TreeUpdate`] whenever it is changed during an update.
    accesskit_node: accesskit::Node,
    /// A hidden node remains in the platform tree as a leaf. Its descendants
    /// stay in our cache so that showing the node can republish the branch.
    hidden_by_ancestor: bool,
    /// An explicit name takes precedence over descendants and wrapping labels.
    has_author_label: bool,
    /// For label elements the target ID, for controls their own ID. Keep
    /// shadow trees separate even when a component reuses the same ID.
    label_key: Option<(Option<OpaqueNode>, String)>,
    /// This node's parent, if any.
    parent_node: Option<WeakRefCell<AccessibilityNode>>,
    /// All this node's children.
    child_nodes: Vec<ArcRefCell<AccessibilityNode>>,
    /// The [`OpaqueNode`] for the DOM node which corresponds to this accessibility node, if any.
    /// An accessibility node may not correspond to a DOM node if it corresponds to a
    /// pseudo-element, or in a test.
    opaque_node: Option<OpaqueNode>,
    /// This node's scroll offset, if it is a scroll container which has scrolled. This is used to
    /// translate this node's children.
    scroll_offset: Option<LayoutVector2D>,
    /// Any dirty state for the current update.
    dirty_state: DirtyState,
}

impl AccessibilityNode {
    pub(super) fn new(id: NodeId) -> Self {
        Self::new_with_role(id, Role::Unknown)
    }

    pub(super) fn new_with_role(id: NodeId, role: Role) -> Self {
        Self {
            id,
            accesskit_node: accesskit::Node::new(role),
            hidden_by_ancestor: false,
            has_author_label: false,
            label_key: None,
            parent_node: None,
            child_nodes: vec![],
            opaque_node: None,
            scroll_offset: None,
            dirty_state: DirtyState::empty(),
        }
    }

    /// Update this node and its subtree based on damage from the DOM.
    ///
    /// - First, if this node has damage from the DOM to be resolved, update the node from the DOM
    ///   tree, recursively populating any new children.
    /// - Next, recursively call this method for any children which are dirty, or have dirty
    ///   descendants.
    /// - Finally, update any properties on this node which are may have changed due to other
    ///   changes in the tree.
    ///
    /// At the end of this method, both `has_dirty_descendants` and `is_dirty` should be false for
    /// this node and all its descendants.
    pub(super) fn update_subtree<'update>(
        &mut self,
        ref_self: ArcRefCell<Self>,
        damage_from_parent: AccessibilityDamage,
        hidden: bool,
        context: &AccessibilityContext,
        tree: &mut AccessibilityTree,
        update: &mut AccessibilityUpdate<'update>,
    ) -> LocalAccessibilityDamage {
        let mut local_damage = LocalAccessibilityDamage::empty();

        let dom_node = update.take_dom_node(&self.id);
        let mut damage = update.take_damage(&self.id) | damage_from_parent;
        if self.hidden_by_ancestor != hidden {
            self.hidden_by_ancestor = hidden;
            // Restore unchanged descendants too, including text runs. An
            // ancestor may have been moved into or out of a hidden subtree.
            damage |= AccessibilityDamage::Layout;
            self.dirty_state |= DirtyState::Updated;
        }
        let mut children_changed = false;

        if let Some(dom_node) = dom_node {
            local_damage.insert(self.update_properties_and_children_from_dom_node(
                &ref_self, &dom_node, damage, tree, update,
            ));
            local_damage
                .insert(self.update_node_from_layout(&dom_node, damage, hidden, context, update));

            if local_damage.contains(LocalAccessibilityDamage::SubtreeChanged) {
                children_changed = true;
            }

            self.dirty_state -= DirtyState::HasDamage;
        }

        let layout_damage = damage & AccessibilityDamage::Layout;
        if self.dirty_state.descendant_has_damage() || !layout_damage.is_empty() {
            for child_node in self.children() {
                let child_node_ref = child_node.clone();
                let mut child_node = child_node.borrow_mut();
                let child_local_damage = child_node.update_subtree(
                    child_node_ref,
                    layout_damage,
                    hidden || self.is_hidden(),
                    context,
                    tree,
                    update,
                );
                if !child_local_damage.is_empty() {
                    local_damage.insert(LocalAccessibilityDamage::SubtreeChanged);
                    if child_local_damage.contains(LocalAccessibilityDamage::VisibilityChanged) {
                        children_changed = true;
                    }
                }
            }
        }
        self.dirty_state -= DirtyState::DescendantHasDamage;

        if children_changed && let Some(scroll_offset) = self.scroll_offset {
            // If this node may have new, or newly-visible, children, update their scroll offsets.
            self.set_scroll_offset(scroll_offset, update);
        }

        local_damage.insert(self.update_node_local(local_damage, update));

        if self.dirty_state.updated() {
            update.add(self);
        }

        local_damage
    }

    /// Update each of this node's ancestors based on changes which have already been applied in the
    /// tree.
    pub(super) fn update_ancestors(
        &self,
        local_damage: LocalAccessibilityDamage,
        update: &mut AccessibilityUpdate,
    ) {
        if local_damage.is_empty() {
            return;
        }
        for node in self.ancestors() {
            let mut node = node.borrow_mut();
            node.update_node_local(LocalAccessibilityDamage::SubtreeChanged, update);
            node.dirty_state -= DirtyState::DescendantHasDamage;
            if node.dirty_state.updated() {
                update.add(&mut node);
            }
        }
    }

    pub(super) fn initialize_from_dom_node(&mut self, dom_node: &ServoLayoutNode) {
        self.opaque_node = Some(dom_node.opaque());
        if let Some(dom_element) = dom_node.as_element() {
            let local_name = dom_element.local_name().to_ascii_lowercase();
            self.set_html_tag(&local_name);
        }
    }

    /// Update the given [`AccessibilityNode`] from its corresponding DOM node and
    /// [`AccessibilityDamage`].
    /// If it has new children, those will be created here, but not yet populated.
    // Any changed nodes will be added to the given [`AccessibilityUpdate`].
    fn update_properties_and_children_from_dom_node<'update>(
        &mut self,
        ref_self: &ArcRefCell<Self>,
        dom_node: &ServoLayoutNode<'update>,
        dom_damage: AccessibilityDamage,
        tree: &mut AccessibilityTree,
        update: &mut AccessibilityUpdate<'update>,
    ) -> LocalAccessibilityDamage {
        let mut local_damage = LocalAccessibilityDamage::empty();

        if !dom_damage.intersects(
            AccessibilityDamage::Node | AccessibilityDamage::Children | AccessibilityDamage::Layout,
        ) {
            return local_damage;
        }

        // We check for layout damage here because we need to walk the DOM children of nodes with
        // layout damage in order to be able to recompute their bounds. Text nodes have neither
        // bounds nor child nodes, so if the only damage is layout, we can early return here.
        if dom_damage == AccessibilityDamage::Layout && dom_node.is_text_node() {
            return local_damage;
        }

        update.counters.nodes_updated_from_dom += 1;

        if dom_damage.intersects(AccessibilityDamage::Node) {
            let was_named = self.has_author_label;
            local_damage.insert(self.update_properties_from_dom_node(dom_node));
            if let Some(element) = dom_node.as_element() &&
                (self.is_labelable_control() || self.html_tag() == Some("label"))
            {
                let key = if self.html_tag() == Some("label") {
                    local_name!("for")
                } else {
                    local_name!("id")
                };
                let association = element.attribute_as_str(&ns!(), &key).map(|value| {
                    // SAFETY: script is blocked throughout this layout update.
                    #[expect(unsafe_code)]
                    let host = unsafe { element.dangerous_style_element() }
                        .containing_shadow_host()
                        .map(|host| host.as_node().opaque());
                    (host, value.to_owned())
                });
                if self.label_key != association || self.has_author_label != was_named {
                    self.label_key = association;
                    update.labels_changed = true;
                }
            }
        }

        if dom_damage.intersects(AccessibilityDamage::Children | AccessibilityDamage::Layout) {
            // If this node has damage from layout, this ensures that all of its children have
            // their corresponding DOM nodes in `update`.
            local_damage
                .insert(self.update_children_from_dom_node(ref_self, dom_node, tree, update));
        }

        local_damage
    }

    /// Update this node's [`Self::children`] from its corresponding DOM node.
    /// If it has new children, those will be created here, but not yet populated.
    fn update_children_from_dom_node<'update>(
        &mut self,
        ref_self: &ArcRefCell<AccessibilityNode>,
        dom_node: &ServoLayoutNode<'update>,
        tree: &mut AccessibilityTree,
        update: &mut AccessibilityUpdate<'update>,
    ) -> LocalAccessibilityDamage {
        let mut remaining_dom_children = dom_node.flat_tree_children().peekable();
        let mut old_child_ids = self.child_ids().iter().peekable();

        // Iterate over existing children and DOM children while they match. No action is necessary
        // for these nodes.
        let mut unchanged_count = 0usize;
        while let Some(&old_id) = old_child_ids.peek() &&
            let Some(dom_child) = remaining_dom_children.peek()
        {
            if tree.existing_id_for_opaque(dom_child.opaque()) == Some(*old_id) {
                update.insert_dom_node(*old_id, *dom_child);
                unchanged_count += 1;
                old_child_ids.next();
                remaining_dom_children.next();
            } else {
                break;
            }
        }

        // If we iterated over all the DOM children without finding any changes, we're done.
        if old_child_ids.peek().is_none() && remaining_dom_children.peek().is_none() {
            return LocalAccessibilityDamage::empty();
        }

        // Remove all child nodes after the first `unchanged_count`.
        self.child_nodes.truncate(unchanged_count);
        let mut new_child_ids = Vec::from(self.child_ids());
        for removed_child_id in new_child_ids.split_off(unchanged_count) {
            update.set_tree_state_change(removed_child_id, TreeChange::Removed);
        }

        // Then, (re-)add all the remaining DOM children. Note that this means that some children
        // may end up being "Moved" even though they haven't changed parents, and may even be in the
        // same position as previously.
        let weak_self = ref_self.downgrade();
        for dom_child in remaining_dom_children {
            let (child_id, child_ref) = tree.get_or_create_node(&dom_child, update);
            // TODO(#47162): Since we need to update bounds for all nodes, we need to ensure every
            // AccessibilityNode has a corresponding DOM node available to be retrieved from the
            // AccessibilityUpdate. Once we no longer update bounds on all nodes, we won't need to
            // add all nodes like this.
            update.insert_dom_node(child_id, dom_child);

            // Update self.child_nodes in place.
            self.child_nodes.push(child_ref.clone());
            new_child_ids.push(child_id);

            let mut child = child_ref.borrow_mut();
            child.parent_node = Some(weak_self.clone());

            if update.is_new(&child_id) {
                self.dirty_state |= DirtyState::DescendantHasDamage;
            } else {
                update.set_tree_state_change(child_id, TreeChange::PendingMove);
            }

            self.dirty_state
                .propagate_descendant_has_damage(child.dirty_state);
        }

        // We can't update the AccessKit node's `children` in place, so we build up the full list
        // and then set it here.
        self.accesskit_node.set_children(new_child_ids);
        self.dirty_state |= DirtyState::Updated;

        LocalAccessibilityDamage::SubtreeChanged
    }

    /// Update this node's properties from its corresponding DOM node.
    fn update_properties_from_dom_node(
        &mut self,
        dom_node: &ServoLayoutNode,
    ) -> LocalAccessibilityDamage {
        let mut local_damage = LocalAccessibilityDamage::empty();
        local_damage.insert(self.set_role(role_from_dom_node(dom_node)));
        if let Some(element) = dom_node.as_element() {
            local_damage.insert(self.update_control_attributes(element));
        }
        if dom_node.type_id() == Some(LayoutNodeType::Text) {
            // The placeholder is already a property on the control. AccessKit
            // traverses hidden descendants for editable text ranges, so the
            // placeholder's text must never become part of the field value.
            // SAFETY: layout reads the flat tree while script is blocked.
            #[expect(unsafe_code)]
            let placeholder = unsafe {
                dom_node
                    .dangerous_flat_tree_parent()
                    .and_then(|parent| parent.as_element())
                    .and_then(|parent| {
                        parent
                            .dangerous_style_element()
                            .implemented_pseudo_element()
                    })
            } == Some(PseudoElement::Placeholder);
            if placeholder {
                local_damage.insert(self.set_value(""));
                return local_damage;
            }
            let text_content = dom_node.text_content();
            trace!("node text content = {text_content:?}");
            // FIXME: this should take into account editing selection units (grapheme clusters?)
            local_damage.insert(self.set_value(&text_content));
        }

        local_damage
    }

    fn update_control_attributes(
        &mut self,
        element: ServoLayoutElement<'_>,
    ) -> LocalAccessibilityDamage {
        let mut damage = LocalAccessibilityDamage::empty();
        let role = self.role();
        let attribute = |name| element.attribute_as_str(&ns!(), &name);
        let aria_label = attribute(local_name!("aria-label"))
            .map(str::trim)
            .filter(|s| !s.is_empty());
        // Only button-like inputs use the value as a name. Never copy text field
        // contents, and in particular never expose a password as a label.
        let name = aria_label.or_else(|| {
            if self.html_tag() == Some("input") &&
                attribute(local_name!("type")).is_some_and(|kind| {
                    ["button", "submit", "reset"]
                        .iter()
                        .any(|name| kind.eq_ignore_ascii_case(name))
                })
            {
                attribute(local_name!("value"))
            } else {
                None
            }
        });
        if let Some(name) = name {
            self.has_author_label = true;
            damage.insert(self.set_label(name));
        } else if self.has_author_label {
            self.has_author_label = false;
            damage.insert(self.clear_label());
            damage.insert(LocalAccessibilityDamage::SubtreeChanged);
        }
        let aria_bool = |name| match attribute(name) {
            Some(value) if value.eq_ignore_ascii_case("true") => Some(true),
            Some(value) if value.eq_ignore_ascii_case("false") => Some(false),
            _ => None,
        };
        let node = &mut self.accesskit_node;
        let disabled = attribute(local_name!("disabled")).is_some() ||
            aria_bool(local_name!("aria-disabled")) == Some(true);
        if disabled != node.is_disabled() {
            if disabled {
                node.set_disabled()
            } else {
                node.clear_disabled()
            }
            self.dirty_state |= DirtyState::Updated;
        }
        // Script currently dispatches Click only. Do not advertise Focus,
        // SetValue or a trusted activation that the engine cannot provide.
        let clickable = !disabled &&
            matches!(
                role,
                Role::Button |
                    Role::Link |
                    Role::Tab |
                    Role::MenuItem |
                    Role::RadioButton |
                    Role::CheckBox |
                    Role::Switch
            );
        if clickable != node.supports_action(Action::Click) {
            if clickable {
                node.add_action(Action::Click);
            } else {
                node.remove_action(Action::Click);
            }
            self.dirty_state |= DirtyState::Updated;
        }
        let selected = aria_bool(local_name!("aria-selected"));
        if node.is_selected() != selected {
            if let Some(value) = selected {
                node.set_selected(value)
            } else {
                node.clear_selected()
            }
            self.dirty_state |= DirtyState::Updated;
        }
        let expanded = aria_bool(local_name!("aria-expanded"));
        if node.is_expanded() != expanded {
            if let Some(value) = expanded {
                node.set_expanded(value)
            } else {
                node.clear_expanded()
            }
            self.dirty_state |= DirtyState::Updated;
        }
        let toggled = match attribute(local_name!("aria-pressed"))
            .or_else(|| attribute(local_name!("aria-checked")))
        {
            Some("mixed") => Some(Toggled::Mixed),
            Some("true") => Some(Toggled::True),
            Some("false") => Some(Toggled::False),
            _ => None,
        };
        if node.toggled() != toggled {
            if let Some(value) = toggled {
                node.set_toggled(value)
            } else {
                node.clear_toggled()
            }
            self.dirty_state |= DirtyState::Updated;
        }
        let placeholder = attribute(local_name!("placeholder"));
        if node.placeholder() != placeholder {
            if let Some(value) = placeholder {
                node.set_placeholder(value)
            } else {
                node.clear_placeholder()
            }
            self.dirty_state |= DirtyState::Updated;
        }
        let live = match attribute(local_name!("aria-live")) {
            Some(value) if value.eq_ignore_ascii_case("off") => Some(Live::Off),
            Some(value) if value.eq_ignore_ascii_case("polite") => Some(Live::Polite),
            Some(value) if value.eq_ignore_ascii_case("assertive") => Some(Live::Assertive),
            _ => match role {
                Role::Status => Some(Live::Polite),
                Role::Alert => Some(Live::Assertive),
                _ => None,
            },
        };
        if node.live() != live {
            if let Some(value) = live {
                node.set_live(value)
            } else {
                node.clear_live()
            }
            self.dirty_state |= DirtyState::Updated;
        }
        damage
    }

    /// Update this node's bounds from the current layout geometry.
    fn update_node_from_layout(
        &mut self,
        dom_node: &ServoLayoutNode<'_>,
        layout_damage: AccessibilityDamage,
        hidden: bool,
        context: &AccessibilityContext,
        update: &mut AccessibilityUpdate,
    ) -> LocalAccessibilityDamage {
        let mut local_damage = LocalAccessibilityDamage::empty();

        // Don't update bounds on nodes in hidden subtrees.
        if hidden || !layout_damage.intersects(AccessibilityDamage::Layout) {
            return local_damage;
        }

        if let Some(dom_element) = dom_node.as_element() &&
            dom_element.style_data().is_some()
        {
            let data = dom_element.element_data();
            let style = data.styles.primary();
            // A popover's minimum role depends on whether it is displayed. Recompute it when
            // layout changes, since a style change need not cause node accessibility damage.
            if dom_node.as_html_element().is_some() &&
                dom_element
                    .attribute(&ns!(), &local_name!("popover"))
                    .is_some()
            {
                local_damage.insert(self.set_role(role_from_dom_node(dom_node)));
            }
            // An empty editor can be painted by its placeholder instead.
            // Keep its accessible text range connected for the first edit.
            #[expect(unsafe_code)]
            let hidden_editor = style.get_display().is_none() &&
                unsafe {
                    dom_element
                        .dangerous_style_element()
                        .implemented_pseudo_element()
                } == Some(PseudoElement::ServoTextControlInnerEditor);
            if style.get_display().is_none() && !hidden_editor {
                self.clear_bounds();
                local_damage.insert(self.set_hidden());
            } else {
                local_damage.insert(self.clear_hidden());
            }
        }

        if self.is_hidden() {
            return local_damage;
        }

        update.counters.nodes_updated_bounds += 1;

        // Border box without transforms. Bounds are in CSS pixels, relative to the document origin;
        // scroll containers set translations on their child nodes, and the embedder's graft node
        // carries the transform that composes them into AccessKit's coordinate space (see the
        // "Coordinates" section of
        // <https://docs.rs/accesskit/latest/accesskit/struct.Node.html>).
        // TODO(#47166): This doesn't take any CSS transforms into account.
        let bounds = process_box_area_request(
            context.layout_thread,
            context.stacking_context_tree,
            *dom_node,
            BoxAreaType::Border,
            BoxAreaInclusion::Inlines,
        )
        .map(au_rect_to_accesskit_rect);

        // For now only nodes with a box of their own get bounds; anything else, including
        // `display: none` content, gets its bounds cleared. That leaves two kinds of nodes
        // without geometry which assistive technology would like to have some:
        //
        // TODO(#47164): A text node never has bounds of its own: `LayoutBox::Text` has no
        // `LayoutBoxBase`, and `Fragment::Text` has no box area, so the query above always returns
        // `None` for one. Text nodes should get the union of the rectangles of their own
        // `Fragment::Text` fragments, once `cumulative_box_area_rect()` can handle those.
        //
        // TODO(#47163): A `display: contents` element generates no box either. Other
        // engines (Blink, WebKit, Gecko) compute its bounds as the union of the bounding boxes of
        // its rendered descendants.
        match bounds {
            Some(bounds) => self.set_bounds(bounds),
            None => self.clear_bounds(),
        }
        local_damage
    }

    /// Update this node's properties based on changes already made to the accessibility tree.
    /// For example, if there were nodes added or removed in its subtree, its computed text may have
    /// changed, so that will be recomputed here.
    /// If any changes are made, add this node to the given [`AccessibilityUpdate`].
    fn update_node_local(
        &mut self,
        local_damage: LocalAccessibilityDamage,
        update: &mut AccessibilityUpdate,
    ) -> LocalAccessibilityDamage {
        let mut new_damage = LocalAccessibilityDamage::empty();
        if local_damage.is_empty() {
            return new_damage;
        }
        update.counters.nodes_updated_from_tree += 1;

        if local_damage.contains(LocalAccessibilityDamage::SubtreeChanged) ||
            local_damage.contains(LocalAccessibilityDamage::RoleChanged)
        {
            if !self.has_author_label {
                if NAME_FROM_CONTENTS_ROLES.contains(&self.role()) {
                    new_damage.insert(self.set_label(&self.descendant_text()));
                } else if local_damage.contains(LocalAccessibilityDamage::RoleChanged) {
                    new_damage.insert(self.clear_label());
                }
            }
            if self.html_tag() == Some("label") {
                update.labels_changed = true;
            }
        }

        new_damage
    }

    fn is_labelable_control(&self) -> bool {
        matches!(
            self.html_tag(),
            Some("input" | "textarea" | "select" | "button")
        )
    }

    fn wrapped_control(&self) -> Option<NodeId> {
        let mut stack = Vec::from_iter(self.children().rev().cloned());
        while let Some(handle) = stack.pop() {
            let child = handle.borrow();
            if child.is_labelable_control() {
                return Some(child.id);
            }
            stack.extend(child.children().rev().cloned());
        }
        None
    }

    /// Resolve labels after the tree is complete. A label can follow its
    /// control, several can name one input, and a removed label must cease
    /// contributing its old name. Keep document order in both directions.
    pub(super) fn associate_labels(
        root: &ArcRefCell<Self>,
        update: &mut AccessibilityUpdate,
    ) -> bool {
        let mut stack = vec![root.clone()];
        let mut labels = Vec::new();
        let mut controls = Vec::new();
        let mut ids = FxHashMap::default();
        while let Some(handle) = stack.pop() {
            let node = handle.borrow();
            if node.html_tag() == Some("label") {
                labels.push(handle.clone());
            } else if node.is_labelable_control() {
                if let Some(key) = node.label_key.as_ref().filter(|(_, key)| !key.is_empty()) {
                    ids.entry(key.clone()).or_insert(node.id);
                }
                controls.push(handle.clone());
            }
            stack.extend(node.children().rev().cloned());
        }

        let mut names: FxHashMap<NodeId, (Vec<NodeId>, Vec<String>)> = FxHashMap::default();
        for label in &labels {
            let label = label.borrow();
            let target = match &label.label_key {
                Some(key) => ids.get(key).copied(),
                None => label.wrapped_control(),
            };
            if let Some(target) = target {
                let (relations, parts) = names.entry(target).or_default();
                relations.push(label.id);
                let text = label.descendant_text();
                if !text.trim().is_empty() {
                    parts.push(text.trim().to_owned());
                }
            }
        }
        for control in controls {
            let mut control = control.borrow_mut();
            let (relations, parts) = names.remove(&control.id).unwrap_or_default();
            let was_associated = !control.accesskit_node.labelled_by().is_empty();
            let changed = control.accesskit_node.labelled_by() != relations.as_slice();
            if changed {
                control.accesskit_node.set_labelled_by(relations);
            }
            let text_changed = if control.has_author_label {
                false
            } else if !parts.is_empty() {
                !control.set_label(&parts.join(" ")).is_empty()
            } else if was_associated {
                if control.role() == Role::Button {
                    let text = control.descendant_text();
                    !control.set_label(&text).is_empty()
                } else {
                    !control.clear_label().is_empty()
                }
            } else {
                false
            };
            if changed || text_changed {
                update.add(&mut control);
            }
        }
        !labels.is_empty()
    }

    /// The document body is the web area exposed to assistive technology.
    /// Its HTML title lives in a separate, non-rendered branch. Use the
    /// cached tree so title edits and Back update the same accessible object.
    pub(super) fn update_document_name(&self, update: &mut AccessibilityUpdate) {
        let Some(body) = self
            .children()
            .find(|node| node.borrow().role() == Role::RootWebArea)
        else {
            return;
        };
        if body.borrow().has_author_label {
            return;
        }
        let title = self.children().find_map(|child| {
            let head = child.borrow();
            if head.html_tag() != Some("head") {
                return None;
            }
            head.children().find_map(|node| {
                let title = node.borrow();
                (title.html_tag() == Some("title")).then(|| title.descendant_text())
            })
        });
        let mut body = body.borrow_mut();
        let damage = match title.filter(|text| !text.is_empty()) {
            Some(title) => {
                body.set_label(&title.split_ascii_whitespace().collect::<Vec<_>>().join(" "))
            },
            None => body.clear_label(),
        };
        if !damage.is_empty() {
            update.add(&mut body);
        }
    }

    fn descendant_text(&self) -> String {
        let mut children = VecDeque::from_iter(self.children().cloned());
        let mut text = String::new();
        while let Some(child) = children.pop_front() {
            let child = child.borrow();
            if child.is_hidden() ||
                matches!(child.html_tag(), Some("input" | "textarea" | "select"))
            {
                continue;
            }
            match child.role() {
                Role::TextRun => {
                    if let Some(child_text) = child.value() {
                        text.push_str(child_text);
                    }
                },
                _ => {
                    for node in child.children().rev() {
                        children.push_front(node.clone());
                    }
                },
            }
        }
        text.trim().to_owned()
    }

    pub(super) fn print(&self, print_tree: &mut PrintTree, tree: &AccessibilityTree) {
        let focused = if tree.focused_node_id() == Some(self.id) {
            "[focused] "
        } else {
            ""
        };
        let node_string = format!("{focused}{self:?}");

        if self.child_nodes.is_empty() {
            print_tree.add_item(node_string);
            return;
        }

        print_tree.new_level(node_string);

        for child in self.children() {
            child.borrow().print(print_tree, tree);
        }
        print_tree.end_level();
    }

    pub(super) fn clone_accesskit_node(&self) -> accesskit::Node {
        self.accesskit_node.clone()
    }

    /// AccessKit filters raw text runs out of platform navigation. A static
    /// text leaf needs a Label to provide a text range. Editable fields own
    /// their ranges directly, and controls named by their contents already
    /// expose that text. Preserve the original paragraph and link semantics.
    pub(super) fn append_platform_nodes(&self, nodes: &mut Vec<(NodeId, accesskit::Node)>) {
        if self.hidden_by_ancestor {
            return;
        }
        let mut node = self.clone_accesskit_node();
        if node.is_hidden() {
            // A hidden subtree is opaque to platform clients. In particular,
            // AccessKit's filtered sibling walk can enter a hidden node after
            // an ignored text run and stop before its next visible sibling.
            node.clear_children();
            nodes.push((self.id, node));
            return;
        }
        if self.role() == Role::TextRun {
            let mut standalone = self.value().is_some_and(|v| !v.trim().is_empty());
            for ancestor in self.ancestors() {
                let ancestor = ancestor.borrow();
                if matches!(ancestor.html_tag(), Some("input" | "textarea" | "select")) {
                    if ancestor.role() == Role::PasswordInput {
                        node.set_value("");
                    }
                    standalone = false;
                    break;
                }
                if NAME_FROM_CONTENTS_ROLES.contains(&ancestor.role()) ||
                    matches!(ancestor.html_tag(), Some("script" | "style" | "title"))
                {
                    standalone = false;
                    break;
                }
            }
            let value = node.value().unwrap_or_default();
            let lengths: Vec<_> = value.chars().map(|c| c.len_utf8() as u8).collect();
            if standalone {
                let run_id = NodeId(self.id.0 + 1);
                let mut label = accesskit::Node::new(Role::Label);
                label.set_value(value);
                label.push_child(run_id);
                nodes.push((self.id, label));
                node.set_character_lengths(lengths);
                nodes.push((run_id, node));
                return;
            }
            node.set_character_lengths(lengths);
        }
        nodes.push((self.id, node));
    }

    pub(super) fn id(&self) -> NodeId {
        self.id
    }

    pub(super) fn opaque_node(&self) -> Option<OpaqueNode> {
        self.opaque_node
    }

    pub(super) fn dirty_state(&self) -> DirtyState {
        self.dirty_state
    }

    pub(super) fn add_dirty_state(&mut self, state: DirtyState) {
        self.dirty_state |= state;
    }

    pub(super) fn remove_dirty_state(&mut self, state: DirtyState) {
        self.dirty_state -= state;
    }

    pub(super) fn parent(&self) -> Option<ArcRefCell<AccessibilityNode>> {
        self.parent_node.as_ref().and_then(|weak| weak.upgrade())
    }

    pub(super) fn children(
        &self,
    ) -> impl DoubleEndedIterator<Item = &ArcRefCell<AccessibilityNode>> {
        self.child_nodes.iter()
    }

    #[cfg(test)]
    pub(super) fn set_children_for_testing(
        &mut self,
        child_ids: Vec<NodeId>,
        child_nodes: Vec<ArcRefCell<AccessibilityNode>>,
    ) {
        self.accesskit_node.set_children(child_ids);
        self.child_nodes = child_nodes;
    }

    pub(super) fn ancestors(&self) -> impl Iterator<Item = ArcRefCell<AccessibilityNode>> {
        AccessibilityNodeIterator::new(self.parent(), |node| node.parent_node.clone()?.upgrade())
    }

    pub(super) fn child_ids(&self) -> &[NodeId] {
        self.accesskit_node.children()
    }

    pub(super) fn set_scroll_offset(
        &mut self,
        offset: LayoutVector2D,
        update: &mut AccessibilityUpdate,
    ) {
        self.scroll_offset = Some(offset);
        let transform = scroll_offset_to_affine(offset);
        for child in self.children() {
            let mut child = child.borrow_mut();
            if child.is_hidden() {
                continue;
            }
            child.set_transform(transform);
            if child.dirty_state.updated() {
                update.add(&mut child);
            }
        }
    }

    pub(super) fn role(&self) -> Role {
        self.accesskit_node.role()
    }

    pub(super) fn set_role(&mut self, role: Role) -> LocalAccessibilityDamage {
        if role == self.accesskit_node.role() {
            return LocalAccessibilityDamage::empty();
        }
        self.accesskit_node.set_role(role);
        self.dirty_state |= DirtyState::Updated;
        LocalAccessibilityDamage::RoleChanged
    }

    fn label(&self) -> Option<&str> {
        self.accesskit_node.label()
    }

    fn set_label(&mut self, label: &str) -> LocalAccessibilityDamage {
        if Some(label) == self.accesskit_node.label() {
            return LocalAccessibilityDamage::empty();
        }
        self.accesskit_node.set_label(label);
        self.dirty_state |= DirtyState::Updated;
        LocalAccessibilityDamage::TextChanged
    }

    fn clear_label(&mut self) -> LocalAccessibilityDamage {
        if self.accesskit_node.label().is_none() {
            return LocalAccessibilityDamage::empty();
        }
        self.accesskit_node.clear_label();
        self.dirty_state |= DirtyState::Updated;
        LocalAccessibilityDamage::TextChanged
    }

    fn html_tag(&self) -> Option<&str> {
        self.accesskit_node.html_tag()
    }

    fn set_html_tag(&mut self, html_tag: &str) {
        if Some(html_tag) == self.accesskit_node.html_tag() {
            return;
        }
        self.accesskit_node.set_html_tag(html_tag);
        self.dirty_state |= DirtyState::Updated;
    }

    fn value(&self) -> Option<&str> {
        self.accesskit_node.value()
    }

    fn set_value(&mut self, value: &str) -> LocalAccessibilityDamage {
        if Some(value) == self.accesskit_node.value() {
            return LocalAccessibilityDamage::empty();
        }
        self.accesskit_node.set_value(value);
        self.dirty_state |= DirtyState::Updated;
        LocalAccessibilityDamage::TextChanged
    }

    pub(super) fn effectively_hidden(&self) -> bool {
        self.hidden_by_ancestor || self.is_hidden()
    }

    fn is_hidden(&self) -> bool {
        self.accesskit_node.is_hidden()
    }

    fn set_hidden(&mut self) -> LocalAccessibilityDamage {
        if self.is_hidden() {
            return LocalAccessibilityDamage::empty();
        }
        self.accesskit_node.set_hidden();
        self.dirty_state |= DirtyState::Updated;
        LocalAccessibilityDamage::VisibilityChanged
    }

    fn clear_hidden(&mut self) -> LocalAccessibilityDamage {
        if !self.is_hidden() {
            return LocalAccessibilityDamage::empty();
        }

        self.accesskit_node.clear_hidden();
        self.dirty_state |= DirtyState::Updated;
        LocalAccessibilityDamage::VisibilityChanged
    }

    fn bounds(&self) -> Option<accesskit::Rect> {
        self.accesskit_node.bounds()
    }

    fn set_bounds(&mut self, bounds: accesskit::Rect) {
        if Some(bounds) == self.accesskit_node.bounds() {
            return;
        }
        self.accesskit_node.set_bounds(bounds);
        self.dirty_state |= DirtyState::Updated;
    }

    fn clear_bounds(&mut self) {
        if self.accesskit_node.bounds().is_none() {
            return;
        }
        self.accesskit_node.clear_bounds();
        self.dirty_state |= DirtyState::Updated;
    }

    fn set_transform(&mut self, transform: Affine) {
        // TODO(#47166): Right now a node will only ever have a single transform from a scroll
        // container, if any. Once we correctly support CSS transforms, a node may have multiple
        // transforms, which we'll need to be able to combine.
        if self.accesskit_node.transform() == Some(&transform) {
            return;
        }
        if transform == Affine::IDENTITY {
            self.clear_transform();
            return;
        }
        self.accesskit_node.set_transform(transform);
        self.dirty_state |= DirtyState::Updated;
    }

    fn clear_transform(&mut self) {
        if self.accesskit_node.transform().is_none() {
            return;
        }
        self.accesskit_node.clear_transform();
        self.dirty_state |= DirtyState::Updated;
    }

    pub(super) fn assert_integrity(&self, expected_parent: Option<WeakRefCell<AccessibilityNode>>) {
        debug_assert!(pref!(expensive_accessibility_test_assertions_enabled));

        if let Some(actual_parent) = &self.parent_node {
            let expected = expected_parent.expect("Actual parent but no expected parent");
            let expected = expected.upgrade().expect("Expected parent was dropped");
            let actual = actual_parent.upgrade().expect("Actual parent was dropped");
            assert!(actual.ptr_eq(&expected));
        } else {
            assert!(
                expected_parent.is_none(),
                "Expected parent but no actual parent"
            );
        }

        assert!(
            self.dirty_state.is_empty(),
            "{self:?} has dirty state {:?}",
            self.dirty_state
        );

        let children_ids: Vec<_> = self.children().map(|child| child.borrow().id).collect();
        assert_eq!(
            children_ids,
            self.child_ids(),
            "children() IDs didn't match child_ids() for {self:?}"
        );
    }
}

impl Debug for AccessibilityNode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if self.is_hidden() {
            write!(f, "[hidden] ")?;
        }
        write!(f, "{:?}: {:?}", self.id, self.role())?;
        if let Some(html_tag) = self.html_tag() {
            write!(f, " (html_tag: {html_tag:?})")?;
        }
        if let Some(label) = self.label() {
            write!(f, "\nlabel: {label:?}")?;
        }
        if let Some(bounds) = self.bounds() {
            write!(f, "\nbounds: {bounds:?}")?;
        }
        if !self.child_ids().is_empty() {
            write!(f, "\nchildren: {:?}", self.child_ids())?;
        }
        Ok(())
    }
}

/// <https://w3c.github.io/aria/#host_general_role>
fn role_from_role_attribute(dom_element: &ServoLayoutElement<'_>) -> Option<Role> {
    let role_attribute = dom_element.attribute(&ns!(), &local_name!("role"))?;
    role_attribute
        .as_tokens()
        .iter()
        .filter_map(|role_name_in_attribute| SUPPORTED_ARIA_ROLES.get(role_name_in_attribute))
        .next()
        .and_then(|aria_role| ARIA_ROLE_TO_ACCESSKIT_ROLE.get(aria_role))
        .cloned()
}

fn role_from_dom_node(dom_node: &ServoLayoutNode<'_>) -> Role {
    if let Some(dom_element) = dom_node.as_element() {
        let local_name = dom_element.local_name().to_ascii_lowercase();
        let implicit_role = match local_name {
            local_name!("input") => match dom_element
                .attribute_as_str(&ns!(), &local_name!("type"))
                .unwrap_or("")
                .to_ascii_lowercase()
                .as_str()
            {
                "button" | "submit" | "reset" | "image" => Role::Button,
                "checkbox" => Role::CheckBox,
                "radio" => Role::RadioButton,
                "range" => Role::Slider,
                "password" => Role::PasswordInput,
                "search" => Role::SearchInput,
                "email" => Role::EmailInput,
                "tel" => Role::PhoneNumberInput,
                "url" => Role::UrlInput,
                "number" => Role::NumberInput,
                "date" => Role::DateInput,
                "datetime-local" => Role::DateTimeInput,
                "week" => Role::WeekInput,
                "month" => Role::MonthInput,
                "time" => Role::TimeInput,
                "hidden" | "color" | "file" => Role::GenericContainer,
                _ => Role::TextInput,
            },
            local_name!("a")
                if dom_element
                    .attribute(&ns!(), &local_name!("href"))
                    .is_none() =>
            {
                Role::GenericContainer
            },
            local_name!("select")
                if dom_element
                    .attribute(&ns!(), &local_name!("multiple"))
                    .is_some() =>
            {
                Role::ListBox
            },
            _ => *HTML_ELEMENT_ROLE_MAPPINGS
                .get(&local_name)
                .unwrap_or(&Role::GenericContainer),
        };
        let explicit_role = role_from_role_attribute(&dom_element);
        if explicit_role == Some(Role::ComboBox) &&
            matches!(
                implicit_role,
                Role::TextInput | Role::SearchInput | Role::UrlInput | Role::EmailInput
            )
        {
            return Role::EditableComboBox;
        }

        // <https://w3c.github.io/aria/html-aam/#att-popover>
        // A popover with an otherwise generic role has a minimum role of group.
        if dom_node.as_html_element().is_some() &&
            dom_element
                .attribute(&ns!(), &local_name!("popover"))
                .is_some() &&
            dom_element.style_data().is_some_and(|_| {
                !dom_element
                    .element_data()
                    .styles
                    .primary()
                    .get_display()
                    .is_none()
            }) &&
            implicit_role == Role::GenericContainer &&
            matches!(
                explicit_role,
                None | Some(Role::GenericContainer | Role::Section)
            )
        {
            Role::Group
        } else {
            explicit_role.unwrap_or(implicit_role)
        }
    } else if dom_node.type_id() == Some(LayoutNodeType::Text) {
        Role::TextRun
    } else {
        Role::GenericContainer
    }
}

struct AccessibilityNodeIterator<I>
where
    I: Fn(&AccessibilityNode) -> Option<ArcRefCell<AccessibilityNode>>,
{
    next_value: Option<ArcRefCell<AccessibilityNode>>,
    next_fn: I,
}

impl<I> AccessibilityNodeIterator<I>
where
    I: Fn(&AccessibilityNode) -> Option<ArcRefCell<AccessibilityNode>>,
{
    fn new(next_value: Option<ArcRefCell<AccessibilityNode>>, next_fn: I) -> Self {
        AccessibilityNodeIterator {
            next_value,
            next_fn,
        }
    }
}

impl<I> Iterator for AccessibilityNodeIterator<I>
where
    I: Fn(&AccessibilityNode) -> Option<ArcRefCell<AccessibilityNode>>,
{
    type Item = ArcRefCell<AccessibilityNode>;

    fn next(&mut self) -> Option<Self::Item> {
        let next_value = self.next_value.take();
        self.next_value = next_value
            .as_ref()
            .and_then(|node| (self.next_fn)(&node.borrow()));
        next_value
    }
}

impl DirtyState {
    pub(super) fn updated(&self) -> bool {
        self.contains(DirtyState::Updated)
    }

    pub(super) fn descendant_has_damage(&self) -> bool {
        self.contains(DirtyState::DescendantHasDamage)
    }

    pub(super) fn propagate_descendant_has_damage(&mut self, child_dirty_state: DirtyState) {
        if child_dirty_state.self_or_descendant_has_damage() {
            self.insert(DirtyState::DescendantHasDamage)
        }
    }

    pub(super) fn self_or_descendant_has_damage(&self) -> bool {
        self.intersects(DirtyState::HasDamage | DirtyState::DescendantHasDamage)
    }
}

static HTML_ELEMENT_ROLE_MAPPINGS: LazyLock<FxHashMap<LocalName, Role>> = LazyLock::new(|| {
    [
        (local_name!("a"), Role::Link),
        (local_name!("article"), Role::Article),
        (local_name!("aside"), Role::Complementary),
        (local_name!("body"), Role::RootWebArea),
        (local_name!("button"), Role::Button),
        (local_name!("select"), Role::ComboBox),
        (local_name!("textarea"), Role::MultilineTextInput),
        (local_name!("footer"), Role::ContentInfo),
        (local_name!("h1"), Role::Heading),
        (local_name!("h2"), Role::Heading),
        (local_name!("h3"), Role::Heading),
        (local_name!("h4"), Role::Heading),
        (local_name!("h5"), Role::Heading),
        (local_name!("h6"), Role::Heading),
        (local_name!("header"), Role::Banner),
        (local_name!("hr"), Role::Splitter),
        (local_name!("main"), Role::Main),
        (local_name!("nav"), Role::Navigation),
        (local_name!("output"), Role::Status),
        (local_name!("p"), Role::Paragraph),
    ]
    .into_iter()
    .collect()
});

/// <https://w3c.github.io/aria/#namefromcontent>
static NAME_FROM_CONTENTS_ROLES: LazyLock<FxHashSet<Role>> = LazyLock::new(|| {
    [
        Role::Heading,
        Role::Link,
        Role::Button,
        Role::Tab,
        Role::MenuItem,
        Role::ListBoxOption,
        Role::Status,
        Role::Alert,
    ]
    .into_iter()
    .collect()
});

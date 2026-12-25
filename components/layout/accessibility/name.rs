/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! The parts that an accessible name can come from.

use accesskit::{NodeId, Role};

use super::accessibility_node::AccessibilityNode;
use super::semantics::Attributes;

/// The sources of an element's name, in the order in which they count.
/// <https://w3c.github.io/accname/#mapping_additional_nd_te>
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct NameSources {
    /// The text of the elements that `aria-labelledby` lists.
    pub(super) labelled_by: Option<String>,
    pub(super) aria_label: Option<String>,
    /// The text of the `<label>` elements of a form control.
    pub(super) labels: Option<String>,
    /// The text that stands in for an image.
    pub(super) alt: Option<String>,
    /// A last resort: the `title` or the `placeholder`.
    pub(super) fallback: Option<String>,
}

impl NameSources {
    /// Take the sources that are attributes of the element itself.
    pub(super) fn set_from_attributes(&mut self, tag: &str, attributes: &Attributes<'_>) {
        self.aria_label = attributes.text("aria-label");
        let has_alt = match tag {
            "area" | "img" => true,
            "input" => attributes
                .get("type")
                .is_some_and(|kind| kind.eq_ignore_ascii_case("image")),
            _ => false,
        };
        self.alt = has_alt.then(|| attributes.text("alt")).flatten();
        self.fallback = attributes
            .text("title")
            .or_else(|| attributes.text("placeholder"))
            .or_else(|| attributes.text("aria-placeholder"));
    }

    /// The name that the author gave, which counts before the contents.
    fn from_author(&self) -> Option<&str> {
        self.labelled_by
            .as_deref()
            .or(self.aria_label.as_deref())
            .or(self.labels.as_deref())
            .or(self.alt.as_deref())
    }
}

/// <https://w3c.github.io/aria/#namefromcontent>
fn takes_name_from_contents(role: Role) -> bool {
    matches!(
        role,
        Role::Button |
            Role::Cell |
            Role::CheckBox |
            Role::ColumnHeader |
            Role::DisclosureTriangle |
            Role::GridCell |
            Role::Heading |
            Role::Legend |
            Role::Link |
            Role::ListBoxOption |
            Role::MenuItem |
            Role::MenuItemCheckBox |
            Role::MenuItemRadio |
            Role::RadioButton |
            Role::Row |
            Role::RowHeader |
            Role::Switch |
            Role::Tab |
            Role::Tooltip |
            Role::TreeItem
    )
}

/// The child element that names this kind of element.
fn naming_child(tag: &str) -> Option<&'static str> {
    Some(match tag {
        "fieldset" => "legend",
        "figure" => "figcaption",
        "table" => "caption",
        "svg" => "title",
        _ => return None,
    })
}

fn one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

impl AccessibilityNode {
    /// <https://w3c.github.io/accname/#dfn-accessible-name>
    pub(super) fn compute_name(&self) -> Option<String> {
        if self.is_text() {
            return None;
        }
        if let Some(name) = self.names().from_author() {
            return Some(one_line(name));
        }
        if let Some(name) = self.name_from_child() {
            return Some(name);
        }
        let from_contents = takes_name_from_contents(self.role()).then(|| {
            let mut text = String::new();
            self.push_text_of_children(&mut text, None);
            one_line(&text)
        });
        from_contents
            .clone()
            .filter(|text| !text.is_empty())
            .or_else(|| self.names().fallback.as_deref().map(one_line))
            .or(from_contents)
    }

    fn name_from_child(&self) -> Option<String> {
        let tag = naming_child(self.html_tag()?)?;
        let child = self
            .children()
            .find(|child| {
                let child = child.borrow();
                child.html_tag() == Some(tag) && !child.is_hidden()
            })?
            .borrow();
        let mut text = String::new();
        child.push_text_of_children(&mut text, None);
        let text = one_line(&text);
        (!text.is_empty()).then_some(text)
    }

    /// What this element says where another one refers to it, without the part for the element
    /// `skip`.
    pub(super) fn text_for_reference(&self, skip: Option<NodeId>) -> String {
        if self.is_text() {
            return self.value().map(one_line).unwrap_or_default();
        }
        if let Some(name) = self
            .names()
            .aria_label
            .as_deref()
            .or(self.names().alt.as_deref())
        {
            return one_line(name);
        }
        let mut text = String::new();
        self.push_text_of_children(&mut text, skip);
        let text = one_line(&text);
        if text.is_empty() {
            return self
                .name_from_child()
                .or_else(|| self.names().fallback.clone())
                .unwrap_or_default();
        }
        text
    }

    /// The text that a form control shows, without the white space between its parts.
    pub(super) fn text_in_control(&self) -> String {
        let mut value = String::new();
        for child in self.children() {
            let child = child.borrow();
            if child.is_hidden() {
                continue;
            }
            if child.is_text() {
                value.push_str(child.value().unwrap_or_default());
            } else {
                value.push_str(&child.text_in_control());
            }
        }
        value
    }

    pub(super) fn push_text_of_children(&self, text: &mut String, skip: Option<NodeId>) {
        for child in self.children() {
            let child = child.borrow();
            if child.is_hidden() || skip == Some(child.id()) {
                continue;
            }
            if child.is_text() {
                text.push_str(child.value().unwrap_or_default());
                continue;
            }
            if let Some(name) = child.names().from_author() {
                text.push(' ');
                text.push_str(name);
                text.push(' ');
                continue;
            }
            let apart = child.is_apart();
            if apart {
                text.push(' ');
            }
            child.push_text_of_children(text, skip);
            if apart {
                text.push(' ');
            }
        }
    }
}

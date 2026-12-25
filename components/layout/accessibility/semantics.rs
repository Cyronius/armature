/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! The roles, states and name attributes that an element gives its accessibility node.

use accesskit::{Action, AriaCurrent, HasPopup, Invalid, Live, Node, Orientation, Role, Toggled};
use layout_api::{ARIA_ROLE_TO_ACCESSKIT_ROLE, LayoutElement, LayoutNode, LayoutNodeType};
use script::layout_dom::{ServoLayoutElement, ServoLayoutNode};
use style::Atom;
use style::selector_parser::PseudoElement;
use stylo_dom::ElementState;
use web_atoms::{local_name, ns};

/// The attributes of an element that have no namespace.
pub(super) struct Attributes<'dom>(Vec<(&'dom str, &'dom str)>);

impl<'dom> Attributes<'dom> {
    pub(super) fn new(element: &ServoLayoutElement<'dom>) -> Self {
        Self(
            element
                .plain_attributes()
                .map(|(name, value)| (&**name, &**value))
                .collect(),
        )
    }

    pub(super) fn get(&self, name: &str) -> Option<&'dom str> {
        self.0
            .iter()
            .find(|(attribute, _)| *attribute == name)
            .map(|(_, value)| *value)
    }

    pub(super) fn has(&self, name: &str) -> bool {
        self.get(name).is_some()
    }

    fn is_true(&self, name: &str) -> bool {
        self.get(name)
            .is_some_and(|value| value.eq_ignore_ascii_case("true"))
    }

    fn bool(&self, name: &str) -> Option<bool> {
        match self.get(name)?.to_ascii_lowercase().as_str() {
            "true" => Some(true),
            "false" => Some(false),
            _ => None,
        }
    }

    fn number(&self, name: &str) -> Option<f64> {
        let number: f64 = self.get(name)?.trim().parse().ok()?;
        number.is_finite().then_some(number)
    }

    /// The text of an attribute that names or describes the element, if there is any.
    pub(super) fn text(&self, name: &str) -> Option<String> {
        let text = self.get(name)?.trim();
        (!text.is_empty()).then(|| text.to_owned())
    }
}

/// <https://html.spec.whatwg.org/multipage/#category-label>
pub(super) fn is_labelable(element: &ServoLayoutElement<'_>) -> bool {
    match element.local_name().as_ref() {
        "button" | "meter" | "output" | "progress" | "select" | "textarea" => true,
        "input" => !input_type(&Attributes::new(element)).eq_ignore_ascii_case("hidden"),
        _ => false,
    }
}

fn input_type<'dom>(attributes: &Attributes<'dom>) -> &'dom str {
    attributes.get("type").unwrap_or("text")
}

#[expect(unsafe_code)]
fn flat_tree_ancestors<'dom>(
    node: &ServoLayoutNode<'dom>,
) -> impl Iterator<Item = ServoLayoutElement<'dom>> {
    // SAFETY: Only the names and attributes of the ancestors are read.
    std::iter::successors(
        unsafe { node.dangerous_flat_tree_parent() },
        |node| unsafe { node.dangerous_flat_tree_parent() },
    )
    .filter_map(|node| node.as_element())
}

/// Whether this text is what a form control shows, which the control itself reports as its value.
fn is_text_of_control(dom_node: &ServoLayoutNode<'_>) -> bool {
    flat_tree_ancestors(dom_node)
        .take(5)
        .take_while(|element| !is_placeholder(element))
        .any(|element| match element.local_name().as_ref() {
            "textarea" | "select" => true,
            "input" => !matches!(
                input_type(&Attributes::new(&element))
                    .to_ascii_lowercase()
                    .as_str(),
                "button" | "file" | "reset" | "submit"
            ),
            _ => false,
        })
}

/// Whether this is the container that a text field shows its `placeholder` in.
pub(super) fn is_placeholder(element: &ServoLayoutElement<'_>) -> bool {
    element.implemented_pseudo_element() == Some(PseudoElement::Placeholder)
}

/// <https://w3c.github.io/html-aam/#html-element-role-mappings>
fn implicit_role(element: &ServoLayoutElement<'_>, attributes: &Attributes<'_>) -> Role {
    let has_aria_name = has_aria_name(element, attributes);
    let has_name = has_aria_name || attributes.text("title").is_some();
    // The parts of a list or a table that is only there for its look have no role either.
    let is_part_of_plain = |owners: &[&str]| {
        flat_tree_ancestors(&element.as_node())
            .find(|ancestor| owners.contains(&ancestor.local_name().as_ref()))
            .is_some_and(|owner| {
                Attributes::new(&owner)
                    .get("role")
                    .is_some_and(|role| matches!(role.trim(), "none" | "presentation"))
            })
    };
    let in_section = || {
        flat_tree_ancestors(&element.as_node()).any(|ancestor| {
            matches!(
                ancestor.local_name().as_ref(),
                "article" | "aside" | "main" | "nav" | "section"
            )
        })
    };
    match element.local_name().to_ascii_lowercase().as_ref() {
        "a" | "area" if attributes.has("href") => Role::Link,
        "a" if element
            .attribute(&ns!(xlink), &local_name!("href"))
            .is_some() =>
        {
            Role::Link
        },
        "article" => Role::Article,
        "aside" => Role::Complementary,
        "audio" if attributes.has("controls") => Role::Audio,
        "blockquote" => Role::Blockquote,
        "body" => Role::RootWebArea,
        "button" => Role::Button,
        "canvas" => Role::Canvas,
        "code" => Role::Code,
        "datalist" => Role::ListBox,
        "dd" => Role::Definition,
        "del" | "s" => Role::ContentDeletion,
        "details" => Role::Details,
        "dfn" | "dt" => Role::Term,
        "dialog" => Role::Dialog,
        "em" => Role::Emphasis,
        "fieldset" | "optgroup" | "address" | "hgroup" => Role::Group,
        "figure" => Role::Figure,
        "footer" if in_section() => Role::SectionFooter,
        "footer" => Role::ContentInfo,
        "form" => Role::Form,
        "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => Role::Heading,
        "header" if in_section() => Role::SectionHeader,
        "header" => Role::Banner,
        "hr" => Role::Splitter,
        "iframe" => Role::Iframe,
        "img" if attributes.text("alt").is_some() || has_aria_name => Role::Image,
        // An empty `alt` says that the image is only for the look.
        "img" if attributes.has("alt") => Role::GenericContainer,
        "img"
            if has_name ||
                attributes.text("src").is_some() ||
                attributes.text("srcset").is_some() =>
        {
            Role::Image
        },
        "input" => input_role(attributes),
        "ins" => Role::ContentInsertion,
        "legend" => Role::Legend,
        "li" if is_part_of_plain(&["ul", "ol", "menu"]) => Role::GenericContainer,
        "li" if flat_tree_ancestors(&element.as_node())
            .take(3)
            .any(|parent| matches!(parent.local_name().as_ref(), "ul" | "ol" | "menu")) =>
        {
            Role::ListItem
        },
        "main" => Role::Main,
        "mark" => Role::Mark,
        "math" => Role::Math,
        "meter" => Role::Meter,
        "nav" => Role::Navigation,
        "ol" | "ul" | "menu" => Role::List,
        "option" => Role::ListBoxOption,
        "output" => Role::Status,
        "p" => Role::Paragraph,
        "progress" => Role::ProgressIndicator,
        "search" => Role::Search,
        "section" if has_name => Role::Region,
        "select" if is_list_box(attributes) => Role::ListBox,
        "select" => Role::ComboBox,
        "strong" => Role::Strong,
        "summary" if is_first_summary(element) => Role::DisclosureTriangle,
        "svg" => Role::Image,
        "table" => Role::Table,
        "caption" | "tbody" | "td" | "tfoot" | "th" | "thead" | "tr"
            if is_part_of_plain(&["table"]) =>
        {
            Role::GenericContainer
        },
        "caption" => Role::Caption,
        "tbody" | "tfoot" | "thead" => Role::RowGroup,
        "td" => Role::Cell,
        "textarea" => Role::MultilineTextInput,
        "th" if matches!(attributes.get("scope"), Some("row" | "rowgroup")) => Role::RowHeader,
        "th" => Role::ColumnHeader,
        "time" => Role::Time,
        "tr" => Role::Row,
        "video" => Role::Video,
        _ if is_editable(attributes) => Role::MultilineTextInput,
        _ => Role::GenericContainer,
    }
}

/// Whether ARIA attributes name this element. A list of ids counts if one of them exists.
fn has_aria_name(element: &ServoLayoutElement<'_>, attributes: &Attributes<'_>) -> bool {
    attributes.text("aria-label").is_some() ||
        attributes.get("aria-labelledby").is_some_and(|ids| {
            ids.split_ascii_whitespace()
                .any(|id| element.element_with_id(id).is_some())
        })
}

/// Whether this `<summary>` opens and closes its parent.
fn is_first_summary(element: &ServoLayoutElement<'_>) -> bool {
    let node = element.as_node();
    flat_tree_ancestors(&node)
        .find(|ancestor| &**ancestor.local_name() != "slot")
        .filter(|parent| &**parent.local_name() == "details")
        .is_some_and(|details| {
            details
                .as_node()
                .dom_children()
                .find(|child| {
                    child
                        .as_element()
                        .is_some_and(|child| &**child.local_name() == "summary")
                })
                .is_some_and(|first| first.opaque() == node.opaque())
        })
}

fn is_list_box(attributes: &Attributes<'_>) -> bool {
    attributes.has("multiple") || attributes.number("size").is_some_and(|size| size > 1.)
}

fn is_editable(attributes: &Attributes<'_>) -> bool {
    attributes
        .get("contenteditable")
        .is_some_and(|value| !value.eq_ignore_ascii_case("false"))
}

fn input_role(attributes: &Attributes<'_>) -> Role {
    let list = attributes.has("list");
    match input_type(attributes).to_ascii_lowercase().as_str() {
        "button" | "file" | "image" | "reset" | "submit" => Role::Button,
        "checkbox" => Role::CheckBox,
        "color" => Role::ColorWell,
        "date" => Role::DateInput,
        "datetime-local" => Role::DateTimeInput,
        "hidden" => Role::GenericContainer,
        "month" => Role::MonthInput,
        "number" => Role::NumberInput,
        "password" => Role::PasswordInput,
        "radio" => Role::RadioButton,
        "range" => Role::Slider,
        "time" => Role::TimeInput,
        "week" => Role::WeekInput,
        _ if list => Role::EditableComboBox,
        "email" => Role::EmailInput,
        "search" => Role::SearchInput,
        "tel" => Role::PhoneNumberInput,
        "url" => Role::UrlInput,
        _ => Role::TextInput,
    }
}

/// <https://w3c.github.io/aria/#host_general_role>
fn explicit_role(
    element: &ServoLayoutElement<'_>,
    attributes: &Attributes<'_>,
    implicit: Role,
) -> Option<Role> {
    let role = attributes
        .get("role")?
        .split_ascii_whitespace()
        .find_map(|name| ARIA_ROLE_TO_ACCESSKIT_ROLE.get(&Atom::from(name.to_ascii_lowercase())))
        .copied()?;
    match role {
        // <https://w3c.github.io/aria/#conflict_resolution_presentation_none>
        Role::GenericContainer
            if is_focusable(element, attributes) || has_aria_name(element, attributes) =>
        {
            None
        },
        Role::Form | Role::Region
            if !has_aria_name(element, attributes) && attributes.text("title").is_none() =>
        {
            None
        },
        Role::ComboBox if &**element.local_name() == "input" => Some(Role::EditableComboBox),
        Role::TextInput if attributes.is_true("aria-multiline") => Some(Role::MultilineTextInput),
        // The more exact native role tells what to type, or that the text is secret.
        Role::TextInput if &**element.local_name() == "input" => match implicit {
            Role::EmailInput | Role::PasswordInput | Role::PhoneNumberInput | Role::UrlInput => {
                Some(implicit)
            },
            _ => Some(Role::TextInput),
        },
        role => Some(role),
    }
}

pub(super) fn role_from_dom_node(dom_node: &ServoLayoutNode<'_>) -> Role {
    if dom_node.type_id() == Some(LayoutNodeType::Text) {
        // White space separates words in a name, but it is nothing to stop at.
        return if dom_node.text_content().trim().is_empty() || is_text_of_control(dom_node) {
            Role::TextRun
        } else {
            Role::Label
        };
    }
    let Some(element) = dom_node.as_element() else {
        return Role::GenericContainer;
    };
    let attributes = Attributes::new(&element);
    let implicit = implicit_role(&element, &attributes);
    let explicit = explicit_role(&element, &attributes, implicit);

    // <https://w3c.github.io/html-aam/#att-popover>
    // A popover with an otherwise generic role has a minimum role of group.
    let is_shown_popover = dom_node.as_html_element().is_some() &&
        attributes.has("popover") &&
        element.style_data().is_some_and(|_| {
            !element
                .element_data()
                .styles
                .primary()
                .get_display()
                .is_none()
        });
    if is_shown_popover &&
        implicit == Role::GenericContainer &&
        matches!(
            explicit,
            None | Some(Role::GenericContainer | Role::Section)
        )
    {
        return Role::Group;
    }
    explicit.unwrap_or(implicit)
}

fn is_focusable(element: &ServoLayoutElement<'_>, attributes: &Attributes<'_>) -> bool {
    if element.state().contains(ElementState::DISABLED) {
        return false;
    }
    let native = match element.local_name().as_ref() {
        "a" | "area" => attributes.has("href"),
        "button" | "select" | "summary" | "textarea" => true,
        "input" => !input_type(attributes).eq_ignore_ascii_case("hidden"),
        _ => is_editable(attributes),
    };
    native || attributes.number("tabindex").is_some()
}

fn is_clickable(role: Role) -> bool {
    matches!(
        role,
        Role::Button |
            Role::CheckBox |
            Role::ColorWell |
            Role::ComboBox |
            Role::DisclosureTriangle |
            Role::Link |
            Role::ListBoxOption |
            Role::MenuItem |
            Role::MenuItemCheckBox |
            Role::MenuItemRadio |
            Role::RadioButton |
            Role::Switch |
            Role::Tab |
            Role::TreeItem
    )
}

/// Whether the element is inert or its author hides it from assistive technology.
pub(super) fn is_hidden_by_attribute(attributes: &Attributes<'_>) -> bool {
    attributes.is_true("aria-hidden") || attributes.has("inert")
}

macro_rules! set_flag {
    ($node:ident, $value:expr, $set:ident, $clear:ident) => {
        if $value {
            $node.$set();
        } else {
            $node.$clear();
        }
    };
}

macro_rules! set_option {
    ($node:ident, $value:expr, $set:ident, $clear:ident) => {
        match $value {
            Some(value) => $node.$set(value),
            None => $node.$clear(),
        }
    };
}

/// Set the states and properties of `node`, whose role is already up to date.
pub(super) fn set_states(
    node: &mut Node,
    element: &ServoLayoutElement<'_>,
    attributes: &Attributes<'_>,
) {
    let role = node.role();
    let state = element.state();
    let tag = element.local_name().as_ref();
    let is_control = matches!(tag, "input" | "select" | "textarea");

    let disabled = state.contains(ElementState::DISABLED) || attributes.is_true("aria-disabled");
    set_flag!(node, disabled, set_disabled, clear_disabled);
    let required = state.contains(ElementState::REQUIRED) || attributes.is_true("aria-required");
    set_flag!(node, required, set_required, clear_required);
    let read_only = attributes.is_true("aria-readonly") ||
        (matches!(tag, "input" | "textarea") && attributes.has("readonly"));
    set_flag!(node, read_only, set_read_only, clear_read_only);
    let multiple = attributes.is_true("aria-multiselectable") ||
        (tag == "select" && attributes.has("multiple"));
    set_flag!(node, multiple, set_multiselectable, clear_multiselectable);
    set_flag!(node, attributes.is_true("aria-busy"), set_busy, clear_busy);
    let modal = attributes.is_true("aria-modal") || state.contains(ElementState::MODAL);
    set_flag!(node, modal, set_modal, clear_modal);

    let toggled = |value: Option<&str>| match value {
        Some(value) if value.eq_ignore_ascii_case("true") => Toggled::True,
        Some(value) if value.eq_ignore_ascii_case("mixed") => Toggled::Mixed,
        _ => Toggled::False,
    };
    let checkable = matches!(
        role,
        Role::CheckBox |
            Role::MenuItemCheckBox |
            Role::MenuItemRadio |
            Role::RadioButton |
            Role::Switch
    );
    let checked = if tag == "input" && checkable {
        Some(
            if state.contains(ElementState::INDETERMINATE) && role == Role::CheckBox {
                Toggled::Mixed
            } else if state.contains(ElementState::CHECKED) {
                Toggled::True
            } else {
                Toggled::False
            },
        )
    } else if checkable {
        Some(toggled(attributes.get("aria-checked")))
    } else if role == Role::Button {
        attributes
            .get("aria-pressed")
            .filter(|value| !matches!(*value, "" | "undefined"))
            .map(|value| toggled(Some(value)))
    } else {
        None
    };
    set_option!(node, checked, set_toggled, clear_toggled);

    let selected = attributes
        .bool("aria-selected")
        .or_else(|| (tag == "option").then(|| state.contains(ElementState::CHECKED)));
    set_option!(node, selected, set_selected, clear_selected);

    let expanded = attributes.bool("aria-expanded").or_else(|| {
        if tag != "summary" {
            return None;
        }
        let details = flat_tree_ancestors(&element.as_node())
            .take(3)
            .find(|ancestor| &**ancestor.local_name() == "details")?;
        Some(Attributes::new(&details).has("open"))
    });
    set_option!(node, expanded, set_expanded, clear_expanded);

    let popup = match attributes.get("aria-haspopup") {
        Some("true" | "menu") => Some(HasPopup::Menu),
        Some("listbox") => Some(HasPopup::Listbox),
        Some("tree") => Some(HasPopup::Tree),
        Some("grid") => Some(HasPopup::Grid),
        Some("dialog") => Some(HasPopup::Dialog),
        _ if role == Role::ComboBox => Some(HasPopup::Listbox),
        _ => None,
    };
    set_option!(node, popup, set_has_popup, clear_has_popup);

    let invalid = match attributes.get("aria-invalid") {
        None | Some("" | "false") => None,
        Some("grammar") => Some(Invalid::Grammar),
        Some("spelling") => Some(Invalid::Spelling),
        Some(_) => Some(Invalid::True),
    };
    set_option!(node, invalid, set_invalid, clear_invalid);

    let current = match attributes.get("aria-current") {
        None | Some("" | "false") => None,
        Some("page") => Some(AriaCurrent::Page),
        Some("step") => Some(AriaCurrent::Step),
        Some("location") => Some(AriaCurrent::Location),
        Some("date") => Some(AriaCurrent::Date),
        Some("time") => Some(AriaCurrent::Time),
        Some(_) => Some(AriaCurrent::True),
    };
    set_option!(node, current, set_aria_current, clear_aria_current);

    let live = match attributes.get("aria-live") {
        Some("assertive") => Some(Live::Assertive),
        Some("polite") => Some(Live::Polite),
        Some("off") => Some(Live::Off),
        _ => match role {
            Role::Alert => Some(Live::Assertive),
            Role::Log | Role::Status => Some(Live::Polite),
            _ => None,
        },
    };
    set_option!(node, live, set_live, clear_live);
    let atomic = attributes
        .bool("aria-atomic")
        .unwrap_or(matches!(role, Role::Alert | Role::Status));
    set_flag!(node, atomic, set_live_atomic, clear_live_atomic);

    let orientation = match attributes.get("aria-orientation") {
        Some("horizontal") => Some(Orientation::Horizontal),
        Some("vertical") => Some(Orientation::Vertical),
        _ => match role {
            Role::MenuBar | Role::Slider | Role::TabList | Role::Toolbar => {
                Some(Orientation::Horizontal)
            },
            Role::ListBox | Role::Menu | Role::ScrollBar | Role::Tree => {
                Some(Orientation::Vertical)
            },
            _ => None,
        },
    };
    set_option!(node, orientation, set_orientation, clear_orientation);

    let whole = |name: &str| {
        attributes
            .number(name)
            .filter(|number| *number >= 1.)
            .map(|number| number as usize)
    };
    let level = whole("aria-level").or_else(|| {
        (role == Role::Heading).then(|| match tag.as_bytes() {
            [b'h' | b'H', digit @ b'1'..=b'6'] => usize::from(digit - b'0'),
            _ => 2,
        })
    });
    set_option!(node, level, set_level, clear_level);
    set_option!(
        node,
        whole("aria-posinset"),
        set_position_in_set,
        clear_position_in_set
    );
    set_option!(
        node,
        whole("aria-setsize"),
        set_size_of_set,
        clear_size_of_set
    );
    let is_cell = matches!(
        role,
        Role::Cell | Role::GridCell | Role::ColumnHeader | Role::RowHeader
    );
    let span = |aria: &str, native: &str| is_cell.then(|| whole(aria).or(whole(native))).flatten();
    set_option!(
        node,
        span("aria-rowspan", "rowspan"),
        set_row_span,
        clear_row_span
    );
    set_option!(
        node,
        span("aria-colspan", "colspan"),
        set_column_span,
        clear_column_span
    );

    let [value, min, max, step] = range(role, tag, element, attributes);
    set_option!(node, value, set_numeric_value, clear_numeric_value);
    set_option!(node, min, set_min_numeric_value, clear_min_numeric_value);
    set_option!(node, max, set_max_numeric_value, clear_max_numeric_value);
    set_option!(node, step, set_numeric_value_step, clear_numeric_value_step);
    if !is_control || role == Role::Slider {
        set_option!(
            node,
            attributes.text("aria-valuetext"),
            set_value,
            clear_value
        );
    }

    let placeholder = attributes
        .text("aria-placeholder")
        .or_else(|| is_control.then(|| attributes.text("placeholder")).flatten());
    set_option!(node, placeholder, set_placeholder, clear_placeholder);
    let shortcut = attributes.text("aria-keyshortcuts");
    set_option!(
        node,
        shortcut,
        set_keyboard_shortcut,
        clear_keyboard_shortcut
    );
    let role_description = attributes.text("aria-roledescription");
    set_option!(
        node,
        role_description,
        set_role_description,
        clear_role_description
    );

    for (action, has) in [
        (Action::Focus, is_focusable(element, attributes)),
        (Action::Click, is_clickable(role) && !disabled),
        (Action::ScrollIntoView, role != Role::GenericContainer),
    ] {
        if has {
            node.add_action(action);
        } else {
            node.remove_action(action);
        }
    }
}

/// The value, the limits and the step of a control that has a number.
fn range(
    role: Role,
    tag: &str,
    element: &ServoLayoutElement<'_>,
    attributes: &Attributes<'_>,
) -> [Option<f64>; 4] {
    let native = |name: &str| attributes.number(name);
    let [value, min, max, step] = match (tag, role) {
        ("progress", _) => [native("value"), Some(0.), native("max").or(Some(1.)), None],
        ("meter", _) => [
            native("value").or(Some(0.)),
            native("min").or(Some(0.)),
            native("max").or(Some(1.)),
            None,
        ],
        ("input", Role::Slider) => [
            element.range_value(),
            native("min").or(Some(0.)),
            native("max").or(Some(100.)),
            native("step").or(Some(1.)),
        ],
        ("input", Role::NumberInput) => [None, native("min"), native("max"), native("step")],
        (_, Role::Meter | Role::ProgressIndicator | Role::ScrollBar | Role::Slider) => {
            [None, Some(0.), Some(100.), None]
        },
        (_, Role::SpinButton | Role::Splitter) => [None; 4],
        _ => return [None; 4],
    };
    [
        attributes.number("aria-valuenow").or(value),
        attributes.number("aria-valuemin").or(min),
        attributes.number("aria-valuemax").or(max),
        step,
    ]
}

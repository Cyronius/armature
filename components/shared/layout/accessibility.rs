/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use std::sync::LazyLock;

use accesskit::Role;
use bitflags::bitflags;
use rustc_hash::FxHashMap;
use style::Atom;

bitflags! {
    #[derive(Clone, Copy, Default, Debug, Eq, PartialEq)]
    pub struct AccessibilityDamage: u16 {
        /// The properties of this node (other than children) have changed.
        const Node = 0b0001;
        /// Children have been added to or removed from this node.
        const Children = 0b0010;
        /// This node and its descendants have bounds damage from layout.
        const Layout = 0b0100;

        /// All properties of this node need to be recomputed.
        const Rebuild = 0b0111;
    }
}
malloc_size_of::malloc_size_of_is_0!(AccessibilityDamage);

/// A map from ARIA role name to the corresponding [`Role`] in AccessKit.
pub static ARIA_ROLE_TO_ACCESSKIT_ROLE: LazyLock<FxHashMap<Atom, Role>> = LazyLock::new(|| {
    [
        (Atom::from("alert"), Role::Alert),
        (Atom::from("alertdialog"), Role::AlertDialog),
        (Atom::from("application"), Role::Application),
        (Atom::from("article"), Role::Article),
        (Atom::from("banner"), Role::Banner),
        (Atom::from("blockquote"), Role::Blockquote),
        (Atom::from("button"), Role::Button),
        (Atom::from("caption"), Role::Caption),
        (Atom::from("cell"), Role::Cell),
        (Atom::from("checkbox"), Role::CheckBox),
        (Atom::from("code"), Role::Code),
        (Atom::from("columnheader"), Role::ColumnHeader),
        (Atom::from("combobox"), Role::ComboBox),
        (Atom::from("complementary"), Role::Complementary),
        (Atom::from("contentinfo"), Role::ContentInfo),
        (Atom::from("definition"), Role::Definition),
        (Atom::from("deletion"), Role::ContentDeletion),
        (Atom::from("dialog"), Role::Dialog),
        (Atom::from("directory"), Role::Unknown),
        (Atom::from("document"), Role::Document),
        (Atom::from("emphasis"), Role::Emphasis),
        (Atom::from("feed"), Role::Feed),
        (Atom::from("figure"), Role::Figure),
        (Atom::from("form"), Role::Form),
        (Atom::from("generic"), Role::Section),
        (Atom::from("graphics-document"), Role::GraphicsDocument),
        (Atom::from("graphics-object"), Role::GraphicsObject),
        (Atom::from("graphics-symbol"), Role::GraphicsSymbol),
        (Atom::from("grid"), Role::Grid),
        (Atom::from("gridcell"), Role::GridCell),
        (Atom::from("group"), Role::Group),
        (Atom::from("heading"), Role::Heading),
        (Atom::from("image"), Role::Image),
        (Atom::from("img"), Role::Image),
        (Atom::from("insertion"), Role::ContentInsertion),
        (Atom::from("link"), Role::Link),
        (Atom::from("list"), Role::List),
        (Atom::from("listbox"), Role::ListBox),
        (Atom::from("listitem"), Role::ListItem),
        (Atom::from("log"), Role::Log),
        (Atom::from("main"), Role::Main),
        (Atom::from("mark"), Role::Mark),
        (Atom::from("marquee"), Role::Marquee),
        (Atom::from("math"), Role::Math),
        (Atom::from("menu"), Role::Menu),
        (Atom::from("menubar"), Role::MenuBar),
        (Atom::from("menuitem"), Role::MenuItem),
        (Atom::from("menuitemcheckbox"), Role::MenuItemCheckBox),
        (Atom::from("menuitemradio"), Role::MenuItemRadio),
        (Atom::from("meter"), Role::Meter),
        (Atom::from("navigation"), Role::Navigation),
        (Atom::from("none"), Role::GenericContainer),
        (Atom::from("note"), Role::Note),
        (Atom::from("option"), Role::ListBoxOption),
        (Atom::from("paragraph"), Role::Paragraph),
        (Atom::from("presentation"), Role::GenericContainer),
        (Atom::from("progressbar"), Role::ProgressIndicator),
        (Atom::from("radio"), Role::RadioButton),
        (Atom::from("radiogroup"), Role::RadioGroup),
        (Atom::from("region"), Role::Region),
        (Atom::from("row"), Role::Row),
        (Atom::from("rowgroup"), Role::RowGroup),
        (Atom::from("rowheader"), Role::RowHeader),
        (Atom::from("scrollbar"), Role::ScrollBar),
        (Atom::from("search"), Role::Search),
        (Atom::from("searchbox"), Role::SearchInput),
        (Atom::from("sectionfooter"), Role::SectionFooter),
        (Atom::from("sectionheader"), Role::SectionHeader),
        (Atom::from("separator"), Role::Splitter),
        (Atom::from("slider"), Role::Slider),
        (Atom::from("spinbutton"), Role::SpinButton),
        (Atom::from("status"), Role::Status),
        (Atom::from("strong"), Role::Strong),
        (Atom::from("suggestion"), Role::Suggestion),
        (Atom::from("switch"), Role::Switch),
        (Atom::from("tab"), Role::Tab),
        (Atom::from("table"), Role::Table),
        (Atom::from("tablist"), Role::TabList),
        (Atom::from("tabpanel"), Role::TabPanel),
        (Atom::from("term"), Role::Term),
        (Atom::from("textbox"), Role::TextInput),
        (Atom::from("time"), Role::Time),
        (Atom::from("timer"), Role::Timer),
        (Atom::from("toolbar"), Role::Toolbar),
        (Atom::from("tooltip"), Role::Tooltip),
        (Atom::from("tree"), Role::Tree),
        (Atom::from("treegrid"), Role::TreeGrid),
        (Atom::from("treeitem"), Role::TreeItem),
        // AccessKit has no roles for subscript and superscript.
    ]
    .into_iter()
    .collect()
});

/// The inverse of the map above, i.e. a map from supported AccessKit role to the corresponding ARIA
/// role.
///
/// This is created by inverting the map above to ensure consistency, then for roles where multiple
/// ARIA roles map to the same AccessKit role an explicit entry is added.
pub static ACCESSKIT_ROLE_TO_ARIA_ROLE: LazyLock<FxHashMap<Role, Atom>> = LazyLock::new(|| {
    let mut accesskit_to_aria: FxHashMap<Role, Atom> = ARIA_ROLE_TO_ACCESSKIT_ROLE
        .iter()
        .map(|(aria_role, accesskit_role)| (*accesskit_role, aria_role.clone()))
        .collect();
    // Note: AccessKit doesn't expose nodes with the `GenericContainer` role by default, so it acts
    // more like ARIA's `none`/`presentation` role.
    accesskit_to_aria.insert(Role::GenericContainer, Atom::from("none"));
    accesskit_to_aria.insert(Role::Image, Atom::from("image"));
    accesskit_to_aria.insert(Role::Details, Atom::from("group"));
    accesskit_to_aria.insert(Role::EditableComboBox, Atom::from("combobox"));
    for role in [
        Role::EmailInput,
        Role::MultilineTextInput,
        Role::PhoneNumberInput,
        Role::UrlInput,
    ] {
        accesskit_to_aria.insert(role, Atom::from("textbox"));
    }
    accesskit_to_aria.insert(Role::NumberInput, Atom::from("spinbutton"));
    accesskit_to_aria
});

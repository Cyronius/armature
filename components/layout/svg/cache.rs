/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use std::collections::HashMap;
use std::collections::hash_map::Entry;
use std::sync::Arc;

use malloc_size_of_derive::MallocSizeOf;
use servo_arc::Arc as ServoArc;
use servo_svg::document::SvgTree;
use servo_svg::element::SvgNode;
use style::dom::OpaqueNode;
use style::properties::ComputedValues;

/// Nodes of the SVG trees built in earlier reflows, so that unchanged parts are shared.
///
/// Armature: upstream's cache (servo/servo#46688) returns a cached subtree when a node's DOM
/// version and computed style are unchanged. That misses style changes of descendants, such as
/// `:hover` on a child, so here a node is reused only when its children were reused too. Sharing
/// unchanged nodes keeps the identity of the whole tree stable, which lets the image cache reuse
/// its rasters.
#[derive(Default, MallocSizeOf)]
pub(crate) struct SvgSubtreeCache {
    entries: HashMap<OpaqueNode, SvgSubtreeCacheEntry>,
    #[conditional_malloc_size_of]
    trees: HashMap<OpaqueNode, Arc<SvgTree>>,
}

#[derive(MallocSizeOf)]
struct SvgSubtreeCacheEntry {
    key: SvgNodeKey,
    #[conditional_malloc_size_of]
    node: Arc<SvgNode>,
}

/// What a built node depends on, apart from its children.
#[derive(MallocSizeOf)]
pub(crate) struct SvgNodeKey {
    pub dom_version: u64,
    #[conditional_malloc_size_of]
    pub computed_style: Option<ServoArc<ComputedValues>>,
    /// The viewport size that transforms were resolved against.
    pub viewport: (f32, f32),
}

impl SvgNodeKey {
    fn matches(&self, other: &SvgNodeKey) -> bool {
        self.dom_version == other.dom_version &&
            self.viewport == other.viewport &&
            match (&self.computed_style, &other.computed_style) {
                (None, None) => true,
                (Some(a), Some(b)) => ServoArc::ptr_eq(a, b),
                _ => false,
            }
    }
}

impl SvgSubtreeCache {
    /// The node built earlier for `node`, if it depends on the same things and has the same
    /// children.
    pub(crate) fn lookup(
        &self,
        node: OpaqueNode,
        key: &SvgNodeKey,
        children: &[Arc<SvgNode>],
    ) -> Option<Arc<SvgNode>> {
        let entry = self.entries.get(&node)?;
        (entry.key.matches(key) && same_children(&entry.node.children, children))
            .then(|| entry.node.clone())
    }

    pub(crate) fn share_node(
        &mut self,
        node: OpaqueNode,
        key: SvgNodeKey,
        built: SvgNode,
    ) -> Arc<SvgNode> {
        match self.entries.entry(node) {
            Entry::Occupied(mut entry) => {
                let previous = entry.get_mut();
                previous.key = key;
                // An animation or restyle can change the computed style without changing the
                // SVG drawing. Keep the raster usable across those restyles.
                if !same_node(&previous.node, &built) {
                    previous.node = Arc::new(built);
                }
                previous.node.clone()
            },
            Entry::Vacant(entry) => entry
                .insert(SvgSubtreeCacheEntry {
                    key,
                    node: Arc::new(built),
                })
                .node
                .clone(),
        }
    }

    /// Return the tree built earlier for the outer `<svg>` `node` if it equals `tree`, so that
    /// an unchanged tree keeps its identity. Otherwise remember `tree`.
    pub(crate) fn share_tree(&mut self, node: OpaqueNode, tree: SvgTree) -> Arc<SvgTree> {
        if let Some(previous) = self.trees.get(&node) &&
            previous.viewport == tree.viewport &&
            previous.gradients == tree.gradients &&
            same_node(&previous.root, &tree.root)
        {
            return previous.clone();
        }
        let tree = Arc::new(tree);
        self.trees.insert(node, tree.clone());
        tree
    }
}

fn same_node(a: &SvgNode, b: &SvgNode) -> bool {
    same_children(&a.children, &b.children) &&
        a.id == b.id &&
        a.tag == b.tag &&
        a.style == b.style &&
        a.transforms == b.transforms &&
        a.viewport == b.viewport
}

fn same_children(a: &[Arc<SvgNode>], b: &[Arc<SvgNode>]) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(a, b)| Arc::ptr_eq(a, b))
}

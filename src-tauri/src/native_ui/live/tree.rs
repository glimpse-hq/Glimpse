//! What screen readers get: every control, and the whole transcript as text.

use super::doc::RowKind;
use super::view::{Act, Kind, View};
use crate::native_ui::a11y;
use crate::native_ui::canvas::Rect;
use accesskit::{Action, Node, NodeId, Role, Toggled, TreeId, TreeInfo, TreeUpdate};
use std::collections::HashSet;
use std::hash::{DefaultHasher, Hash, Hasher};

const ROOT: NodeId = NodeId(1);
const TRANSCRIPT: NodeId = NodeId(2);

#[derive(Clone, Default)]
pub struct Tree {
    controls: Vec<(NodeId, Node)>,
    turns: Vec<(NodeId, Node)>,
    list: Option<accesskit::Rect>,
    focus: Option<NodeId>,
    #[cfg(debug_assertions)]
    places: Vec<(String, Rect)>,
}

fn id(key: impl Hash) -> NodeId {
    let mut hasher = DefaultHasher::new();
    key.hash(&mut hasher);
    // Clear of the fixed ids.
    NodeId(hasher.finish() | 1 << 63)
}

pub fn act_of(view: &View, node: u64) -> Option<Act> {
    view.hits
        .iter()
        .find(|hit| id(&hit.act).0 == node && hit.enabled)
        .map(|hit| hit.act.clone())
}

impl Tree {
    /// `scale` is pixels per point. True when focus moved.
    pub fn set_controls(&mut self, view: &View, scale: f64) -> bool {
        self.controls.clear();
        #[cfg(debug_assertions)]
        self.places.clear();
        for hit in &view.hits {
            #[cfg(debug_assertions)]
            self.places.push((hit.label.clone(), hit.rect));
            let role = match hit.kind {
                Kind::Button => Role::Button,
                Kind::Switch => Role::Switch,
                Kind::Radio => Role::RadioButton,
                Kind::Field => Role::TextInput,
                Kind::MenuItem => Role::MenuItem,
                Kind::Hidden => continue,
            };
            let mut node = Node::new(role);
            node.set_label(hit.label.clone());
            node.set_bounds(bounds(hit.rect, scale));
            if hit.enabled {
                node.add_action(Action::Click);
            } else {
                node.set_disabled();
            }
            match hit.kind {
                Kind::Switch | Kind::Radio => {
                    node.set_toggled(Toggled::from(hit.on == Some(true)));
                }
                _ => {
                    if let Some(open) = hit.on {
                        node.set_expanded(open);
                    }
                }
            }
            if hit.kind == Kind::Field {
                node.set_value(field_text(view, &hit.act));
            }
            self.controls.push((id(&hit.act), node));
        }
        // Narrator reads this when it changes; VoiceOver is told with `a11y::announce`.
        if let Some(status) = view.status_text() {
            let mut node = Node::new(Role::Status);
            a11y::live(&mut node, false);
            node.set_label(status);
            self.controls.push((id(("status", status)), node));
        }
        let focus = view.edit.as_ref().map(|edit| &edit.act);
        let focus = focus
            .or(view.focus.as_ref())
            .filter(|act| view.hits.iter().any(|hit| hit.act == **act))
            .map(id);
        std::mem::replace(&mut self.focus, focus) != focus
    }

    /// `scale` is pixels per point.
    pub fn set_transcript(&mut self, view: &View, scale: f64) {
        let bounds = |y: f32, h: f32| {
            let list = view.list;
            bounds(Rect::new(list.x, list.y + y, list.w, h), scale)
        };
        self.list = Some(bounds(0.0, view.list.h));
        self.turns = view
            .doc
            .rows
            .iter()
            .filter_map(|row| match row.kind {
                RowKind::Turn(i) => Some((row, &view.doc.turns[i])),
                RowKind::Note(_) => None,
            })
            .map(|(row, turn)| {
                let name = (view.doc.speaker(&turn.speaker)).map_or(&turn.speaker, |s| &s.name);
                let mut node = Node::new(Role::Paragraph);
                node.set_label(format!("{name}: {}", view.doc.turn_text(turn)));
                node.set_bounds(bounds(row.y - view.scroll, row.h));
                (id(("turn", &turn.key)), node)
            })
            .collect();
    }

    pub fn update(mut self) -> TreeUpdate {
        // AccessKit panics when an id comes twice.
        let mut seen = HashSet::new();
        self.controls.retain(|(id, _)| seen.insert(*id));
        self.turns.retain(|(id, _)| seen.insert(*id));
        let mut transcript = Node::new(Role::List);
        if let Some(list) = self.list {
            transcript.set_bounds(list);
        }
        for (id, _) in &self.turns {
            transcript.push_child(*id);
        }
        let mut root = Node::new(Role::Group);
        root.push_child(TRANSCRIPT);
        for (id, _) in &self.controls {
            root.push_child(*id);
        }
        let mut nodes = vec![(ROOT, root), (TRANSCRIPT, transcript)];
        nodes.extend(self.controls);
        nodes.extend(self.turns);
        TreeUpdate {
            nodes,
            tree: Some(TreeInfo::new(ROOT)),
            tree_id: TreeId::ROOT,
            focus: self.focus.unwrap_or(ROOT),
        }
    }

    #[cfg(debug_assertions)]
    pub fn find(&self, label: &str) -> Option<(f32, f32)> {
        self.places
            .iter()
            .rev()
            .find(|(name, _)| name == label)
            .map(|(_, rect)| rect.center())
    }
}

fn field_text(view: &View, act: &Act) -> String {
    if let Some(edit) = view.edit.as_ref().filter(|edit| edit.act == *act) {
        return edit.field.text().to_string();
    }
    match act {
        Act::Note(id) => view
            .doc
            .notes
            .iter()
            .find(|note| note.id == *id)
            .and_then(|note| note.label.clone())
            .unwrap_or_default(),
        _ => String::new(),
    }
}

fn bounds(rect: Rect, scale: f64) -> accesskit::Rect {
    accesskit::Rect::new(
        f64::from(rect.x) * scale,
        f64::from(rect.y) * scale,
        f64::from(rect.right()) * scale,
        f64::from(rect.bottom()) * scale,
    )
}

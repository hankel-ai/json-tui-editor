use anyhow::Result;
use serde_json::Value;
use std::collections::HashMap;

#[derive(Debug, Clone)]
pub struct JsonNode {
    pub id: usize,
    pub key: Option<String>,
    pub value: Value,
    pub depth: usize,
    pub expanded: bool,
    pub children: Vec<usize>,
    pub parent: Option<usize>,
}

impl JsonNode {
    pub fn new(id: usize, key: Option<String>, value: Value, depth: usize, parent: Option<usize>) -> Self {
        let children = extract_children(&value, depth + 1, id);
        Self {
            id,
            key,
            value,
            depth,
            expanded: depth == 0, // Root is expanded by default
            children,
            parent,
        }
    }

    pub fn get_display_name(&self) -> String {
        match &self.key {
            Some(k) => format!("{}: {}", k, self.get_value_preview()),
            None => self.get_value_preview(),
        }
    }

    fn get_value_preview(&self) -> String {
        match &self.value {
            Value::Null => "null".to_string(),
            Value::Bool(b) => b.to_string(),
            Value::Number(n) => n.to_string(),
            Value::String(s) => format!("\"{}\"", s),
            Value::Array(arr) => {
                if arr.is_empty() {
                    "[]".to_string()
                } else {
                    format!("[{} items]", arr.len())
                }
            }
            Value::Object(obj) => {
                if obj.is_empty() {
                    "{}".to_string()
                } else {
                    format!("{{ {}}} {}", obj.len(), "items")
                }
            }
        }
    }

    pub fn get_value_string(&self) -> String {
        match &self.value {
            Value::Null => "null".to_string(),
            Value::Bool(b) => b.to_string(),
            Value::Number(n) => n.to_string(),
            Value::String(s) => s.clone(),
            Value::Array(_) | Value::Object(_) => {
                serde_json::to_string_pretty(&self.value).unwrap_or_default()
            }
        }
    }

    pub fn can_edit_value(&self) -> bool {
        !matches!(&self.value, Value::Array(_) | Value::Object(_))
    }

    pub fn has_children(&self) -> bool {
        !self.children.is_empty()
    }

    pub fn is_expanded(&self) -> bool {
        self.expanded
    }
}

#[derive(Debug)]
pub struct JsonTree {
    nodes: HashMap<usize, JsonNode>,
    root_id: usize,
    selected_id: usize,
    visible_ids: Vec<usize>,
    next_id: usize,
    modified: bool,
}

impl JsonTree {
    pub fn new(root_value: Value) -> Self {
        let mut nodes = HashMap::new();
        let root_id = 0;
        let root = JsonNode::new(root_id, None, root_value, 0, None);
        nodes.insert(root_id, root);
        
        let mut tree = Self {
            nodes,
            root_id,
            selected_id: root_id,
            visible_ids: vec![root_id],
            next_id: 1,
            modified: false,
        };
        
        // Build initial children
        tree.rebuild_children(root_id);
        tree.rebuild_visible();
        tree
    }

    fn rebuild_children(&mut self, parent_id: usize) {
        let children_to_add: Vec<(Value, Option<String>, usize)> = {
            if let Some(node) = self.nodes.get(&parent_id) {
                let depth = node.depth + 1;
                match &node.value {
                    Value::Array(arr) => {
                        arr.iter()
                            .enumerate()
                            .map(|(idx, val)| (val.clone(), Some(idx.to_string()), depth))
                            .collect()
                    }
                    Value::Object(obj) => {
                        obj.iter()
                            .map(|(key, val)| (val.clone(), Some(key.clone()), depth))
                            .collect()
                    }
                    _ => vec![],
                }
            } else {
                vec![]
            }
        };

        let mut child_ids = Vec::new();
        for (val, key, depth) in children_to_add {
            let id = self.next_id;
            self.next_id += 1;
            let node = JsonNode::new(id, key, val, depth, Some(parent_id));
            child_ids.push(id);
            self.nodes.insert(id, node);
            self.rebuild_children(id);
        }

        if let Some(node) = self.nodes.get_mut(&parent_id) {
            node.children = child_ids;
        }
    }

    fn rebuild_visible(&mut self) {
        self.visible_ids.clear();
        self.add_visible_recursive(self.root_id);
    }

    fn add_visible_recursive(&mut self, node_id: usize) {
        let is_expanded = {
            if let Some(node) = self.nodes.get(&node_id) {
                self.visible_ids.push(node_id);
                node.expanded
            } else {
                false
            }
        };
        
        if is_expanded {
            let children: Vec<usize> = {
                if let Some(node) = self.nodes.get(&node_id) {
                    node.children.clone()
                } else {
                    vec![]
                }
            };
            
            for child_id in children {
                self.add_visible_recursive(child_id);
            }
        }
    }

    pub fn get_selected_node(&self) -> Option<&JsonNode> {
        self.nodes.get(&self.selected_id)
    }

    pub fn get_selected_node_mut(&mut self) -> Option<&mut JsonNode> {
        self.nodes.get_mut(&self.selected_id)
    }

    pub fn get_visible_nodes(&self) -> Vec<&JsonNode> {
        self.visible_ids
            .iter()
            .filter_map(|id| self.nodes.get(id))
            .collect()
    }

    pub fn move_up(&mut self) {
        if let Some(pos) = self.visible_ids.iter().position(|&id| id == self.selected_id) {
            if pos > 0 {
                self.selected_id = self.visible_ids[pos - 1];
            }
        }
    }

    pub fn move_down(&mut self) {
        if let Some(pos) = self.visible_ids.iter().position(|&id| id == self.selected_id) {
            if pos < self.visible_ids.len() - 1 {
                self.selected_id = self.visible_ids[pos + 1];
            }
        }
    }

    pub fn toggle_current(&mut self) {
        if let Some(node) = self.nodes.get_mut(&self.selected_id) {
            if node.has_children() {
                node.expanded = !node.expanded;
                self.rebuild_visible();
            }
        }
    }

    pub fn expand_current(&mut self) {
        if let Some(node) = self.nodes.get_mut(&self.selected_id) {
            if node.has_children() && !node.expanded {
                node.expanded = true;
                self.rebuild_visible();
            }
        }
    }

    pub fn collapse_current(&mut self) {
        if let Some(node) = self.nodes.get_mut(&self.selected_id) {
            if node.expanded {
                node.expanded = false;
                self.rebuild_visible();
            } else if let Some(parent) = node.parent {
                // Move selection to parent if collapsing already collapsed node
                self.selected_id = parent;
            }
        }
    }

    pub fn expand_all(&mut self) {
        for node in self.nodes.values_mut() {
            if node.has_children() {
                node.expanded = true;
            }
        }
        self.rebuild_visible();
    }

    pub fn collapse_all(&mut self) {
        for node in self.nodes.values_mut() {
            if node.id != self.root_id {
                node.expanded = false;
            }
        }
        self.rebuild_visible();
    }

    pub fn delete_current(&mut self) {
        if self.selected_id == self.root_id {
            return; // Can't delete root
        }

        if let Some(node) = self.nodes.get(&self.selected_id) {
            let parent_id = node.parent;
            let node_id = self.selected_id;
            let node_key = node.key.clone();
            
            // Move selection to parent or previous sibling
            self.selected_id = parent_id.unwrap_or(self.root_id);
            
            // Get the deleted node's index in the parent's children if it's an array
            let deleted_index: Option<usize> = if let Some(pid) = parent_id {
                if let Some(parent) = self.nodes.get(&pid) {
                    if let Value::Array(_) = &parent.value {
                        node_key.as_ref().and_then(|k| k.parse::<usize>().ok())
                    } else {
                        None
                    }
                } else {
                    None
                }
            } else {
                None
            };
            
            // Remove from parent's children
            if let Some(parent) = parent_id.and_then(|id| self.nodes.get_mut(&id)) {
                parent.children.retain(|&id| id != node_id);
                parent.expanded = !parent.children.is_empty() || parent.expanded;
                
                // Update the parent's JSON value
                match &mut parent.value {
                    Value::Array(arr) => {
                        if let Some(idx) = deleted_index {
                            if idx < arr.len() {
                                arr.remove(idx);
                            }
                        }
                    }
                    Value::Object(obj) => {
                        if let Some(key) = &node_key {
                            obj.remove(key);
                        }
                    }
                    _ => {}
                }
            }
            
            // Update remaining children's keys (only for arrays after deletion)
            if let Some(pid) = parent_id {
                if let Some(parent) = self.nodes.get(&pid) {
                    if matches!(&parent.value, Value::Array(_)) {
                        // Get all children that need reindexing
                        let children_to_update: Vec<(usize, usize)> = parent.children
                            .iter()
                            .enumerate()
                            .filter_map(|(new_idx, &child_id)| {
                                self.nodes.get(&child_id).and_then(|child| {
                                    child.key.as_ref().and_then(|k| {
                                        k.parse::<usize>().ok().and_then(|old_idx| {
                                            if old_idx != new_idx {
                                                Some((child_id, new_idx))
                                            } else {
                                                None
                                            }
                                        })
                                    })
                                })
                            })
                            .collect();
                        
                        // Update the keys
                        for (child_id, new_idx) in children_to_update {
                            if let Some(child) = self.nodes.get_mut(&child_id) {
                                child.key = Some(new_idx.to_string());
                            }
                        }
                    }
                }
            }
            
            // Remove node and all its descendants
            self.remove_node_recursive(node_id);
            
            self.modified = true;
            self.rebuild_visible();
        }
    }

    fn remove_node_recursive(&mut self, node_id: usize) {
        if let Some(node) = self.nodes.remove(&node_id) {
            for child_id in node.children {
                self.remove_node_recursive(child_id);
            }
        }
    }

    pub fn update_selected_value(&mut self, new_value: Value) -> Result<()> {
        // Get all the information we need first
        let old_children: Vec<usize> = {
            if let Some(node) = self.nodes.get(&self.selected_id) {
                node.children.clone()
            } else {
                vec![]
            }
        };
        
        let depth = {
            if let Some(node) = self.nodes.get(&self.selected_id) {
                node.depth
            } else {
                0
            }
        };
        
        // Remove old children
        for child_id in old_children {
            self.remove_node_recursive(child_id);
        }
        
        // Update value and children
        if let Some(node) = self.nodes.get_mut(&self.selected_id) {
            node.value = new_value.clone();
            node.children = extract_children(&new_value, depth + 1, self.selected_id);
        }
        
        // Add new children
        self.rebuild_children(self.selected_id);
        
        // If it's an array or object, auto-expand
        if let Some(node) = self.nodes.get_mut(&self.selected_id) {
            if matches!(new_value, Value::Array(_) | Value::Object(_)) && !node.children.is_empty() {
                node.expanded = true;
            }
        }
        
        self.modified = true;
        self.rebuild_visible();
        
        Ok(())
    }

    pub fn is_modified(&self) -> bool {
        self.modified
    }

    pub fn mark_saved(&mut self) {
        self.modified = false;
    }

    pub fn to_json(&self) -> Value {
        self.build_json_recursive(self.root_id)
    }

    fn build_json_recursive(&self, node_id: usize) -> Value {
        if let Some(node) = self.nodes.get(&node_id) {
            match &node.value {
                Value::Array(_) => {
                    let mut arr = Vec::new();
                    for child_id in &node.children {
                        arr.push(self.build_json_recursive(*child_id));
                    }
                    Value::Array(arr)
                }
                Value::Object(_) => {
                    let mut obj = serde_json::Map::new();
                    for child_id in &node.children {
                        if let Some(child) = self.nodes.get(child_id) {
                            if let Some(key) = &child.key {
                                obj.insert(key.clone(), self.build_json_recursive(*child_id));
                            }
                        }
                    }
                    Value::Object(obj)
                }
                _ => node.value.clone(),
            }
        } else {
            Value::Null
        }
    }
}

fn extract_children(_value: &Value, _depth: usize, _parent: usize) -> Vec<usize> {
    // This is a placeholder that returns empty vec
    // Actual children are added during tree construction
    vec![]
}

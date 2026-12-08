//! Business-id keyed control tree for EW GIS.
//!
//! `ew_gis_control` owns only control data: element attributes, field
//! definitions, the automatically derived visibility tree and per-node font
//! colours. It never owns plot geometry and never uses an `ElementId`; the
//! association with `ew_gis` is the element's [`BusinessId`].

use std::collections::{BTreeMap, HashMap, HashSet};

use ew_gis::scene::plot::{BusinessId, ElementKind};

pub mod error;
pub mod model;

pub use error::{ControlError, ControlResult};
pub use model::{
    AttributeTemplate, AttributeTemplateId, AttributeValue, ControlElement, ControlNode,
    ControlNodeKey, ControlNodeKind, DisplayValue, FieldCatalog, FieldDef, FieldGroup,
    FieldGroupId, FieldId, FieldValueType, FontColor, NodeVisibility, VisibilityReport,
};

/// Built-in field ids used by [`FieldCatalog::builtin`] and by the host bridge.
pub mod builtin {
    use super::FieldId;

    pub const BUSINESS: FieldId = FieldId(1);
    pub const KIND: FieldId = FieldId(2);
    pub const LABEL: FieldId = FieldId(3);
    pub const LAYER: FieldId = FieldId(4);
    pub const GROUP: FieldId = FieldId(5);
}

/// One element as it exists in the plot document, reduced to the fields the
/// control layer needs.
#[derive(Clone, Debug)]
pub struct GisElementSnapshot {
    pub business_id: BusinessId,
    pub kind: ElementKind,
    pub attributes: BTreeMap<FieldId, AttributeValue>,
}

impl GisElementSnapshot {
    /// Build a snapshot using the built-in field schema.
    pub fn builtin(
        business_id: impl Into<BusinessId>,
        kind: ElementKind,
        label: impl Into<String>,
        layer: impl Into<String>,
        group: impl Into<String>,
    ) -> Self {
        let mut attributes = BTreeMap::new();
        let business_id = business_id.into();
        attributes.insert(
            builtin::BUSINESS,
            AttributeValue::Text(business_id.to_string()),
        );
        attributes.insert(
            builtin::KIND,
            AttributeValue::Text(kind.label().to_string()),
        );
        attributes.insert(builtin::LABEL, AttributeValue::Text(label.into()));
        attributes.insert(builtin::LAYER, AttributeValue::Text(layer.into()));
        attributes.insert(builtin::GROUP, AttributeValue::Text(group.into()));
        Self {
            business_id,
            kind,
            attributes,
        }
    }
}

/// Automatic tree discovery policy.
#[derive(Clone, Debug)]
pub struct AutoControlPolicy {
    pub max_depth: usize,
    pub max_values_per_field: usize,
    pub max_children: usize,
    pub skip_unique_fields: bool,
    pub include_unset: bool,
}

impl Default for AutoControlPolicy {
    fn default() -> Self {
        Self {
            max_depth: 8,
            max_values_per_field: 64,
            max_children: 256,
            skip_unique_fields: true,
            include_unset: true,
        }
    }
}

/// Complete configuration of the control layer.
#[derive(Clone, Debug)]
pub struct ControlConfig {
    pub catalog: FieldCatalog,
    pub templates: BTreeMap<AttributeTemplateId, AttributeTemplate>,
    pub default_template: AttributeTemplateId,
    pub policy: AutoControlPolicy,
}

impl Default for ControlConfig {
    fn default() -> Self {
        Self::builtin()
    }
}

impl ControlConfig {
    pub fn builtin() -> Self {
        let catalog = FieldCatalog::builtin();
        let template = AttributeTemplate {
            id: AttributeTemplateId(1),
            name: "完整属性".to_string(),
            fields: vec![
                builtin::BUSINESS,
                builtin::KIND,
                builtin::LABEL,
                builtin::LAYER,
                builtin::GROUP,
            ],
            display_name_field: builtin::BUSINESS,
        };
        let mut templates = BTreeMap::new();
        templates.insert(template.id, template);
        Self {
            catalog,
            templates,
            default_template: AttributeTemplateId(1),
            policy: AutoControlPolicy::default(),
        }
    }

    pub fn template(&self, id: AttributeTemplateId) -> Option<&AttributeTemplate> {
        self.templates.get(&id)
    }
}

#[derive(Clone, Debug, Default)]
pub struct BatchOptions {
    pub atomic: bool,
}

#[derive(Clone, Debug, Default)]
pub struct BatchReport {
    pub succeeded: Vec<BusinessId>,
    pub failed: Vec<(BusinessId, ControlError)>,
}

impl BatchReport {
    pub fn is_ok(&self) -> bool {
        self.failed.is_empty()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClearScope {
    /// Remove elements, tree state and styles; keep field/template config.
    Content,
    /// Also reset field definitions and templates to the built-in config.
    ResetConfiguration,
}

#[derive(Clone, Debug, Default)]
pub struct ClearReport {
    pub removed_elements: usize,
    pub removed_nodes: usize,
    pub reset_configuration: bool,
}

#[derive(Clone, Debug, Default)]
pub struct SyncReport {
    pub added: usize,
    pub removed: usize,
    pub updated: usize,
    pub unbound_gis_elements: usize,
}

/// Patch used by [`ControlTree::update_element`].
#[derive(Clone, Debug, Default)]
pub struct ElementPatch {
    pub template: Option<AttributeTemplateId>,
    pub display_name_field: Option<FieldId>,
    pub attributes: Vec<AttributeMutation>,
}

#[derive(Clone, Debug)]
pub enum AttributeMutation {
    Set {
        field: FieldId,
        value: AttributeValue,
    },
    Unset {
        field: FieldId,
    },
}

/// The control tree and all business-id keyed control state.
pub struct ControlTree {
    config: ControlConfig,
    elements: BTreeMap<BusinessId, ControlElement>,
    hidden_nodes: HashSet<ControlNodeKey>,
    hidden_elements: HashSet<BusinessId>,
    styles: HashMap<ControlNodeKey, FontColor>,
    expanded: HashSet<ControlNodeKey>,
    root: ControlNode,
    revision: u64,
}

impl ControlTree {
    pub fn new(config: ControlConfig) -> Self {
        let mut tree = Self {
            config,
            elements: BTreeMap::new(),
            hidden_nodes: HashSet::new(),
            hidden_elements: HashSet::new(),
            styles: HashMap::new(),
            expanded: HashSet::new(),
            root: ControlNode::empty_root(),
            revision: 0,
        };
        tree.rebuild();
        tree
    }

    pub fn config(&self) -> &ControlConfig {
        &self.config
    }

    pub fn config_mut(&mut self) -> &mut ControlConfig {
        &mut self.config
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn root(&self) -> &ControlNode {
        &self.root
    }

    pub fn snapshot(&self) -> &ControlNode {
        &self.root
    }

    pub fn element_count(&self) -> usize {
        self.elements.len()
    }

    pub fn node(&self, key: &ControlNodeKey) -> Option<&ControlNode> {
        self.root.find(key)
    }

    pub fn element(&self, business_id: &BusinessId) -> Option<&ControlElement> {
        self.elements.get(business_id)
    }

    pub fn elements(&self) -> impl Iterator<Item = &ControlElement> {
        self.elements.values()
    }

    pub fn is_expanded(&self, key: &ControlNodeKey) -> bool {
        self.expanded.contains(key)
    }

    pub fn set_expanded(&mut self, key: ControlNodeKey, expanded: bool) {
        if expanded {
            self.expanded.insert(key);
        } else {
            self.expanded.remove(&key);
        }
        self.revision = self.revision.wrapping_add(1);
    }

    pub fn toggle_expanded(&mut self, key: ControlNodeKey) -> bool {
        let expanded = if self.expanded.contains(&key) {
            self.expanded.remove(&key);
            false
        } else {
            self.expanded.insert(key);
            true
        };
        self.revision = self.revision.wrapping_add(1);
        expanded
    }

    pub fn expanded(&self) -> impl Iterator<Item = &ControlNodeKey> {
        self.expanded.iter()
    }

    pub fn expanded_keys(&self) -> &HashSet<ControlNodeKey> {
        &self.expanded
    }

    /// Expand the field/value/element path leading to one business id.
    fn expand_element_path(&mut self, business: &BusinessId) {
        let mut path = Vec::new();
        if Self::find_element_path(&self.root, business, &mut path) {
            self.expanded.extend(path);
            self.revision = self.revision.wrapping_add(1);
        }
    }

    fn find_element_path(
        node: &ControlNode,
        business: &BusinessId,
        path: &mut Vec<ControlNodeKey>,
    ) -> bool {
        path.push(node.key.clone());
        if node.key.business_id() == Some(business) {
            return true;
        }
        for child in &node.children {
            if Self::find_element_path(child, business, path) {
                return true;
            }
        }
        path.pop();
        false
    }

    /// Collapse every non-root node so a large tree returns to its top-level
    /// groups. The root itself is always rendered open.
    pub fn collapse_all(&mut self) {
        if !self.expanded.is_empty() {
            self.expanded.clear();
            self.revision = self.revision.wrapping_add(1);
        }
    }

    // ------------------------------------------------------------------
    // Single element CRUD
    // ------------------------------------------------------------------

    pub fn add_element(&mut self, element: ControlElement) -> ControlResult<BusinessId> {
        if element.business_id.as_str().is_empty() {
            return Err(ControlError::InvalidBusinessId);
        }
        if self.elements.contains_key(&element.business_id) {
            return Err(ControlError::DuplicateBusinessId(
                element.business_id.clone(),
            ));
        }
        let element = self.normalize_element(element)?;
        let key = element.business_id.clone();
        self.elements.insert(key.clone(), element);
        self.rebuild();
        Ok(key)
    }

    pub fn remove_element(&mut self, business_id: &BusinessId) -> ControlResult<ControlElement> {
        let removed = self
            .elements
            .remove(business_id)
            .ok_or_else(|| ControlError::ElementNotFound(business_id.clone()))?;
        self.hidden_elements.remove(business_id);
        self.rebuild();
        Ok(removed)
    }

    pub fn replace_element(&mut self, element: ControlElement) -> ControlResult<()> {
        if element.business_id.as_str().is_empty() {
            return Err(ControlError::InvalidBusinessId);
        }
        let element = self.normalize_element(element)?;
        let key = element.business_id.clone();
        self.elements.insert(key, element);
        self.rebuild();
        Ok(())
    }

    pub fn update_element(
        &mut self,
        business_id: &BusinessId,
        patch: ElementPatch,
    ) -> ControlResult<()> {
        let current = self
            .elements
            .get(business_id)
            .cloned()
            .ok_or_else(|| ControlError::ElementNotFound(business_id.clone()))?;
        let template = patch.template.unwrap_or(current.template);
        let mut attributes = current.attributes;
        let mut display_name_field = patch
            .display_name_field
            .unwrap_or(current.display_name_field);
        if let Some(template_def) = self.config.templates.get(&template) {
            if patch.display_name_field.is_none() {
                display_name_field = template_def.display_name_field;
            }
            for field in &template_def.fields {
                attributes.entry(*field).or_insert(AttributeValue::Unset);
            }
        }
        for mutation in patch.attributes {
            match mutation {
                AttributeMutation::Set { field, value } => {
                    if !self.config.catalog.fields.contains_key(&field) {
                        return Err(ControlError::FieldNotFound(field));
                    }
                    attributes.insert(field, value);
                }
                AttributeMutation::Unset { field } => {
                    attributes.insert(field, AttributeValue::Unset);
                }
            }
        }
        let element = ControlElement {
            business_id: business_id.clone(),
            kind: current.kind,
            template,
            display_name_field,
            attributes,
        };
        self.elements
            .insert(business_id.clone(), self.normalize_element(element)?);
        self.rebuild();
        Ok(())
    }

    /// Alias for callers that name a partial replacement "modify".
    pub fn modify_element(
        &mut self,
        business_id: &BusinessId,
        patch: ElementPatch,
    ) -> ControlResult<()> {
        self.update_element(business_id, patch)
    }

    pub fn upsert_element(&mut self, element: ControlElement) -> ControlResult<bool> {
        if self.elements.contains_key(&element.business_id) {
            self.replace_element(element)?;
            Ok(false)
        } else {
            self.add_element(element)?;
            Ok(true)
        }
    }

    // ------------------------------------------------------------------
    // Batch APIs
    // ------------------------------------------------------------------

    pub fn add_elements(
        &mut self,
        elements: impl IntoIterator<Item = ControlElement>,
        options: BatchOptions,
    ) -> BatchReport {
        self.insert_batch(elements.into_iter().collect(), options, false)
    }

    pub fn upsert_elements(
        &mut self,
        elements: impl IntoIterator<Item = ControlElement>,
        options: BatchOptions,
    ) -> BatchReport {
        self.insert_batch(elements.into_iter().collect(), options, true)
    }

    fn insert_batch(
        &mut self,
        elements: Vec<ControlElement>,
        options: BatchOptions,
        upsert: bool,
    ) -> BatchReport {
        let mut next = self.elements.clone();
        let mut report = BatchReport::default();
        for element in elements {
            let key = element.business_id.clone();
            if key.as_str().is_empty() {
                report.failed.push((key, ControlError::InvalidBusinessId));
                continue;
            }
            if next.contains_key(&key) && !upsert {
                report.failed.push((
                    key,
                    ControlError::DuplicateBusinessId(element.business_id.clone()),
                ));
                continue;
            }
            match self.normalize_element(element) {
                Ok(element) => {
                    next.insert(key.clone(), element);
                    report.succeeded.push(key);
                }
                Err(error) => report.failed.push((key, error)),
            }
        }
        if options.atomic && !report.failed.is_empty() {
            let failed = report.failed;
            return BatchReport {
                succeeded: Vec::new(),
                failed,
            };
        }
        self.elements = next;
        self.rebuild();
        report
    }

    pub fn remove_elements(
        &mut self,
        business_ids: &[BusinessId],
        options: BatchOptions,
    ) -> BatchReport {
        if options.atomic {
            let missing: Vec<_> = business_ids
                .iter()
                .filter(|key| !self.elements.contains_key(*key))
                .map(|key| (key.clone(), ControlError::ElementNotFound(key.clone())))
                .collect();
            if !missing.is_empty() {
                return BatchReport {
                    succeeded: Vec::new(),
                    failed: missing,
                };
            }
        }
        let mut report = BatchReport::default();
        for key in business_ids {
            if self.elements.remove(key).is_some() {
                self.hidden_elements.remove(key);
                report.succeeded.push(key.clone());
            } else {
                report
                    .failed
                    .push((key.clone(), ControlError::ElementNotFound(key.clone())));
            }
        }
        self.rebuild();
        report
    }

    pub fn update_elements(
        &mut self,
        updates: impl IntoIterator<Item = (BusinessId, ElementPatch)>,
        options: BatchOptions,
    ) -> BatchReport {
        let mut report = BatchReport::default();
        let mut next = self.elements.clone();
        for (key, patch) in updates {
            let current = match next.get(&key).cloned() {
                Some(current) => current,
                None => {
                    report
                        .failed
                        .push((key.clone(), ControlError::ElementNotFound(key.clone())));
                    continue;
                }
            };
            let template = patch.template.unwrap_or(current.template);
            let mut attributes = current.attributes;
            let template_def = match self.config.templates.get(&template) {
                Some(template) => template,
                None => {
                    report
                        .failed
                        .push((key.clone(), ControlError::TemplateNotFound(template)));
                    continue;
                }
            };
            for field in &template_def.fields {
                attributes.entry(*field).or_insert(AttributeValue::Unset);
            }
            let display_name_field = patch
                .display_name_field
                .unwrap_or(template_def.display_name_field);
            for mutation in patch.attributes {
                match mutation {
                    AttributeMutation::Set { field, value } => {
                        attributes.insert(field, value);
                    }
                    AttributeMutation::Unset { field } => {
                        attributes.insert(field, AttributeValue::Unset);
                    }
                }
            }
            next.insert(
                key.clone(),
                ControlElement {
                    business_id: key.clone(),
                    kind: current.kind,
                    template,
                    display_name_field,
                    attributes,
                },
            );
            report.succeeded.push(key);
        }
        if options.atomic && !report.failed.is_empty() {
            return BatchReport {
                succeeded: Vec::new(),
                failed: report.failed,
            };
        }
        self.elements = next;
        self.rebuild();
        report
    }

    /// Remove every control element while retaining field/template config.
    pub fn clear_elements(&mut self) -> ClearReport {
        self.clear_all(ClearScope::Content)
    }

    pub fn clear_all(&mut self, scope: ClearScope) -> ClearReport {
        let removed_elements = self.elements.len();
        let removed_nodes = count_nodes(&self.root).saturating_sub(1);
        self.elements.clear();
        self.hidden_nodes.clear();
        self.hidden_elements.clear();
        self.styles.clear();
        self.expanded.clear();
        if scope == ClearScope::ResetConfiguration {
            self.config = ControlConfig::builtin();
        }
        self.rebuild();
        ClearReport {
            removed_elements,
            removed_nodes,
            reset_configuration: scope == ClearScope::ResetConfiguration,
        }
    }

    /// Synchronize scenario elements from EW GIS. Elements absent from the
    /// snapshot are removed; new ones receive the default template.
    pub fn sync_from_gis(&mut self, snapshot: &[GisElementSnapshot]) -> SyncReport {
        let previous: HashSet<BusinessId> = self.elements.keys().cloned().collect();
        let mut incoming = BTreeMap::new();
        let mut unbound = 0;
        for element in snapshot {
            if element.business_id.as_str().is_empty() {
                unbound += 1;
                continue;
            }
            incoming.insert(element.business_id.clone(), element.clone());
        }

        let mut report = SyncReport {
            unbound_gis_elements: unbound,
            ..SyncReport::default()
        };
        let mut next = BTreeMap::new();
        for (key, snapshot) in incoming {
            let existing = self.elements.get(&key);
            let template = existing
                .map(|element| element.template)
                .unwrap_or(self.config.default_template);
            let display_name_field = existing
                .map(|element| element.display_name_field)
                .unwrap_or_else(|| {
                    self.config
                        .templates
                        .get(&template)
                        .map(|template| template.display_name_field)
                        .unwrap_or(builtin::BUSINESS)
                });
            let mut attributes = existing
                .map(|element| element.attributes.clone())
                .unwrap_or_default();
            attributes.extend(snapshot.attributes);
            if let Some(template_def) = self.config.templates.get(&template) {
                for field in &template_def.fields {
                    attributes.entry(*field).or_insert(AttributeValue::Unset);
                }
            }
            let element = ControlElement {
                business_id: key.clone(),
                kind: snapshot.kind,
                template,
                display_name_field,
                attributes,
            };
            if existing.is_some() {
                report.updated += 1;
            } else {
                report.added += 1;
            }
            next.insert(key, element);
        }
        report.removed = self
            .elements
            .keys()
            .filter(|key| !next.contains_key(*key))
            .count();
        self.elements = next;
        self.hidden_elements
            .retain(|business_id| self.elements.contains_key(business_id));
        self.rebuild();
        // Expand the branch for each element introduced by this sync so a new
        // item is immediately visible even when its field was collapsed.
        let added: Vec<BusinessId> = self
            .elements
            .keys()
            .filter(|business| !previous.contains(*business))
            .cloned()
            .collect();
        // Only reveal the newest addition. Expanding every path in a bulk
        // import would turn a 400-element preview into a fully open tree.
        if let Some(business) = added.last() {
            self.expand_element_path(business);
        }
        report
    }

    // ------------------------------------------------------------------
    // Visibility
    // ------------------------------------------------------------------

    pub fn set_visibility(
        &mut self,
        business_ids: &[BusinessId],
        visible: bool,
    ) -> VisibilityReport {
        for business_id in business_ids {
            if visible {
                self.hidden_elements.remove(business_id);
            } else {
                self.hidden_elements.insert(business_id.clone());
            }
        }
        self.rebuild();
        VisibilityReport {
            changed: business_ids.len(),
            revision: self.revision,
        }
    }

    pub fn toggle_visibility(&mut self, business_ids: &[BusinessId]) -> VisibilityReport {
        let mut changed = 0;
        for business_id in business_ids {
            if self.is_visible(business_id) {
                self.hidden_elements.insert(business_id.clone());
            } else {
                self.hidden_elements.remove(business_id);
            }
            changed += 1;
        }
        self.rebuild();
        VisibilityReport {
            changed,
            revision: self.revision,
        }
    }

    pub fn set_node_visibility(
        &mut self,
        key: &ControlNodeKey,
        visible: bool,
    ) -> ControlResult<VisibilityReport> {
        if !self.contains_node(key) {
            return Err(ControlError::NodeNotFound(key.clone()));
        }
        if visible {
            self.hidden_nodes
                .retain(|hidden| !hidden.is_descendant_of(key) && hidden != key);
        } else {
            self.hidden_nodes.insert(key.clone());
        }
        self.rebuild();
        Ok(VisibilityReport {
            changed: 1,
            revision: self.revision,
        })
    }

    pub fn set_nodes_visibility(
        &mut self,
        updates: &[(ControlNodeKey, bool)],
    ) -> ControlResult<VisibilityReport> {
        for (key, _) in updates {
            if !self.contains_node(key) {
                return Err(ControlError::NodeNotFound(key.clone()));
            }
        }
        for (key, visible) in updates {
            if *visible {
                self.hidden_nodes
                    .retain(|hidden| !hidden.is_descendant_of(key) && hidden != key);
            } else {
                self.hidden_nodes.insert(key.clone());
            }
        }
        self.rebuild();
        Ok(VisibilityReport {
            changed: updates.len(),
            revision: self.revision,
        })
    }

    pub fn show_all(&mut self) -> VisibilityReport {
        self.hidden_nodes.clear();
        self.hidden_elements.clear();
        self.rebuild();
        VisibilityReport {
            changed: self.elements.len(),
            revision: self.revision,
        }
    }

    pub fn hide_all(&mut self) -> VisibilityReport {
        let hidden: Vec<_> = self.elements.keys().cloned().collect();
        self.hidden_elements.extend(hidden.iter().cloned());
        self.rebuild();
        VisibilityReport {
            changed: hidden.len(),
            revision: self.revision,
        }
    }

    pub fn is_visible(&self, business_id: &BusinessId) -> bool {
        if self.hidden_elements.contains(business_id) {
            return false;
        }
        match self.find_element_node(business_id) {
            Some(node) => node.visibility != NodeVisibility::Hidden,
            None => true,
        }
    }

    pub fn visibility_mask(&self) -> ew_gis::scene::plot::BusinessVisibilityMask {
        let mut mask = ew_gis::scene::plot::BusinessVisibilityMask::default();
        self.collect_visibility(&self.root, false, &mut mask);
        mask
    }

    fn collect_visibility(
        &self,
        node: &ControlNode,
        inherited_hidden: bool,
        mask: &mut ew_gis::scene::plot::BusinessVisibilityMask,
    ) {
        let hidden = inherited_hidden || self.hidden_nodes.contains(&node.key);
        if let ControlNodeKind::Element { business_id } = &node.kind {
            if hidden || self.hidden_elements.contains(business_id) {
                mask.hide(business_id);
            } else {
                mask.show(business_id);
            }
            return;
        }
        for child in &node.children {
            self.collect_visibility(child, hidden, mask);
        }
    }

    // ------------------------------------------------------------------
    // Font colours
    // ------------------------------------------------------------------

    pub fn set_node_font_color(
        &mut self,
        key: &ControlNodeKey,
        color: Option<FontColor>,
    ) -> ControlResult<()> {
        if key != &ControlNodeKey::Root && !self.contains_node(key) {
            return Err(ControlError::NodeNotFound(key.clone()));
        }
        if let Some(color) = color {
            self.styles.insert(key.clone(), color);
        } else {
            self.styles.remove(key);
        }
        self.rebuild();
        Ok(())
    }

    pub fn set_nodes_font_color(
        &mut self,
        keys: &[ControlNodeKey],
        color: Option<FontColor>,
    ) -> ControlResult<()> {
        for key in keys {
            if key != &ControlNodeKey::Root && !self.contains_node(key) {
                return Err(ControlError::NodeNotFound(key.clone()));
            }
        }
        for key in keys {
            if let Some(color) = color {
                self.styles.insert(key.clone(), color);
            } else {
                self.styles.remove(key);
            }
        }
        self.rebuild();
        Ok(())
    }

    pub fn set_element_font_color(
        &mut self,
        business_id: &BusinessId,
        color: Option<FontColor>,
    ) -> ControlResult<()> {
        self.set_elements_font_color(std::slice::from_ref(business_id), color)
    }

    pub fn set_elements_font_color(
        &mut self,
        business_ids: &[BusinessId],
        color: Option<FontColor>,
    ) -> ControlResult<()> {
        let keys: Vec<_> = business_ids
            .iter()
            .filter_map(|business_id| self.find_element_key(business_id))
            .collect();
        if keys.len() != business_ids.len() {
            return Err(ControlError::ElementNotFound(
                business_ids
                    .iter()
                    .find(|business_id| self.find_element_key(business_id).is_none())
                    .cloned()
                    .unwrap_or_else(|| BusinessId::from("")),
            ));
        }
        for key in keys {
            if let Some(color) = color {
                self.styles.insert(key, color);
            } else {
                self.styles.remove(&key);
            }
        }
        self.rebuild();
        Ok(())
    }

    pub fn node_font_color(&self, key: &ControlNodeKey) -> Option<FontColor> {
        self.styles.get(key).copied()
    }

    pub fn effective_font_color(&self, key: &ControlNodeKey) -> Option<FontColor> {
        let mut current = Some(key.clone());
        while let Some(key) = current {
            if let Some(color) = self.styles.get(&key) {
                return Some(*color);
            }
            current = key.parent();
        }
        None
    }

    pub fn clear_node_font_color(&mut self, key: &ControlNodeKey) -> ControlResult<()> {
        self.set_node_font_color(key, None)
    }

    // ------------------------------------------------------------------
    // Helpers
    // ------------------------------------------------------------------

    fn normalize_element(&self, mut element: ControlElement) -> ControlResult<ControlElement> {
        let template = self
            .config
            .templates
            .get(&element.template)
            .ok_or(ControlError::TemplateNotFound(element.template))?;
        for field in &template.fields {
            element
                .attributes
                .entry(*field)
                .or_insert(AttributeValue::Unset);
        }
        if !self.config.catalog.fields.is_empty()
            && !self
                .config
                .catalog
                .fields
                .contains_key(&element.display_name_field)
        {
            return Err(ControlError::FieldNotFound(element.display_name_field));
        }
        Ok(element)
    }

    fn contains_node(&self, key: &ControlNodeKey) -> bool {
        self.root.find(key).is_some()
    }

    fn find_element_node(&self, business_id: &BusinessId) -> Option<&ControlNode> {
        self.root
            .all_nodes()
            .into_iter()
            .find(|node| matches!(&node.kind, ControlNodeKind::Element { business_id: id } if id == business_id))
    }

    fn find_element_key(&self, business_id: &BusinessId) -> Option<ControlNodeKey> {
        self.find_element_node(business_id)
            .map(|node| node.key.clone())
    }

    fn rebuild(&mut self) {
        let elements: Vec<BusinessId> = self.elements.keys().cloned().collect();
        let root = self.build_node(
            ControlNodeKey::Root,
            "态势元素".to_string(),
            ControlNodeKind::Root,
            &elements,
            &mut Vec::new(),
            0,
            false,
            None,
        );
        self.root = root;
        self.revision = self.revision.wrapping_add(1);
        let valid_keys: HashSet<ControlNodeKey> = self
            .root
            .all_nodes()
            .into_iter()
            .map(|node| node.key.clone())
            .collect();
        self.hidden_nodes
            .retain(|key| valid_keys.contains(key) || key == &ControlNodeKey::Root);
        self.styles.retain(|key, _| valid_keys.contains(key));
        self.expanded.retain(|key| valid_keys.contains(key));
    }

    fn build_node(
        &self,
        key: ControlNodeKey,
        label: String,
        kind: ControlNodeKind,
        elements: &[BusinessId],
        used_fields: &mut Vec<FieldId>,
        depth: usize,
        inherited_hidden: bool,
        inherited_color: Option<FontColor>,
    ) -> ControlNode {
        let hidden = inherited_hidden || self.hidden_nodes.contains(&key);
        let color = self.styles.get(&key).copied().or(inherited_color);
        let mut node = ControlNode {
            key: key.clone(),
            label,
            kind,
            children: Vec::new(),
            total_elements: elements.len(),
            visible_elements: 0,
            visibility: NodeVisibility::Visible,
            font_color: color,
        };
        let field = if depth < self.config.policy.max_depth && !elements.is_empty() {
            self.next_field(elements, used_fields)
        } else {
            None
        };

        let Some(field) = field else {
            for business_id in elements {
                let element = match self.elements.get(business_id) {
                    Some(element) => element,
                    None => continue,
                };
                let element_hidden = hidden || self.hidden_elements.contains(business_id);
                let name = element
                    .attributes
                    .get(&element.display_name_field)
                    .map(|value| value.display_value())
                    .filter(|value| !value.is_empty())
                    .unwrap_or_else(|| "未命名".to_string());
                let child_key = ControlNodeKey::Element {
                    parent: Box::new(key.clone()),
                    business_id: business_id.clone(),
                };
                let child = ControlNode {
                    key: child_key.clone(),
                    label: name,
                    kind: ControlNodeKind::Element {
                        business_id: business_id.clone(),
                    },
                    children: Vec::new(),
                    total_elements: 1,
                    visible_elements: u16::from(!element_hidden) as usize,
                    visibility: if element_hidden {
                        NodeVisibility::Hidden
                    } else {
                        NodeVisibility::Visible
                    },
                    font_color: self.styles.get(&child_key).copied().or(color),
                };
                node.visible_elements += child.visible_elements;
                node.children.push(child);
            }
            node.visibility = visibility_of(node.total_elements, node.visible_elements);
            return node;
        };

        let field_def = match self.config.catalog.fields.get(&field) {
            Some(field) => field.clone(),
            None => return node,
        };
        let field_key = ControlNodeKey::Field {
            parent: Box::new(key.clone()),
            field,
        };
        let field_hidden = hidden || self.hidden_nodes.contains(&field_key);
        let field_color = self.styles.get(&field_key).copied().or(color);
        let mut field_level = ControlNode {
            key: field_key.clone(),
            label: field_def.label.clone(),
            kind: ControlNodeKind::Field { field },
            children: Vec::new(),
            total_elements: elements.len(),
            visible_elements: 0,
            visibility: NodeVisibility::Visible,
            font_color: field_color,
        };

        let mut groups: BTreeMap<String, (String, Vec<BusinessId>)> = BTreeMap::new();
        for business_id in elements {
            let value = self
                .elements
                .get(business_id)
                .and_then(|element| element.attributes.get(&field))
                .cloned()
                .unwrap_or(AttributeValue::Unset);
            let value_key = value.key();
            let value_label = value.display_value();
            groups
                .entry(value_key)
                .or_insert_with(|| (value_label, Vec::new()))
                .1
                .push(business_id.clone());
        }
        for (value_key, (value_label, group_elements)) in groups {
            let value_node_key = ControlNodeKey::Value {
                parent: Box::new(field_key.clone()),
                field,
                value: value_key.clone(),
            };
            let value_hidden = field_hidden || self.hidden_nodes.contains(&value_node_key);
            let value_color = self.styles.get(&value_node_key).copied().or(field_color);
            used_fields.push(field);
            let mut value_node = self.build_node(
                value_node_key,
                value_label,
                ControlNodeKind::Value {
                    field,
                    value: value_key.clone(),
                },
                &group_elements,
                used_fields,
                depth + 1,
                value_hidden,
                value_color,
            );
            used_fields.pop();
            value_node.visibility =
                visibility_of(value_node.total_elements, value_node.visible_elements);
            field_level.visible_elements += value_node.visible_elements;
            field_level.children.push(value_node);
        }
        field_level.visibility =
            visibility_of(field_level.total_elements, field_level.visible_elements);
        node.children.push(field_level);
        node.visible_elements = node
            .children
            .iter()
            .map(|child| child.visible_elements)
            .sum();
        node.visibility = visibility_of(node.total_elements, node.visible_elements);
        node
    }

    fn next_field(&self, elements: &[BusinessId], used_fields: &[FieldId]) -> Option<FieldId> {
        for field in self.config.catalog.ordered_fields() {
            if used_fields.contains(&field) {
                continue;
            }
            let Some(def) = self.config.catalog.fields.get(&field) else {
                continue;
            };
            if !def.groupable {
                continue;
            }
            let mut values = HashSet::new();
            let mut unset = false;
            for business_id in elements {
                let value = self
                    .elements
                    .get(business_id)
                    .and_then(|element| element.attributes.get(&field))
                    .cloned()
                    .unwrap_or(AttributeValue::Unset);
                if matches!(value, AttributeValue::Unset) {
                    unset = true;
                }
                values.insert(value.key());
            }
            if values.len() < 2 && !(unset && values.len() == 1) {
                continue;
            }
            if values.len() > self.config.policy.max_values_per_field {
                continue;
            }
            if self.config.policy.skip_unique_fields
                && values.len() == elements.len()
                && elements.len() > 2
                && !unset
            {
                continue;
            }
            if values.len() > self.config.policy.max_children {
                continue;
            }
            return Some(field);
        }
        None
    }
}

fn visibility_of(total: usize, visible: usize) -> NodeVisibility {
    if total == 0 || (visible == 0 && total == 0) {
        NodeVisibility::Visible
    } else if visible == 0 {
        NodeVisibility::Hidden
    } else if visible == total {
        NodeVisibility::Visible
    } else {
        NodeVisibility::Mixed
    }
}

fn count_nodes(node: &ControlNode) -> usize {
    1 + node.children.iter().map(count_nodes).sum::<usize>()
}

impl ControlNode {
    pub fn empty_root() -> Self {
        Self {
            key: ControlNodeKey::Root,
            label: "态势元素".to_string(),
            kind: ControlNodeKind::Root,
            children: Vec::new(),
            total_elements: 0,
            visible_elements: 0,
            visibility: NodeVisibility::Visible,
            font_color: None,
        }
    }

    pub fn find(&self, key: &ControlNodeKey) -> Option<&ControlNode> {
        if &self.key == key {
            return Some(self);
        }
        self.children.iter().find_map(|child| child.find(key))
    }

    pub fn all_nodes(&self) -> Vec<&ControlNode> {
        let mut nodes = Vec::new();
        self.collect_nodes(&mut nodes);
        nodes
    }

    fn collect_nodes<'a>(&'a self, nodes: &mut Vec<&'a ControlNode>) {
        nodes.push(self);
        for child in &self.children {
            child.collect_nodes(nodes);
        }
    }

    pub fn element_leaves(&self) -> Vec<&ControlNode> {
        self.all_nodes()
            .into_iter()
            .filter(|node| matches!(node.kind, ControlNodeKind::Element { .. }))
            .collect()
    }

    pub fn is_element(&self) -> bool {
        matches!(self.kind, ControlNodeKind::Element { .. })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_element(business: &str, kind: &str, layer: &str, group: &str) -> ControlElement {
        let mut attributes = BTreeMap::new();
        attributes.insert(builtin::BUSINESS, AttributeValue::Text(business.into()));
        attributes.insert(builtin::KIND, AttributeValue::Text(kind.into()));
        attributes.insert(
            builtin::LABEL,
            AttributeValue::Text(format!("目标 {business}")),
        );
        attributes.insert(builtin::LAYER, AttributeValue::Text(layer.into()));
        attributes.insert(builtin::GROUP, AttributeValue::Text(group.into()));
        ControlElement {
            business_id: BusinessId::from(business),
            kind: ElementKind::Point,
            template: AttributeTemplateId(1),
            display_name_field: builtin::BUSINESS,
            attributes,
        }
    }

    #[test]
    fn should_build_tree_and_single_field_labels() {
        let mut tree = ControlTree::new(ControlConfig::builtin());
        tree.add_element(test_element("T-1", "point", "基础", "一组"))
            .unwrap();
        tree.add_element(test_element("T-2", "point", "基础", "一组"))
            .unwrap();
        tree.add_element(test_element("T-3", "area", "基础", "二组"))
            .unwrap();
        let labels: Vec<_> = tree
            .root()
            .all_nodes()
            .iter()
            .map(|n| n.label.clone())
            .collect();
        assert!(labels.contains(&"类型".to_string()));
        assert!(labels.contains(&"point".to_string()));
        assert!(labels.iter().any(|label| label == "T-1"));
        assert!(!labels.iter().any(|label| label.contains('/')));
        assert_eq!(tree.element_count(), 3);
    }

    #[test]
    fn should_cascade_node_visibility_to_elements() {
        let mut tree = ControlTree::new(ControlConfig::builtin());
        tree.add_element(test_element("T-1", "point", "基础", "一组"))
            .unwrap();
        tree.add_element(test_element("T-2", "area", "基础", "二组"))
            .unwrap();
        let field = tree
            .root()
            .all_nodes()
            .into_iter()
            .find(|node| {
                matches!(
                    node.kind,
                    ControlNodeKind::Field {
                        field: builtin::KIND
                    }
                )
            })
            .unwrap()
            .key
            .clone();
        tree.set_node_visibility(&field, false).unwrap();
        assert!(!tree.is_visible(&BusinessId::from("T-1")));
        assert!(!tree.is_visible(&BusinessId::from("T-2")));
        assert_eq!(tree.root().visible_elements, 0);
        tree.set_node_visibility(&field, true).unwrap();
        assert!(tree.is_visible(&BusinessId::from("T-1")));
    }

    #[test]
    fn should_crud_and_clear_with_business_ids() {
        let mut tree = ControlTree::new(ControlConfig::builtin());
        tree.add_element(test_element("A", "point", "L", "G"))
            .unwrap();
        assert!(
            tree.add_element(test_element("A", "point", "L", "G"))
                .is_err()
        );
        let patch = ElementPatch {
            attributes: vec![AttributeMutation::Set {
                field: builtin::KIND,
                value: AttributeValue::Text("area".into()),
            }],
            ..Default::default()
        };
        tree.update_element(&BusinessId::from("A"), patch).unwrap();
        assert_eq!(tree.element_count(), 1);
        tree.clear_all(ClearScope::Content);
        assert_eq!(tree.element_count(), 0);
        assert!(tree.root().children.is_empty());
    }

    #[test]
    fn should_sync_business_snapshots_without_element_ids() {
        let mut tree = ControlTree::new(ControlConfig::builtin());
        let report = tree.sync_from_gis(&[
            GisElementSnapshot::builtin("S-1", ElementKind::Point, "一号", "图层", "一组"),
            GisElementSnapshot::builtin("S-2", ElementKind::Area, "二号", "图层", "二组"),
        ]);
        assert_eq!(report.added, 2);
        assert_eq!(tree.element_count(), 2);
        let report = tree.sync_from_gis(&[GisElementSnapshot::builtin(
            "S-1",
            ElementKind::Point,
            "一号",
            "图层",
            "一组",
        )]);
        assert_eq!(report.removed, 1);
        assert!(tree.element(&BusinessId::from("S-1")).is_some());
    }

    #[test]
    fn should_inherit_font_colour_from_parent() {
        let mut tree = ControlTree::new(ControlConfig::builtin());
        tree.add_element(test_element("F-1", "point", "L", "G"))
            .unwrap();
        tree.add_element(test_element("F-2", "area", "L", "G"))
            .unwrap();
        let field_key = tree
            .root()
            .all_nodes()
            .into_iter()
            .find(|node| matches!(node.kind, ControlNodeKind::Field { .. }))
            .unwrap()
            .key
            .clone();
        let value_key = tree
            .root()
            .find(&field_key)
            .unwrap()
            .children
            .first()
            .unwrap()
            .key
            .clone();
        let red = FontColor::rgba(1.0, 0.0, 0.0, 1.0);
        tree.set_node_font_color(&field_key, Some(red)).unwrap();
        assert_eq!(tree.effective_font_color(&value_key), Some(red));
        tree.set_node_font_color(&value_key, Some(FontColor::rgba(0.0, 1.0, 0.0, 1.0)))
            .unwrap();
        assert_eq!(
            tree.effective_font_color(&value_key),
            Some(FontColor::rgba(0.0, 1.0, 0.0, 1.0))
        );
    }

    #[test]
    fn should_batch_controls_in_one_revision() {
        let mut tree = ControlTree::new(ControlConfig::builtin());
        let report = tree.add_elements(
            vec![
                test_element("B-1", "point", "L", "G"),
                test_element("B-2", "point", "L", "G"),
            ],
            BatchOptions::default(),
        );
        assert!(report.is_ok());
        let revision = tree.revision();
        tree.set_visibility(&[BusinessId::from("B-1"), BusinessId::from("B-2")], false);
        assert!(tree.revision() > revision);
        assert!(!tree.is_visible(&BusinessId::from("B-1")));
    }
    #[test]
    fn should_handle_four_thousand_business_elements() {
        let mut tree = ControlTree::new(ControlConfig::builtin());
        let elements = (0..4000)
            .map(|index| {
                test_element(
                    &format!("BULK-{index}"),
                    if index % 2 == 0 { "point" } else { "area" },
                    "批量图层",
                    "批量组",
                )
            })
            .collect::<Vec<_>>();
        let report = tree.add_elements(elements, BatchOptions::default());
        assert!(report.is_ok(), "{:?}", report.failed);
        assert_eq!(tree.element_count(), 4000);
        let mask = tree.visibility_mask();
        assert_eq!(mask.hidden_count(), 0);
    }
    #[test]
    fn should_collapse_all_expanded_nodes() {
        let mut tree = ControlTree::new(ControlConfig::builtin());
        tree.add_element(test_element("T-1", "point", "basic", "g1"))
            .unwrap();
        let key = tree.root().children[0].key.clone();
        tree.set_expanded(key.clone(), true);
        assert!(tree.is_expanded(&key));
        tree.collapse_all();
        assert!(tree.expanded_keys().is_empty());
        assert!(!tree.is_expanded(&key));
    }
    #[test]
    fn should_expand_the_path_of_a_newly_synced_element() {
        let mut tree = ControlTree::new(ControlConfig::builtin());
        tree.sync_from_gis(&[GisElementSnapshot::builtin(
            "S-1",
            ElementKind::Point,
            "one",
            "layer",
            "group",
        )]);
        tree.collapse_all();
        assert!(tree.expanded_keys().is_empty());
        tree.sync_from_gis(&[
            GisElementSnapshot::builtin("S-1", ElementKind::Point, "one", "layer", "group"),
            GisElementSnapshot::builtin("S-2", ElementKind::Point, "two", "layer", "group"),
        ]);
        assert!(
            !tree.expanded_keys().is_empty(),
            "a newly added element must reveal its tree path"
        );
    }
}

use std::collections::{BTreeMap, HashSet};

use ew_gis::scene::plot::{BusinessId, ElementKind};

/// A stable field identifier. Field ids never depend on a display label.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct FieldId(pub u64);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct FieldGroupId(pub u64);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct AttributeTemplateId(pub u64);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FieldValueType {
    Text,
    Integer,
    Number,
    Bool,
    Enum,
}

#[derive(Clone, Debug)]
pub struct FieldGroup {
    pub id: FieldGroupId,
    pub parent: Option<FieldGroupId>,
    pub key: String,
    pub label: String,
    pub order: i32,
}

#[derive(Clone, Debug)]
pub struct FieldDef {
    pub id: FieldId,
    pub group: Option<FieldGroupId>,
    pub key: String,
    pub label: String,
    pub value_type: FieldValueType,
    pub groupable: bool,
    pub order: i32,
}

#[derive(Clone, Debug, Default)]
pub struct FieldCatalog {
    pub groups: BTreeMap<FieldGroupId, FieldGroup>,
    pub fields: BTreeMap<FieldId, FieldDef>,
}

impl FieldCatalog {
    pub fn builtin() -> Self {
        let mut catalog = Self::default();
        catalog.add_group(FieldGroup {
            id: FieldGroupId(1),
            parent: None,
            key: "identity".to_string(),
            label: "标识".to_string(),
            order: 0,
        });
        catalog.add_group(FieldGroup {
            id: FieldGroupId(2),
            parent: None,
            key: "organization".to_string(),
            label: "归属".to_string(),
            order: 1,
        });
        for (id, group, key, label, type_, groupable, order) in [
            (
                crate::builtin::BUSINESS,
                FieldGroupId(1),
                "business",
                "业务编号",
                FieldValueType::Text,
                false,
                0,
            ),
            (
                crate::builtin::KIND,
                FieldGroupId(1),
                "kind",
                "类型",
                FieldValueType::Enum,
                true,
                1,
            ),
            (
                crate::builtin::LABEL,
                FieldGroupId(1),
                "label",
                "名称",
                FieldValueType::Text,
                false,
                2,
            ),
            (
                crate::builtin::LAYER,
                FieldGroupId(2),
                "layer",
                "图层",
                FieldValueType::Text,
                true,
                0,
            ),
            (
                crate::builtin::GROUP,
                FieldGroupId(2),
                "group",
                "分组",
                FieldValueType::Text,
                true,
                1,
            ),
        ] {
            catalog.add_field(FieldDef {
                id,
                group: Some(group),
                key: key.to_string(),
                label: label.to_string(),
                value_type: type_,
                groupable,
                order,
            });
        }
        catalog
    }

    pub fn add_group(&mut self, group: FieldGroup) {
        self.groups.insert(group.id, group);
    }

    pub fn add_field(&mut self, field: FieldDef) {
        self.fields.insert(field.id, field);
    }

    pub fn field(&self, id: FieldId) -> Option<&FieldDef> {
        self.fields.get(&id)
    }

    pub fn group_path(&self, group: Option<FieldGroupId>) -> Vec<FieldGroupId> {
        let mut path = Vec::new();
        let mut current = group;
        let mut steps = 0;
        while let Some(id) = current {
            path.push(id);
            current = self.groups.get(&id).and_then(|group| group.parent);
            steps += 1;
            if steps > 64 {
                break;
            }
        }
        path.reverse();
        path
    }

    /// Fields in the field hierarchy's display order.
    pub fn ordered_fields(&self) -> Vec<FieldId> {
        let mut result = Vec::new();
        let mut roots: Vec<_> = self
            .groups
            .values()
            .filter(|group| group.parent.is_none())
            .map(|group| group.id)
            .collect();
        roots.sort_by_key(|id| {
            self.groups
                .get(id)
                .map(|group| group.order)
                .unwrap_or(i32::MAX)
        });
        for root in roots {
            self.collect_group_fields(root, &mut result);
        }
        for field in self.fields.values() {
            if field.group.is_none() && !result.contains(&field.id) {
                result.push(field.id);
            }
        }
        result
    }

    fn collect_group_fields(&self, group: FieldGroupId, result: &mut Vec<FieldId>) {
        let mut groups: Vec<_> = self
            .groups
            .values()
            .filter(|candidate| candidate.parent == Some(group))
            .map(|candidate| candidate.id)
            .collect();
        groups.sort_by_key(|id| {
            self.groups
                .get(id)
                .map(|group| group.order)
                .unwrap_or(i32::MAX)
        });
        let mut fields: Vec<_> = self
            .fields
            .values()
            .filter(|field| field.group == Some(group))
            .collect();
        fields.sort_by_key(|field| field.order);
        for field in fields {
            result.push(field.id);
        }
        for group in groups {
            self.collect_group_fields(group, result);
        }
    }

    pub fn validate(&self) -> Result<(), String> {
        for group in self.groups.values() {
            let mut current = Some(group.id);
            let mut steps = 0;
            let mut seen = HashSet::new();
            while let Some(id) = current {
                if !seen.insert(id) {
                    return Err(format!("field group cycle at {id:?}"));
                }
                current = self.groups.get(&id).and_then(|group| group.parent);
                steps += 1;
                if steps > 64 {
                    return Err("field group hierarchy too deep".to_string());
                }
            }
        }
        for field in self.fields.values() {
            if let Some(group) = field.group {
                if !self.groups.contains_key(&group) {
                    return Err(format!("field {:?} references missing group", field.id));
                }
            }
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum AttributeValue {
    Unset,
    Text(String),
    Enum(String),
    Integer(i64),
    Number(f64),
    Bool(bool),
}

impl Default for AttributeValue {
    fn default() -> Self {
        Self::Unset
    }
}

impl AttributeValue {
    pub fn key(&self) -> String {
        match self {
            Self::Unset => "unset".to_string(),
            Self::Text(value) | Self::Enum(value) => format!("text:{value}"),
            Self::Integer(value) => format!("int:{value}"),
            Self::Number(value) => format!("num:{value}"),
            Self::Bool(value) => format!("bool:{value}"),
        }
    }

    pub fn display_value(&self) -> String {
        match self {
            Self::Unset => "未设置".to_string(),
            Self::Text(value) | Self::Enum(value) => value.clone(),
            Self::Integer(value) => value.to_string(),
            Self::Number(value) => value.to_string(),
            Self::Bool(value) => value.to_string(),
        }
    }
}

pub type DisplayValue = String;

#[derive(Clone, Debug)]
pub struct AttributeTemplate {
    pub id: AttributeTemplateId,
    pub name: String,
    pub fields: Vec<FieldId>,
    /// The element node's display name comes from exactly this one field.
    pub display_name_field: FieldId,
}

#[derive(Clone, Debug)]
pub struct ControlElement {
    pub business_id: BusinessId,
    pub kind: ElementKind,
    pub template: AttributeTemplateId,
    pub display_name_field: FieldId,
    pub attributes: BTreeMap<FieldId, AttributeValue>,
}

impl ControlElement {
    pub fn from_builtin_snapshot(
        snapshot: &crate::GisElementSnapshot,
        template: AttributeTemplateId,
    ) -> Self {
        Self {
            business_id: snapshot.business_id.clone(),
            kind: snapshot.kind,
            template,
            display_name_field: crate::builtin::BUSINESS,
            attributes: snapshot.attributes.clone(),
        }
    }
}

/// Stable node key. It is independent of the runtime tree allocation.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum ControlNodeKey {
    Root,
    Field {
        parent: Box<ControlNodeKey>,
        field: FieldId,
    },
    Value {
        parent: Box<ControlNodeKey>,
        field: FieldId,
        value: String,
    },
    Element {
        parent: Box<ControlNodeKey>,
        business_id: BusinessId,
    },
}

impl ControlNodeKey {
    pub fn parent(&self) -> Option<ControlNodeKey> {
        match self {
            Self::Root => None,
            Self::Field { parent, .. }
            | Self::Value { parent, .. }
            | Self::Element { parent, .. } => Some((**parent).clone()),
        }
    }

    pub fn is_descendant_of(&self, ancestor: &ControlNodeKey) -> bool {
        if self == ancestor {
            return true;
        }
        let mut current = self.parent();
        while let Some(key) = current {
            if &key == ancestor {
                return true;
            }
            current = key.parent();
        }
        false
    }

    pub fn is_element(&self) -> bool {
        matches!(self, Self::Element { .. })
    }

    pub fn business_id(&self) -> Option<&BusinessId> {
        match self {
            Self::Element { business_id, .. } => Some(business_id),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ControlNodeKind {
    Root,
    Field { field: FieldId },
    Value { field: FieldId, value: DisplayValue },
    Element { business_id: BusinessId },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NodeVisibility {
    Visible,
    Hidden,
    Mixed,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FontColor {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}

impl FontColor {
    pub fn rgba(r: f32, g: f32, b: f32, a: f32) -> Self {
        Self { r, g, b, a }
    }

    pub fn to_array(self) -> [f32; 4] {
        [self.r, self.g, self.b, self.a]
    }
}

#[derive(Clone, Debug)]
pub struct ControlNode {
    pub key: ControlNodeKey,
    /// Single-field label. Never constructed by concatenating field values.
    pub label: String,
    pub kind: ControlNodeKind,
    pub children: Vec<ControlNode>,
    pub total_elements: usize,
    pub visible_elements: usize,
    pub visibility: NodeVisibility,
    pub font_color: Option<FontColor>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct VisibilityReport {
    pub changed: usize,
    pub revision: u64,
}

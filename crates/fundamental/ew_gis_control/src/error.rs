use ew_gis::scene::plot::BusinessId;
use thiserror::Error;

use crate::FieldId;

pub type ControlResult<T> = Result<T, ControlError>;

#[derive(Clone, Debug, Error, PartialEq, Eq)]
pub enum ControlError {
    #[error("business id is empty")]
    InvalidBusinessId,
    #[error("business id already exists: {0}")]
    DuplicateBusinessId(BusinessId),
    #[error("business id not found: {0}")]
    ElementNotFound(BusinessId),
    #[error("field not found: {0:?}")]
    FieldNotFound(FieldId),
    #[error("template not found: {0:?}")]
    TemplateNotFound(crate::AttributeTemplateId),
    #[error("control tree node not found: {0:?}")]
    NodeNotFound(crate::ControlNodeKey),
    #[error("invalid control tree: {0}")]
    InvalidTree(String),
}

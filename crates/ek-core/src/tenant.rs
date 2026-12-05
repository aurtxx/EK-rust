use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Typed tenant context derived from the authenticated user's session.
/// Every repository query touching tenant-scoped tables must require `&TenantCtx`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct TenantCtx {
    pub organization_id: Uuid,
}

impl TenantCtx {
    pub fn new(organization_id: Uuid) -> Self {
        Self { organization_id }
    }

    pub fn org_id(&self) -> Uuid {
        self.organization_id
    }
}

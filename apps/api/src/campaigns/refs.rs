//! A contact's campaign history, for the contact detail panel.

use sqlx::PgExecutor;
use uuid::Uuid;

use crate::contacts::CampaignRef;
use crate::error::ApiResult;
use crate::tenancy::OrgId;

pub async fn for_contact(
    db: impl PgExecutor<'_>,
    org: &OrgId,
    contact: Uuid,
) -> ApiResult<Vec<CampaignRef>> {
    Ok(sqlx::query!(
        "SELECT r.campaign_id, c.name, r.status, r.updated_at
         FROM campaign_recipients r JOIN campaigns c ON c.organization_id = r.organization_id AND c.id = r.campaign_id
         WHERE r.organization_id = $1 AND r.contact_id = $2
         ORDER BY r.updated_at DESC",
        org.as_uuid(),
        contact
    )
    .fetch_all(db)
    .await?
    .into_iter()
    .map(|r| CampaignRef {
        id: r.campaign_id,
        name: r.name,
        status: if r.status == "sending" { "queued".into() } else { r.status },
        at: r.updated_at,
    })
    .collect())
}

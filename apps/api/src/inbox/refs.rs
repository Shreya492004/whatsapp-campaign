//! A contact's conversations, for the contact detail panel.

use sqlx::PgExecutor;
use uuid::Uuid;

use crate::contacts::ConversationRef;
use crate::error::ApiResult;
use crate::tenancy::OrgId;

pub async fn for_contact(
    db: impl PgExecutor<'_>,
    org: &OrgId,
    contact: Uuid,
) -> ApiResult<Vec<ConversationRef>> {
    Ok(sqlx::query_as!(
        ConversationRef,
        "SELECT id, status, last_message_at, last_message_preview AS preview FROM conversations
         WHERE organization_id = $1 AND contact_id = $2 ORDER BY last_message_at DESC",
        org.as_uuid(),
        contact
    )
    .fetch_all(db)
    .await?)
}

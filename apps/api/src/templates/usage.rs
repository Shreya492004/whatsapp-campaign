//! Where templates reference contact data (contactUsage.ts fieldUsage).

use sqlx::PgConnection;

use crate::error::ApiResult;
use crate::tenancy::OrgId;

/// Templates whose variables read `source` (e.g. "field.city").
pub async fn field_usage(
    conn: &mut PgConnection,
    org: &OrgId,
    source: &str,
) -> ApiResult<Vec<String>> {
    let names = sqlx::query_scalar!(
        "SELECT name FROM message_templates
         WHERE organization_id = $1 AND variables @> jsonb_build_array(jsonb_build_object('source', $2::text))
         ORDER BY created_at",
        org.as_uuid(),
        source
    )
    .fetch_all(&mut *conn)
    .await?;
    Ok(names
        .into_iter()
        .map(|n| format!("template \"{n}\""))
        .collect())
}

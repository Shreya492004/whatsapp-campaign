//! services/contactUsage.ts — where tags, custom fields and saved lists are
//! used. Deleting something still referenced would silently change who
//! receives messages, so deletion is blocked and the message names what has
//! to change first. Each module that references these adds its check here.

use sqlx::PgConnection;
use uuid::Uuid;

use crate::contacts::repo;
use crate::error::{ApiError, ApiResult};
use crate::rules::segments::needs_value;
use crate::tenancy::OrgId;

pub async fn tag_usage(
    conn: &mut PgConnection,
    org: &OrgId,
    tag_id: Uuid,
) -> ApiResult<Vec<String>> {
    let id = tag_id.to_string();
    let mut out: Vec<String> = repo::segments(&mut *conn, org)
        .await?
        .into_iter()
        .filter(|s| {
            s.groups
                .iter()
                .flatten()
                .any(|r| r.attribute == "tag" && needs_value(r.operator) && r.value == id)
        })
        .map(|s| format!("saved list \"{}\"", s.name))
        .collect();
    out.extend(crate::automation::usage::tag_usage(conn, org, tag_id).await?);
    out.extend(crate::campaigns::usage::tag_usage(conn, org, tag_id).await?);
    Ok(out)
}

pub async fn field_usage(
    conn: &mut PgConnection,
    org: &OrgId,
    key: &str,
) -> ApiResult<Vec<String>> {
    let source = format!("field.{key}");
    let mut out = crate::templates::usage::field_usage(conn, org, &source).await?;
    out.extend(
        repo::segments(&mut *conn, org)
            .await?
            .into_iter()
            .filter(|s| s.groups.iter().flatten().any(|r| r.attribute == source))
            .map(|s| format!("saved list \"{}\"", s.name)),
    );
    out.extend(crate::automation::usage::field_usage(conn, org, key).await?);
    out.extend(crate::campaigns::usage::field_usage(conn, org, &source).await?);
    Ok(out)
}

pub async fn segment_usage(
    conn: &mut PgConnection,
    org: &OrgId,
    segment_id: Uuid,
) -> ApiResult<Vec<String>> {
    let mut out = crate::automation::usage::segment_usage(conn, org, segment_id).await?;
    out.extend(crate::campaigns::usage::segment_usage(conn, org, segment_id).await?);
    Ok(out)
}

/// `requireUnused`.
pub fn require_unused(what: &str, usage: &[String]) -> ApiResult<()> {
    if usage.is_empty() {
        return Ok(());
    }
    let shown = usage.iter().take(3).cloned().collect::<Vec<_>>().join(", ");
    let more = if usage.len() > 3 {
        format!(" and {} more", usage.len() - 3)
    } else {
        String::new()
    };
    let those = if usage.len() > 1 { "those" } else { "that" };
    Err(ApiError::conflict(format!(
        "{what} is used by {shown}{more}. Change {those} first."
    ))
    .with_code("in_use"))
}

#[cfg(test)]
mod tests {
    use super::require_unused;

    #[test]
    fn message_like_the_web() {
        assert!(require_unused("x", &[]).is_ok());
        let one = require_unused("The tag \"VIP\"", &["saved list \"A\"".into()]).unwrap_err();
        assert_eq!(
            one.message(),
            "The tag \"VIP\" is used by saved list \"A\". Change that first."
        );
        let many: Vec<String> = (1..=5).map(|i| format!("campaign \"{i}\"")).collect();
        let err = require_unused("The field \"City\"", &many).unwrap_err();
        assert_eq!(
            err.message(),
            "The field \"City\" is used by campaign \"1\", campaign \"2\", campaign \"3\" and 2 more. Change those first."
        );
    }
}

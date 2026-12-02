//! Where sequences, routing rules and chatbots reference tags, fields, saved
//! lists, saved replies and chatbots (contactUsage.ts, chatbotUsage).

use sqlx::PgConnection;
use uuid::Uuid;

use crate::error::ApiResult;
use crate::rules::automation::Condition;
use crate::rules::chatbot::Block;
use crate::sequences::Entry;
use crate::tenancy::OrgId;

async fn bots_using(
    conn: &mut PgConnection,
    org: &OrgId,
    uses: impl Fn(&Block) -> bool,
) -> ApiResult<Vec<String>> {
    Ok(crate::chatbots::service::all(conn, org)
        .await?
        .into_iter()
        .filter(|b| b.blocks.iter().any(&uses))
        .map(|b| format!("chatbot \"{}\"", b.name))
        .collect())
}

fn data<'a>(b: &'a Block, key: &str) -> &'a str {
    b.data[key].as_str().unwrap_or("")
}

pub async fn tag_usage(
    conn: &mut PgConnection,
    org: &OrgId,
    tag_id: Uuid,
) -> ApiResult<Vec<String>> {
    let id = tag_id.to_string();
    let mut out: Vec<String> = crate::sequences::engine::sequences(&mut *conn, org)
        .await?
        .into_iter()
        .filter(|s| matches!(&s.entry, Entry::Tag { tag_id } if *tag_id == id))
        .map(|s| format!("sequence \"{}\"", s.name))
        .collect();
    out.extend(
        crate::routing::service::rules(&mut *conn, org)
            .await?
            .into_iter()
            .filter(|r| matches!(&r.condition, Condition::Tag { tag_id } if *tag_id == id))
            .map(|r| format!("routing rule \"{}\"", r.name)),
    );
    out.extend(
        bots_using(conn, org, |b| {
            (b.kind == "tag" && data(b, "tagId") == id)
                || (b.kind == "condition" && data(b, "subject") == "tag" && data(b, "tagId") == id)
        })
        .await?,
    );
    Ok(out)
}

pub async fn field_usage(
    conn: &mut PgConnection,
    org: &OrgId,
    key: &str,
) -> ApiResult<Vec<String>> {
    let mut out: Vec<String> = crate::routing::service::rules(&mut *conn, org)
        .await?
        .into_iter()
        .filter(|r| matches!(&r.condition, Condition::Field { key: k, .. } if k == key))
        .map(|r| format!("routing rule \"{}\"", r.name))
        .collect();
    let placeholder = format!("{{{key}}}");
    out.extend(
        bots_using(conn, org, |b| {
            (b.kind == "question" && data(b, "saveTo") == key)
                || (b.kind == "set_field" && data(b, "fieldKey") == key)
                || (b.kind == "condition" && data(b, "subject") == "field" && data(b, "fieldKey") == key)
                // Placeholders such as {city} inside message text.
                || b.data.as_object().is_some_and(|o| {
                    o.values().any(|v| v.as_str().is_some_and(|s| s.contains(&placeholder)))
                })
        })
        .await?,
    );
    Ok(out)
}

pub async fn segment_usage(
    conn: &mut PgConnection,
    org: &OrgId,
    segment_id: Uuid,
) -> ApiResult<Vec<String>> {
    let id = segment_id.to_string();
    Ok(crate::sequences::engine::sequences(conn, org)
        .await?
        .into_iter()
        .filter(|s| matches!(&s.entry, Entry::Segment { segment_id } if *segment_id == id))
        .map(|s| format!("sequence \"{}\"", s.name))
        .collect())
}

/// Keyword actions that send this saved reply.
pub async fn saved_reply_usage(
    conn: &mut PgConnection,
    org: &OrgId,
    reply_id: Uuid,
) -> ApiResult<i64> {
    Ok(sqlx::query_scalar!(
        r#"SELECT count(*) AS "n!" FROM keyword_actions WHERE organization_id = $1 AND saved_reply_id = $2"#,
        org.as_uuid(),
        reply_id
    )
    .fetch_one(&mut *conn)
    .await?)
}

/// `chatbotUsage`: rules and keyword actions that start this bot.
pub async fn chatbot_usage(
    conn: &mut PgConnection,
    org: &OrgId,
    bot_id: Uuid,
) -> ApiResult<Vec<String>> {
    let mut out: Vec<String> = sqlx::query_scalar!(
        "SELECT name FROM workflows WHERE organization_id = $1 AND config ->> 'chatbotId' = $2 ORDER BY position",
        org.as_uuid(),
        bot_id.to_string()
    )
    .fetch_all(&mut *conn)
    .await?
    .into_iter()
    .map(|n| format!("rule \"{n}\""))
    .collect();
    out.extend(
        sqlx::query_scalar!(
            "SELECT keywords FROM keyword_actions WHERE organization_id = $1 AND chatbot_id = $2 ORDER BY position",
            org.as_uuid(),
            bot_id
        )
        .fetch_all(&mut *conn)
        .await?
        .into_iter()
        .map(|k| format!("keyword action \"{}\"", k.join(", "))),
    );
    Ok(out)
}

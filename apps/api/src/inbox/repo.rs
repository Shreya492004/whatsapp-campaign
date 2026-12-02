use std::collections::HashMap;

use chrono::{DateTime, Utc};
use sqlx::{PgConnection, PgExecutor};
use uuid::Uuid;

use crate::error::ApiResult;
use crate::inbox::{Conversation, ConversationNote, InboxSettings, Message, Rating};
use crate::tenancy::OrgId;

pub async fn settings(db: impl PgExecutor<'_>, org: &OrgId) -> ApiResult<InboxSettings> {
    let r = sqlx::query!(
        "SELECT mask_phones_for_agents, reply_target_minutes, rating_enabled, rating_question
         FROM organizations WHERE id = $1",
        org.as_uuid()
    )
    .fetch_one(db)
    .await?;
    Ok(InboxSettings {
        mask_phones_for_agents: r.mask_phones_for_agents,
        reply_target_minutes: r.reply_target_minutes.map(i64::from),
        rating_enabled: r.rating_enabled,
        rating_question: r.rating_question,
    })
}

pub async fn save_settings(
    db: impl PgExecutor<'_>,
    org: &OrgId,
    s: &InboxSettings,
) -> ApiResult<()> {
    sqlx::query!(
        "UPDATE organizations SET mask_phones_for_agents = $2, reply_target_minutes = $3,
                rating_enabled = $4, rating_question = $5
         WHERE id = $1",
        org.as_uuid(),
        s.mask_phones_for_agents,
        s.reply_target_minutes.map(|m| m as i32),
        s.rating_enabled,
        s.rating_question
    )
    .execute(db)
    .await?;
    Ok(())
}

struct ConvRow {
    id: Uuid,
    contact_id: Uuid,
    account_id: Option<Uuid>,
    status: String,
    assignee_member_id: Option<Uuid>,
    labels: Vec<String>,
    unread: i32,
    last_message_at: DateTime<Utc>,
    last_message_preview: String,
    last_customer_message_at: Option<DateTime<Utc>>,
    first_response_ms: Option<i64>,
    resolved_at: Option<DateTime<Utc>>,
    blocked: bool,
    favorite_by: Vec<Uuid>,
}

impl ConvRow {
    fn into_conv(self, ratings: Vec<Rating>) -> Conversation {
        Conversation {
            id: self.id,
            contact_id: self.contact_id,
            account_id: self.account_id.map(|a| a.to_string()).unwrap_or_default(),
            status: self.status,
            assignee_id: self.assignee_member_id,
            labels: self.labels,
            unread: self.unread,
            last_message_at: self.last_message_at,
            last_message_preview: self.last_message_preview,
            last_customer_message_at: self.last_customer_message_at,
            first_response_ms: self.first_response_ms,
            resolved_at: self.resolved_at,
            favorite_by: self.favorite_by,
            blocked: self.blocked,
            ratings,
        }
    }
}

async fn ratings(
    db: impl PgExecutor<'_>,
    org: &OrgId,
    only: Option<Uuid>,
) -> ApiResult<HashMap<Uuid, Vec<Rating>>> {
    let rows = sqlx::query!(
        "SELECT id, conversation_id, asked_at, agent_member_id, score, rated_at FROM conversation_ratings
         WHERE organization_id = $1 AND ($2::uuid IS NULL OR conversation_id = $2)
         ORDER BY asked_at, id",
        org.as_uuid(),
        only
    )
    .fetch_all(db)
    .await?;
    let mut out: HashMap<Uuid, Vec<Rating>> = HashMap::new();
    for r in rows {
        out.entry(r.conversation_id).or_default().push(Rating {
            id: r.id,
            asked_at: r.asked_at,
            agent_id: r.agent_member_id.map(|a| a.to_string()).unwrap_or_default(),
            score: r.score,
            rated_at: r.rated_at,
        });
    }
    Ok(out)
}

/// Every conversation of the business, newest activity first.
pub async fn conversations(
    conn: &mut PgConnection,
    org: &OrgId,
    only: Option<Uuid>,
) -> ApiResult<Vec<Conversation>> {
    let rows = sqlx::query_as!(
        ConvRow,
        r#"SELECT c.id, c.contact_id, c.account_id, c.status, c.assignee_member_id, c.labels, c.unread,
                  c.last_message_at, c.last_message_preview, c.last_customer_message_at, c.first_response_ms,
                  c.resolved_at, c.blocked,
                  COALESCE((SELECT array_agg(f.member_id) FROM conversation_favorites f
                            WHERE f.organization_id = c.organization_id AND f.conversation_id = c.id), '{}') AS "favorite_by!"
           FROM conversations c
           WHERE c.organization_id = $1 AND ($2::uuid IS NULL OR c.id = $2)
           ORDER BY c.last_message_at DESC, c.id"#,
        org.as_uuid(),
        only
    )
    .fetch_all(&mut *conn)
    .await?;
    let mut ratings = ratings(&mut *conn, org, only).await?;
    Ok(rows
        .into_iter()
        .map(|r| {
            let rt = ratings.remove(&r.id).unwrap_or_default();
            r.into_conv(rt)
        })
        .collect())
}

pub async fn conversation(
    conn: &mut PgConnection,
    org: &OrgId,
    id: Uuid,
) -> ApiResult<Option<Conversation>> {
    Ok(conversations(conn, org, Some(id)).await?.into_iter().next())
}

pub async fn messages(
    db: impl PgExecutor<'_>,
    org: &OrgId,
    conversation: Option<Uuid>,
) -> ApiResult<Vec<Message>> {
    Ok(sqlx::query_as!(
        Message,
        "SELECT id, conversation_id, direction, text, at, status, author, template_name FROM messages
         WHERE organization_id = $1 AND ($2::uuid IS NULL OR conversation_id = $2)
         ORDER BY at, id",
        org.as_uuid(),
        conversation
    )
    .fetch_all(db)
    .await?)
}

pub async fn notes(
    db: impl PgExecutor<'_>,
    org: &OrgId,
    conversation: Option<Uuid>,
) -> ApiResult<Vec<ConversationNote>> {
    Ok(sqlx::query!(
        "SELECT id, conversation_id, author_member_id, author, text, at, mentions FROM conversation_notes
         WHERE organization_id = $1 AND ($2::uuid IS NULL OR conversation_id = $2)
         ORDER BY at, id",
        org.as_uuid(),
        conversation
    )
    .fetch_all(db)
    .await?
    .into_iter()
    .map(|r| ConversationNote {
        id: r.id,
        conversation_id: r.conversation_id,
        author_id: r.author_member_id.map(|a| a.to_string()).unwrap_or_default(),
        author: r.author,
        text: r.text,
        at: r.at,
        mentions: r.mentions,
    })
    .collect())
}

pub struct NewMessage<'a> {
    pub conversation: Uuid,
    pub direction: &'a str,
    pub text: &'a str,
    pub status: Option<&'a str>,
    pub author: Option<&'a str>,
    pub author_member: Option<Uuid>,
    pub template_name: Option<&'a str>,
    pub provider_message_id: Option<&'a str>,
}

pub async fn insert_message(
    db: impl PgExecutor<'_>,
    org: &OrgId,
    m: NewMessage<'_>,
) -> ApiResult<Option<Uuid>> {
    Ok(sqlx::query_scalar!(
        "INSERT INTO messages (organization_id, conversation_id, direction, text, status, author, author_member_id,
                               template_name, provider_message_id)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)
         ON CONFLICT (provider_message_id) DO NOTHING
         RETURNING id",
        org.as_uuid(),
        m.conversation,
        m.direction,
        m.text,
        m.status,
        m.author,
        m.author_member,
        m.template_name,
        m.provider_message_id
    )
    .fetch_optional(db)
    .await?)
}

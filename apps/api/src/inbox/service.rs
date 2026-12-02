//! services/inboxService.ts on the server, with the same messages. Messages
//! are sent through Meta before they are stored; delivery and read receipts
//! arrive by webhook.

use std::collections::{HashMap, HashSet};

use chrono::Utc;
use serde::{Deserialize, Deserializer, Serialize};
use uuid::Uuid;

use crate::audit;
use crate::contacts::repo as contacts;
use crate::contacts::service::{masked, phone_hidden};
use crate::entitlements;
use crate::error::{ApiError, ApiResult};
use crate::inbox::{
    repo, Conversation, ConversationNote, InboxRow, InboxSettings, InboxSnapshot, Message,
    RatingOutcome, ThreadSnapshot, INBOX_LABELS,
};
use crate::integrations::meta::{Ctx, OutboundMessage};
use crate::permissions::{has_permission, Permission, Role};
use crate::rules::audience::{fill_placeholders, resolve_source};
use crate::rules::inbox::{
    is_overdue, is_window_open, mentions_in, waiting_since, MentionCandidate, WaitingMessage,
    AUTOMATIC_AUTHOR, SERVICE_WINDOW,
};
use crate::rules::phone::mask_phone;
use crate::state::AppState;
use crate::team::dto::{Member, MemberStatus};
use crate::tenancy::{OrgCtx, OrgId};

fn not_found() -> ApiError {
    ApiError::not_found("Conversation not found.")
}

/// Agents see their own and unassigned conversations; inbox:all sees everything.
fn can_see(ctx: &OrgCtx, c: &Conversation) -> bool {
    ctx.can(Permission::InboxAll) || c.assignee_id.is_none_or(|a| a == ctx.actor.id)
}

async fn find_visible(
    conn: &mut sqlx::PgConnection,
    ctx: &OrgCtx,
    id: Uuid,
) -> ApiResult<Conversation> {
    match repo::conversation(conn, ctx.org(), id).await? {
        Some(c) if can_see(ctx, &c) => Ok(c),
        _ => Err(not_found()),
    }
}

fn waiting_of(c: &Conversation, msgs: &[Message]) -> Option<chrono::DateTime<Utc>> {
    let w: Vec<WaitingMessage> = msgs
        .iter()
        .map(|m| WaitingMessage {
            inbound: m.direction == "in",
            at: m.at,
            author: m.author.as_deref(),
        })
        .collect();
    waiting_since(&c.status, c.blocked, &w)
}

/// Members who handle conversations (owners, admins, agents), active only.
pub async fn inbox_members(conn: &mut sqlx::PgConnection, org: &OrgId) -> ApiResult<Vec<Member>> {
    Ok(crate::team::repo::list_members(conn, org)
        .await?
        .into_iter()
        .filter(|m| {
            m.status == MemberStatus::Active
                && matches!(m.role, Role::Owner | Role::Admin | Role::Agent)
        })
        .collect())
}

#[derive(Debug, Clone, Copy, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum View {
    Inbox,
    Assigned,
    History,
}

pub async fn list(state: &AppState, ctx: &OrgCtx, view: View) -> ApiResult<InboxSnapshot> {
    let mut conn = state.db.acquire().await?;
    let settings = repo::settings(&mut *conn, ctx.org()).await?;
    let hide = phone_hidden(state, ctx).await?;
    let all_contacts: HashMap<Uuid, crate::contacts::Contact> =
        contacts::list(&mut *conn, ctx.org())
            .await?
            .into_iter()
            .map(|c| (c.id, c))
            .collect();
    let mut by_conv: HashMap<Uuid, Vec<Message>> = HashMap::new();
    for m in repo::messages(&mut *conn, ctx.org(), None).await? {
        by_conv.entry(m.conversation_id).or_default().push(m);
    }
    let mentioned: HashSet<Uuid> = repo::notes(&mut *conn, ctx.org(), None)
        .await?
        .into_iter()
        .filter(|n| n.mentions.contains(&ctx.actor.id))
        .map(|n| n.conversation_id)
        .collect();
    let now = Utc::now();
    let rows = repo::conversations(&mut conn, ctx.org(), None)
        .await?
        .into_iter()
        .filter(|c| can_see(ctx, c))
        .filter(|c| match view {
            View::History => c.status == "resolved",
            View::Assigned => c.assignee_id == Some(ctx.actor.id) && c.status != "resolved",
            View::Inbox => c.status != "resolved",
        })
        .map(|c| {
            let msgs = by_conv.get(&c.id).map(Vec::as_slice).unwrap_or(&[]);
            let last = msgs
                .iter()
                .rfind(|m| m.author.as_deref() != Some(AUTOMATIC_AUTHOR));
            let since = waiting_of(&c, msgs);
            let contact = all_contacts.get(&c.contact_id);
            let phone = contact.map(|x| x.phone.clone()).unwrap_or_default();
            InboxRow {
                contact_name: contact
                    .map(|x| x.name.clone())
                    .unwrap_or_else(|| "Unknown contact".into()),
                contact_phone: if hide { mask_phone(&phone) } else { phone },
                last_direction: last.map(|m| m.direction.clone()),
                favorite: c.favorite_by.contains(&ctx.actor.id),
                mentions_me: mentioned.contains(&c.id),
                window_open: is_window_open(c.last_customer_message_at, now),
                waiting_since: since,
                overdue: is_overdue(since, settings.reply_target_minutes, now),
                conversation: c,
            }
        })
        .collect();
    Ok(InboxSnapshot {
        conversations: rows,
        members: inbox_members(&mut conn, ctx.org()).await?,
        labels: INBOX_LABELS.to_vec(),
        settings,
    })
}

pub async fn thread(state: &AppState, ctx: &OrgCtx, id: Uuid) -> ApiResult<ThreadSnapshot> {
    let mut conn = state.db.acquire().await?;
    let mut c = find_visible(&mut conn, ctx, id).await?;
    if c.unread > 0 {
        sqlx::query!(
            "UPDATE conversations SET unread = 0 WHERE organization_id = $1 AND id = $2",
            ctx.org().as_uuid(),
            id
        )
        .execute(&mut *conn)
        .await?;
        c.unread = 0;
    }
    let contact = contacts::get(&mut *conn, ctx.org(), c.contact_id)
        .await?
        .ok_or_else(|| ApiError::not_found("Contact for this conversation was deleted."))?;
    let contact = if phone_hidden(state, ctx).await? {
        masked(contact)
    } else {
        contact
    };
    let settings = repo::settings(&mut *conn, ctx.org()).await?;
    let messages = repo::messages(&mut *conn, ctx.org(), Some(id)).await?;
    let since = waiting_of(&c, &messages);
    let now = Utc::now();
    let counts = sqlx::query!(
        r#"SELECT (SELECT count(*) FROM conversations WHERE organization_id = $1 AND contact_id = $2) AS "conversations!",
                  (SELECT count(*) FROM campaign_recipients WHERE organization_id = $1 AND contact_id = $2
                     AND status IN ('sent', 'delivered', 'read')) AS "campaign_messages!""#,
        ctx.org().as_uuid(),
        c.contact_id
    )
    .fetch_one(&mut *conn)
    .await?;
    Ok(ThreadSnapshot {
        contact_conversations: counts.conversations,
        contact_campaign_messages: counts.campaign_messages,
        window_open: is_window_open(c.last_customer_message_at, now),
        window_closes_at: c.last_customer_message_at.map(|t| t + SERVICE_WINDOW),
        waiting_since: since,
        overdue: is_overdue(since, settings.reply_target_minutes, now),
        notes: repo::notes(&mut *conn, ctx.org(), Some(id)).await?,
        messages,
        contact,
        conversation: c,
    })
}

/// Sends a message through the conversation's number and returns Meta's id.
async fn send_via_meta(
    state: &AppState,
    org: &OrgId,
    c: &Conversation,
    to: &str,
    message: &OutboundMessage,
) -> ApiResult<String> {
    let account = match Uuid::parse_str(&c.account_id).ok() {
        Some(a) => crate::whatsapp::repo::sending_account(&state.db, org, a).await?,
        None => None,
    };
    let Some(account) = account.filter(|a| a.status == "connected") else {
        return Err(ApiError::conflict(
            "This conversation's WhatsApp number isn't connected. Reconnect it to reply.",
        ));
    };
    let token = account
        .access_token_enc
        .as_deref()
        .and_then(|t| state.secrets.decrypt_string(t).ok())
        .unwrap_or_default();
    let sent = state
        .meta
        .send_message(
            &Ctx {
                waba_id: &account.waba_id,
                phone_number_id: &account.phone_number_id,
                access_token: &token,
            },
            to,
            message,
        )
        .await
        .map_err(crate::whatsapp::service::meta_error)?;
    Ok(sent.provider_message_id)
}

/// `pushMessage`: stores our message and updates the conversation (first
/// response time, assignee, reopening a resolved chat).
async fn push_message(
    state: &AppState,
    ctx: &OrgCtx,
    c: &Conversation,
    text: &str,
    template_name: Option<&str>,
    provider_id: &str,
) -> ApiResult<()> {
    let mut tx = state.db.begin().await?;
    let msgs = repo::messages(&mut *tx, ctx.org(), Some(c.id)).await?;
    let open = Conversation {
        status: "open".into(),
        blocked: false,
        ..c.clone()
    };
    let since = waiting_of(&open, &msgs);
    repo::insert_message(
        &mut *tx,
        ctx.org(),
        repo::NewMessage {
            conversation: c.id,
            direction: "out",
            text,
            status: Some("sent"),
            author: Some(&ctx.actor.name),
            author_member: Some(ctx.actor.id),
            template_name,
            provider_message_id: Some(provider_id),
        },
    )
    .await?;
    let first_response = c
        .first_response_ms
        .or_else(|| since.map(|s| (Utc::now() - s).num_milliseconds()));
    sqlx::query!(
        "UPDATE conversations
         SET last_message_at = now(), last_message_preview = $3, first_response_ms = $4,
             assignee_member_id = COALESCE(assignee_member_id, $5),
             status = CASE WHEN status = 'resolved' THEN 'open' ELSE status END
         WHERE organization_id = $1 AND id = $2",
        ctx.org().as_uuid(),
        c.id,
        text,
        first_response,
        ctx.actor.id
    )
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(())
}

async fn require_active(state: &AppState, org: &OrgId) -> ApiResult<()> {
    let mut conn = state.db.acquire().await?;
    entitlements::load(&mut conn, org)
        .await?
        .require_active_subscription()
}

pub async fn reply(state: &AppState, ctx: &OrgCtx, id: Uuid, text: &str) -> ApiResult<()> {
    require_active(state, ctx.org()).await?;
    let mut conn = state.db.acquire().await?;
    let c = find_visible(&mut conn, ctx, id).await?;
    if c.blocked {
        return Err(ApiError::conflict(
            "This contact is blocked. Unblock them to reply.",
        ));
    }
    let text = text.trim();
    if text.is_empty() {
        return Err(ApiError::validation("Type a message first."));
    }
    if text.chars().count() > 4096 {
        return Err(ApiError::validation(
            "WhatsApp messages can be at most 4,096 characters.",
        ));
    }
    if !is_window_open(c.last_customer_message_at, Utc::now()) {
        return Err(ApiError::conflict(
            "The 24-hour customer service window has closed. Send an approved template instead.",
        ));
    }
    let contact = contacts::get(&mut *conn, ctx.org(), c.contact_id)
        .await?
        .ok_or_else(not_found)?;
    drop(conn);
    let pid = send_via_meta(
        state,
        ctx.org(),
        &c,
        &contact.phone,
        &OutboundMessage::Text { body: text.into() },
    )
    .await?;
    push_message(state, ctx, &c, text, None, &pid).await
}

pub async fn send_template(
    state: &AppState,
    ctx: &OrgCtx,
    id: Uuid,
    template_id: Uuid,
) -> ApiResult<()> {
    require_active(state, ctx.org()).await?;
    let mut conn = state.db.acquire().await?;
    let c = find_visible(&mut conn, ctx, id).await?;
    if c.blocked {
        return Err(ApiError::conflict(
            "This contact is blocked. Unblock them to send messages.",
        ));
    }
    let template = crate::templates::repo::get(&mut *conn, ctx.org(), template_id)
        .await?
        .filter(|t| t.status == "approved")
        .ok_or_else(|| ApiError::validation("Choose an approved template."))?;
    let contact = contacts::get(&mut *conn, ctx.org(), c.contact_id)
        .await?
        .ok_or_else(|| ApiError::not_found("Contact not found."))?;
    if template.category == "marketing" && contact.consent != "opted_in" {
        return Err(ApiError::validation(
            "This contact hasn't opted in to marketing messages.",
        ));
    }
    drop(conn);
    let view = contact.rule_view();
    let values: HashMap<u32, String> = template
        .variables
        .iter()
        .map(|v| (v.index, resolve_source(&view, &v.source, &v.sample)))
        .collect();
    let mut idx: Vec<u32> = values.keys().copied().collect();
    idx.sort_unstable();
    let params = idx.iter().map(|i| values[i].clone()).collect();
    let pid = send_via_meta(
        state,
        ctx.org(),
        &c,
        &contact.phone,
        &OutboundMessage::Template {
            name: template.name.clone(),
            language: template.language.clone(),
            params,
        },
    )
    .await?;
    push_message(
        state,
        ctx,
        &c,
        &fill_placeholders(&template.body, &values),
        Some(&template.name),
        &pid,
    )
    .await
}

pub async fn add_note(state: &AppState, ctx: &OrgCtx, id: Uuid, text: &str) -> ApiResult<()> {
    let mut conn = state.db.acquire().await?;
    find_visible(&mut conn, ctx, id).await?;
    let text = text.trim();
    if text.is_empty() {
        return Err(ApiError::validation("Write a note first."));
    }
    let members = crate::team::repo::list_members(&mut conn, ctx.org()).await?;
    let ids: Vec<String> = members.iter().map(|m| m.id.to_string()).collect();
    let candidates: Vec<MentionCandidate> = members
        .iter()
        .zip(&ids)
        .map(|(m, id)| MentionCandidate {
            id,
            name: &m.name,
            active: m.status == MemberStatus::Active,
        })
        .collect();
    let mentions: Vec<Uuid> = mentions_in(text, &candidates)
        .iter()
        .filter_map(|s| Uuid::parse_str(s).ok())
        .collect();
    sqlx::query!(
        "INSERT INTO conversation_notes (organization_id, conversation_id, author_member_id, author, text, mentions)
         VALUES ($1, $2, $3, $4, $5, $6)",
        ctx.org().as_uuid(),
        id,
        ctx.actor.id,
        ctx.actor.name,
        text,
        &mentions[..]
    )
    .execute(&mut *conn)
    .await?;
    Ok(())
}

pub async fn toggle_favorite(state: &AppState, ctx: &OrgCtx, id: Uuid) -> ApiResult<bool> {
    let mut conn = state.db.acquire().await?;
    let c = find_visible(&mut conn, ctx, id).await?;
    let favorite = !c.favorite_by.contains(&ctx.actor.id);
    if favorite {
        sqlx::query!(
            "INSERT INTO conversation_favorites (organization_id, conversation_id, member_id) VALUES ($1, $2, $3)
             ON CONFLICT DO NOTHING",
            ctx.org().as_uuid(),
            id,
            ctx.actor.id
        )
        .execute(&mut *conn)
        .await?;
    } else {
        sqlx::query!(
            "DELETE FROM conversation_favorites WHERE organization_id = $1 AND conversation_id = $2 AND member_id = $3",
            ctx.org().as_uuid(),
            id,
            ctx.actor.id
        )
        .execute(&mut *conn)
        .await?;
    }
    Ok(favorite)
}

pub async fn set_blocked(state: &AppState, ctx: &OrgCtx, id: Uuid, blocked: bool) -> ApiResult<()> {
    let mut tx = state.db.begin().await?;
    let c = find_visible(&mut tx, ctx, id).await?;
    sqlx::query!(
        "UPDATE conversations
         SET blocked = $3,
             status = CASE WHEN $3 THEN 'resolved' ELSE status END,
             resolved_at = CASE WHEN $3 THEN now() ELSE resolved_at END
         WHERE organization_id = $1 AND id = $2",
        ctx.org().as_uuid(),
        id,
        blocked
    )
    .execute(&mut *tx)
    .await?;
    let name = contacts::get(&mut *tx, ctx.org(), c.contact_id)
        .await?
        .map(|x| x.name)
        .unwrap_or_else(|| "a contact".into());
    audit::record(
        &mut *tx,
        ctx.org(),
        (&ctx.actor).into(),
        "inbox",
        &format!("{} {name}", if blocked { "blocked" } else { "unblocked" }),
    )
    .await?;
    tx.commit().await?;
    Ok(())
}

fn present<'de, D: Deserializer<'de>, T: Deserialize<'de>>(
    d: D,
) -> Result<Option<Option<T>>, D::Error> {
    Option::<T>::deserialize(d).map(Some)
}

/// A partial `InboxSettings` update. `replyTargetMinutes: null` turns the target off.
#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SettingsPatch {
    pub mask_phones_for_agents: Option<bool>,
    #[serde(default, deserialize_with = "present")]
    pub reply_target_minutes: Option<Option<f64>>,
    pub rating_enabled: Option<bool>,
    pub rating_question: Option<String>,
}

pub async fn save_settings(
    state: &AppState,
    ctx: &OrgCtx,
    patch: SettingsPatch,
) -> ApiResult<InboxSettings> {
    let mut tx = state.db.begin().await?;
    let before = repo::settings(&mut *tx, ctx.org()).await?;
    let target = match patch.reply_target_minutes {
        None => before.reply_target_minutes,
        Some(None) => None,
        Some(Some(v)) => {
            if v.fract() != 0.0 || !(1.0..=10080.0).contains(&v) {
                return Err(ApiError::validation(
                    "The reply target must be a whole number of minutes, from 1 to 10080 (7 days).",
                ));
            }
            Some(v as i64)
        }
    };
    let question = patch
        .rating_question
        .unwrap_or_else(|| before.rating_question.clone())
        .trim()
        .to_owned();
    if question.is_empty() {
        return Err(ApiError::validation("Write the rating question."));
    }
    if question.encode_utf16().count() > 500 {
        return Err(ApiError::validation(
            "Keep the rating question under 500 characters.",
        ));
    }
    let next = InboxSettings {
        mask_phones_for_agents: patch
            .mask_phones_for_agents
            .unwrap_or(before.mask_phones_for_agents),
        reply_target_minutes: target,
        rating_enabled: patch.rating_enabled.unwrap_or(before.rating_enabled),
        rating_question: question,
    };
    repo::save_settings(&mut *tx, ctx.org(), &next).await?;
    let on_off = |on: bool| if on { "on" } else { "off" };
    let mut lines = Vec::new();
    if next.mask_phones_for_agents != before.mask_phones_for_agents {
        lines.push(format!(
            "turned {} phone number masking for agents",
            on_off(next.mask_phones_for_agents)
        ));
    }
    if next.reply_target_minutes != before.reply_target_minutes {
        lines.push(match next.reply_target_minutes {
            None => "turned off the reply target".to_owned(),
            Some(t) => format!("set the reply target to {t} minutes"),
        });
    }
    if next.rating_enabled != before.rating_enabled {
        lines.push(format!(
            "turned {} satisfaction ratings",
            on_off(next.rating_enabled)
        ));
    }
    if next.rating_question != before.rating_question {
        lines.push("changed the rating question".to_owned());
    }
    for line in lines {
        audit::record(&mut *tx, ctx.org(), (&ctx.actor).into(), "inbox", &line).await?;
    }
    tx.commit().await?;
    Ok(next)
}

pub async fn assign(
    state: &AppState,
    ctx: &OrgCtx,
    id: Uuid,
    member_id: Option<Uuid>,
) -> ApiResult<()> {
    let mut tx = state.db.begin().await?;
    let c = find_visible(&mut tx, ctx, id).await?;
    let self_claim = member_id == Some(ctx.actor.id) && c.assignee_id.is_none();
    if !ctx.can(Permission::InboxAll) && !self_claim {
        return Err(ApiError::forbidden(
            "Only admins can reassign conversations.",
        ));
    }
    let member = match member_id {
        Some(m) => Some(
            crate::team::repo::list_members(&mut tx, ctx.org())
                .await?
                .into_iter()
                .find(|x| x.id == m && x.status == MemberStatus::Active)
                .ok_or_else(|| ApiError::validation("That team member isn't active."))?,
        ),
        None => None,
    };
    sqlx::query!(
        "UPDATE conversations SET assignee_member_id = $3 WHERE organization_id = $1 AND id = $2",
        ctx.org().as_uuid(),
        id,
        member_id
    )
    .execute(&mut *tx)
    .await?;
    let line = match &member {
        Some(m) => format!("assigned a conversation to {}", m.name),
        None => "unassigned a conversation".into(),
    };
    audit::record(&mut *tx, ctx.org(), (&ctx.actor).into(), "inbox", &line).await?;
    tx.commit().await?;
    Ok(())
}

/// `askForRating`: sends the satisfaction question after a chat is resolved, when allowed.
async fn ask_for_rating(
    state: &AppState,
    ctx: &OrgCtx,
    c: &Conversation,
) -> ApiResult<Option<RatingOutcome>> {
    let settings = repo::settings(&state.db, ctx.org()).await?;
    if !settings.rating_enabled {
        return Ok(None);
    }
    let skip = |reason: &str| {
        Ok(Some(RatingOutcome {
            sent: false,
            reason: Some(reason.into()),
        }))
    };
    if c.blocked {
        return skip("this contact is blocked.");
    }
    let contact = contacts::get(&state.db, ctx.org(), c.contact_id).await?;
    let Some(contact) = contact.filter(|x| x.consent != "opted_out") else {
        return skip("this contact has opted out.");
    };
    if require_active(state, ctx.org()).await.is_err() {
        return skip("sending is paused for your subscription.");
    }
    if !is_window_open(c.last_customer_message_at, Utc::now()) {
        return skip("the 24-hour reply window has closed.");
    }
    let asked_recently = sqlx::query_scalar!(
        r#"SELECT EXISTS (SELECT 1 FROM conversation_ratings r JOIN conversations c
             ON c.organization_id = r.organization_id AND c.id = r.conversation_id
             WHERE r.organization_id = $1 AND c.contact_id = $2 AND r.asked_at > now() - interval '1 day') AS "x!""#,
        ctx.org().as_uuid(),
        c.contact_id
    )
    .fetch_one(&state.db)
    .await?;
    if asked_recently {
        return skip("this contact was already asked in the last 24 hours.");
    }
    let pid = match send_via_meta(
        state,
        ctx.org(),
        c,
        &contact.phone,
        &OutboundMessage::Text {
            body: settings.rating_question.clone(),
        },
    )
    .await
    {
        Ok(pid) => pid,
        Err(_) => return skip("the message couldn't be sent."),
    };
    let mut tx = state.db.begin().await?;
    repo::insert_message(
        &mut *tx,
        ctx.org(),
        repo::NewMessage {
            conversation: c.id,
            direction: "out",
            text: &settings.rating_question,
            status: Some("sent"),
            author: Some(AUTOMATIC_AUTHOR),
            author_member: None,
            template_name: None,
            provider_message_id: Some(&pid),
        },
    )
    .await?;
    // Not push_message: that would reopen the chat and count as a reply.
    sqlx::query!(
        "UPDATE conversations SET last_message_at = now(), last_message_preview = $3 WHERE organization_id = $1 AND id = $2",
        ctx.org().as_uuid(),
        c.id,
        settings.rating_question
    )
    .execute(&mut *tx)
    .await?;
    sqlx::query!(
        "INSERT INTO conversation_ratings (organization_id, conversation_id, agent_member_id) VALUES ($1, $2, $3)",
        ctx.org().as_uuid(),
        c.id,
        c.assignee_id.unwrap_or(ctx.actor.id)
    )
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Some(RatingOutcome {
        sent: true,
        reason: None,
    }))
}

pub async fn set_status(
    state: &AppState,
    ctx: &OrgCtx,
    id: Uuid,
    status: &str,
) -> ApiResult<Option<RatingOutcome>> {
    if !matches!(status, "open" | "pending" | "resolved") {
        return Err(ApiError::validation("Choose open, pending or resolved."));
    }
    let mut conn = state.db.acquire().await?;
    let c = find_visible(&mut conn, ctx, id).await?;
    if c.status == status {
        return Ok(None);
    }
    sqlx::query!(
        "UPDATE conversations SET status = $3, resolved_at = CASE WHEN $3 = 'resolved' THEN now() ELSE NULL END
         WHERE organization_id = $1 AND id = $2",
        ctx.org().as_uuid(),
        id,
        status
    )
    .execute(&mut *conn)
    .await?;
    if status != "resolved" {
        return Ok(None);
    }
    let c = find_visible(&mut conn, ctx, id).await?;
    drop(conn);
    ask_for_rating(state, ctx, &c).await
}

/// Records the customer's answer to the rating question (staff entry; a
/// numeric reply also lands here through the inbound pipeline).
pub async fn record_rating(state: &AppState, ctx: &OrgCtx, id: Uuid, score: i16) -> ApiResult<()> {
    let mut conn = state.db.acquire().await?;
    let c = find_visible(&mut conn, ctx, id).await?;
    let Some(pending) = c.ratings.iter().rev().find(|r| r.score.is_none()) else {
        return Err(ApiError::conflict(
            "There's no rating request waiting for an answer.",
        ));
    };
    if pending.agent_id == ctx.actor.id.to_string() {
        return Err(ApiError::forbidden(
            "You can't rate a chat that's credited to you.",
        ));
    }
    if !(1..=5).contains(&score) {
        return Err(ApiError::validation("Ratings go from 1 to 5."));
    }
    sqlx::query!(
        "UPDATE conversation_ratings SET score = $3, rated_at = now() WHERE organization_id = $1 AND id = $2",
        ctx.org().as_uuid(),
        pending.id,
        score
    )
    .execute(&mut *conn)
    .await?;
    Ok(())
}

pub async fn set_labels(
    state: &AppState,
    ctx: &OrgCtx,
    id: Uuid,
    labels: Vec<String>,
) -> ApiResult<()> {
    let mut conn = state.db.acquire().await?;
    find_visible(&mut conn, ctx, id).await?;
    let mut clean: Vec<String> = Vec::new();
    for l in labels {
        let l = l.trim().to_owned();
        if !l.is_empty() && l.chars().count() <= 40 && !clean.contains(&l) {
            clean.push(l);
        }
    }
    sqlx::query!(
        "UPDATE conversations SET labels = $3 WHERE organization_id = $1 AND id = $2",
        ctx.org().as_uuid(),
        id,
        &clean[..]
    )
    .execute(&mut *conn)
    .await?;
    Ok(())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MyNote {
    #[serde(flatten)]
    pub note: ConversationNote,
    pub contact_name: String,
}

pub async fn my_notes(state: &AppState, ctx: &OrgCtx) -> ApiResult<Vec<MyNote>> {
    let mut conn = state.db.acquire().await?;
    let convs: HashMap<Uuid, Uuid> = repo::conversations(&mut conn, ctx.org(), None)
        .await?
        .into_iter()
        .map(|c| (c.id, c.contact_id))
        .collect();
    let names: HashMap<Uuid, String> = contacts::list(&mut *conn, ctx.org())
        .await?
        .into_iter()
        .map(|c| (c.id, c.name))
        .collect();
    let all = ctx.can(Permission::InboxAll);
    let me = ctx.actor.id.to_string();
    let mut out: Vec<MyNote> = repo::notes(&mut *conn, ctx.org(), None)
        .await?
        .into_iter()
        .filter(|n| all || n.author_id == me)
        .map(|n| MyNote {
            contact_name: convs
                .get(&n.conversation_id)
                .and_then(|c| names.get(c))
                .cloned()
                .unwrap_or_else(|| "Unknown".into()),
            note: n,
        })
        .collect();
    out.sort_by_key(|n| std::cmp::Reverse(n.note.at));
    Ok(out)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Workload {
    pub within_target_percent: Option<i64>,
    pub rating_count: i64,
    pub avg_rating: Option<f64>,
    pub member_id: Uuid,
    pub name: String,
    pub assigned: i64,
    pub open: i64,
    pub resolved: i64,
    pub messages_sent: i64,
    pub avg_first_response_ms: Option<i64>,
}

/// `workload`: per-agent figures. Without team:view a member only gets their own row.
pub async fn workload(
    state: &AppState,
    ctx: &OrgCtx,
    member_ids: Option<Vec<Uuid>>,
) -> ApiResult<Vec<Workload>> {
    let mut conn = state.db.acquire().await?;
    let settings = repo::settings(&mut *conn, ctx.org()).await?;
    let target = settings.reply_target_minutes;
    let wanted = if has_permission(ctx.actor.role, Permission::TeamView) {
        member_ids
    } else {
        Some(vec![ctx.actor.id])
    };
    let members: Vec<Member> = crate::team::repo::list_members(&mut conn, ctx.org())
        .await?
        .into_iter()
        .filter(|m| match &wanted {
            Some(ids) => ids.contains(&m.id),
            None => matches!(m.role, Role::Owner | Role::Admin | Role::Agent),
        })
        .collect();
    let convs = repo::conversations(&mut conn, ctx.org(), None).await?;
    let mut by_conv: HashMap<Uuid, Vec<Message>> = HashMap::new();
    for m in repo::messages(&mut *conn, ctx.org(), None).await? {
        by_conv.entry(m.conversation_id).or_default().push(m);
    }
    let sent: HashMap<Uuid, i64> = sqlx::query!(
        r#"SELECT author_member_id AS "m!", count(*) AS "n!" FROM messages
           WHERE organization_id = $1 AND direction = 'out' AND author_member_id IS NOT NULL
           GROUP BY author_member_id"#,
        ctx.org().as_uuid()
    )
    .fetch_all(&mut *conn)
    .await?
    .into_iter()
    .map(|r| (r.m, r.n))
    .collect();
    let now = Utc::now();
    Ok(members
        .into_iter()
        .map(|m| {
            let mine: Vec<&Conversation> = convs
                .iter()
                .filter(|c| c.assignee_id == Some(m.id))
                .collect();
            let responded: Vec<i64> = mine.iter().filter_map(|c| c.first_response_ms).collect();
            let missed = mine
                .iter()
                .filter(|c| {
                    c.first_response_ms.is_none()
                        && is_overdue(
                            waiting_of(c, by_conv.get(&c.id).map(Vec::as_slice).unwrap_or(&[])),
                            target,
                            now,
                        )
                })
                .count() as i64;
            let measured = responded.len() as i64 + missed;
            let on_time = target.map_or(0, |t| {
                responded.iter().filter(|&&ms| ms <= t * 60_000).count() as i64
            });
            let scores: Vec<i64> = convs
                .iter()
                .flat_map(|c| c.ratings.iter())
                .filter(|r| r.agent_id == m.id.to_string())
                .filter_map(|r| r.score.map(i64::from))
                .collect();
            Workload {
                within_target_percent: (target.is_some() && measured > 0)
                    .then(|| ((on_time as f64 / measured as f64) * 100.0).round() as i64),
                rating_count: scores.len() as i64,
                avg_rating: (!scores.is_empty()).then(|| {
                    ((scores.iter().sum::<i64>() as f64 / scores.len() as f64) * 10.0).round()
                        / 10.0
                }),
                member_id: m.id,
                name: m.name,
                assigned: mine.len() as i64,
                open: mine.iter().filter(|c| c.status != "resolved").count() as i64,
                resolved: mine.iter().filter(|c| c.status == "resolved").count() as i64,
                messages_sent: sent.get(&m.id).copied().unwrap_or(0),
                avg_first_response_ms: (!responded.is_empty()).then(|| {
                    (responded.iter().sum::<i64>() as f64 / responded.len() as f64).round() as i64
                }),
            }
        })
        .collect())
}

/// Window of the last `days` days of outgoing messages by this member, per day
/// (My Performance chart).
pub async fn my_daily_sent(
    state: &AppState,
    ctx: &OrgCtx,
    days: i64,
) -> ApiResult<Vec<(chrono::NaiveDate, i64)>> {
    Ok(sqlx::query!(
        r#"SELECT (at AT TIME ZONE 'UTC')::date AS "day!", count(*) AS "n!" FROM messages
           WHERE organization_id = $1 AND direction = 'out' AND author_member_id = $2 AND at > now() - make_interval(days => $3)
           GROUP BY 1 ORDER BY 1"#,
        ctx.org().as_uuid(),
        ctx.actor.id,
        days as i32
    )
    .fetch_all(&state.db)
    .await?
    .into_iter()
    .map(|r| (r.day, r.n))
    .collect())
}

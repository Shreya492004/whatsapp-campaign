//! The inbound message pipeline: what happens when a customer writes.
//!
//! One transaction, serialized per customer (advisory lock on business +
//! phone), so two quick messages can't both create a conversation or both
//! pass a loop-prevention check:
//!
//! 1. Resolve the number the message came in on.
//! 2. Find or create the contact (consent unknown).
//! 3. Find or create the conversation and store the message. If the message
//!    was already stored (a replayed webhook) nothing else runs.
//! 4. Ratings: a 1–5 answer to a pending rating question is recorded.
//! 5. Campaign replies are counted.
//! 6. A chatbot waiting for this customer continues.
//! 7. Keyword actions (with opt-out), then chatbot keyword triggers.
//! 8. Workflows top to bottom (welcome, business hours, keyword replies,
//!    follow-up, notifications), then routing for new conversations.
//! 9. The default action is scheduled when nothing answered.
//!
//! Nothing here calls Meta: replies are queued as `automation.send` jobs
//! keyed by the inbound message, so a replay queues nothing new. Sequences
//! see the reply on their next tick.

use std::collections::HashMap;

use chrono::{DateTime, Duration, Utc};
use sqlx::PgConnection;
use uuid::Uuid;

use crate::automation::send::{self, Guard, SendPayload};
use crate::automation::service::{default_action, keyword_actions, routable_ids, workflows};
use crate::automation::Workflow;
use crate::chatbots::{Chatbot, Trigger};
use crate::contacts::repo as contacts;
use crate::contacts::Contact;
use crate::error::ApiResult;
use crate::jobs::queue::{self, NewJob};
use crate::notifications::{self, Kind};
use crate::rules::automation::keyword_matches;
use crate::rules::chatbot::{self as engine, Effect, SimContact, SimState};
use crate::state::AppState;
use crate::tenancy::OrgId;
use crate::webhooks::meta::MetaEvent;
use crate::whatsapp::normalize_phone;

pub const NOTIFY: &str = "automation.notify";

/// One inbound message being handled.
struct Run<'a> {
    org: &'a OrgId,
    conversation: Uuid,
    contact: Contact,
    wamid: String,
    text: String,
    since: DateTime<Utc>,
    /// Something already answered the customer.
    handled: bool,
    /// Messages queued so far, to keep their order.
    queued: i64,
}

impl Run<'_> {
    /// Queues an automatic message. `rule_key` limits it to once per contact per 24 hours.
    async fn reply(
        &mut self,
        conn: &mut PgConnection,
        key: &str,
        text: &str,
        rule_key: Option<String>,
        delay: Duration,
        guard: Guard,
    ) -> ApiResult<()> {
        if text.trim().is_empty() {
            return Ok(());
        }
        if let Some(rk) = &rule_key {
            if send::recently_sent(conn, self.org, self.contact.id, rk).await? {
                return Ok(());
            }
        }
        // A second apart keeps several lines in order.
        let at = self.since + delay + Duration::seconds(self.queued);
        self.queued += 1;
        let payload = SendPayload {
            conversation_id: self.conversation,
            message_id: Uuid::new_v4(),
            text: text.to_owned(),
            guard,
            since: self.since,
            rule_key,
        };
        send::enqueue(
            conn,
            self.org,
            format!("auto:{}:{key}", self.wamid),
            payload,
            Some(at),
        )
        .await
    }
}

fn sim_contact(c: &Contact) -> SimContact {
    SimContact {
        name: c.name.clone(),
        email: c.email.clone().unwrap_or_default(),
        tag_ids: c.tag_ids.iter().map(Uuid::to_string).collect(),
        fields: c.fields.clone(),
    }
}

pub async fn receive(state: &AppState, org: &OrgId, event: &MetaEvent) -> ApiResult<()> {
    let MetaEvent::Message {
        phone_number_id,
        wamid,
        from,
        profile_name,
        message_type,
        text,
        ..
    } = event
    else {
        return Ok(());
    };
    let body = text
        .clone()
        .filter(|t| !t.trim().is_empty())
        .unwrap_or_else(|| format!("[{message_type}]"));
    let phone = normalize_phone(&format!("+{}", from.trim_start_matches('+')));
    let now = Utc::now();

    let mut tx = state.db.begin().await?;
    sqlx::query!(
        "SELECT pg_advisory_xact_lock(hashtext($1))",
        format!("inbound:{}:{phone}", org.as_uuid())
    )
    .execute(&mut *tx)
    .await?;

    // 1. The number it came in on.
    let account = sqlx::query_scalar!(
        "SELECT id FROM whatsapp_accounts WHERE organization_id = $1 AND phone_number_id = $2",
        org.as_uuid(),
        phone_number_id
    )
    .fetch_optional(&mut *tx)
    .await?;

    // 2. The contact.
    let (contact_id, new_contact) =
        match contacts::find_by_phone(&mut *tx, org, &phone, None).await? {
            Some((id, _)) => (id, false),
            None => {
                let name = profile_name
                    .clone()
                    .filter(|n| !n.trim().is_empty())
                    .unwrap_or_else(|| phone.clone());
                let fields = HashMap::new();
                let id = contacts::insert(
                    &mut tx,
                    org,
                    contacts::NewContact {
                        name: name.trim(),
                        phone: &phone,
                        email: None,
                        fields: &fields,
                        consent: "unknown",
                        consent_source: None,
                        consent_at: None,
                        opted_out_at: None,
                    },
                )
                .await?;
                match id {
                    Some(id) => (id, true),
                    None => match contacts::find_by_phone(&mut *tx, org, &phone, None).await? {
                        Some((id, _)) => (id, false),
                        None => return Ok(()),
                    },
                }
            }
        };

    // 3. The conversation and the message.
    let existing = sqlx::query!(
        "SELECT id, blocked, assignee_member_id FROM conversations
         WHERE organization_id = $1 AND contact_id = $2 ORDER BY last_message_at DESC LIMIT 1",
        org.as_uuid(),
        contact_id
    )
    .fetch_optional(&mut *tx)
    .await?;
    let (conversation, new_conversation, blocked) = match existing {
        Some(c) => (c.id, false, c.blocked),
        None => {
            let id = sqlx::query_scalar!(
                "INSERT INTO conversations (organization_id, contact_id, account_id) VALUES ($1, $2, $3) RETURNING id",
                org.as_uuid(),
                contact_id,
                account
            )
            .fetch_one(&mut *tx)
            .await?;
            (id, true, false)
        }
    };
    let stored = crate::inbox::repo::insert_message(
        &mut *tx,
        org,
        crate::inbox::repo::NewMessage {
            conversation,
            direction: "in",
            text: &body,
            status: None,
            author: None,
            author_member: None,
            template_name: None,
            provider_message_id: Some(wamid),
        },
    )
    .await?;
    if stored.is_none() {
        // Already handled (replayed webhook).
        return Ok(());
    }
    sqlx::query!(
        "UPDATE conversations
         SET last_message_at = now(), last_message_preview = $3, last_customer_message_at = now(),
             unread = unread + 1, account_id = COALESCE(account_id, $4),
             status = CASE WHEN status = 'resolved' THEN 'open' ELSE status END,
             resolved_at = CASE WHEN status = 'resolved' THEN NULL ELSE resolved_at END
         WHERE organization_id = $1 AND id = $2",
        org.as_uuid(),
        conversation,
        body,
        account
    )
    .execute(&mut *tx)
    .await?;
    if blocked {
        tx.commit().await?;
        return Ok(());
    }

    let Some(contact) = contacts::get(&mut *tx, org, contact_id).await? else {
        tx.commit().await?;
        return Ok(());
    };
    let mut run = Run {
        org,
        conversation,
        contact,
        wamid: wamid.clone(),
        text: body.clone(),
        since: now,
        handled: false,
        queued: 0,
    };

    // 4. A rating answer.
    if let Ok(score) = body.trim().parse::<i16>() {
        if (1..=5).contains(&score) {
            let rated = sqlx::query!(
                "UPDATE conversation_ratings SET score = $3, rated_at = now()
                 WHERE organization_id = $1 AND conversation_id = $2 AND score IS NULL AND asked_at > now() - interval '1 day'",
                org.as_uuid(),
                conversation,
                score
            )
            .execute(&mut *tx)
            .await?
            .rows_affected();
            if rated > 0 {
                tx.commit().await?;
                return Ok(());
            }
        }
    }

    // 5. Campaign replies (within a week of the send).
    sqlx::query!(
        "UPDATE campaign_recipients SET replied_at = now(), updated_at = now()
         WHERE organization_id = $1 AND contact_id = $2 AND replied_at IS NULL
           AND sent_at IS NOT NULL AND sent_at > now() - interval '7 days'",
        org.as_uuid(),
        contact_id
    )
    .execute(&mut *tx)
    .await?;

    // 6. A chatbot waiting for this customer.
    let session = sqlx::query!(
        "SELECT chatbot_id, waiting_at FROM chatbot_sessions WHERE organization_id = $1 AND conversation_id = $2",
        org.as_uuid(),
        conversation
    )
    .fetch_optional(&mut *tx)
    .await?;
    if let Some(s) = session {
        match crate::chatbots::service::get_one(&mut tx, org, s.chatbot_id)
            .await?
            .filter(|b| b.enabled)
        {
            Some(bot) => {
                continue_bot(&mut tx, &mut run, &bot, s.waiting_at).await?;
                run.handled = true;
            }
            None => {
                end_session(&mut tx, org, conversation).await?;
            }
        }
    }

    // 7. Keyword actions, then chatbot keywords.
    if !run.handled {
        keyword_step(&mut tx, &mut run).await?;
    }
    if !run.handled {
        let bots = crate::chatbots::service::all(&mut tx, org).await?;
        let hit = bots.into_iter().find(|b| {
            b.enabled
                && matches!(&b.trigger, Trigger::Keyword { keywords } if keywords.iter().any(|k| keyword_matches(&run.text, k, "exact")))
        });
        if let Some(bot) = hit {
            start_bot(&mut tx, &mut run, &bot).await?;
            run.handled = true;
        }
    }

    // 8. Workflows, then routing.
    let flows: Vec<Workflow> = workflows(&mut tx, org)
        .await?
        .into_iter()
        .filter(|w| w.enabled)
        .collect();
    for wf in &flows {
        workflow_step(&mut tx, &mut run, wf, new_contact).await?;
    }
    if new_conversation {
        assign_new(&mut tx, &mut run, &flows).await?;
    }

    // 9. The default action.
    if !run.handled {
        let da = default_action(&mut tx, org).await?;
        if da.enabled && !da.message.trim().is_empty() {
            let rule_key = da.once_per_day.then(|| "default".to_owned());
            run.reply(
                &mut tx,
                "default",
                &da.message,
                rule_key,
                Duration::minutes(da.wait_minutes),
                Guard::NoAgentReply,
            )
            .await?;
        }
    }
    tx.commit().await?;
    Ok(())
}

async fn keyword_step(conn: &mut PgConnection, run: &mut Run<'_>) -> ApiResult<()> {
    for action in keyword_actions(conn, run.org).await? {
        if !action.enabled {
            continue;
        }
        let Some(keyword) = action
            .keywords
            .iter()
            .find(|k| keyword_matches(&run.text, k, &action.match_kind))
            .cloned()
        else {
            continue;
        };
        if action.opt_out {
            contacts::mark_opted_out(
                &mut *conn,
                run.org,
                run.contact.id,
                &format!("Replied \"{}\"", keyword.to_uppercase()),
            )
            .await?;
        }
        sqlx::query!(
            "UPDATE keyword_actions SET triggered = triggered + 1 WHERE organization_id = $1 AND id = $2",
            run.org.as_uuid(),
            action.id
        )
        .execute(&mut *conn)
        .await?;
        if let Some(bot_id) = action.chatbot_id {
            if let Some(bot) = crate::chatbots::service::get_one(conn, run.org, bot_id)
                .await?
                .filter(|b| b.enabled)
            {
                start_bot(conn, run, &bot).await?;
            }
        } else {
            let reply = match action.saved_reply_id {
                Some(id) => sqlx::query_scalar!(
                    "SELECT text FROM saved_replies WHERE organization_id = $1 AND id = $2",
                    run.org.as_uuid(),
                    id
                )
                .fetch_optional(&mut *conn)
                .await?
                .unwrap_or_default(),
                None => action.reply.clone(),
            };
            // Opt-out confirmations always go out; other replies once a day per contact.
            let rule_key = (!action.opt_out).then(|| format!("ka:{}", action.id));
            run.reply(
                conn,
                &format!("ka:{}", action.id),
                &reply,
                rule_key,
                Duration::zero(),
                Guard::None,
            )
            .await?;
        }
        run.handled = true;
        return Ok(());
    }
    Ok(())
}

/// Whether `now` (in the business's time zone) is outside the configured hours.
async fn outside_hours(conn: &mut PgConnection, org: &OrgId, wf: &Workflow) -> ApiResult<bool> {
    let local = sqlx::query!(
        r#"SELECT extract(isodow FROM now() AT TIME ZONE COALESCE(NULLIF(timezone, ''), 'UTC'))::int AS "dow!",
                  to_char(now() AT TIME ZONE COALESCE(NULLIF(timezone, ''), 'UTC'), 'HH24:MI') AS "hm!"
           FROM organizations WHERE id = $1"#,
        org.as_uuid()
    )
    .fetch_one(&mut *conn)
    .await?;
    let get = |k: &str| wf.config.get(k).map(String::as_str).unwrap_or("");
    let open_day = match get("days") {
        "Every day" => true,
        "Mon–Sat" => local.dow <= 6,
        _ => local.dow <= 5,
    };
    let hm = local.hm.as_str();
    Ok(!(open_day && hm >= get("start") && hm < get("end")))
}

async fn log_run(
    conn: &mut PgConnection,
    run: &Run<'_>,
    wf: &Workflow,
    result: &str,
    detail: &str,
) -> ApiResult<()> {
    sqlx::query!(
        "INSERT INTO workflow_runs (organization_id, workflow_id, workflow_name, contact_name, result, detail)
         VALUES ($1, $2, $3, $4, $5, $6)",
        run.org.as_uuid(),
        wf.id,
        wf.name,
        run.contact.name,
        result,
        detail
    )
    .execute(&mut *conn)
    .await?;
    sqlx::query!(
        "UPDATE workflows SET runs = runs + 1, last_run_at = now() WHERE organization_id = $1 AND id = $2",
        run.org.as_uuid(),
        wf.id
    )
    .execute(&mut *conn)
    .await?;
    Ok(())
}

async fn workflow_step(
    conn: &mut PgConnection,
    run: &mut Run<'_>,
    wf: &Workflow,
    new_contact: bool,
) -> ApiResult<()> {
    let get = |k: &str| wf.config.get(k).cloned().unwrap_or_default();
    let key = format!("wf:{}", wf.id);
    match wf.kind.as_str() {
        "welcome" if new_contact => {
            if run.handled {
                return log_run(conn, run, wf, "skipped", "Another rule already replied.").await;
            }
            run.reply(
                conn,
                &key,
                &get("message"),
                Some(key.clone()),
                Duration::zero(),
                Guard::None,
            )
            .await?;
            run.handled = true;
            let bot = match Uuid::parse_str(&get("chatbotId")) {
                Ok(id) => crate::chatbots::service::get_one(conn, run.org, id)
                    .await?
                    .filter(|b| b.enabled),
                Err(_) => None,
            };
            if let Some(bot) = bot {
                start_bot(conn, run, &bot).await?;
            }
            log_run(conn, run, wf, "success", "Sent the welcome message.").await
        }
        "business_hours" => {
            if !outside_hours(conn, run.org, wf).await? {
                return Ok(());
            }
            if run.handled {
                return log_run(conn, run, wf, "skipped", "Another rule already replied.").await;
            }
            if send::recently_sent(conn, run.org, run.contact.id, &key).await? {
                return log_run(
                    conn,
                    run,
                    wf,
                    "skipped",
                    "Already sent to this contact in the last 24 hours.",
                )
                .await;
            }
            run.reply(
                conn,
                &key,
                &get("awayMessage"),
                Some(key.clone()),
                Duration::zero(),
                Guard::None,
            )
            .await?;
            run.handled = true;
            log_run(conn, run, wf, "success", "Sent the away message.").await
        }
        "keyword" => {
            let hit = get("keywords")
                .split(',')
                .map(str::trim)
                .find(|k| keyword_matches(&run.text, k, "contains"))
                .map(str::to_owned);
            let Some(hit) = hit else { return Ok(()) };
            if run.handled {
                return log_run(conn, run, wf, "skipped", "Another rule already replied.").await;
            }
            if send::recently_sent(conn, run.org, run.contact.id, &key).await? {
                return log_run(
                    conn,
                    run,
                    wf,
                    "skipped",
                    "Already sent to this contact in the last 24 hours.",
                )
                .await;
            }
            run.reply(
                conn,
                &key,
                &get("reply"),
                Some(key.clone()),
                Duration::zero(),
                Guard::None,
            )
            .await?;
            run.handled = true;
            log_run(conn, run, wf, "success", &format!("Matched \"{hit}\".")).await
        }
        "follow_up" => {
            let hours: i64 = get("afterHours").parse().unwrap_or(0);
            if !(1..=23).contains(&hours) {
                return Ok(());
            }
            run.reply(
                conn,
                &key,
                &get("message"),
                Some(key.clone()),
                Duration::hours(hours),
                Guard::NoCustomerReply,
            )
            .await
        }
        "agent_notify" if get("event") == "unanswered_30m" => {
            let job = NewJob::new(
                NOTIFY,
                &serde_json::json!({ "conversationId": run.conversation, "since": run.since, "workflowId": wf.id }),
            )?
            .org(run.org)
            .unique(format!("notify:{}:{}", run.wamid, wf.id))
            .at(run.since + Duration::minutes(30));
            queue::enqueue(&mut *conn, job).await?;
            Ok(())
        }
        _ => Ok(()),
    }
}

/// Routing for a new conversation the bot didn't hand off: routing rules
/// first, then the "assign" workflow; then "new conversation" notifications.
async fn assign_new(
    conn: &mut PgConnection,
    run: &mut Run<'_>,
    flows: &[Workflow],
) -> ApiResult<()> {
    let assigned = sqlx::query_scalar!(
        "SELECT assignee_member_id FROM conversations WHERE organization_id = $1 AND id = $2",
        run.org.as_uuid(),
        run.conversation
    )
    .fetch_one(&mut *conn)
    .await?;
    let mut member = assigned;
    if member.is_none() {
        // Loads and the round-robin pointer are shared by every conversation.
        crate::entitlements::lock(conn, run.org).await?;
        let settings = crate::routing::service::settings(conn, run.org).await?;
        let has_rules = !crate::routing::service::rules(conn, run.org)
            .await?
            .is_empty();
        if has_rules || settings.fallback_team_id.is_some() {
            let d = crate::routing::service::route(conn, run.org, &run.contact, &run.text, true)
                .await?;
            member = d.member_id.as_deref().and_then(|m| Uuid::parse_str(m).ok());
        }
        if member.is_none() {
            if let Some(wf) = flows.iter().find(|w| w.kind == "assign") {
                member = assign_workflow(conn, run, wf).await?;
            }
        }
        if let Some(m) = member {
            set_assignee(conn, run.org, run.conversation, m).await?;
        }
    }
    let Some(member) = member else { return Ok(()) };
    for wf in flows.iter().filter(|w| {
        w.kind == "agent_notify"
            && w.config.get("event").map(String::as_str) == Some("new_conversation")
    }) {
        notify_agent(
            conn,
            run.org,
            member,
            wf.config.get("channel").map(String::as_str) == Some("email"),
            &run.contact.name,
            "A new conversation was assigned to you",
        )
        .await?;
        log_run(conn, run, wf, "success", "Notified the assigned agent.").await?;
    }
    Ok(())
}

async fn assign_workflow(
    conn: &mut PgConnection,
    run: &mut Run<'_>,
    wf: &Workflow,
) -> ApiResult<Option<Uuid>> {
    let routable = crate::inbox::service::inbox_members(conn, run.org).await?;
    let get = |k: &str| wf.config.get(k).map(String::as_str).unwrap_or("");
    let pick = if get("strategy") == "specific" {
        Uuid::parse_str(get("agentId"))
            .ok()
            .filter(|a| routable.iter().any(|m| m.id == *a))
    } else {
        let settings = crate::routing::service::settings(conn, run.org).await?;
        let last = settings
            .last_assigned
            .get("__assign")
            .and_then(|l| Uuid::parse_str(l).ok());
        let pos = last.and_then(|l| routable.iter().position(|m| m.id == l));
        let next = match pos {
            Some(p) => routable.get((p + 1) % routable.len()),
            None => routable.first(),
        };
        if let Some(m) = next {
            sqlx::query!(
                "UPDATE organizations SET routing_last_assigned = routing_last_assigned || jsonb_build_object('__assign', $2::text)
                 WHERE id = $1",
                run.org.as_uuid(),
                m.id.to_string()
            )
            .execute(&mut *conn)
            .await?;
        }
        next.map(|m| m.id)
    };
    match pick {
        Some(_) => log_run(conn, run, wf, "success", "Assigned the new conversation.").await?,
        None => log_run(conn, run, wf, "skipped", "No active agent to assign.").await?,
    }
    Ok(pick)
}

async fn set_assignee(
    conn: &mut PgConnection,
    org: &OrgId,
    conversation: Uuid,
    member: Uuid,
) -> ApiResult<()> {
    sqlx::query!(
        "UPDATE conversations SET assignee_member_id = $3 WHERE organization_id = $1 AND id = $2",
        org.as_uuid(),
        conversation,
        member
    )
    .execute(&mut *conn)
    .await?;
    Ok(())
}

/// An in-app notification, and an email to the agent when asked.
pub async fn notify_agent(
    conn: &mut PgConnection,
    org: &OrgId,
    member: Uuid,
    email: bool,
    contact_name: &str,
    title: &str,
) -> ApiResult<()> {
    let body = format!("Conversation with {contact_name}.");
    notifications::notify(conn, org, Kind::System, title, &body, Some("/app/inbox")).await?;
    if email {
        let to = sqlx::query_scalar!(
            "SELECT u.email FROM organization_members m JOIN users u ON u.id = m.user_id
             WHERE m.organization_id = $1 AND m.id = $2 AND m.status = 'active'",
            org.as_uuid(),
            member
        )
        .fetch_optional(&mut *conn)
        .await?;
        if let Some(to) = to {
            let mail = crate::integrations::mail::Email {
                to,
                subject: title.to_owned(),
                text: body,
            };
            queue::enqueue(
                &mut *conn,
                NewJob::new(crate::jobs::handlers::MAIL_SEND, &mail)?
                    .org(org)
                    .max_attempts(5),
            )
            .await?;
        }
    }
    Ok(())
}

// ---- chatbots ------------------------------------------------------------

async fn engine_ctx(conn: &mut PgConnection, org: &OrgId) -> ApiResult<engine::Ctx> {
    let bc = crate::chatbots::service::bot_context(conn, org).await?;
    Ok(crate::chatbots::service::engine_ctx(&bc))
}

async fn start_bot(conn: &mut PgConnection, run: &mut Run<'_>, bot: &Chatbot) -> ApiResult<()> {
    let ctx = engine_ctx(conn, run.org).await?;
    let st = engine::start(&bot.engine(), sim_contact(&run.contact), &ctx);
    sqlx::query!(
        "UPDATE chatbots SET runs = runs + 1 WHERE organization_id = $1 AND id = $2",
        run.org.as_uuid(),
        bot.id
    )
    .execute(&mut *conn)
    .await?;
    apply(conn, run, bot, st).await
}

async fn continue_bot(
    conn: &mut PgConnection,
    run: &mut Run<'_>,
    bot: &Chatbot,
    waiting_at: Option<String>,
) -> ApiResult<()> {
    let ctx = engine_ctx(conn, run.org).await?;
    let engine_bot = bot.engine();
    // A typed number picks that option of a button or list question.
    let option = waiting_at
        .as_deref()
        .and_then(|w| engine_bot.blocks.iter().find(|b| b.id == w))
        .filter(|b| b.kind == "buttons" || b.kind == "list")
        .and_then(|b| {
            let n: usize = run.text.trim().parse().ok()?;
            b.data["options"].as_array()?.get(n.checked_sub(1)?)?["id"]
                .as_str()
                .map(str::to_owned)
        });
    let st = SimState {
        waiting_at,
        done: false,
        contact: sim_contact(&run.contact),
        lines: vec![],
        path: vec![],
        effects: vec![],
    };
    let st = engine::answer(&engine_bot, st, &run.text, option.as_deref(), &ctx);
    apply(conn, run, bot, st).await
}

async fn end_session(conn: &mut PgConnection, org: &OrgId, conversation: Uuid) -> ApiResult<()> {
    sqlx::query!(
        "DELETE FROM chatbot_sessions WHERE organization_id = $1 AND conversation_id = $2",
        org.as_uuid(),
        conversation
    )
    .execute(&mut *conn)
    .await?;
    Ok(())
}

/// Sends the bot's lines (after any waits), applies its effects and saves
/// where it now waits.
async fn apply(
    conn: &mut PgConnection,
    run: &mut Run<'_>,
    bot: &Chatbot,
    st: SimState,
) -> ApiResult<()> {
    let waits: HashMap<&str, i64> = bot
        .blocks
        .iter()
        .filter(|b| b.kind == "wait")
        .map(|b| {
            (
                b.id.as_str(),
                b.data["minutes"].as_i64().unwrap_or(0).max(0),
            )
        })
        .collect();
    // Lines are produced in path order; a wait delays every line after it.
    let mut delay = 0i64;
    let mut cursor = 0usize;
    for (i, line) in st.lines.iter().enumerate() {
        if let Some(block) = &line.block_id {
            while cursor < st.path.len() && &st.path[cursor] != block {
                delay += waits.get(st.path[cursor].as_str()).copied().unwrap_or(0);
                cursor += 1;
            }
        }
        if line.from != "bot" {
            continue;
        }
        let mut text = line.text.clone();
        if let Some(options) = &line.options {
            let list: Vec<String> = options
                .iter()
                .enumerate()
                .map(|(n, (_, label))| format!("{}. {label}", n + 1))
                .collect();
            text = format!("{text}\n\n{}", list.join("\n"));
        }
        run.reply(
            conn,
            &format!("bot:{}:{i}", bot.id),
            &text,
            None,
            Duration::minutes(delay),
            Guard::None,
        )
        .await?;
    }
    for effect in &st.effects {
        match effect {
            Effect::AddTag(tag) | Effect::RemoveTag(tag) => {
                let Ok(tag) = Uuid::parse_str(tag) else {
                    continue;
                };
                let known = contacts::tags(&mut *conn, run.org)
                    .await?
                    .iter()
                    .any(|t| t.id == tag);
                if !known {
                    continue;
                }
                if matches!(effect, Effect::AddTag(_)) {
                    contacts::add_tag_links(&mut *conn, run.org, &[run.contact.id], &[tag]).await?;
                } else {
                    sqlx::query!(
                        "DELETE FROM contact_tags WHERE organization_id = $1 AND contact_id = $2 AND tag_id = $3",
                        run.org.as_uuid(),
                        run.contact.id,
                        tag
                    )
                    .execute(&mut *conn)
                    .await?;
                }
            }
            Effect::SetField(key, value) => match key.as_str() {
                "name" => {
                    sqlx::query!(
                        "UPDATE contacts SET name = $3, updated_at = now() WHERE organization_id = $1 AND id = $2",
                        run.org.as_uuid(),
                        run.contact.id,
                        value
                    )
                    .execute(&mut *conn)
                    .await?;
                }
                "email" => {
                    sqlx::query!(
                        "UPDATE contacts SET email = $3, updated_at = now() WHERE organization_id = $1 AND id = $2",
                        run.org.as_uuid(),
                        run.contact.id,
                        value
                    )
                    .execute(&mut *conn)
                    .await?;
                }
                _ => {
                    sqlx::query!(
                        "UPDATE contacts SET fields = fields || jsonb_build_object($3::text, $4::text), updated_at = now()
                         WHERE organization_id = $1 AND id = $2",
                        run.org.as_uuid(),
                        run.contact.id,
                        key,
                        value
                    )
                    .execute(&mut *conn)
                    .await?;
                }
            },
            Effect::HandOffAgent(member) => {
                let routable = routable_ids(conn, run.org).await?;
                if let Some(m) = Uuid::parse_str(member)
                    .ok()
                    .filter(|m| routable.contains(m))
                {
                    set_assignee(conn, run.org, run.conversation, m).await?;
                }
            }
            Effect::HandOffTeam(team) => {
                let Ok(team) = Uuid::parse_str(team) else {
                    continue;
                };
                let teams = crate::routing::service::teams(conn, run.org).await?;
                let Some(team) = teams.into_iter().find(|t| t.id == team) else {
                    continue;
                };
                let routable = routable_ids(conn, run.org).await?;
                let loads = crate::routing::service::open_loads(conn, run.org).await?;
                let pick = team
                    .member_ids
                    .iter()
                    .enumerate()
                    .filter(|(_, m)| routable.contains(m))
                    .min_by_key(|(i, m)| (loads.get(m).copied().unwrap_or(0), *i))
                    .map(|(_, m)| *m);
                if let Some(m) = pick {
                    set_assignee(conn, run.org, run.conversation, m).await?;
                }
            }
            Effect::Wait(_) => {}
        }
    }
    if st.done {
        end_session(conn, run.org, run.conversation).await?;
        sqlx::query!(
            "UPDATE chatbots SET completed = completed + 1 WHERE organization_id = $1 AND id = $2",
            run.org.as_uuid(),
            bot.id
        )
        .execute(&mut *conn)
        .await?;
    } else {
        sqlx::query!(
            "INSERT INTO chatbot_sessions (organization_id, conversation_id, chatbot_id, waiting_at)
             VALUES ($1, $2, $3, $4)
             ON CONFLICT (organization_id, conversation_id)
             DO UPDATE SET chatbot_id = EXCLUDED.chatbot_id, waiting_at = EXCLUDED.waiting_at, updated_at = now()",
            run.org.as_uuid(),
            run.conversation,
            bot.id,
            st.waiting_at
        )
        .execute(&mut *conn)
        .await?;
    }
    // Contact changes made by the bot are visible to later steps.
    if let Some(c) = contacts::get(&mut *conn, run.org, run.contact.id).await? {
        run.contact = c;
    }
    Ok(())
}

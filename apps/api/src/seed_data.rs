//! Demo Company sample data exported from the web app (`apps/api/seed/demo.json`,
//! written by `npm run seed:export`). Mock ids such as "c12" become fixed
//! UUIDs, and timestamps move forward by the time since the export, so the
//! data looks as fresh as in the web demo. Each module adds its own seeder.

use std::sync::LazyLock;

use chrono::{DateTime, Duration, Utc};
use serde_json::Value;
use sha2::{Digest, Sha256};
use sqlx::PgConnection;
use uuid::Uuid;

use crate::seed::DEMO_ORG_ID;

pub const DEMO_JSON: &str = include_str!("../seed/demo.json");

pub static DEMO: LazyLock<Value> =
    LazyLock::new(|| serde_json::from_str(DEMO_JSON).expect("seed/demo.json is valid JSON"));

/// The fixed UUID for a mock id. Ids that already are UUIDs (members,
/// WhatsApp accounts) are kept.
pub fn demo_uuid(mock_id: &str) -> Uuid {
    if let Ok(u) = Uuid::parse_str(mock_id) {
        return u;
    }
    let digest = Sha256::digest(mock_id.as_bytes());
    let mut bytes = [0u8; 16];
    bytes.copy_from_slice(&digest[..16]);
    // Mark it as a v4-shaped UUID so it looks like every other id.
    bytes[6] = (bytes[6] & 0x0f) | 0x40;
    bytes[8] = (bytes[8] & 0x3f) | 0x80;
    Uuid::from_bytes(bytes)
}

pub fn demo_uuid_v(v: &Value) -> Option<Uuid> {
    v.as_str().map(demo_uuid)
}

fn shift() -> Duration {
    let exported: DateTime<Utc> = DEMO["exportedAt"]
        .as_str()
        .and_then(|s| s.parse().ok())
        .unwrap_or_else(Utc::now);
    Utc::now() - exported
}

/// A timestamp from the export, moved to the present.
pub fn time(v: &Value) -> Option<DateTime<Utc>> {
    v.as_str()
        .and_then(|s| s.parse::<DateTime<Utc>>().ok())
        .map(|t| t + shift())
}

pub fn s(v: &Value) -> String {
    v.as_str().unwrap_or_default().to_owned()
}

pub fn opt_s(v: &Value) -> Option<String> {
    v.as_str().map(str::to_owned)
}

pub fn arr(key: &str) -> &'static [Value] {
    DEMO[key].as_array().map(Vec::as_slice).unwrap_or(&[])
}

/// Replaces mock ids inside a JSON document (segment conditions, chatbot
/// blocks, …): any string value equal to a key in `ids` becomes its UUID.
pub fn remap_ids(v: &Value, is_id: &dyn Fn(&str) -> bool) -> Value {
    match v {
        Value::String(s) if is_id(s) => Value::String(demo_uuid(s).to_string()),
        Value::Array(a) => Value::Array(a.iter().map(|x| remap_ids(x, is_id)).collect()),
        Value::Object(o) => Value::Object(
            o.iter()
                .map(|(k, x)| (k.clone(), remap_ids(x, is_id)))
                .collect(),
        ),
        other => other.clone(),
    }
}

/// Contacts, custom fields, tags and saved lists.
pub async fn seed_contacts(tx: &mut PgConnection) -> anyhow::Result<()> {
    for t in arr("tags") {
        sqlx::query!(
            "INSERT INTO tags (id, organization_id, name) VALUES ($1, $2, $3) ON CONFLICT (id) DO NOTHING",
            demo_uuid(&s(&t["id"])),
            DEMO_ORG_ID,
            s(&t["name"])
        )
        .execute(&mut *tx)
        .await?;
    }
    for f in arr("customFields") {
        sqlx::query!(
            "INSERT INTO custom_fields (id, organization_id, key, label, type) VALUES ($1, $2, $3, $4, $5)
             ON CONFLICT (id) DO NOTHING",
            demo_uuid(&s(&f["id"])),
            DEMO_ORG_ID,
            s(&f["key"]),
            s(&f["label"]),
            s(&f["type"])
        )
        .execute(&mut *tx)
        .await?;
    }
    for c in arr("contacts") {
        let id = demo_uuid(&s(&c["id"]));
        sqlx::query!(
            "INSERT INTO contacts (id, organization_id, name, phone, email, fields, consent, consent_source,
                                   consent_at, opted_out_at, created_at, updated_at, last_message_at)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13)
             ON CONFLICT DO NOTHING",
            id,
            DEMO_ORG_ID,
            s(&c["name"]),
            s(&c["phone"]),
            opt_s(&c["email"]),
            c["fields"].clone(),
            s(&c["consent"]),
            opt_s(&c["consentSource"]),
            time(&c["consentAt"]),
            time(&c["optedOutAt"]),
            time(&c["createdAt"]).unwrap_or_else(Utc::now),
            time(&c["updatedAt"]).unwrap_or_else(Utc::now),
            time(&c["lastMessageAt"])
        )
        .execute(&mut *tx)
        .await?;
        for t in c["tagIds"].as_array().into_iter().flatten() {
            sqlx::query!(
                "INSERT INTO contact_tags (organization_id, contact_id, tag_id) VALUES ($1, $2, $3)
                 ON CONFLICT DO NOTHING",
                DEMO_ORG_ID,
                id,
                demo_uuid(&s(t))
            )
            .execute(&mut *tx)
            .await?;
        }
    }
    let tag_ids: Vec<String> = arr("tags").iter().map(|t| s(&t["id"])).collect();
    for g in arr("segments") {
        let groups = remap_ids(&g["groups"], &|v| tag_ids.iter().any(|t| t == v));
        sqlx::query!(
            "INSERT INTO segments (id, organization_id, name, description, groups, created_at)
             VALUES ($1, $2, $3, $4, $5, $6) ON CONFLICT (id) DO NOTHING",
            demo_uuid(&s(&g["id"])),
            DEMO_ORG_ID,
            s(&g["name"]),
            s(&g["description"]),
            groups,
            time(&g["createdAt"]).unwrap_or_else(Utc::now)
        )
        .execute(&mut *tx)
        .await?;
    }
    Ok(())
}

/// Message templates (data/seedTemplates.ts).
pub async fn seed_templates(tx: &mut PgConnection) -> anyhow::Result<()> {
    for t in arr("templates") {
        let account = demo_uuid_v(&t["accountId"]).filter(|_| !s(&t["accountId"]).is_empty());
        let updated = time(&t["updatedAt"]).unwrap_or_else(Utc::now);
        sqlx::query!(
            "INSERT INTO message_templates
               (id, organization_id, name, language, category, account_id, header_format, header,
                header_media_name, body, footer, buttons, variables, auth, status, rejection_reason,
                submitted_at, created_at, updated_at)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16, $17, $18, $18)
             ON CONFLICT DO NOTHING",
            demo_uuid(&s(&t["id"])),
            DEMO_ORG_ID,
            s(&t["name"]),
            s(&t["language"]),
            s(&t["category"]),
            account,
            s(&t["headerFormat"]),
            s(&t["header"]),
            opt_s(&t["headerMediaName"]),
            s(&t["body"]),
            s(&t["footer"]),
            t["buttons"].clone(),
            t["variables"].clone(),
            (!t["auth"].is_null()).then(|| t["auth"].clone()),
            s(&t["status"]),
            opt_s(&t["rejectionReason"]),
            time(&t["submittedAt"]),
            updated
        )
        .execute(&mut *tx)
        .await?;
    }
    Ok(())
}

/// `hash` from utils/time.ts (FNV-1a over UTF-16 units, absolute value).
pub fn js_hash(value: &str) -> i64 {
    let mut h: i32 = 2_166_136_261_u32 as i32;
    for unit in value.encode_utf16() {
        h ^= unit as i32;
        h = h.wrapping_mul(16_777_619);
    }
    (h as i64).abs()
}

/// The web demo's outcome for one recipient (campaignEngine.ts `outcome`),
/// used only to make the sample campaigns' history look like the demo's.
fn demo_outcome(campaign: &str, contact: &str) -> (&'static str, Option<&'static str>, f64) {
    const FAILURES: [&str; 3] = [
        "131026 · Message undeliverable (number may not be on WhatsApp)",
        "131049 · Meta limited marketing messages to this user",
        "131047 · Re-engagement message outside the 24-hour window",
    ];
    let h = js_hash(&format!("{campaign}{contact}"));
    let roll = h % 100;
    let offset = ((h >> 7) % 1000) as f64 / 1000.0;
    match roll {
        0..=4 => ("failed", Some(FAILURES[(h % 3) as usize]), offset),
        5..=10 => ("sent", None, offset),
        11..=35 => ("delivered", None, offset),
        _ => ("read", None, offset),
    }
}

/// Campaigns (data/seedCampaigns.ts). Completed ones get recipients with the
/// demo's outcomes; the scheduled one gets its start job.
pub async fn seed_campaigns(tx: &mut PgConnection) -> anyhow::Result<()> {
    use crate::rules::audience::{is_eligible, resolve_audience, Audience};

    let mock_contacts = arr("contacts");
    let views: Vec<crate::rules::segments::RuleContact> = mock_contacts
        .iter()
        .map(|c| serde_json::from_value(c.clone()).expect("demo contact"))
        .collect();
    let segments: std::collections::HashMap<String, crate::rules::segments::Groups> =
        arr("segments")
            .iter()
            .map(|s| {
                (
                    s["id"].as_str().unwrap_or_default().to_owned(),
                    serde_json::from_value(s["groups"].clone()).unwrap_or_default(),
                )
            })
            .collect();

    for c in arr("campaigns") {
        let mock_id = s(&c["id"]);
        let id = demo_uuid(&mock_id);
        let audience: Audience = serde_json::from_value(c["audience"].clone())?;
        let stored_audience = serde_json::json!({
            "type": audience.kind,
            "tagIds": audience.tag_ids.iter().map(|t| demo_uuid(t).to_string()).collect::<Vec<_>>(),
            "segmentId": audience.segment_id.as_deref().map(|s| demo_uuid(s).to_string()),
        });
        let status = s(&c["status"]);
        let started = time(&c["startedAt"]);
        let idx = resolve_audience(&audience, &views, &segments);
        let eligible: Vec<usize> = idx
            .iter()
            .copied()
            .filter(|&i| is_eligible(&views[i]))
            .collect();
        let inserted = sqlx::query_scalar!(
            "INSERT INTO campaigns (id, organization_id, name, account_id, template_id, audience, variable_map,
                                    scheduled_at, timezone, status, created_by, created_at, started_at, completed_at, excluded)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15)
             ON CONFLICT DO NOTHING RETURNING id",
            id,
            DEMO_ORG_ID,
            s(&c["name"]),
            demo_uuid_v(&c["accountId"]),
            demo_uuid_v(&c["templateId"]),
            stored_audience,
            c["variableMap"].clone(),
            time(&c["scheduledAt"]),
            s(&c["timezone"]),
            status,
            s(&c["createdBy"]),
            time(&c["createdAt"]).unwrap_or_else(Utc::now),
            started,
            time(&c["completedAt"]),
            if status == "completed" { (idx.len() - eligible.len()) as i32 } else { 0 }
        )
        .fetch_optional(&mut *tx)
        .await?;
        if inserted.is_none() {
            continue; // already seeded
        }
        if status == "completed" {
            let start = started.unwrap_or_else(Utc::now);
            for i in eligible {
                let mock_contact = s(&mock_contacts[i]["id"]);
                let (st, error, offset) = demo_outcome(&mock_id, &mock_contact);
                let at = start + chrono::Duration::milliseconds((offset * 8000.0) as i64 + 4000);
                sqlx::query!(
                    "INSERT INTO campaign_recipients
                       (organization_id, campaign_id, contact_id, name, phone, status, error, sent_at,
                        delivered_at, read_at, failed_at, updated_at, provider_message_id)
                     VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $8, $12)
                     ON CONFLICT DO NOTHING",
                    DEMO_ORG_ID,
                    id,
                    demo_uuid(&mock_contact),
                    views[i].name,
                    views[i].phone,
                    st,
                    error,
                    at,
                    (st == "delivered" || st == "read").then_some(at),
                    (st == "read").then_some(at),
                    (st == "failed").then_some(at),
                    (st != "failed").then(|| format!("wamid.DEMO.{mock_id}.{mock_contact}"))
                )
                .execute(&mut *tx)
                .await?;
            }
        }
        if status == "scheduled" {
            if let Some(at) = time(&c["scheduledAt"]) {
                sqlx::query!(
                    "INSERT INTO jobs (kind, organization_id, payload, unique_key, run_at)
                     VALUES ('campaign.start', $1, $2, $3, $4) ON CONFLICT (unique_key) DO NOTHING",
                    DEMO_ORG_ID,
                    serde_json::json!({ "campaignId": id }),
                    format!("campaign-start:{id}"),
                    at
                )
                .execute(&mut *tx)
                .await?;
            }
        }
    }
    Ok(())
}

/// Conversations, messages, notes, ratings and saved replies (data/seedInbox.ts, seedReplies.ts).
pub async fn seed_inbox(tx: &mut PgConnection) -> anyhow::Result<()> {
    for c in arr("conversations") {
        let id = demo_uuid(&s(&c["id"]));
        let labels: Vec<String> = serde_json::from_value(c["labels"].clone()).unwrap_or_default();
        let inserted = sqlx::query_scalar!(
            "INSERT INTO conversations (id, organization_id, contact_id, account_id, status, assignee_member_id, labels,
                                        unread, last_message_at, last_message_preview, last_customer_message_at,
                                        first_response_ms, resolved_at, blocked)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14)
             ON CONFLICT DO NOTHING RETURNING id",
            id,
            DEMO_ORG_ID,
            demo_uuid(&s(&c["contactId"])),
            demo_uuid_v(&c["accountId"]),
            s(&c["status"]),
            demo_uuid_v(&c["assigneeId"]),
            &labels[..],
            c["unread"].as_i64().unwrap_or(0) as i32,
            time(&c["lastMessageAt"]).unwrap_or_else(Utc::now),
            s(&c["lastMessagePreview"]),
            time(&c["lastCustomerMessageAt"]),
            c["firstResponseMs"].as_i64(),
            time(&c["resolvedAt"]),
            c["blocked"].as_bool().unwrap_or(false)
        )
        .fetch_optional(&mut *tx)
        .await?;
        if inserted.is_none() {
            continue;
        }
        for r in c["ratings"].as_array().into_iter().flatten() {
            sqlx::query!(
                "INSERT INTO conversation_ratings (id, organization_id, conversation_id, asked_at, agent_member_id, score, rated_at)
                 VALUES ($1, $2, $3, $4, $5, $6, $7) ON CONFLICT DO NOTHING",
                demo_uuid(&s(&r["id"])),
                DEMO_ORG_ID,
                id,
                time(&r["askedAt"]).unwrap_or_else(Utc::now),
                demo_uuid_v(&r["agentId"]),
                r["score"].as_i64().map(|x| x as i16),
                time(&r["ratedAt"])
            )
            .execute(&mut *tx)
            .await?;
        }
        for m in c["favoriteBy"].as_array().into_iter().flatten() {
            sqlx::query!(
                "INSERT INTO conversation_favorites (organization_id, conversation_id, member_id) VALUES ($1, $2, $3)
                 ON CONFLICT DO NOTHING",
                DEMO_ORG_ID,
                id,
                demo_uuid(&s(m))
            )
            .execute(&mut *tx)
            .await?;
        }
        let conv_mock = s(&c["id"]);
        for m in arr("messages")
            .iter()
            .filter(|m| s(&m["conversationId"]) == conv_mock)
        {
            let author = opt_s(&m["author"]);
            let author_member = author.as_deref().and_then(|a| {
                [1u128, 2, 3, 4, 5]
                    .iter()
                    .map(|&n| (n, crate::seed::demo_member_name(n)))
                    .find(|(_, name)| *name == a)
                    .map(|(n, _)| crate::seed::demo_member_id(n))
            });
            sqlx::query!(
                "INSERT INTO messages (id, organization_id, conversation_id, direction, text, at, status, author,
                                       author_member_id, template_name)
                 VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10) ON CONFLICT DO NOTHING",
                demo_uuid(&s(&m["id"])),
                DEMO_ORG_ID,
                id,
                s(&m["direction"]),
                s(&m["text"]),
                time(&m["at"]).unwrap_or_else(Utc::now),
                opt_s(&m["status"]),
                author,
                author_member,
                opt_s(&m["templateName"])
            )
            .execute(&mut *tx)
            .await?;
        }
        for n in arr("notes")
            .iter()
            .filter(|n| s(&n["conversationId"]) == conv_mock)
        {
            let mentions: Vec<Uuid> = n["mentions"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|x| demo_uuid(&s(x)))
                .collect();
            sqlx::query!(
                "INSERT INTO conversation_notes (id, organization_id, conversation_id, author_member_id, author, text, at, mentions)
                 VALUES ($1, $2, $3, $4, $5, $6, $7, $8) ON CONFLICT DO NOTHING",
                demo_uuid(&s(&n["id"])),
                DEMO_ORG_ID,
                id,
                demo_uuid_v(&n["authorId"]),
                s(&n["author"]),
                s(&n["text"]),
                time(&n["at"]).unwrap_or_else(Utc::now),
                &mentions[..]
            )
            .execute(&mut *tx)
            .await?;
        }
    }
    for r in arr("savedReplies") {
        sqlx::query!(
            "INSERT INTO saved_replies (id, organization_id, shortcut, title, text, created_by, updated_at)
             VALUES ($1, $2, $3, $4, $5, $6, $7) ON CONFLICT DO NOTHING",
            demo_uuid(&s(&r["id"])),
            DEMO_ORG_ID,
            s(&r["shortcut"]),
            s(&r["title"]),
            s(&r["text"]),
            s(&r["createdBy"]),
            time(&r["updatedAt"]).unwrap_or_else(Utc::now)
        )
        .execute(&mut *tx)
        .await?;
    }
    Ok(())
}

/// Automation: workflows and their runs, keyword actions, the default action,
/// chatbots, teams, routing and sequences.
pub async fn seed_automation(tx: &mut PgConnection) -> anyhow::Result<()> {
    let mut known: Vec<String> = Vec::new();
    for key in [
        "tags",
        "segments",
        "templates",
        "teams",
        "chatbots",
        "savedReplies",
        "workflows",
    ] {
        known.extend(arr(key).iter().map(|x| s(&x["id"])));
    }
    let is_id = |v: &str| known.iter().any(|k| k == v);
    let remap = |v: &Value| remap_ids(v, &is_id);
    for t in arr("teams") {
        let members: Vec<Uuid> = t["memberIds"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|m| demo_uuid(&s(m)))
            .collect();
        sqlx::query!(
            "INSERT INTO teams (id, organization_id, name, member_ids) VALUES ($1, $2, $3, $4) ON CONFLICT DO NOTHING",
            demo_uuid(&s(&t["id"])),
            DEMO_ORG_ID,
            s(&t["name"]),
            &members[..]
        )
        .execute(&mut *tx)
        .await?;
    }
    for (i, r) in arr("routingRules").iter().enumerate() {
        sqlx::query!(
            "INSERT INTO routing_rules (id, organization_id, name, enabled, condition, target, matched, position)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8) ON CONFLICT DO NOTHING",
            demo_uuid(&s(&r["id"])),
            DEMO_ORG_ID,
            s(&r["name"]),
            r["enabled"].as_bool().unwrap_or(true),
            remap(&r["condition"]),
            remap(&r["target"]),
            r["matched"].as_i64().unwrap_or(0) as i32,
            i as i32
        )
        .execute(&mut *tx)
        .await?;
    }
    let rs = &DEMO["routingSettings"];
    sqlx::query!(
        "UPDATE organizations SET max_open_per_agent = $2, fallback_team_id = $3, default_action = $4 WHERE id = $1",
        DEMO_ORG_ID,
        rs["maxOpenPerAgent"].as_i64().map(|n| n as i32),
        demo_uuid_v(&rs["fallbackTeamId"]),
        DEMO["defaultAction"].clone()
    )
    .execute(&mut *tx)
    .await?;
    for b in arr("chatbots") {
        sqlx::query!(
            "INSERT INTO chatbots (id, organization_id, name, description, enabled, trigger, blocks, connections, runs, completed,
                                   created_at, updated_at, updated_by)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13) ON CONFLICT DO NOTHING",
            demo_uuid(&s(&b["id"])),
            DEMO_ORG_ID,
            s(&b["name"]),
            s(&b["description"]),
            b["enabled"].as_bool().unwrap_or(false),
            b["trigger"].clone(),
            remap(&b["blocks"]),
            b["connections"].clone(),
            b["runs"].as_i64().unwrap_or(0) as i32,
            b["completed"].as_i64().unwrap_or(0) as i32,
            time(&b["createdAt"]).unwrap_or_else(Utc::now),
            time(&b["updatedAt"]).unwrap_or_else(Utc::now),
            s(&b["updatedBy"])
        )
        .execute(&mut *tx)
        .await?;
    }
    for (i, w) in arr("workflows").iter().enumerate() {
        sqlx::query!(
            "INSERT INTO workflows (id, organization_id, name, type, enabled, config, position, runs, last_run_at, created_at, updated_at)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11) ON CONFLICT DO NOTHING",
            demo_uuid(&s(&w["id"])),
            DEMO_ORG_ID,
            s(&w["name"]),
            s(&w["type"]),
            w["enabled"].as_bool().unwrap_or(true),
            remap(&w["config"]),
            i as i32,
            w["runs"].as_i64().unwrap_or(0) as i32,
            time(&w["lastRunAt"]),
            time(&w["createdAt"]).unwrap_or_else(Utc::now),
            time(&w["updatedAt"]).unwrap_or_else(Utc::now)
        )
        .execute(&mut *tx)
        .await?;
    }
    for r in arr("workflowRuns") {
        sqlx::query!(
            "INSERT INTO workflow_runs (id, organization_id, workflow_id, workflow_name, at, contact_name, result, detail)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8) ON CONFLICT DO NOTHING",
            demo_uuid(&format!("run-{}", s(&r["id"]))),
            DEMO_ORG_ID,
            demo_uuid_v(&r["workflowId"]),
            s(&r["workflowName"]),
            time(&r["at"]).unwrap_or_else(Utc::now),
            s(&r["contactName"]),
            s(&r["result"]),
            s(&r["detail"])
        )
        .execute(&mut *tx)
        .await?;
    }
    for (i, k) in arr("keywordActions").iter().enumerate() {
        let keywords: Vec<String> = k["keywords"]
            .as_array()
            .into_iter()
            .flatten()
            .map(s)
            .collect();
        sqlx::query!(
            "INSERT INTO keyword_actions (id, organization_id, keywords, match, reply, saved_reply_id, chatbot_id, opt_out, enabled,
                                         triggered, position, updated_at)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12) ON CONFLICT DO NOTHING",
            demo_uuid(&s(&k["id"])),
            DEMO_ORG_ID,
            &keywords[..],
            s(&k["match"]),
            s(&k["reply"]),
            demo_uuid_v(&k["savedReplyId"]),
            demo_uuid_v(&k["chatbotId"]),
            k["optOut"].as_bool().unwrap_or(false),
            k["enabled"].as_bool().unwrap_or(true),
            k["triggered"].as_i64().unwrap_or(0) as i32,
            i as i32,
            time(&k["updatedAt"]).unwrap_or_else(Utc::now)
        )
        .execute(&mut *tx)
        .await?;
    }
    for q in arr("sequences") {
        sqlx::query!(
            "INSERT INTO sequences (id, organization_id, name, enabled, entry, steps, exit_on_reply, created_at, updated_at)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9) ON CONFLICT DO NOTHING",
            demo_uuid(&s(&q["id"])),
            DEMO_ORG_ID,
            s(&q["name"]),
            q["enabled"].as_bool().unwrap_or(false),
            remap(&q["entry"]),
            remap(&q["steps"]),
            q["exitOnReply"].as_bool().unwrap_or(true),
            time(&q["createdAt"]).unwrap_or_else(Utc::now),
            time(&q["updatedAt"]).unwrap_or_else(Utc::now)
        )
        .execute(&mut *tx)
        .await?;
    }
    Ok(())
}

/// Past invoices from the web demo.
pub async fn seed_billing(tx: &mut PgConnection) -> anyhow::Result<()> {
    for i in arr("invoices") {
        sqlx::query!(
            "INSERT INTO invoices (id, organization_id, number, issued_at, description, amount, status)
             VALUES ($1, $2, $3, $4, $5, $6, $7) ON CONFLICT DO NOTHING",
            demo_uuid(&s(&i["id"])),
            DEMO_ORG_ID,
            s(&i["number"]),
            time(&i["date"]).unwrap_or_else(Utc::now),
            s(&i["description"]),
            i["amount"].as_i64().unwrap_or(0),
            s(&i["status"])
        )
        .execute(&mut *tx)
        .await?;
    }
    for n in arr("notifications") {
        let id = demo_uuid(&s(&n["id"]));
        sqlx::query!(
            "INSERT INTO notifications (id, organization_id, kind, title, body, link, created_at)
             VALUES ($1, $2, $3, $4, $5, $6, $7) ON CONFLICT DO NOTHING",
            id,
            DEMO_ORG_ID,
            s(&n["kind"]),
            s(&n["title"]),
            s(&n["body"]),
            opt_s(&n["link"]).map(|l| match l.strip_prefix("/app/campaigns/") {
                Some(mock) if !mock.is_empty() => format!("/app/campaigns/{}", demo_uuid(mock)),
                _ => l,
            }),
            time(&n["at"]).unwrap_or_else(Utc::now)
        )
        .execute(&mut *tx)
        .await?;
        for m in n["readBy"].as_array().into_iter().flatten() {
            sqlx::query!(
                "INSERT INTO notification_reads (organization_id, notification_id, member_id) VALUES ($1, $2, $3)
                 ON CONFLICT DO NOTHING",
                DEMO_ORG_ID,
                id,
                demo_uuid(&s(m))
            )
            .execute(&mut *tx)
            .await?;
        }
    }
    Ok(())
}

/// Every module's sample data, in dependency order.
pub async fn seed_all(tx: &mut PgConnection) -> anyhow::Result<()> {
    seed_contacts(tx).await?;
    seed_templates(tx).await?;
    seed_campaigns(tx).await?;
    seed_inbox(tx).await?;
    seed_automation(tx).await?;
    seed_billing(tx).await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_are_stable_and_uuids_kept() {
        assert_eq!(demo_uuid("c1"), demo_uuid("c1"));
        assert_ne!(demo_uuid("c1"), demo_uuid("c2"));
        assert_eq!(demo_uuid("c1").get_version_num(), 4);
        let member = "00000000-0000-4000-8000-000000020001";
        assert_eq!(demo_uuid(member).to_string(), member);
        assert_eq!(arr("contacts").len(), 42);
    }
}

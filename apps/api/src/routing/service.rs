//! services/routingService.ts on the server, with the same messages.

use std::collections::{BTreeMap, HashMap, HashSet};

use sqlx::PgConnection;
use uuid::Uuid;

use crate::audit;
use crate::contacts::Contact;
use crate::entitlements;
use crate::error::{ApiError, ApiResult};
use crate::routing::{
    RoutingDecision, RoutingRule, RoutingSettings, RoutingSnapshot, RuleInput, TeamDto,
};
use crate::rules::automation::{self as rules, Candidate, Condition, RouteContact, Target};
use crate::state::AppState;
use crate::tenancy::{OrgCtx, OrgId};

pub async fn teams(conn: &mut PgConnection, org: &OrgId) -> ApiResult<Vec<TeamDto>> {
    Ok(sqlx::query_as!(
        TeamDto,
        "SELECT id, name, member_ids FROM teams WHERE organization_id = $1 ORDER BY lower(name)",
        org.as_uuid()
    )
    .fetch_all(&mut *conn)
    .await?)
}

pub async fn rules(conn: &mut PgConnection, org: &OrgId) -> ApiResult<Vec<RoutingRule>> {
    let rows = sqlx::query!(
        "SELECT id, name, enabled, condition, target, matched FROM routing_rules
         WHERE organization_id = $1 ORDER BY position, name",
        org.as_uuid()
    )
    .fetch_all(&mut *conn)
    .await?;
    Ok(rows
        .into_iter()
        .filter_map(|r| {
            Some(RoutingRule {
                id: r.id,
                name: r.name,
                enabled: r.enabled,
                condition: serde_json::from_value(r.condition).ok()?,
                target: serde_json::from_value(r.target).ok()?,
                matched: r.matched,
            })
        })
        .collect())
}

pub async fn settings(conn: &mut PgConnection, org: &OrgId) -> ApiResult<RoutingSettings> {
    let r = sqlx::query!(
        "SELECT max_open_per_agent, fallback_team_id, routing_last_assigned FROM organizations WHERE id = $1",
        org.as_uuid()
    )
    .fetch_one(&mut *conn)
    .await?;
    Ok(RoutingSettings {
        max_open_per_agent: r.max_open_per_agent,
        fallback_team_id: r.fallback_team_id,
        last_assigned: serde_json::from_value(r.routing_last_assigned).unwrap_or_default(),
    })
}

/// Open conversations per member (not resolved, not blocked).
pub async fn open_loads(conn: &mut PgConnection, org: &OrgId) -> ApiResult<HashMap<Uuid, i64>> {
    Ok(sqlx::query!(
        r#"SELECT assignee_member_id AS "id!", count(*) AS "n!" FROM conversations
           WHERE organization_id = $1 AND assignee_member_id IS NOT NULL AND status <> 'resolved' AND NOT blocked
           GROUP BY assignee_member_id"#,
        org.as_uuid()
    )
    .fetch_all(&mut *conn)
    .await?
    .into_iter()
    .map(|r| (r.id, r.n))
    .collect())
}

pub async fn snapshot(state: &AppState, ctx: &OrgCtx) -> ApiResult<RoutingSnapshot> {
    let mut conn = state.db.acquire().await?;
    let org = ctx.org();
    let agents = crate::inbox::service::inbox_members(&mut conn, org).await?;
    let loads = open_loads(&mut conn, org).await?;
    let unassigned_open = sqlx::query_scalar!(
        r#"SELECT count(*) AS "n!" FROM conversations
           WHERE organization_id = $1 AND assignee_member_id IS NULL AND status <> 'resolved' AND NOT blocked"#,
        org.as_uuid()
    )
    .fetch_one(&mut *conn)
    .await?;
    Ok(RoutingSnapshot {
        teams: teams(&mut conn, org).await?,
        rules: rules(&mut conn, org).await?,
        settings: settings(&mut conn, org).await?,
        loads: agents
            .iter()
            .map(|m| (m.id, loads.get(&m.id).copied().unwrap_or(0)))
            .collect::<BTreeMap<_, _>>(),
        agents,
        unassigned_open,
    })
}

/// `route`: decides who gets a new conversation. With `commit`, moves the
/// round-robin pointer and counts the rule. Call inside a transaction that
/// holds the organization lock when committing, so two conversations can't
/// both take the last free slot.
pub async fn route(
    conn: &mut PgConnection,
    org: &OrgId,
    contact: &Contact,
    message: &str,
    commit: bool,
) -> ApiResult<RoutingDecision> {
    let settings = settings(&mut *conn, org).await?;
    let teams: Vec<rules::Team> = teams(&mut *conn, org)
        .await?
        .into_iter()
        .map(|t| rules::Team {
            id: t.id.to_string(),
            name: t.name,
            member_ids: t.member_ids.iter().map(Uuid::to_string).collect(),
        })
        .collect();
    let rule_list: Vec<rules::Rule> = rules(&mut *conn, org)
        .await?
        .into_iter()
        .map(|r| rules::Rule {
            id: r.id.to_string(),
            name: r.name,
            enabled: r.enabled,
            condition: r.condition,
            target: r.target,
        })
        .collect();
    let loads = open_loads(&mut *conn, org).await?;
    let members: Vec<Candidate> = crate::inbox::service::inbox_members(&mut *conn, org)
        .await?
        .into_iter()
        .map(|m| Candidate {
            id: m.id.to_string(),
            name: m.name,
            open: loads.get(&m.id).copied().unwrap_or(0),
        })
        .collect();
    let rule_settings = rules::Settings {
        max_open_per_agent: settings.max_open_per_agent.map(i64::from),
        fallback_team_id: settings.fallback_team_id.map(|t| t.to_string()),
        last_assigned: settings.last_assigned.clone(),
    };
    let tag_ids: Vec<String> = contact.tag_ids.iter().map(Uuid::to_string).collect();
    let (decision, team) = rules::decide_route(
        &rule_list,
        &rule_settings,
        &teams,
        &members,
        &RouteContact {
            tag_ids: &tag_ids,
            fields: &contact.fields,
        },
        message,
    );
    if commit && decision.member_id.is_some() {
        if let (Some(team), Some(member)) = (team, decision.member_id.as_ref()) {
            sqlx::query!(
                "UPDATE organizations SET routing_last_assigned = routing_last_assigned || jsonb_build_object($2::text, $3::text)
                 WHERE id = $1",
                org.as_uuid(),
                team,
                member
            )
            .execute(&mut *conn)
            .await?;
        }
        if let Some(rule) = decision
            .rule_id
            .as_deref()
            .and_then(|r| Uuid::parse_str(r).ok())
        {
            sqlx::query!(
                "UPDATE routing_rules SET matched = matched + 1 WHERE organization_id = $1 AND id = $2",
                org.as_uuid(),
                rule
            )
            .execute(&mut *conn)
            .await?;
        }
    }
    Ok(decision)
}

async fn validate_rule(conn: &mut PgConnection, org: &OrgId, input: &RuleInput) -> ApiResult<()> {
    if input.name.trim().is_empty() {
        return Err(ApiError::validation("Give the rule a name."));
    }
    match &input.condition {
        Condition::Any => {}
        Condition::Keyword { keywords } => {
            if keywords.iter().all(|k| k.trim().is_empty()) {
                return Err(ApiError::validation("Add at least one keyword."));
            }
        }
        Condition::Tag { tag_id } => {
            let ok = match Uuid::parse_str(tag_id) {
                Ok(id) => crate::contacts::repo::tags(&mut *conn, org)
                    .await?
                    .iter()
                    .any(|t| t.id == id),
                Err(_) => false,
            };
            if !ok {
                return Err(ApiError::validation("Choose a tag."));
            }
        }
        Condition::Field { key, value } => {
            let known = crate::contacts::repo::custom_fields(&mut *conn, org)
                .await?
                .iter()
                .any(|f| &f.key == key);
            if !known || value.trim().is_empty() {
                return Err(ApiError::validation("Choose a field and enter the value."));
            }
        }
    }
    match &input.target {
        Target::Team { team_id, strategy } => {
            if !matches!(strategy.as_str(), "round_robin" | "least_busy") {
                return Err(ApiError::validation(
                    "Choose how the team shares conversations.",
                ));
            }
            let ok = match Uuid::parse_str(team_id) {
                Ok(id) => teams(&mut *conn, org).await?.iter().any(|t| t.id == id),
                Err(_) => false,
            };
            if !ok {
                return Err(ApiError::validation("Choose a team."));
            }
        }
        Target::Agent { member_id } => {
            let ok = match Uuid::parse_str(member_id) {
                Ok(id) => crate::automation::service::routable_ids(&mut *conn, org)
                    .await?
                    .contains(&id),
                Err(_) => false,
            };
            if !ok {
                return Err(ApiError::validation("Choose an active agent."));
            }
        }
    }
    Ok(())
}

/// Where a team is referenced, so it can't be deleted from under them.
pub async fn team_usage(
    conn: &mut PgConnection,
    org: &OrgId,
    team_id: Uuid,
) -> ApiResult<Vec<String>> {
    let id = team_id.to_string();
    let mut out: Vec<String> = rules(&mut *conn, org)
        .await?
        .into_iter()
        .filter(|r| matches!(&r.target, Target::Team { team_id, .. } if *team_id == id))
        .map(|r| format!("rule \"{}\"", r.name))
        .collect();
    if settings(&mut *conn, org).await?.fallback_team_id == Some(team_id) {
        out.push("the fallback setting".into());
    }
    for bot in crate::chatbots::service::all(&mut *conn, org).await? {
        let uses = bot.blocks.iter().any(|b| {
            b.kind == "assign"
                && b.data["target"].as_str() == Some("team")
                && b.data["teamId"].as_str() == Some(id.as_str())
        });
        if uses {
            out.push(format!("chatbot \"{}\"", bot.name));
        }
    }
    Ok(out)
}

pub async fn save_team(
    state: &AppState,
    ctx: &OrgCtx,
    name: &str,
    member_ids: Vec<Uuid>,
    id: Option<Uuid>,
) -> ApiResult<()> {
    let name = name.trim();
    if name.is_empty() {
        return Err(ApiError::validation("Give the team a name."));
    }
    let mut tx = state.db.begin().await?;
    entitlements::lock(&mut tx, ctx.org()).await?;
    let org = ctx.org().as_uuid();
    let taken = sqlx::query_scalar!(
        r#"SELECT EXISTS (SELECT 1 FROM teams WHERE organization_id = $1 AND lower(name) = lower($2)
             AND ($3::uuid IS NULL OR id <> $3)) AS "x!""#,
        org,
        name,
        id
    )
    .fetch_one(&mut *tx)
    .await?;
    if taken {
        return Err(ApiError::conflict(format!(
            "There's already a team called \"{name}\"."
        )));
    }
    let valid = crate::automation::service::routable_ids(&mut tx, ctx.org()).await?;
    let mut seen = HashSet::new();
    let members: Vec<Uuid> = member_ids
        .into_iter()
        .filter(|m| valid.contains(m) && seen.insert(*m))
        .collect();
    if members.is_empty() {
        return Err(ApiError::validation(
            "Add at least one active owner, admin or agent.",
        ));
    }
    match id {
        Some(id) => {
            let n = sqlx::query!(
                "UPDATE teams SET name = $3, member_ids = $4 WHERE organization_id = $1 AND id = $2",
                org,
                id,
                name,
                &members
            )
            .execute(&mut *tx)
            .await?
            .rows_affected();
            if n == 0 {
                return Err(ApiError::not_found("Team not found."));
            }
        }
        None => {
            sqlx::query!(
                "INSERT INTO teams (organization_id, name, member_ids) VALUES ($1, $2, $3)",
                org,
                name,
                &members
            )
            .execute(&mut *tx)
            .await?;
        }
    }
    let line = format!(
        "{} team \"{name}\"",
        if id.is_some() { "updated" } else { "created" }
    );
    audit::record(&mut *tx, ctx.org(), (&ctx.actor).into(), "inbox", &line).await?;
    tx.commit().await?;
    Ok(())
}

pub async fn remove_team(state: &AppState, ctx: &OrgCtx, id: Uuid) -> ApiResult<()> {
    let mut tx = state.db.begin().await?;
    entitlements::lock(&mut tx, ctx.org()).await?;
    let usage = team_usage(&mut tx, ctx.org(), id).await?;
    if !usage.is_empty() {
        let those = if usage.len() > 1 { "those" } else { "that" };
        return Err(ApiError::conflict(format!(
            "This team is used by {}. Change {those} first.",
            usage.join(", ")
        )));
    }
    let name = sqlx::query_scalar!(
        "DELETE FROM teams WHERE organization_id = $1 AND id = $2 RETURNING name",
        ctx.org().as_uuid(),
        id
    )
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| ApiError::not_found("Team not found."))?;
    sqlx::query!(
        "UPDATE organizations SET routing_last_assigned = routing_last_assigned - $2 WHERE id = $1",
        ctx.org().as_uuid(),
        id.to_string()
    )
    .execute(&mut *tx)
    .await?;
    audit::record(
        &mut *tx,
        ctx.org(),
        (&ctx.actor).into(),
        "inbox",
        &format!("deleted team \"{name}\""),
    )
    .await?;
    tx.commit().await?;
    Ok(())
}

pub async fn save_rule(
    state: &AppState,
    ctx: &OrgCtx,
    input: RuleInput,
    id: Option<Uuid>,
) -> ApiResult<()> {
    let mut tx = state.db.begin().await?;
    entitlements::lock(&mut tx, ctx.org()).await?;
    validate_rule(&mut tx, ctx.org(), &input).await?;
    let condition = match input.condition {
        Condition::Keyword { keywords } => Condition::Keyword {
            keywords: keywords
                .iter()
                .map(|k| k.trim().to_lowercase())
                .filter(|k| !k.is_empty())
                .collect(),
        },
        other => other,
    };
    let name = input.name.trim();
    let condition = serde_json::to_value(&condition).unwrap_or_default();
    let target = serde_json::to_value(&input.target).unwrap_or_default();
    match id {
        Some(id) => {
            let n = sqlx::query!(
                "UPDATE routing_rules SET name = $3, condition = $4, target = $5 WHERE organization_id = $1 AND id = $2",
                ctx.org().as_uuid(),
                id,
                name,
                condition,
                target
            )
            .execute(&mut *tx)
            .await?
            .rows_affected();
            if n == 0 {
                return Err(ApiError::not_found("Rule not found."));
            }
        }
        None => {
            sqlx::query!(
                "INSERT INTO routing_rules (organization_id, name, condition, target, position)
                 VALUES ($1, $2, $3, $4, (SELECT COALESCE(max(position) + 1, 0) FROM routing_rules WHERE organization_id = $1))",
                ctx.org().as_uuid(),
                name,
                condition,
                target
            )
            .execute(&mut *tx)
            .await?;
        }
    }
    let line = format!(
        "{} routing rule \"{name}\"",
        if id.is_some() { "updated" } else { "created" }
    );
    audit::record(&mut *tx, ctx.org(), (&ctx.actor).into(), "inbox", &line).await?;
    tx.commit().await?;
    Ok(())
}

pub async fn toggle_rule(state: &AppState, ctx: &OrgCtx, id: Uuid, enabled: bool) -> ApiResult<()> {
    let n = sqlx::query!(
        "UPDATE routing_rules SET enabled = $3 WHERE organization_id = $1 AND id = $2",
        ctx.org().as_uuid(),
        id,
        enabled
    )
    .execute(&state.db)
    .await?
    .rows_affected();
    if n == 0 {
        return Err(ApiError::not_found("Rule not found."));
    }
    Ok(())
}

/// Swaps a rule with its neighbour (`direction` -1 = up, 1 = down).
pub async fn move_rule(state: &AppState, ctx: &OrgCtx, id: Uuid, direction: i32) -> ApiResult<()> {
    if direction != -1 && direction != 1 {
        return Err(ApiError::validation("Move a rule up or down by one."));
    }
    let mut tx = state.db.begin().await?;
    entitlements::lock(&mut tx, ctx.org()).await?;
    let ids: Vec<Uuid> = rules(&mut tx, ctx.org())
        .await?
        .into_iter()
        .map(|r| r.id)
        .collect();
    let Some(i) = ids.iter().position(|r| *r == id) else {
        return Err(ApiError::not_found("Rule not found."));
    };
    let j = i as i64 + i64::from(direction);
    if j < 0 || j >= ids.len() as i64 {
        return Ok(());
    }
    let mut ids = ids;
    ids.swap(i, j as usize);
    let positions: Vec<i32> = (0..ids.len() as i32).collect();
    sqlx::query!(
        "UPDATE routing_rules r SET position = o.pos FROM unnest($2::uuid[], $3::int[]) AS o(id, pos)
         WHERE r.organization_id = $1 AND r.id = o.id",
        ctx.org().as_uuid(),
        &ids,
        &positions
    )
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(())
}

pub async fn remove_rule(state: &AppState, ctx: &OrgCtx, id: Uuid) -> ApiResult<()> {
    let mut tx = state.db.begin().await?;
    let name = sqlx::query_scalar!(
        "DELETE FROM routing_rules WHERE organization_id = $1 AND id = $2 RETURNING name",
        ctx.org().as_uuid(),
        id
    )
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| ApiError::not_found("Rule not found."))?;
    audit::record(
        &mut *tx,
        ctx.org(),
        (&ctx.actor).into(),
        "inbox",
        &format!("deleted routing rule \"{name}\""),
    )
    .await?;
    tx.commit().await?;
    Ok(())
}

pub async fn save_settings(
    state: &AppState,
    ctx: &OrgCtx,
    max_open_per_agent: Option<i32>,
    fallback_team_id: Option<Uuid>,
) -> ApiResult<()> {
    if max_open_per_agent.is_some_and(|m| !(1..=500).contains(&m)) {
        return Err(ApiError::validation(
            "The limit must be between 1 and 500 open conversations.",
        ));
    }
    let mut tx = state.db.begin().await?;
    entitlements::lock(&mut tx, ctx.org()).await?;
    if let Some(team) = fallback_team_id {
        if !teams(&mut tx, ctx.org())
            .await?
            .iter()
            .any(|t| t.id == team)
        {
            return Err(ApiError::validation("Choose an existing team."));
        }
    }
    sqlx::query!(
        "UPDATE organizations SET max_open_per_agent = $2, fallback_team_id = $3 WHERE id = $1",
        ctx.org().as_uuid(),
        max_open_per_agent,
        fallback_team_id
    )
    .execute(&mut *tx)
    .await?;
    audit::record(
        &mut *tx,
        ctx.org(),
        (&ctx.actor).into(),
        "inbox",
        "updated routing settings",
    )
    .await?;
    tx.commit().await?;
    Ok(())
}

/// The latest customer message of a conversation, for routing.
async fn last_inbound(
    conn: &mut PgConnection,
    org: &OrgId,
    conversation: Uuid,
) -> ApiResult<String> {
    Ok(sqlx::query_scalar!(
        "SELECT text FROM messages WHERE organization_id = $1 AND conversation_id = $2 AND direction = 'in'
         ORDER BY at DESC LIMIT 1",
        org.as_uuid(),
        conversation
    )
    .fetch_optional(&mut *conn)
    .await?
    .unwrap_or_default())
}

/// Routes every open, unassigned conversation now, using each one's latest customer message.
pub async fn route_unassigned(state: &AppState, ctx: &OrgCtx) -> ApiResult<(i64, i64)> {
    let mut tx = state.db.begin().await?;
    entitlements::lock(&mut tx, ctx.org()).await?;
    let open = sqlx::query!(
        "SELECT id, contact_id FROM conversations
         WHERE organization_id = $1 AND assignee_member_id IS NULL AND status <> 'resolved' AND NOT blocked
         ORDER BY last_message_at",
        ctx.org().as_uuid()
    )
    .fetch_all(&mut *tx)
    .await?;
    let (mut assigned, mut left) = (0, 0);
    for c in open {
        let Some(contact) = crate::contacts::repo::get(&mut *tx, ctx.org(), c.contact_id).await?
        else {
            continue;
        };
        let text = last_inbound(&mut tx, ctx.org(), c.id).await?;
        let decision = route(&mut tx, ctx.org(), &contact, &text, true).await?;
        match decision
            .member_id
            .as_deref()
            .and_then(|m| Uuid::parse_str(m).ok())
        {
            Some(member) => {
                sqlx::query!(
                    "UPDATE conversations SET assignee_member_id = $3 WHERE organization_id = $1 AND id = $2",
                    ctx.org().as_uuid(),
                    c.id,
                    member
                )
                .execute(&mut *tx)
                .await?;
                assigned += 1;
            }
            None => left += 1,
        }
    }
    let s = if assigned == 1 { "" } else { "s" };
    audit::record(
        &mut *tx,
        ctx.org(),
        (&ctx.actor).into(),
        "inbox",
        &format!("routed {assigned} unassigned conversation{s}"),
    )
    .await?;
    tx.commit().await?;
    Ok((assigned, left))
}

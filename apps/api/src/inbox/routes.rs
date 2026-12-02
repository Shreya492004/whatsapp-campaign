use axum::extract::State;
use axum::http::{Method, StatusCode};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::error::{ApiJson, ApiPath, ApiQuery, ApiResult};
use crate::inbox::replies::{self, SavedReply, SavedReplyInput};
use crate::inbox::service::{self, MyNote, SettingsPatch, View, Workload};
use crate::inbox::{InboxSettings, InboxSnapshot, RatingOutcome, ThreadSnapshot};
use crate::permissions::Permission;
use crate::routes::{org, RouteDef};
use crate::state::AppState;
use crate::tenancy::OrgCtx;

pub fn routes() -> Vec<RouteDef> {
    use Permission::{InboxAll as All, InboxReply as Reply, InboxView as ViewP, RepliesManage};
    vec![
        org(Method::GET, "/conversations", Some(ViewP), list),
        org(
            Method::GET,
            "/conversations/notes/mine",
            Some(ViewP),
            my_notes,
        ),
        org(Method::GET, "/conversations/{id}", Some(ViewP), thread),
        org(
            Method::POST,
            "/conversations/{id}/reply",
            Some(Reply),
            reply,
        ),
        org(
            Method::POST,
            "/conversations/{id}/template",
            Some(Reply),
            send_template,
        ),
        org(
            Method::POST,
            "/conversations/{id}/notes",
            Some(ViewP),
            add_note,
        ),
        org(
            Method::POST,
            "/conversations/{id}/favorite",
            Some(ViewP),
            toggle_favorite,
        ),
        org(
            Method::POST,
            "/conversations/{id}/block",
            Some(All),
            set_blocked,
        ),
        org(
            Method::POST,
            "/conversations/{id}/assign",
            Some(ViewP),
            assign,
        ),
        org(
            Method::POST,
            "/conversations/{id}/status",
            Some(Reply),
            set_status,
        ),
        org(
            Method::POST,
            "/conversations/{id}/rating",
            Some(All),
            record_rating,
        ),
        org(
            Method::PUT,
            "/conversations/{id}/labels",
            Some(Reply),
            set_labels,
        ),
        org(Method::PATCH, "/inbox/settings", Some(All), save_settings),
        // workload: My Performance (own row) and analytics (team:view sees all).
        org(Method::GET, "/inbox/workload", None, workload),
        org(Method::GET, "/inbox/my-activity", Some(ViewP), my_activity),
        org(Method::GET, "/saved-replies", Some(ViewP), list_replies),
        org(
            Method::POST,
            "/saved-replies",
            Some(RepliesManage),
            create_reply,
        ),
        org(
            Method::PUT,
            "/saved-replies/{id}",
            Some(RepliesManage),
            update_reply,
        ),
        org(
            Method::DELETE,
            "/saved-replies/{id}",
            Some(RepliesManage),
            remove_reply,
        ),
    ]
}

type S = State<AppState>;
type Id = ApiPath<Uuid>;
type NoContent = ApiResult<StatusCode>;

#[derive(Deserialize)]
struct ViewQuery {
    view: Option<View>,
}

async fn list(
    ctx: OrgCtx,
    State(s): S,
    ApiQuery(q): ApiQuery<ViewQuery>,
) -> ApiResult<ApiJson<InboxSnapshot>> {
    Ok(ApiJson(
        service::list(&s, &ctx, q.view.unwrap_or(View::Inbox)).await?,
    ))
}

async fn thread(ctx: OrgCtx, State(s): S, ApiPath(id): Id) -> ApiResult<ApiJson<ThreadSnapshot>> {
    Ok(ApiJson(service::thread(&s, &ctx, id).await?))
}

#[derive(Deserialize)]
struct Text {
    text: String,
}

async fn reply(ctx: OrgCtx, State(s): S, ApiPath(id): Id, ApiJson(b): ApiJson<Text>) -> NoContent {
    service::reply(&s, &ctx, id, &b.text).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct TemplateBody {
    template_id: Uuid,
}

async fn send_template(
    ctx: OrgCtx,
    State(s): S,
    ApiPath(id): Id,
    ApiJson(b): ApiJson<TemplateBody>,
) -> NoContent {
    service::send_template(&s, &ctx, id, b.template_id).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn add_note(
    ctx: OrgCtx,
    State(s): S,
    ApiPath(id): Id,
    ApiJson(b): ApiJson<Text>,
) -> NoContent {
    service::add_note(&s, &ctx, id, &b.text).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Serialize)]
struct Favorite {
    favorite: bool,
}

async fn toggle_favorite(
    ctx: OrgCtx,
    State(s): S,
    ApiPath(id): Id,
) -> ApiResult<ApiJson<Favorite>> {
    Ok(ApiJson(Favorite {
        favorite: service::toggle_favorite(&s, &ctx, id).await?,
    }))
}

#[derive(Deserialize)]
struct Blocked {
    blocked: bool,
}

async fn set_blocked(
    ctx: OrgCtx,
    State(s): S,
    ApiPath(id): Id,
    ApiJson(b): ApiJson<Blocked>,
) -> NoContent {
    service::set_blocked(&s, &ctx, id, b.blocked).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Assign {
    member_id: Option<Uuid>,
}

async fn assign(
    ctx: OrgCtx,
    State(s): S,
    ApiPath(id): Id,
    ApiJson(b): ApiJson<Assign>,
) -> NoContent {
    service::assign(&s, &ctx, id, b.member_id).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
struct StatusBody {
    status: String,
}

async fn set_status(
    ctx: OrgCtx,
    State(s): S,
    ApiPath(id): Id,
    ApiJson(b): ApiJson<StatusBody>,
) -> ApiResult<ApiJson<Option<RatingOutcome>>> {
    Ok(ApiJson(service::set_status(&s, &ctx, id, &b.status).await?))
}

#[derive(Deserialize)]
struct Score {
    score: i16,
}

async fn record_rating(
    ctx: OrgCtx,
    State(s): S,
    ApiPath(id): Id,
    ApiJson(b): ApiJson<Score>,
) -> NoContent {
    service::record_rating(&s, &ctx, id, b.score).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
struct Labels {
    labels: Vec<String>,
}

async fn set_labels(
    ctx: OrgCtx,
    State(s): S,
    ApiPath(id): Id,
    ApiJson(b): ApiJson<Labels>,
) -> NoContent {
    service::set_labels(&s, &ctx, id, b.labels).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn my_notes(ctx: OrgCtx, State(s): S) -> ApiResult<ApiJson<Vec<MyNote>>> {
    Ok(ApiJson(service::my_notes(&s, &ctx).await?))
}

async fn save_settings(
    ctx: OrgCtx,
    State(s): S,
    ApiJson(p): ApiJson<SettingsPatch>,
) -> ApiResult<ApiJson<InboxSettings>> {
    Ok(ApiJson(service::save_settings(&s, &ctx, p).await?))
}

#[derive(Deserialize)]
struct Members {
    /// Comma-separated member ids; all handlers when absent.
    members: Option<String>,
}

async fn workload(
    ctx: OrgCtx,
    State(s): S,
    ApiQuery(q): ApiQuery<Members>,
) -> ApiResult<ApiJson<Vec<Workload>>> {
    let ids = q.members.map(|m| {
        m.split(',')
            .filter_map(|x| Uuid::parse_str(x.trim()).ok())
            .collect()
    });
    Ok(ApiJson(service::workload(&s, &ctx, ids).await?))
}

#[derive(Serialize)]
struct DaySent {
    date: chrono::NaiveDate,
    sent: i64,
}

async fn my_activity(ctx: OrgCtx, State(s): S) -> ApiResult<ApiJson<Vec<DaySent>>> {
    Ok(ApiJson(
        service::my_daily_sent(&s, &ctx, 14)
            .await?
            .into_iter()
            .map(|(date, sent)| DaySent { date, sent })
            .collect(),
    ))
}

async fn list_replies(ctx: OrgCtx, State(s): S) -> ApiResult<ApiJson<Vec<SavedReply>>> {
    Ok(ApiJson(replies::list(&s, &ctx).await?))
}

async fn create_reply(ctx: OrgCtx, State(s): S, ApiJson(b): ApiJson<SavedReplyInput>) -> NoContent {
    replies::save(&s, &ctx, b, None).await?;
    Ok(StatusCode::CREATED)
}

async fn update_reply(
    ctx: OrgCtx,
    State(s): S,
    ApiPath(id): Id,
    ApiJson(b): ApiJson<SavedReplyInput>,
) -> NoContent {
    replies::save(&s, &ctx, b, Some(id)).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn remove_reply(ctx: OrgCtx, State(s): S, ApiPath(id): Id) -> NoContent {
    replies::remove(&s, &ctx, id).await?;
    Ok(StatusCode::NO_CONTENT)
}

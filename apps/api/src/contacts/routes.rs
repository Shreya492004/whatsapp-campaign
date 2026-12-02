use axum::extract::{DefaultBodyLimit, State};
use axum::http::{Method, StatusCode};
use serde::Deserialize;
use uuid::Uuid;

use crate::contacts::csv_jobs::{self, ExportRequest, ImportRequest, RunStatus};
use crate::contacts::service::{self, SegmentInput};
use crate::contacts::{
    Contact, ContactDetail, ContactInput, ContactsSnapshot, CustomField, ImportRow, Tag,
};
use crate::error::{ApiJson, ApiPath, ApiResult};
use crate::permissions::Permission;
use crate::routes::{org, RouteDef};
use crate::state::AppState;
use crate::tenancy::OrgCtx;

/// CSV uploads may be larger than ordinary JSON bodies.
const CSV_BODY_LIMIT: usize = 12 * 1024 * 1024;

fn big(mut def: RouteDef) -> RouteDef {
    def.handler = def.handler.layer(DefaultBodyLimit::max(CSV_BODY_LIMIT));
    def
}

pub fn routes() -> Vec<RouteDef> {
    use Permission::{ContactsExport as Export, ContactsManage as Manage, ContactsView as View};
    vec![
        org(Method::GET, "/contacts", Some(View), snapshot),
        org(Method::GET, "/contacts/{id}", Some(View), detail),
        org(Method::POST, "/contacts", Some(Manage), create),
        org(Method::PUT, "/contacts/{id}", Some(Manage), update),
        org(Method::POST, "/contacts/delete", Some(Manage), remove),
        org(Method::POST, "/contacts/tag", Some(Manage), add_tag),
        org(
            Method::POST,
            "/contacts/{id}/opt-out",
            Some(Manage),
            opt_out,
        ),
        big(org(
            Method::POST,
            "/contacts/import/preview",
            Some(Manage),
            preview_import,
        )),
        big(org(
            Method::POST,
            "/contacts/imports",
            Some(Manage),
            start_import,
        )),
        org(
            Method::GET,
            "/contacts/imports/{id}",
            Some(Manage),
            import_status,
        ),
        org(
            Method::POST,
            "/contacts/exports",
            Some(Export),
            start_export,
        ),
        org(
            Method::GET,
            "/contacts/exports/{id}",
            Some(Export),
            export_status,
        ),
        org(Method::POST, "/tags", Some(Manage), create_tag),
        org(Method::PUT, "/tags/{id}", Some(Manage), rename_tag),
        org(Method::DELETE, "/tags/{id}", Some(Manage), delete_tag),
        org(Method::POST, "/custom-fields", Some(Manage), create_field),
        org(
            Method::DELETE,
            "/custom-fields/{id}",
            Some(Manage),
            delete_field,
        ),
        org(Method::POST, "/segments", Some(Manage), create_segment),
        org(Method::PUT, "/segments/{id}", Some(Manage), update_segment),
        org(
            Method::DELETE,
            "/segments/{id}",
            Some(Manage),
            delete_segment,
        ),
    ]
}

type Ctx = OrgCtx;
type S = State<AppState>;

async fn snapshot(ctx: Ctx, State(s): S) -> ApiResult<ApiJson<ContactsSnapshot>> {
    Ok(ApiJson(service::snapshot(&s, &ctx).await?))
}

async fn detail(
    ctx: Ctx,
    State(s): S,
    ApiPath(id): ApiPath<Uuid>,
) -> ApiResult<ApiJson<ContactDetail>> {
    Ok(ApiJson(service::detail(&s, &ctx, id).await?))
}

async fn create(
    ctx: Ctx,
    State(s): S,
    ApiJson(input): ApiJson<ContactInput>,
) -> ApiResult<(StatusCode, ApiJson<Contact>)> {
    Ok((
        StatusCode::CREATED,
        ApiJson(service::create(&s, &ctx, input).await?),
    ))
}

async fn update(
    ctx: Ctx,
    State(s): S,
    ApiPath(id): ApiPath<Uuid>,
    ApiJson(input): ApiJson<ContactInput>,
) -> ApiResult<StatusCode> {
    service::update(&s, &ctx, id, input).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
struct Ids {
    ids: Vec<Uuid>,
}

async fn remove(ctx: Ctx, State(s): S, ApiJson(body): ApiJson<Ids>) -> ApiResult<StatusCode> {
    service::remove(&s, &ctx, &body.ids).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct TagBody {
    ids: Vec<Uuid>,
    tag_id: Uuid,
}

async fn add_tag(ctx: Ctx, State(s): S, ApiJson(body): ApiJson<TagBody>) -> ApiResult<StatusCode> {
    service::add_tag(&s, &ctx, &body.ids, body.tag_id).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn opt_out(ctx: Ctx, State(s): S, ApiPath(id): ApiPath<Uuid>) -> ApiResult<StatusCode> {
    service::opt_out(&s, &ctx, id).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
struct PreviewBody {
    text: String,
}

async fn preview_import(
    ctx: Ctx,
    State(s): S,
    ApiJson(body): ApiJson<PreviewBody>,
) -> ApiResult<ApiJson<Vec<ImportRow>>> {
    Ok(ApiJson(
        service::preview_import(&s, &ctx, &body.text).await?,
    ))
}

async fn start_import(
    ctx: Ctx,
    State(s): S,
    ApiJson(body): ApiJson<ImportRequest>,
) -> ApiResult<(StatusCode, ApiJson<RunStatus>)> {
    Ok((
        StatusCode::ACCEPTED,
        ApiJson(csv_jobs::start_import(&s, &ctx, body).await?),
    ))
}

async fn import_status(
    ctx: Ctx,
    State(s): S,
    ApiPath(id): ApiPath<Uuid>,
) -> ApiResult<ApiJson<RunStatus>> {
    Ok(ApiJson(csv_jobs::import_status(&s, &ctx, id).await?))
}

async fn start_export(
    ctx: Ctx,
    State(s): S,
    ApiJson(body): ApiJson<ExportRequest>,
) -> ApiResult<(StatusCode, ApiJson<RunStatus>)> {
    Ok((
        StatusCode::ACCEPTED,
        ApiJson(csv_jobs::start_export(&s, &ctx, body).await?),
    ))
}

async fn export_status(
    ctx: Ctx,
    State(s): S,
    ApiPath(id): ApiPath<Uuid>,
) -> ApiResult<ApiJson<RunStatus>> {
    Ok(ApiJson(csv_jobs::export_status(&s, &ctx, id).await?))
}

#[derive(Deserialize)]
struct NameBody {
    name: String,
}

async fn create_tag(
    ctx: Ctx,
    State(s): S,
    ApiJson(body): ApiJson<NameBody>,
) -> ApiResult<(StatusCode, ApiJson<Tag>)> {
    Ok((
        StatusCode::CREATED,
        ApiJson(service::save_tag(&s, &ctx, &body.name, None).await?),
    ))
}

async fn rename_tag(
    ctx: Ctx,
    State(s): S,
    ApiPath(id): ApiPath<Uuid>,
    ApiJson(body): ApiJson<NameBody>,
) -> ApiResult<ApiJson<Tag>> {
    Ok(ApiJson(
        service::save_tag(&s, &ctx, &body.name, Some(id)).await?,
    ))
}

async fn delete_tag(ctx: Ctx, State(s): S, ApiPath(id): ApiPath<Uuid>) -> ApiResult<StatusCode> {
    service::delete_tag(&s, &ctx, id).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
struct FieldBody {
    label: String,
    #[serde(rename = "type")]
    field_type: String,
}

async fn create_field(
    ctx: Ctx,
    State(s): S,
    ApiJson(body): ApiJson<FieldBody>,
) -> ApiResult<(StatusCode, ApiJson<CustomField>)> {
    Ok((
        StatusCode::CREATED,
        ApiJson(service::create_field(&s, &ctx, &body.label, &body.field_type).await?),
    ))
}

async fn delete_field(ctx: Ctx, State(s): S, ApiPath(id): ApiPath<Uuid>) -> ApiResult<StatusCode> {
    service::delete_field(&s, &ctx, id).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn create_segment(
    ctx: Ctx,
    State(s): S,
    ApiJson(body): ApiJson<SegmentInput>,
) -> ApiResult<StatusCode> {
    service::save_segment(&s, &ctx, body, None).await?;
    Ok(StatusCode::CREATED)
}

async fn update_segment(
    ctx: Ctx,
    State(s): S,
    ApiPath(id): ApiPath<Uuid>,
    ApiJson(body): ApiJson<SegmentInput>,
) -> ApiResult<StatusCode> {
    service::save_segment(&s, &ctx, body, Some(id)).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn delete_segment(
    ctx: Ctx,
    State(s): S,
    ApiPath(id): ApiPath<Uuid>,
) -> ApiResult<StatusCode> {
    service::delete_segment(&s, &ctx, id).await?;
    Ok(StatusCode::NO_CONTENT)
}

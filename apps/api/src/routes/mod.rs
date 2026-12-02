//! The `/api/v1` route table.
//!
//! Every route is declared once, with who may call it ([`Access`]). The router
//! is built from this table, and the isolation test harness walks the same
//! table, so a route cannot exist without a declared access rule and cannot
//! drift from what the tests check.
//!
//! For [`Access::Org`] routes the required permission is attached to the
//! route and enforced by the `OrgCtx` extractor while headers are read,
//! before any request body is parsed. Handlers may add finer checks (e.g.
//! "only the assignee"), but never weaker ones.

use std::collections::BTreeMap;

use axum::handler::Handler;
use axum::http::Method;
use axum::routing::{on, MethodFilter, MethodRouter};
use axum::{Extension, Router};

use crate::permissions::Permission;
use crate::state::AppState;
use crate::tenancy::RequiredPermission;

pub mod health;

/// Who may call a route.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Access {
    /// Anyone (sign-up, login, refresh).
    Public,
    /// Any signed-in user, no business selected (`AuthUser`).
    User,
    /// A member of the `X-Org-Id` business with this permission (`OrgCtx`).
    Org(Option<Permission>),
}

#[derive(Debug, Clone)]
pub struct RouteSpec {
    pub method: Method,
    /// Path under `/api/v1`, axum syntax (`/things/{id}`).
    pub path: &'static str,
    pub access: Access,
}

pub struct RouteDef {
    pub spec: RouteSpec,
    pub handler: MethodRouter<AppState>,
}

fn filter(method: &Method) -> MethodFilter {
    MethodFilter::try_from(method.clone()).expect("route table uses standard methods")
}

pub fn public<H, T>(method: Method, path: &'static str, handler: H) -> RouteDef
where
    H: Handler<T, AppState>,
    T: 'static,
{
    RouteDef {
        handler: on(filter(&method), handler),
        spec: RouteSpec {
            method,
            path,
            access: Access::Public,
        },
    }
}

pub fn user<H, T>(method: Method, path: &'static str, handler: H) -> RouteDef
where
    H: Handler<T, AppState>,
    T: 'static,
{
    RouteDef {
        handler: on(filter(&method), handler),
        spec: RouteSpec {
            method,
            path,
            access: Access::User,
        },
    }
}

pub fn org<H, T>(
    method: Method,
    path: &'static str,
    permission: Option<Permission>,
    handler: H,
) -> RouteDef
where
    H: Handler<T, AppState>,
    T: 'static,
{
    RouteDef {
        handler: on(filter(&method), handler)
            .route_layer(Extension(RequiredPermission(permission))),
        spec: RouteSpec {
            method,
            path,
            access: Access::Org(permission),
        },
    }
}

/// Every `/api/v1` route, in one list.
pub fn v1_routes() -> Vec<RouteDef> {
    let mut defs = Vec::new();
    defs.extend(crate::auth::routes());
    defs.extend(crate::audit::routes());
    defs.extend(crate::team::routes());
    defs.extend(crate::whatsapp::routes());
    defs.extend(crate::contacts::routes());
    defs.extend(crate::templates::routes());
    defs.extend(crate::campaigns::routes());
    defs.extend(crate::inbox::routes());
    defs.extend(crate::automation::routes());
    defs.extend(crate::chatbots::routes());
    defs.extend(crate::routing::routes());
    defs.extend(crate::sequences::routes());
    defs.extend(crate::billing::routes());
    defs.extend(crate::uploads::routes());
    defs.extend(crate::analytics::routes());
    defs.extend(crate::settings::routes());
    defs.extend(crate::notifications::routes());
    defs.extend(crate::dashboard::routes());
    defs.extend(crate::webhooks::routes());
    defs
}

/// The table without handlers, for tests and docs.
pub fn route_specs() -> Vec<RouteSpec> {
    v1_routes().into_iter().map(|d| d.spec).collect()
}

/// Everything under `/api/v1`, built from [`v1_routes`].
pub fn v1_router() -> Router<AppState> {
    let mut by_path: BTreeMap<&'static str, MethodRouter<AppState>> = BTreeMap::new();
    let mut seen = std::collections::HashSet::new();
    for def in v1_routes() {
        assert!(
            seen.insert((def.spec.method.clone(), def.spec.path)),
            "route {} {} is declared twice",
            def.spec.method,
            def.spec.path
        );
        let merged = match by_path.remove(def.spec.path) {
            Some(existing) => existing.merge(def.handler),
            None => def.handler,
        };
        by_path.insert(def.spec.path, merged);
    }
    by_path
        .into_iter()
        .fold(Router::new(), |router, (path, handler)| {
            router.route(path, handler)
        })
}

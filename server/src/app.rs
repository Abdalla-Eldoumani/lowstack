//! Every address the server answers, and what surrounds them all.

use crate::db::Db;
use crate::error::Error;
use crate::limits::{Limiter, Workers};
use crate::{auth, checks, classes, reports, work};
use axum::extract::{ConnectInfo, DefaultBodyLimit, FromRequestParts, Request, State};
use axum::http::request::Parts;
use axum::http::{header, HeaderName, HeaderValue, StatusCode};
use axum::middleware::{self, Next};
use axum::response::Response;
use axum::routing::{delete, get, post, put};
use axum::{Json, Router};
use serde_json::{json, Value};
use std::net::{IpAddr, Ipv6Addr, SocketAddr};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;
use tower_http::catch_panic::CatchPanicLayer;
use tower_http::csrf::CsrfLayer;
use tower_http::services::{ServeDir, ServeFile};
use tower_http::set_header::SetResponseHeaderLayer;
use tower_http::timeout::TimeoutLayer;

#[derive(Clone)]
pub struct App {
    pub db: Db,
    pub workers: Workers,
    pub limiter: Arc<Limiter>,
    /// The hash of a password that nobody has.
    pub nobody: Arc<str>,
    /// Cookies only travel over HTTPS. Off for a test on one's own machine.
    pub secure: bool,
    /// The proxy in front, if there is one, says who is asking.
    pub proxy: bool,
}

/// The address a request comes from, for limits.
pub struct From(pub String);

impl FromRequestParts<App> for From {
    type Rejection = Error;
    async fn from_request_parts(parts: &mut Parts, app: &App) -> Result<From, Error> {
        // The last entry was written by our own proxy. The ones before it are whatever the visitor sent.
        let told = || parts.headers.get("x-forwarded-for")?.to_str().ok()?.rsplit(',').next()?.trim().parse().ok();
        let peer = || parts.extensions.get::<ConnectInfo<SocketAddr>>().map(|c| c.0.ip());
        let from = if app.proxy { told().or_else(peer) } else { peer() };
        Ok(From(from.map(place).unwrap_or_default()))
    }
}

/// With IPv6, every phone and every home has 2^64 addresses of its own, so all of those are one place.
fn place(ip: IpAddr) -> String {
    match ip.to_canonical() {
        IpAddr::V6(ip) => Ipv6Addr::from_bits(ip.to_bits() >> 64 << 64).to_string(),
        ip => ip.to_string(),
    }
}

async fn health(State(app): State<App>) -> Result<Json<Value>, Error> {
    app.db.call(|c| Ok(c.query_row("SELECT 1", [], |r| r.get::<_, i64>(0))?)).await?;
    Ok(Json(json!({ "ok": true })))
}

async fn nothing() -> Error {
    Error::NotFound
}

/// Answers about people are for the one who asked, and for no cache on the way.
async fn private(r: Request, next: Next) -> Response {
    let mut answer = next.run(r).await;
    answer.headers_mut().insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    answer
}

/// Files with a hash in their name never change. Everything else is asked for again every time.
async fn keep(r: Request, next: Next) -> Response {
    let ever = r.uri().path().starts_with("/_next/static/");
    let mut answer = next.run(r).await;
    if answer.status() == StatusCode::OK {
        let how = if ever { "public, max-age=31536000, immutable" } else { "no-cache" };
        answer.headers_mut().insert(header::CACHE_CONTROL, HeaderValue::from_static(how));
    }
    answer
}

/// Scripts come from the site itself. `unsafe-inline` is there because the exported pages carry their
/// data in inline scripts, and `wasm-unsafe-eval` because the engine is WebAssembly.
const POLICY: &str = "default-src 'self'; script-src 'self' 'unsafe-inline' 'wasm-unsafe-eval'; style-src 'self' 'unsafe-inline'; \
                      img-src 'self' data:; object-src 'none'; base-uri 'self'; form-action 'self'; frame-ancestors 'none'";

pub fn router(app: App, site: Option<PathBuf>) -> Router {
    let api = Router::new()
        .route("/health", get(health))
        .route("/register", post(auth::register))
        .route("/login", post(auth::login))
        .route("/logout", post(auth::logout))
        .route("/password", post(auth::password))
        .route("/me", get(auth::me).delete(auth::leave))
        .route("/me/export", get(auth::export))
        .route("/classes", post(classes::create))
        .route("/classes/join", post(classes::join))
        .route("/classes/{id}", get(classes::show).delete(classes::delete))
        .route("/classes/{id}/people/{who}", put(classes::change).delete(classes::remove))
        .route("/classes/{id}/assignments", post(work::create))
        .route("/classes/{id}/assignments/copy", post(work::copy))
        .route("/assignments/{id}", get(work::show).put(work::change).delete(work::delete))
        .route("/assignments/{id}/submissions", post(work::submit))
        .route("/assignments/{id}/submissions/{who}", get(work::read))
        .route("/assignments/{id}/grades.csv", get(reports::gradebook))
        .route("/assignments/{id}/check", post(checks::open).delete(checks::close))
        .route("/assignments/{id}/sitting", post(checks::sit))
        .route("/assignments/{id}/sittings/{who}", get(checks::inspect).delete(checks::reset))
        .route("/sittings/{id}", get(checks::show).post(checks::answer))
        .route("/{*rest}", delete(nothing).get(nothing).post(nothing).put(nothing))
        .layer(DefaultBodyLimit::max(128 * 1024))
        .layer(middleware::from_fn(private))
        .layer(TimeoutLayer::with_status_code(StatusCode::REQUEST_TIMEOUT, Duration::from_secs(20)))
        .layer(CatchPanicLayer::new())
        .layer(CsrfLayer::new())
        .with_state(app.clone());

    let mut all = Router::new().nest("/api", api);
    if let Some(dir) = site {
        let files = ServeDir::new(&dir)
            .precompressed_br()
            .precompressed_gzip()
            .not_found_service(ServeFile::new(dir.join("404.html")));
        all = all.fallback_service(Router::new().fallback_service(files).layer(middleware::from_fn(keep)));
    }
    let set = |name: HeaderName, value: &'static str| {
        SetResponseHeaderLayer::overriding(name, HeaderValue::from_static(value))
    };
    let all = all
        .layer(set(header::CONTENT_SECURITY_POLICY, POLICY))
        .layer(set(header::X_CONTENT_TYPE_OPTIONS, "nosniff"))
        .layer(set(header::REFERRER_POLICY, "strict-origin-when-cross-origin"))
        .layer(set(HeaderName::from_static("cross-origin-opener-policy"), "same-origin"))
        .layer(set(HeaderName::from_static("permissions-policy"), "camera=(), microphone=(), geolocation=()"));
    if app.secure {
        all.layer(set(header::STRICT_TRANSPORT_SECURITY, "max-age=31536000"))
    } else {
        all
    }
}

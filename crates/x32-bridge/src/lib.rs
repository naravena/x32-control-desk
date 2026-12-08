use axum::{
    Json, Router,
    extract::ws::{Message, WebSocket},
    extract::{DefaultBodyLimit, State, WebSocketUpgrade},
    http::{HeaderMap, StatusCode, header},
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::{get, post},
};
use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    path::PathBuf,
    sync::Arc,
    time::{Duration, Instant},
};
use tokio::sync::Mutex;
use x32_core::{
    session::{Session, Snapshot, Write},
    state::{Parameter, Target},
};
use x32_sim::{Faults, Simulator};
#[derive(Debug, Clone, Copy)]
pub enum Role {
    Foh,
    Iem(u8),
}
pub fn permits(role: Role, target: &Target, parameter: Parameter) -> bool {
    match role {
        Role::Foh => true,
        Role::Iem(bus) => {
            (match target {
                Target::Bus { index } => *index == bus,
                Target::Send {
                    bus: destination, ..
                } => *destination == bus,
                _ => false,
            }) && matches!(parameter, Parameter::Fader | Parameter::Mute)
        }
    }
}
pub fn project(mut snapshot: Snapshot, role: Role) -> Snapshot {
    if let Role::Iem(bus) = role {
        snapshot
            .controls
            .retain(|c| permits(role, &c.target, c.parameter));
        snapshot.fx.clear();
        snapshot.scenes.clear();
        snapshot.highlighted_scene = None;
        snapshot.details = None;
        snapshot.rta_sources.clear();
        snapshot.meter_bindings = x32_core::meters::iem_bindings(bus);
    }
    snapshot
}
pub struct Config {
    pub origin: String,
    pub role: Role,
    pub dist: PathBuf,
    pub pairing_code: String,
    pub additional_pairings: Vec<(String, Role)>,
}
struct Client {
    role: Role,
    expires: Instant,
}
struct Host {
    session: Option<Session>,
    demo: Option<Simulator>,
    clients: HashMap<String, Client>,
    pairing: Vec<(String, Instant, Role)>,
    pairing_failures: u8,
}
impl Host {
    fn close(&mut self) {
        if let Some(s) = self.session.take() {
            s.close();
        }
        if let Some(s) = self.demo.take() {
            s.close();
        }
    }
}
impl Drop for Host {
    fn drop(&mut self) {
        self.close();
    }
}
#[derive(Clone)]
struct Shared {
    config: Arc<Config>,
    host: Arc<Mutex<Host>>,
}
type ApiResult = Result<Json<serde_json::Value>, StatusCode>;
pub fn token() -> Result<String, std::io::Error> {
    let mut bytes = [0u8; 32];
    getrandom::fill(&mut bytes).map_err(std::io::Error::other)?;
    Ok(bytes.iter().map(|b| format!("{b:02x}")).collect())
}
pub fn router(config: Config) -> Router {
    router_with_session(config, None)
}
pub fn router_with_session(config: Config, session: Option<Session>) -> Router {
    let mut pairing = vec![(
        config.pairing_code.clone(),
        Instant::now() + Duration::from_secs(300),
        config.role,
    )];
    pairing.extend(
        config
            .additional_pairings
            .iter()
            .take(16)
            .map(|(code, role)| {
                (
                    code.clone(),
                    Instant::now() + Duration::from_secs(300),
                    *role,
                )
            }),
    );
    let dist = config.dist.clone();
    let shared = Shared {
        config: Arc::new(config),
        host: Arc::new(Mutex::new(Host {
            session,
            demo: None,
            clients: HashMap::new(),
            pairing,
            pairing_failures: 0,
        })),
    };
    Router::new()
        .route("/api/pair", post(pair))
        .route("/api/pairing_info", post(pairing_info))
        .route("/api/connect", post(connect))
        .route("/api/disconnect", post(disconnect))
        .route("/api/snapshot", post(snapshot))
        .route("/api/events", post(events))
        .route("/api/set_rta", post(set_rta))
        .route("/api/write", post(write))
        .route("/api/write_fx", post(write_fx))
        .route("/api/read_show", post(read_show))
        .route("/api/read_details", post(read_details))
        .route("/api/write_detail", post(write_detail))
        .route("/api/apply_preset", post(apply_preset))
        .route("/api/ws", get(websocket))
        .fallback_service(tower_http::services::ServeDir::new(dist))
        .layer(DefaultBodyLimit::max(16 * 1024))
        .layer(middleware::from_fn_with_state(shared.clone(), guard))
        .with_state(shared)
}
async fn guard(
    State(shared): State<Shared>,
    request: axum::extract::Request,
    next: Next,
) -> Response {
    let Ok(origin) = shared.config.origin.parse::<axum::http::Uri>() else {
        return StatusCode::INTERNAL_SERVER_ERROR.into_response();
    };
    if request
        .headers()
        .get(header::HOST)
        .and_then(|v| v.to_str().ok())
        != origin.authority().map(|v| v.as_str())
    {
        return StatusCode::FORBIDDEN.into_response();
    }
    if request.uri().path().starts_with("/api/")
        && request
            .headers()
            .get(header::ORIGIN)
            .and_then(|v| v.to_str().ok())
            != Some(shared.config.origin.as_str())
    {
        return StatusCode::FORBIDDEN.into_response();
    }
    if request.uri().path().starts_with("/api/") {
        let version = if request.uri().path() == "/api/ws" {
            request
                .headers()
                .get("sec-websocket-protocol")
                .and_then(|v| v.to_str().ok())
                .map(|value| value == "x32-v1")
        } else {
            request
                .headers()
                .get("x-x32-contract-version")
                .and_then(|v| v.to_str().ok())
                .map(|value| value == "1")
        };
        if version != Some(true) {
            return StatusCode::BAD_REQUEST.into_response();
        }
    }
    let mut response = next.run(request).await;
    response.headers_mut().insert(
        header::CACHE_CONTROL,
        header::HeaderValue::from_static("no-store"),
    );
    response.headers_mut().insert(
        header::X_CONTENT_TYPE_OPTIONS,
        header::HeaderValue::from_static("nosniff"),
    );
    response
}
fn client_token(headers: &HeaderMap) -> Option<&str> {
    headers
        .get(header::COOKIE)?
        .to_str()
        .ok()?
        .split(';')
        .map(str::trim)
        .find_map(|cookie| cookie.strip_prefix("x32_session="))
}
async fn authenticate(shared: &Shared, headers: &HeaderMap) -> Result<Role, StatusCode> {
    let host = shared.host.lock().await;
    let client = host
        .clients
        .get(client_token(headers).ok_or(StatusCode::UNAUTHORIZED)?)
        .ok_or(StatusCode::UNAUTHORIZED)?;
    if client.expires < Instant::now() {
        return Err(StatusCode::UNAUTHORIZED);
    }
    Ok(client.role)
}
fn foh(role: Role) -> Result<(), StatusCode> {
    if matches!(role, Role::Foh) {
        Ok(())
    } else {
        Err(StatusCode::FORBIDDEN)
    }
}
#[derive(Deserialize)]
struct Pair {
    code: String,
}
#[derive(Serialize)]
struct PairingInfo {
    origin: String,
    width: usize,
    modules: Vec<bool>,
}
async fn pairing_info(State(shared): State<Shared>) -> Result<Json<PairingInfo>, StatusCode> {
    let origin = &shared.config.origin;
    if origin.len() > 512 {
        return Err(StatusCode::BAD_REQUEST);
    }
    let code = qrcode::QrCode::new(origin.as_bytes()).map_err(|_| StatusCode::BAD_REQUEST)?;
    let width = code.width();
    Ok(Json(PairingInfo {
        origin: origin.clone(),
        width,
        modules: code
            .into_colors()
            .into_iter()
            .map(|color| color == qrcode::Color::Dark)
            .collect(),
    }))
}
async fn pair(
    State(shared): State<Shared>,
    Json(input): Json<Pair>,
) -> Result<Response, StatusCode> {
    let mut host = shared.host.lock().await;
    host.pairing
        .retain(|(_, expires, _)| *expires > Instant::now());
    if host.pairing_failures >= 5 {
        return Err(StatusCode::UNAUTHORIZED);
    }
    let Some(index) = host
        .pairing
        .iter()
        .position(|(code, _, _)| input.code == *code)
    else {
        host.pairing_failures = host.pairing_failures.saturating_add(1);
        return Err(StatusCode::UNAUTHORIZED);
    };
    let token = token().map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    let (_, _, role) = host.pairing.remove(index);
    host.clients.insert(
        token.clone(),
        Client {
            role,
            expires: Instant::now() + Duration::from_secs(3600),
        },
    );
    let cookie = format!(
        "x32_session={token}; HttpOnly; SameSite=Strict; Path=/api; Max-Age=3600{}",
        if shared.config.origin.starts_with("https://") {
            "; Secure"
        } else {
            ""
        }
    );
    let mut response =
        Json(serde_json::json!({"paired":true,"expiresSeconds":3600})).into_response();
    response.headers_mut().insert(
        header::SET_COOKIE,
        cookie
            .parse()
            .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?,
    );
    Ok(response)
}
#[derive(Deserialize)]
struct Connection {
    mode: String,
    endpoint: Option<String>,
}
async fn connect(
    State(shared): State<Shared>,
    headers: HeaderMap,
    Json(input): Json<Connection>,
) -> ApiResult {
    foh(authenticate(&shared, &headers).await?)?;
    let mut host = shared.host.lock().await;
    host.close();
    let endpoint = match input.mode.as_str() {
        "demo" => {
            let demo = Simulator::start(Faults::default())
                .await
                .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
            let address = demo.address;
            host.demo = Some(demo);
            address
        }
        "real" => input
            .endpoint
            .ok_or(StatusCode::BAD_REQUEST)?
            .parse()
            .map_err(|_| StatusCode::BAD_REQUEST)?,
        _ => return Err(StatusCode::BAD_REQUEST),
    };
    host.session = Some(
        if host.demo.is_some() {
            Session::connect_demo(endpoint).await
        } else {
            Session::connect(endpoint).await
        }
        .map_err(|_| StatusCode::BAD_GATEWAY)?,
    );
    Ok(Json(serde_json::Value::Null))
}
async fn disconnect(State(shared): State<Shared>, headers: HeaderMap) -> ApiResult {
    foh(authenticate(&shared, &headers).await?)?;
    shared.host.lock().await.close();
    Ok(Json(serde_json::Value::Null))
}
async fn snapshot(State(shared): State<Shared>, headers: HeaderMap) -> ApiResult {
    let role = authenticate(&shared, &headers).await?;
    let host = shared.host.lock().await;
    Ok(Json(match &host.session {
        Some(session) => serde_json::to_value(project(session.snapshots.borrow().clone(), role))
            .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?,
        None => serde_json::Value::Null,
    }))
}
#[derive(Deserialize)]
struct WriteBody {
    command: Write,
}
async fn write(
    State(shared): State<Shared>,
    headers: HeaderMap,
    Json(input): Json<WriteBody>,
) -> ApiResult {
    let role = authenticate(&shared, &headers).await?;
    if !permits(role, &input.command.target, input.command.parameter) {
        return Err(StatusCode::FORBIDDEN);
    }
    let session = shared
        .host
        .lock()
        .await
        .session
        .clone()
        .ok_or(StatusCode::CONFLICT)?;
    session
        .write(input.command)
        .await
        .map_err(|_| StatusCode::CONFLICT)?;
    Ok(Json(serde_json::Value::Null))
}
#[derive(Deserialize)]
struct FxBody {
    command: x32_core::fx::FxWrite,
}
async fn write_fx(
    State(shared): State<Shared>,
    headers: HeaderMap,
    Json(input): Json<FxBody>,
) -> ApiResult {
    foh(authenticate(&shared, &headers).await?)?;
    let session = shared
        .host
        .lock()
        .await
        .session
        .clone()
        .ok_or(StatusCode::CONFLICT)?;
    session
        .write_fx(input.command)
        .await
        .map_err(|_| StatusCode::CONFLICT)?;
    Ok(Json(serde_json::Value::Null))
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ShowBody {
    session_id: String,
}
async fn read_show(
    State(shared): State<Shared>,
    headers: HeaderMap,
    Json(input): Json<ShowBody>,
) -> ApiResult {
    foh(authenticate(&shared, &headers).await?)?;
    let session = shared
        .host
        .lock()
        .await
        .session
        .clone()
        .ok_or(StatusCode::CONFLICT)?;
    session
        .read_show(input.session_id)
        .await
        .map_err(|_| StatusCode::CONFLICT)?;
    Ok(Json(serde_json::Value::Null))
}
async fn websocket(
    State(shared): State<Shared>,
    headers: HeaderMap,
    upgrade: WebSocketUpgrade,
) -> Result<Response, StatusCode> {
    authenticate(&shared, &headers).await?;
    Ok(upgrade
        .protocols(["x32-v1"])
        .max_message_size(16 * 1024)
        .on_upgrade(move |socket| stream(socket, shared, headers)))
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct DetailRequest {
    session_id: String,
    target: Target,
}
async fn read_details(
    State(shared): State<Shared>,
    headers: HeaderMap,
    Json(input): Json<DetailRequest>,
) -> ApiResult {
    foh(authenticate(&shared, &headers).await?)?;
    let session = shared
        .host
        .lock()
        .await
        .session
        .clone()
        .ok_or(StatusCode::CONFLICT)?;
    session
        .read_details(input.session_id, input.target)
        .await
        .map_err(|_| StatusCode::CONFLICT)?;
    Ok(Json(serde_json::Value::Null))
}
#[derive(Deserialize)]
struct DetailBody {
    command: x32_core::details::DetailWrite,
}
async fn write_detail(
    State(shared): State<Shared>,
    headers: HeaderMap,
    Json(input): Json<DetailBody>,
) -> ApiResult {
    foh(authenticate(&shared, &headers).await?)?;
    let session = shared
        .host
        .lock()
        .await
        .session
        .clone()
        .ok_or(StatusCode::CONFLICT)?;
    session
        .write_detail(input.command)
        .await
        .map_err(|_| StatusCode::CONFLICT)?;
    Ok(Json(serde_json::Value::Null))
}
async fn stream(mut socket: WebSocket, shared: Shared, headers: HeaderMap) {
    let mut tick = tokio::time::interval(Duration::from_millis(100));
    loop {
        tokio::select! {
            _=tick.tick()=>{let Ok(role)=authenticate(&shared,&headers).await else{break};let session=shared.host.lock().await.session.clone();if let Some(session)=&session {let packets:Vec<_>=match role {Role::Foh=>session.meters.borrow().values().cloned().collect(),Role::Iem(bus)=>x32_core::meters::iem_packets(bus,&session.meters.borrow()).unwrap_or_default()};for packet in packets{if !matches!(tokio::time::timeout(Duration::from_secs(2),socket.send(Message::Binary(packet.into()))).await,Ok(Ok(()))){return;}}}let snapshot=session.as_ref().map(|s|project(s.snapshots.borrow().clone(),role));if let Some(snapshot)=snapshot{let Ok(text)=serde_json::to_string(&snapshot)else{break};if !matches!(tokio::time::timeout(Duration::from_secs(2),socket.send(Message::Text(text.into()))).await,Ok(Ok(()))){break;}}},
            message=socket.recv()=>{match message{Some(Ok(Message::Ping(bytes)))=>{if socket.send(Message::Pong(bytes)).await.is_err(){break;}},Some(Ok(Message::Pong(_)))=>{},_=>break}}
        }
    }
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RtaRequest {
    session_id: String,
    active: bool,
}
async fn set_rta(
    State(shared): State<Shared>,
    headers: HeaderMap,
    Json(input): Json<RtaRequest>,
) -> ApiResult {
    foh(authenticate(&shared, &headers).await?)?;
    let session = shared
        .host
        .lock()
        .await
        .session
        .clone()
        .ok_or(StatusCode::CONFLICT)?;
    session
        .set_rta(&input.session_id, input.active)
        .map_err(|_| StatusCode::CONFLICT)?;
    Ok(Json(serde_json::Value::Null))
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct EventRequest {
    session_id: String,
    after: String,
}
async fn events(
    State(shared): State<Shared>,
    headers: HeaderMap,
    Json(input): Json<EventRequest>,
) -> ApiResult {
    let role = authenticate(&shared, &headers).await?;
    let session = shared
        .host
        .lock()
        .await
        .session
        .clone()
        .ok_or(StatusCode::CONFLICT)?;
    let mut result = session
        .state_since(&input.session_id, &input.after)
        .map_err(|_| StatusCode::CONFLICT)?;
    result.snapshot = project(result.snapshot, role);
    if let Role::Iem(_) = role {
        result.batch.events.retain(|event|matches!(&event.change,x32_core::events::Change::Control{control} if permits(role,&control.target,control.parameter)));
    }
    Ok(Json(
        serde_json::to_value(result).map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?,
    ))
}
#[derive(Deserialize)]
struct PresetBody {
    request: x32_core::presets::ApplyPreset,
}
async fn apply_preset(
    State(shared): State<Shared>,
    headers: HeaderMap,
    Json(input): Json<PresetBody>,
) -> ApiResult {
    foh(authenticate(&shared, &headers).await?)?;
    let session = shared
        .host
        .lock()
        .await
        .session
        .clone()
        .ok_or(StatusCode::CONFLICT)?;
    let result = session
        .apply_preset(input.request)
        .await
        .map_err(|_| StatusCode::CONFLICT)?;
    Ok(Json(
        serde_json::to_value(result).map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?,
    ))
}
#[derive(Serialize)]
pub struct WebCapabilities {
    pub secure_context_required: bool,
    pub ios_requires_bridge: bool,
}
#[cfg(test)]
mod tests {
    use super::*;
    use tower::ServiceExt;
    #[test]
    fn forged_iem_targets_and_snapshot_leaks_rejected() {
        assert!(permits(
            Role::Iem(1),
            &Target::Send { index: 32, bus: 1 },
            Parameter::Fader
        ));
        assert!(!permits(
            Role::Iem(1),
            &Target::Send { index: 1, bus: 2 },
            Parameter::Fader
        ));
        assert!(!permits(Role::Iem(1), &Target::Main, Parameter::Fader));
        assert!(!permits(
            Role::Iem(1),
            &Target::Bus { index: 2 },
            Parameter::Mute
        ));
        assert!(permits(
            Role::Iem(1),
            &Target::Bus { index: 1 },
            Parameter::Fader
        ));
    }
    #[tokio::test]
    async fn missing_auth_and_foreign_origin_rejected() {
        let router = router(Config {
            origin: "http://127.0.0.1:8080".into(),
            role: Role::Foh,
            dist: PathBuf::from("missing"),
            pairing_code: "temporary".into(),
            additional_pairings: vec![],
        });
        let response = router
            .clone()
            .oneshot(
                axum::http::Request::builder()
                    .method("POST")
                    .uri("/api/pairing_info")
                    .header("host", "127.0.0.1:8080")
                    .header("origin", "http://127.0.0.1:8080")
                    .header("x-x32-contract-version", "1")
                    .body(axum::body::Body::empty())
                    .expect("fixture"),
            )
            .await
            .expect("request");
        assert_eq!(response.status(), StatusCode::OK);
        let body = axum::body::to_bytes(response.into_body(), 65536)
            .await
            .expect("QR response");
        let text = std::str::from_utf8(&body).expect("UTF8");
        assert!(!text.contains("temporary"));
        assert!(!text.contains("pairing_code"));
        for origin in ["http://evil.test", "http://127.0.0.1:8080"] {
            let request = axum::http::Request::builder()
                .method("POST")
                .uri("/api/snapshot")
                .header("host", "127.0.0.1:8080")
                .header("x-x32-contract-version", "1")
                .header("origin", origin)
                .body(axum::body::Body::empty())
                .expect("fixture");
            let response = router.clone().oneshot(request).await.expect("request");
            assert_eq!(
                response.status(),
                if origin.contains("evil") {
                    StatusCode::FORBIDDEN
                } else {
                    StatusCode::UNAUTHORIZED
                }
            );
        }
    }

    #[tokio::test]
    async fn paired_iem_cannot_forge_main_or_see_other_bus()
    -> Result<(), Box<dyn std::error::Error>> {
        let sim = Simulator::start(Faults::default()).await?;
        let session = Session::connect_demo(sim.address).await?;
        let app = router_with_session(
            Config {
                origin: "http://127.0.0.1:8080".into(),
                role: Role::Iem(1),
                dist: PathBuf::from("missing"),
                pairing_code: "temporary".into(),
                additional_pairings: vec![
                    ("foh-only".into(), Role::Foh),
                    ("bus-two".into(), Role::Iem(2)),
                ],
            },
            Some(session),
        );
        let request = |path: &str, body: serde_json::Value, cookie: &str| {
            axum::http::Request::builder()
                .method("POST")
                .uri(path)
                .header("host", "127.0.0.1:8080")
                .header("x-x32-contract-version", "1")
                .header("origin", "http://127.0.0.1:8080")
                .header("content-type", "application/json")
                .header("cookie", cookie)
                .body(axum::body::Body::from(body.to_string()))
                .expect("fixture")
        };
        let paired = app
            .clone()
            .oneshot(request(
                "/api/pair",
                serde_json::json!({"code":"temporary"}),
                "",
            ))
            .await?;
        assert_eq!(paired.status(), StatusCode::OK);
        let cookie = paired
            .headers()
            .get(header::SET_COOKIE)
            .expect("cookie")
            .to_str()?
            .split(';')
            .next()
            .expect("cookie")
            .to_owned();
        let response = app
            .clone()
            .oneshot(request("/api/snapshot", serde_json::json!({}), &cookie))
            .await?;
        assert_eq!(response.status(), StatusCode::OK);
        let bytes = axum::body::to_bytes(response.into_body(), 1024 * 1024).await?;
        let state: Snapshot = serde_json::from_slice(&bytes)?;
        assert!(state.controls.iter().all(|c| matches!(
            c.target,
            Target::Bus { index: 1 } | Target::Send { bus: 1, .. }
        )));
        assert!(state.fx.is_empty());
        assert!(state.scenes.is_empty());
        let response=app.clone().oneshot(request("/api/write",serde_json::json!({"command":{"sessionId":state.session_id,"target":{"kind":"main"},"parameter":"fader","value":0}}),&cookie)).await?;
        assert_eq!(response.status(), StatusCode::FORBIDDEN);
        assert_eq!(*sim.writes.borrow(), 0);
        for (code, bus) in [("bus-two", Some(2)), ("foh-only", None)] {
            let paired = app
                .clone()
                .oneshot(request(
                    "/api/pair",
                    serde_json::json!({"code":code,"role":"foh","bus":16}),
                    "",
                ))
                .await?;
            assert_eq!(paired.status(), StatusCode::OK);
            let extra_cookie = paired
                .headers()
                .get(header::SET_COOKIE)
                .ok_or("cookie")?
                .to_str()?
                .split(';')
                .next()
                .ok_or("cookie")?
                .to_owned();
            let response = app
                .clone()
                .oneshot(request(
                    "/api/snapshot",
                    serde_json::json!({}),
                    &extra_cookie,
                ))
                .await?;
            let bytes = axum::body::to_bytes(response.into_body(), 1024 * 1024).await?;
            let projected: Snapshot = serde_json::from_slice(&bytes)?;
            if let Some(bus) = bus {
                assert!(projected.controls.iter().all(|control| permits(
                    Role::Iem(bus),
                    &control.target,
                    control.parameter
                )));
                assert!(!projected.controls.is_empty());
            } else {
                assert!(
                    projected
                        .controls
                        .iter()
                        .any(|control| control.target == Target::Main)
                );
            }
            assert_eq!(
                app.clone()
                    .oneshot(request("/api/pair", serde_json::json!({"code":code}), ""))
                    .await?
                    .status(),
                StatusCode::UNAUTHORIZED
            );
        }
        let response = app
            .clone()
            .oneshot(request("/api/snapshot", serde_json::json!({}), &cookie))
            .await?;
        let bytes = axum::body::to_bytes(response.into_body(), 1024 * 1024).await?;
        let still_iem: Snapshot = serde_json::from_slice(&bytes)?;
        assert!(still_iem.controls.iter().all(|control| permits(
            Role::Iem(1),
            &control.target,
            control.parameter
        )));
        let response = app
            .oneshot(request(
                "/api/pair",
                serde_json::json!({"code":"temporary"}),
                "",
            ))
            .await?;
        assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
        sim.close();
        Ok(())
    }
}

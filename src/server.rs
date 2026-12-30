use crate::{
    App, State, mcp,
    sessions::{BrowserSession, Connected},
    store, terminal,
};
use anyhow::{Context, Result, ensure};
use axum::{
    Extension, Json, Router,
    body::Body,
    extract::{
        Request, State as AxumState, WebSocketUpgrade,
        ws::{Message, WebSocket},
    },
    http::{HeaderMap, StatusCode, header},
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::{delete, get, post},
};
use serde_json::{Value, json};
use std::{
    net::{IpAddr, SocketAddr},
    path::Path,
    time::Duration,
};

include!(concat!(env!("OUT_DIR"), "/assets.rs"));

pub fn cert(dir: &Path, ip: IpAddr) -> Result<()> {
    use rcgen::{
        BasicConstraints, CertificateParams, DnType, ExtendedKeyUsagePurpose, IsCa, Issuer,
        KeyPair, KeyUsagePurpose,
    };
    ensure!(
        !dir.join("server.key").exists(),
        "This directory already has an identity"
    );
    let mut ca = CertificateParams::new(vec![])?;
    ca.is_ca = IsCa::Ca(BasicConstraints::Constrained(0));
    ca.distinguished_name
        .push(DnType::CommonName, "XR Mix local pairing root");
    ca.key_usages = vec![KeyUsagePurpose::KeyCertSign, KeyUsagePurpose::CrlSign];
    let signer = KeyPair::generate()?;
    let root = ca.self_signed(&signer)?;
    let mut params =
        CertificateParams::new(vec![ip.to_string(), "localhost".into(), "127.0.0.1".into()])?;
    params.distinguished_name.push(DnType::CommonName, "XR Mix");
    params.extended_key_usages = vec![ExtendedKeyUsagePurpose::ServerAuth];
    params.not_before = time::OffsetDateTime::now_utc() - time::Duration::days(1);
    params.not_after = time::OffsetDateTime::now_utc() + time::Duration::days(180);
    let key = KeyPair::generate()?;
    let cert = params.signed_by(&key, &Issuer::new(ca, signer))?;
    // Only the leaf key is persisted. The pairing root cannot sign other hosts later.
    std::fs::write(dir.join("xr-mix-root.cer"), root.der())?;
    std::fs::write(dir.join("server.pem"), cert.pem())?;
    let mut opts = std::fs::OpenOptions::new();
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.mode(0o600);
    }
    use std::io::Write;
    opts.create_new(true)
        .write(true)
        .open(dir.join("server.key"))?
        .write_all(key.serialize_pem().as_bytes())?;
    println!(
        "Trust the public certificate {} on paired devices.",
        dir.join("xr-mix-root.cer").display()
    );
    Ok(())
}

fn error(code: StatusCode, text: impl ToString) -> Response {
    (code, Json(json!({"error":text.to_string()}))).into_response()
}

async fn socket(mut socket: WebSocket, app: App, user: BrowserSession) {
    use std::sync::atomic::{AtomicUsize, Ordering};
    struct Browser<'a>(&'a AtomicUsize);
    impl Drop for Browser<'_> {
        fn drop(&mut self) {
            self.0.fetch_sub(1, Ordering::Relaxed);
        }
    }
    app.clients.fetch_add(1, Ordering::Relaxed);
    let _browser = Browser(&app.clients);
    let _online = Connected::new(&app.db, &user.id);
    let mut last = State::default();
    let mut last_meta = Value::Null;
    let mut ticks = tokio::time::interval(Duration::from_millis(50));
    ticks.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    let mut count = 0u32;
    loop {
        tokio::select! {
            _=ticks.tick()=>{},
            msg=socket.recv()=>match msg { Some(Ok(Message::Ping(_)|Message::Pong(_)))=>continue, _=>break },
        }
        if count.is_multiple_of(20) && user.id != "demo" && !app.db.browser_active(&user.id) {
            break;
        }
        count = count.wrapping_add(1);
        let shared = app.state.read().await;
        let monitor = user.monitor_view(&shared);
        let s = monitor.as_ref().unwrap_or(&shared);
        if s.epoch != last.epoch && count > 1 {
            break;
        }
        let mut frame = json!({"meters":s.meters});
        let meta = if user.role == "admin" {
            json!({"epoch":s.epoch,"generation":s.telemetry.generation(),"connected":s.connected,"armed":s.armed,"proposals_only":s.proposals_only,"model":s.model,"firmware":s.firmware,"agents":s.agents,"viewers":s.viewers,"reviewers":s.reviewers,"scenes":s.scenes,"pending":s.pending,"activity":s.activity})
        } else {
            json!({"epoch":s.epoch,"generation":s.telemetry.generation(),"connected":s.connected,"model":s.model,"firmware":s.firmware,"scenes":s.scenes})
        };
        if meta != last_meta {
            frame
                .as_object_mut()
                .unwrap()
                .extend(meta.as_object().unwrap().clone());
            last_meta = meta;
        }
        let removed: Vec<_> = last
            .values
            .keys()
            .filter(|k| !s.values.contains_key(*k))
            .cloned()
            .collect();
        if !removed.is_empty() {
            for k in &removed {
                last.values.remove(k);
            }
            frame["removed"] = json!(removed);
        }
        // JSON in the browser cannot distinguish OSC 0.0 from integer 0.
        // Send the wire-type hints on initial sync and after an FX update.
        let mut fx_changed = count == 1 || removed.iter().any(|k| k.starts_with("/fx/"));
        for (k, v) in &s.values {
            if last.values.get(k) != Some(v) {
                fx_changed |= k.starts_with("/fx/");
                last.values.insert(k.clone(), v.clone());
                frame["values"][k] = v.clone();
            }
        }
        if fx_changed {
            let ints: Vec<_> = s
                .values
                .range("/fx/".to_owned()..)
                .take_while(|(path, _)| path.starts_with("/fx/"))
                .filter(|(path, value)| path.contains("/par/") && value.is_i64())
                .map(|(path, _)| path)
                .collect();
            frame["fxIntegers"] = json!(ints);
        }
        last.epoch = s.epoch;
        drop(shared);
        let result = tokio::time::timeout(
            Duration::from_secs(3),
            socket.send(Message::Text(frame.to_string().into())),
        )
        .await;
        if !matches!(result, Ok(Ok(()))) {
            break;
        }
    }
}

#[derive(Clone)]
struct Web {
    app: App,
    tls: bool,
    demo: bool,
    // Both listeners advertise the LAN URL for invitations, including when
    // the admin has opened the console using the local-only address.
    public: SocketAddr,
}

impl Web {
    fn cookie(&self) -> String {
        if self.demo {
            format!("xr_demo_{}", self.public.port())
        } else {
            "xr_session".into()
        }
    }

    fn session(&self, headers: &HeaderMap) -> Option<BrowserSession> {
        let cookie = self.cookie();
        let token = headers
            .get(header::COOKIE)
            .and_then(|v| v.to_str().ok())
            .and_then(|v| {
                v.split(';')
                    .filter_map(|s| s.trim().split_once('='))
                    .find(|(k, _)| *k == cookie)
            })
            .map(|(_, value)| value);
        match token {
            Some(value) => self.app.db.browser(value, !self.tls),
            None if self.demo => Some(BrowserSession::demo()),
            _ => None,
        }
    }

    fn set_cookie(&self, token: &str) -> Response {
        let secure = if self.tls { "; Secure" } else { "" };
        let duration = if token.is_empty() { 0 } else { 2592000 };
        let cookie = format!(
            "{}={token}; HttpOnly; SameSite=Strict; Path=/; Max-Age={duration}{secure}",
            self.cookie()
        );
        ([(header::SET_COOKIE, cookie)], Json(json!({}))).into_response()
    }

    fn base_url(&self) -> String {
        let protocol = if self.public.ip().is_loopback() {
            "http"
        } else {
            "https"
        };
        format!("{protocol}://{}/", self.public)
    }
}

async fn pair(
    AxumState(web): AxumState<Web>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> Response {
    match web
        .app
        .db
        .exchange(body["code"].as_str().unwrap_or(""), !web.tls)
    {
        Ok(token) => {
            if let Some(old) = web.session(&headers)
                && old.id != "demo"
            {
                let _ = web.app.db.revoke_browser(&old.id);
            }
            web.set_cookie(&token)
        }
        Err(e) => error(StatusCode::UNAUTHORIZED, e),
    }
}

async fn leave(
    AxumState(web): AxumState<Web>,
    headers: HeaderMap,
    Json(_): Json<Value>,
) -> Response {
    if let Some(user) = web.session(&headers)
        && user.id != "demo"
    {
        let _ = web.app.db.revoke_browser(&user.id);
    }
    web.set_cookie("")
}

async fn state(
    AxumState(web): AxumState<Web>,
    Extension(user): Extension<BrowserSession>,
) -> Json<Value> {
    let mut snapshot = {
        let source = web.app.state.read().await;
        user.monitor_view(&source).unwrap_or_else(|| source.clone())
    };
    if user.role != "admin" {
        snapshot.agents.clear();
        snapshot.viewers.clear();
        snapshot.reviewers.clear();
        snapshot.pending.clear();
        snapshot.activity.clear();
        snapshot.armed = false;
        snapshot.proposals_only = false;
    }
    let mut value = json!(snapshot);
    value["generation"] = json!(snapshot.telemetry.generation());
    value["session"] = json!(user);
    value["version"] = json!(crate::VERSION);
    Json(value)
}

async fn analysis(
    AxumState(web): AxumState<Web>,
    Extension(user): Extension<BrowserSession>,
    axum::extract::Query(query): axum::extract::Query<crate::advisor::Window>,
) -> Response {
    if user.role == "monitor" {
        return error(
            StatusCode::FORBIDDEN,
            "Monitor sessions cannot inspect the full mixer",
        );
    }
    let Ok(seconds) = query.seconds() else {
        return error(StatusCode::BAD_REQUEST, "Choose 15, 30 or 60 seconds");
    };
    let snapshot = web.app.state.read().await.clone();
    Json(crate::advisor::report(&snapshot, seconds).0).into_response()
}

async fn command(
    AxumState(web): AxumState<Web>,
    Extension(user): Extension<BrowserSession>,
    Json(body): Json<Value>,
) -> Response {
    let action = body["action"].as_str().unwrap_or_default();
    if !user.allows(action) {
        return error(
            StatusCode::FORBIDDEN,
            "This session cannot perform that action",
        );
    }
    match web.app.browser_command(&user, body).await {
        Ok(v) => Json(v).into_response(),
        Err(e) => error(StatusCode::BAD_REQUEST, e),
    }
}

async fn upgrade(
    AxumState(web): AxumState<Web>,
    Extension(user): Extension<BrowserSession>,
    ws: WebSocketUpgrade,
) -> Response {
    ws.max_message_size(1024)
        .on_upgrade(move |client| socket(client, web.app, user))
}

async fn sessions(AxumState(web): AxumState<Web>) -> Response {
    match web.app.db.browser_sessions() {
        Ok(rows) => {
            Json(json!({"sessions":rows,"url":web.base_url(),"lan":!web.public.ip().is_loopback()}))
                .into_response()
        }
        Err(e) => error(StatusCode::INTERNAL_SERVER_ERROR, e),
    }
}

// Encode the invitation locally. Only numeric SVG path coordinates cross
// the API. The four-module quiet zone is included in the view box.
fn qr(url: &str) -> Result<Value> {
    use std::fmt::Write;
    let code = qrcode::QrCode::new(url.as_bytes())?;
    let width = code.width();
    let mut path = String::new();
    for y in 0..width {
        for x in 0..width {
            if code[(x, y)] == qrcode::Color::Dark {
                write!(path, "M{} {}h1v1h-1z", x + 4, y + 4)?;
            }
        }
    }
    Ok(json!({"path":path,"size":width+8}))
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Invite {
    name: String,
    role: String,
    bus: Option<u8>,
}
async fn invite(
    AxumState(web): AxumState<Web>,
    Extension(admin): Extension<BrowserSession>,
    Json(request): Json<Invite>,
) -> Response {
    if let Some(bus) = request.bus
        && !crate::sessions::unlinked(bus, &web.app.state.read().await.values)
    {
        return error(StatusCode::BAD_REQUEST, "Choose an unlinked monitor bus");
    }
    if admin.id != "demo" && !web.app.db.browser_active(&admin.id) {
        return error(StatusCode::UNAUTHORIZED, "Pair this device");
    }
    match web.app.db.invite(&request.name, &request.role, request.bus) {
        Ok(invite) => {
            let url = format!("{}#join={}", web.base_url(), invite.code);
            match qr(&url) {
                Ok(qr) => Json(json!({
                    "id": invite.id, "expires": invite.expires,
                    "code": invite.code, "url": url, "qr": qr
                }))
                .into_response(),
                Err(e) => {
                    let _ = web.app.db.revoke_browser(&invite.id);
                    error(StatusCode::INTERNAL_SERVER_ERROR, e)
                }
            }
        }
        Err(e) => error(StatusCode::BAD_REQUEST, e),
    }
}

async fn revoke(
    AxumState(web): AxumState<Web>,
    Extension(user): Extension<BrowserSession>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Response {
    if id == user.id {
        return error(StatusCode::BAD_REQUEST, "Use Leave session on this device");
    }
    match web.app.db.revoke_browser(&id) {
        Ok(()) => Json(json!({})).into_response(),
        Err(e) => error(StatusCode::NOT_FOUND, e),
    }
}

async fn files(uri: axum::http::Uri) -> Response {
    let path = match uri.path() {
        "/" => "index.html",
        p => p.trim_start_matches('/'),
    };
    match asset(path) {
        Some(bytes) => {
            let mime = mime_guess::from_path(path)
                .first_or_octet_stream()
                .to_string();
            ([(header::CONTENT_TYPE, mime)], Body::from(bytes)).into_response()
        }
        None => StatusCode::NOT_FOUND.into_response(),
    }
}
async fn authorize(
    AxumState((web, listen)): AxumState<(Web, SocketAddr)>,
    mut req: Request,
    next: Next,
) -> Response {
    let db = &web.app.db;
    let host = req
        .headers()
        .get(header::HOST)
        .and_then(|v| v.to_str().ok())
        .or_else(|| req.uri().authority().map(|x| x.as_str()))
        .unwrap_or("");
    if host != listen.to_string()
        && !(listen.ip().is_loopback() && host == format!("localhost:{}", listen.port()))
    {
        return error(StatusCode::FORBIDDEN, "Unexpected host");
    }
    let expected = format!("{}://{host}", if web.tls { "https" } else { "http" });
    let origin = req.headers().get(header::ORIGIN);
    if origin.is_some_and(|v| v != expected.as_str())
        || (req.uri().path() == "/ws" && origin.is_none())
    {
        return error(StatusCode::FORBIDDEN, "Invalid origin");
    }
    let path = req.uri().path();
    if path == "/mcp" {
        let name = req
            .headers()
            .get(header::AUTHORIZATION)
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.strip_prefix("Bearer "))
            .and_then(|token| db.identify(token));
        let Some(agent) = name else {
            return error(StatusCode::UNAUTHORIZED, "Agent token required");
        };
        req.extensions_mut().insert(agent);
    } else if path == "/ws"
        || (path.starts_with("/api/") && !matches!(path, "/api/pair" | "/api/leave"))
    {
        let Some(user) = web.session(req.headers()) else {
            return error(StatusCode::UNAUTHORIZED, "Pair this device");
        };
        if path.starts_with("/api/sessions") && user.role != "admin" {
            return error(
                StatusCode::FORBIDDEN,
                "Only the host admin manages browser sessions",
            );
        }
        req.extensions_mut().insert(user);
    }
    let mut response = next.run(req).await;
    let headers = response.headers_mut();
    headers.insert(header::CACHE_CONTROL, "no-store".parse().unwrap());
    headers.insert(header::CONTENT_SECURITY_POLICY,"default-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' data:; connect-src 'self' ws: wss:; frame-ancestors 'none'; base-uri 'none'".parse().unwrap());
    headers.insert(header::X_CONTENT_TYPE_OPTIONS, "nosniff".parse().unwrap());
    response
}

pub(crate) fn router(app: App, listen: SocketAddr, mcp_only: bool, demo: bool) -> Router {
    router_for(app, listen, listen, mcp_only, demo)
}

fn router_for(
    app: App,
    listen: SocketAddr,
    public: SocketAddr,
    mcp_only: bool,
    demo: bool,
) -> Router {
    let web = Web {
        public,
        tls: !listen.ip().is_loopback(),
        app: app.clone(),
        demo,
    };
    let console = if !mcp_only {
        Router::new()
            .route("/api/pair", post(pair))
            .route("/api/leave", post(leave))
            .route("/api/sessions", get(sessions).post(invite))
            .route("/api/sessions/{id}", delete(revoke))
            .route("/api/state", get(state))
            .route("/api/analysis", get(analysis))
            .route("/api/command", post(command))
            .route("/ws", get(upgrade))
            .fallback(get(files))
            .with_state(web.clone())
    } else {
        Router::new()
    };
    console
        .merge(mcp::router(app))
        .layer(middleware::from_fn_with_state((web, listen), authorize))
}

pub async fn serve(
    app: App,
    listen: SocketAddr,
    mcp_only: bool,
    home: &Path,
    screen: Option<&mut terminal::Screen>,
    open: bool,
) -> Result<()> {
    ensure!(
        mcp_only || asset("index.html").is_some(),
        "Build web/dist before compiling the server, or use --mcp-only"
    );
    // Bind before issuing credentials. A duplicate launch must not replace the
    // pairing code displayed by the running instance.
    let demo = app.state.read().await.demo;
    let listener = tokio::net::TcpListener::bind(listen)
        .await
        .with_context(|| format!("Cannot listen at {listen}. Is XR Mix already running?"))?;
    let listen = listener.local_addr()?;
    let tls = !listen.ip().is_loopback();
    let local = SocketAddr::from(([127, 0, 0, 1], listen.port()));
    let lan = if tls {
        let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();
        let cfg = axum_server::tls_rustls::RustlsConfig::from_pem_file(
            home.join("server.pem"),
            home.join("server.key"),
        )
        .await
        .context("Missing or invalid TLS identity. Run xr-mix cert <LAN-IP>")?;
        let local_listener = tokio::net::TcpListener::bind(local).await?;
        Some((
            cfg,
            local_listener,
            router_for(app.clone(), local, listen, mcp_only, demo),
        ))
    } else {
        None
    };
    let router = router(app.clone(), listen, mcp_only, demo);
    let code = if !demo && !mcp_only {
        Some(app.db.pair()?)
    } else {
        None
    };
    let demo_token = if demo {
        let token = store::secret();
        app.db.issue("agent", "Demo", &token, 86400)?;
        Some(token)
    } else {
        None
    };
    if screen.is_none() {
        if let Some(token) = &demo_token {
            println!("Ephemeral MCP token: {token}");
        } else if let Some(code) = &code {
            println!("Local admin code (5 min, host browser only): {code}");
        }
        println!(
            "XR Mix {}://{listen}{}",
            if tls { "https" } else { "http" },
            if mcp_only { "/mcp" } else { "/" }
        );
        if tls {
            println!("Local access http://{local}");
        }
        if open && let Err(e) = terminal::open_browser(listen) {
            eprintln!("Could not open browser: {e}");
        }
    }
    if mcp_only && screen.is_none() {
        let terminal = app.clone();
        let runtime = tokio::runtime::Handle::current();
        std::thread::spawn(move || {
            use std::io::BufRead;
            for line in std::io::stdin().lock().lines().map_while(Result::ok) {
                let mut args = line.split_whitespace();
                let action = args.next().unwrap_or_default();
                if action == "pending" {
                    println!(
                        "{}",
                        serde_json::to_string(&terminal.state.blocking_read().pending).unwrap()
                    );
                } else if matches!(action, "approve" | "reject" | "arm" | "disarm") {
                    let arg = args.next();
                    if action == "arm"
                        && (arg.is_some_and(|x| x != "--proposals-only") || args.next().is_some())
                    {
                        println!("Use arm --proposals-only or arm");
                        continue;
                    }
                    let body = json!({"action":action,"id":arg,"confirm":true,"proposals_only":arg==Some("--proposals-only")});
                    println!("{:?}", runtime.block_on(terminal.command(None, body)));
                } else {
                    println!(
                        "pending | approve ID | reject ID | arm --proposals-only | arm | disarm"
                    );
                }
            }
        });
    }
    let refresh = async {
        let mut remembered = false;
        let mut epoch = 0;
        loop {
            tokio::time::sleep(Duration::from_millis(500)).await;
            let mut s = app.state.write().await;
            if !remembered
                && s.connected
                && let Some(ip) = s.mixer_ip
            {
                app.db.remember_mixer(ip)?;
                remembered = true;
            }
            if s.epoch != epoch || !s.connected {
                epoch = s.epoch;
                if app.db.armed() {
                    let _ = app.db.arm(false);
                }
            }
            if let Err(e) = app.db.refresh(&mut s) {
                tracing::error!(%e,"Session refresh failed");
            }
        }
    };
    let serve = async {
        if let Some((cfg, local_listener, loopback)) = lan {
            let server = axum_server::from_tcp_rustls(listener.into_std()?, cfg)?;
            tokio::select! {
                result=server.serve(router.into_make_service())=>result?,
                result=axum::serve(local_listener,loopback)=>result?,
            }
        } else {
            axum::serve(listener, router).await?;
        }
        Ok(())
    };
    let dashboard = async {
        match screen {
            Some(screen) => {
                terminal::monitor(screen, &app, listen, code, open, mcp_only, demo_token).await
            }
            None => std::future::pending().await,
        }
    };
    tokio::select! {
        result = serve => result,
        result = refresh => result,
        result = dashboard => result,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_app;
    use tower::ServiceExt;
    fn get_request(host: &str, origin: &str, cookie: &str) -> Request {
        Request::get("/api/state")
            .header(header::HOST, host)
            .header(header::ORIGIN, origin)
            .header(header::COOKIE, cookie)
            .body(Body::empty())
            .unwrap()
    }
    #[tokio::test]
    async fn one_time_browser_sessions_check_host_and_origin() {
        let app = test_app().await;
        let host = "127.0.0.1:8787";
        let origin = "http://127.0.0.1:8787";
        let r = router(app.clone(), host.parse().unwrap(), false, false);
        let code = app.db.pair().unwrap();
        let token = app.db.exchange(&code, true).unwrap();
        assert!(app.db.exchange(&code, true).is_err());
        let cookie = format!("xr_session={token}");
        let next_code = app.db.pair().unwrap();
        let other = format!("xr_session={}", app.db.exchange(&next_code, true).unwrap());
        assert_ne!(cookie, other);
        for (request, status) in [
            (get_request(host, origin, ""), 401),
            (get_request(host, origin, &cookie), 200),
            (get_request(host, origin, &other), 200),
            (get_request("other.invalid", origin, &cookie), 403),
            (get_request(host, "https://other.invalid", &cookie), 403),
        ] {
            assert_eq!(r.clone().oneshot(request).await.unwrap().status(), status);
        }
        app.db.browsers_off().unwrap();
        for session in [&cookie, &other] {
            let request = get_request(host, origin, session);
            assert_eq!(r.clone().oneshot(request).await.unwrap().status(), 401);
        }
        let headless = router(app, host.parse().unwrap(), true, true);
        assert_eq!(
            headless
                .oneshot(get_request(host, origin, &cookie))
                .await
                .unwrap()
                .status(),
            404
        );
    }
    #[tokio::test]
    async fn admin_invites_from_loopback_use_lan_address_and_guest_permissions() -> Result<()> {
        use axum::body::to_bytes;
        let app = test_app().await;
        let local: SocketAddr = "127.0.0.1:8787".parse()?;
        let lan: SocketAddr = "192.0.2.20:8787".parse()?;
        let host = router_for(app.clone(), local, lan, false, false);
        let remote = router(app.clone(), lan, false, false);
        let request = |addr: SocketAddr, path: &str, cookie: &str, body: Value| {
            Request::post(path)
                .header(header::HOST, addr.to_string())
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::COOKIE, cookie)
                .body(Body::from(body.to_string()))
                .unwrap()
        };
        let cookie = |response: &Response| {
            response.headers()[header::SET_COOKIE]
                .to_str()
                .unwrap()
                .split(';')
                .next()
                .unwrap()
                .to_string()
        };

        let code = json!({"code":app.db.pair()?});
        let denied = remote
            .clone()
            .oneshot(request(lan, "/api/pair", "", code.clone()))
            .await?;
        assert_eq!(denied.status(), 401);
        let result = host
            .clone()
            .oneshot(request(local, "/api/pair", "", code))
            .await?;
        let admin = cookie(&result);
        let invite = json!({"name":"Lee","role":"monitor","bus":2});
        let result = host
            .clone()
            .oneshot(request(local, "/api/sessions", &admin, invite.clone()))
            .await?;
        assert_eq!(result.status(), 200);
        let details: Value = serde_json::from_slice(&to_bytes(result.into_body(), 65536).await?)?;
        let code = details["code"].as_str().unwrap();
        assert_eq!(details["url"], format!("https://{lan}/#join={code}"));
        let result = remote
            .clone()
            .oneshot(request(lan, "/api/pair", "", json!({"code":code})))
            .await?;
        let guest = cookie(&result);
        assert!(
            result.headers()[header::SET_COOKIE]
                .to_str()?
                .contains("; Secure")
        );
        let result = remote
            .clone()
            .oneshot(request(lan, "/api/sessions", &guest, invite))
            .await?;
        assert_eq!(result.status(), 403);
        let result = remote
            .clone()
            .oneshot(request(
                lan,
                "/api/command",
                &guest,
                json!({"action":"arm"}),
            ))
            .await?;
        assert_eq!(result.status(), 403);
        let analysis = |addr: SocketAddr, session: &str, seconds| {
            Request::get(format!("/api/analysis?seconds={seconds}"))
                .header(header::HOST, addr.to_string())
                .header(header::COOKIE, session)
                .body(Body::empty())
                .unwrap()
        };
        assert_eq!(
            remote
                .clone()
                .oneshot(analysis(lan, "", 15))
                .await?
                .status(),
            401
        );
        assert_eq!(
            remote
                .clone()
                .oneshot(analysis(lan, &guest, 15))
                .await?
                .status(),
            403
        );
        assert_eq!(
            host.clone()
                .oneshot(analysis(local, &admin, 12))
                .await?
                .status(),
            400
        );
        let result = host.clone().oneshot(analysis(local, &admin, 30)).await?;
        assert_eq!(result.status(), 200);
        let report: Value = serde_json::from_slice(&to_bytes(result.into_body(), 65536).await?)?;
        assert_eq!(report["seconds"], 30);
        assert!(report.get("report_id").is_none());
        let req = Request::get("/api/sessions")
            .header(header::HOST, local.to_string())
            .header(header::COOKIE, &admin)
            .body(Body::empty())?;
        let result = host.clone().oneshot(req).await?;
        let raw = String::from_utf8(to_bytes(result.into_body(), 65536).await?.to_vec())?;
        assert!(raw.contains("Lee") && !raw.contains(code) && !raw.contains("#join="));
        let req = Request::delete(format!("/api/sessions/{}", details["id"].as_str().unwrap()))
            .header(header::HOST, local.to_string())
            .header(header::COOKIE, &admin)
            .body(Body::empty())?;
        assert_eq!(host.oneshot(req).await?.status(), 200);
        let req = get_request(&lan.to_string(), &format!("https://{lan}"), &guest);
        assert_eq!(remote.oneshot(req).await?.status(), 401);
        Ok(())
    }

    #[tokio::test]
    async fn observer_cannot_adjust_an_armed_console() {
        let app = test_app().await;
        app.db.issue("viewer", "monitor", "token", 300).unwrap();
        app.db.arm(true).unwrap();
        let cmd = json!({"action":"set","changes":[{"path":"/lr/mix/on","value":1}]});
        assert!(app.command(app.db.identify("token"), cmd).await.is_err());
    }
}

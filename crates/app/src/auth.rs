//! OAuth runs on one background thread; session tokens never enter Bevy resources.
use bevy::prelude::*;
use serde::Deserialize;
use std::sync::{Mutex, mpsc};
use std::time::{Duration, Instant};

const API: &str = "https://gridcalm.hoanglonggg79.workers.dev";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Provider {
    Google,
    Discord,
}
impl Provider {
    pub fn name(self) -> &'static str {
        match self {
            Self::Google => "google",
            Self::Discord => "discord",
        }
    }
}

#[derive(Default, Debug)]
pub enum View {
    #[default]
    Guest,
    Busy,
    Cancelling,
    Pairing(String),
    SignedIn,
    Offline,
    LogoutFailed,
    CancelFailed,
    Failed(&'static str),
}

#[derive(Clone, Debug, Deserialize)]
pub struct User {
    pub id: String,
    pub display_name: String,
    #[serde(default)]
    pub providers: Vec<String>,
}

enum Action {
    SubmitBest(u32),
    Login(Provider),
    Link(Provider),
    Cancel,
    Check,
    Logout,
}
#[derive(Debug)]
enum Update {
    Pairing(String),
    Settled {
        view: View,
        user: Option<User>,
        saved: bool,
        cancelled: bool,
    },
}

#[derive(Resource, Default)]
pub struct Auth {
    pub view: View,
    pub user: Option<User>,
    pub saved: bool,
    pub open: bool,
    commands: Option<mpsc::Sender<Action>>,
    events: Option<Mutex<mpsc::Receiver<Update>>>,
}
impl Auth {
    pub fn submit_best(&self, score: u32) {
        if self.user.is_some() && !self.waiting() {
            if let Some(commands) = &self.commands {
                let _ = commands.send(Action::SubmitBest(score));
            }
        }
    }
    pub fn waiting(&self) -> bool {
        matches!(self.view, View::Busy | View::Pairing(_) | View::Cancelling)
    }
    pub fn choose(&mut self, provider: Provider) {
        if self.waiting()
            || matches!(
                self.view,
                View::Offline | View::LogoutFailed | View::CancelFailed
            )
        {
            return;
        }
        if self
            .user
            .as_ref()
            .is_some_and(|u| u.providers.iter().any(|p| p == provider.name()))
        {
            return;
        }
        self.send(if self.user.is_some() {
            Action::Link(provider)
        } else {
            Action::Login(provider)
        });
    }
    pub fn activate(&mut self) {
        match self.view {
            View::Pairing(_) | View::CancelFailed => self.cancel(),
            View::Offline => self.send(Action::Check),
            View::LogoutFailed => self.send(Action::Logout),
            View::Busy | View::Cancelling => {}
            _ if self.user.is_some() => self.send(Action::Logout),
            _ => {}
        }
    }
    pub fn close(&mut self) {
        self.open = false;
        if self.waiting() && !matches!(self.view, View::Cancelling) {
            self.cancel();
        }
    }
    fn cancel(&mut self) {
        self.send(Action::Cancel);
        if matches!(self.view, View::Busy) {
            self.view = View::Cancelling;
        }
    }
    fn send(&mut self, action: Action) {
        self.view = if self
            .commands
            .as_ref()
            .is_some_and(|tx| tx.send(action).is_ok())
        {
            View::Busy
        } else {
            View::Failed("auth.failed")
        };
    }
}

pub struct AuthPlugin;
impl Plugin for AuthPlugin {
    fn build(&self, app: &mut App) {
        let (commands, inbox) = mpsc::channel();
        let (updates, events) = mpsc::channel();
        std::thread::spawn(move || worker(inbox, updates));
        app.insert_resource(Auth {
            view: View::Busy,
            commands: Some(commands),
            events: Some(Mutex::new(events)),
            ..default()
        })
        .add_systems(PreUpdate, receive);
    }
}
fn receive(mut auth: ResMut<Auth>) {
    let Some(events) = &auth.events else { return };
    let next = events.lock().unwrap().try_recv();
    match next {
        Ok(Update::Pairing(code)) if !matches!(auth.view, View::Cancelling) => {
            auth.view = View::Pairing(code)
        }
        Ok(Update::Settled {
            view,
            user,
            saved,
            cancelled,
        }) if cancelled || !matches!(auth.view, View::Cancelling) => {
            auth.view = view;
            auth.user = user;
            auth.saved = saved;
        }
        Err(mpsc::TryRecvError::Disconnected) => {
            auth.events = None;
            auth.view = View::Failed("auth.failed");
        }
        _ => {}
    }
}

#[cfg(windows)]
mod store {
    fn entry() -> keyring::Result<keyring::Entry> {
        keyring::Entry::new("GridCalm", "session")
    }
    pub fn load() -> Result<Option<String>, ()> {
        match entry().and_then(|e| e.get_password()) {
            Ok(token) => Ok(Some(token)),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(_) => Err(()),
        }
    }
    pub fn save(token: &str) -> bool {
        entry().and_then(|e| e.set_password(token)).is_ok()
    }
    pub fn clear() -> bool {
        matches!(
            entry().and_then(|e| e.delete_credential()),
            Ok(()) | Err(keyring::Error::NoEntry)
        )
    }
}

#[cfg(not(windows))]
mod store {
    pub fn load() -> Result<Option<String>, ()> {
        Ok(None)
    }
    pub fn save(_: &str) -> bool {
        false
    }
    pub fn clear() -> bool {
        true
    }
}

#[derive(Deserialize)]
struct Login {
    login_url: String,
    pairing_code: String,
    poll_token: String,
    interval: u64,
    expires_in: u64,
}
#[derive(Deserialize)]
struct Profile {
    user: User,
}
#[derive(Deserialize)]
#[serde(tag = "status")]
enum PairResult {
    #[serde(rename = "authenticated")]
    Authenticated { access_token: String },
    #[serde(rename = "linked")]
    Linked,
}
struct Pending {
    poll_token: String,
    linking: bool,
}
enum PairError {
    Cancelled,
    Failed(&'static str),
}

fn agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(12)))
        .max_redirects(0)
        .http_status_as_error(false)
        .build()
        .into()
}
fn worker(inbox: mpsc::Receiver<Action>, updates: mpsc::Sender<Update>) {
    let agent = agent();
    let token = store::load().unwrap_or_default();
    let saved = token.is_some();
    run_worker(agent, token, saved, inbox, updates, |url| open::that(url));
}
fn run_worker(
    agent: ureq::Agent,
    mut token: Option<String>,
    mut saved: bool,
    inbox: mpsc::Receiver<Action>,
    updates: mpsc::Sender<Update>,
    launch: impl Fn(&str) -> std::io::Result<()>,
) {
    let mut user = None;
    let mut pending = None;
    let mut recent_login = false;
    let mut action = Action::Check;
    loop {
        let mut cancelled = false;
        let view = match action {
            Action::SubmitBest(score) => {
                if let Some(value) = token.as_deref() {
                    if !submit_best(&agent, value, score) {
                        warn!("Không thể đồng bộ kỷ lục lên máy chủ; điểm vẫn được lưu trên máy.");
                    }
                }
                let Ok(next) = inbox.recv() else { break };
                action = next;
                continue;
            }
            Action::Check => {
                recent_login = false;
                profile(&agent, &mut token, &mut user, saved)
            }
            Action::Logout => {
                recent_login = false;
                end_session(&agent, &mut token, &mut user, saved)
            }
            Action::Cancel => {
                cancelled = true;
                if !cancel_pending(&agent, &mut pending, token.as_deref()) {
                    View::CancelFailed
                } else if recent_login {
                    recent_login = false;
                    end_session(&agent, &mut token, &mut user, saved)
                } else {
                    // A late cancel can follow a committed link or an offline refresh.
                    profile(&agent, &mut token, &mut user, saved)
                }
            }
            Action::Login(provider) | Action::Link(provider) => {
                let linking = matches!(action, Action::Link(_));
                recent_login = false;
                if pending.is_some() {
                    View::CancelFailed
                } else if linking && token.is_none() {
                    View::Failed("auth.expired")
                } else {
                    let result = pairing(
                        &agent,
                        &inbox,
                        &updates,
                        provider,
                        if linking { token.as_deref() } else { None },
                        &mut pending,
                        &launch,
                    );
                    match result {
                        Ok(PairResult::Authenticated { access_token }) if !linking => {
                            saved = store::save(&access_token);
                            token = Some(access_token);
                            recent_login = true;
                            profile(&agent, &mut token, &mut user, saved)
                        }
                        Ok(PairResult::Linked) if linking => {
                            profile(&agent, &mut token, &mut user, saved)
                        }
                        Ok(_) => View::Failed("auth.failed"),
                        Err(PairError::Cancelled) => {
                            cancelled = true;
                            settle_pairing(&agent, &mut pending, &mut token, &mut user, saved, None)
                        }
                        Err(PairError::Failed(key)) => settle_pairing(
                            &agent,
                            &mut pending,
                            &mut token,
                            &mut user,
                            saved,
                            Some(key),
                        ),
                    }
                }
            }
        };
        if updates
            .send(Update::Settled {
                view,
                user: user.clone(),
                saved,
                cancelled,
            })
            .is_err()
        {
            break;
        }
        let Ok(next) = inbox.recv() else {
            let _ = cancel_pending(&agent, &mut pending, token.as_deref());
            break;
        };
        action = next;
    }
}
fn submit_best(agent: &ureq::Agent, token: &str, score: u32) -> bool {
    // MAX on the server makes retries safe, including a lost success response.
    for _ in 0..3 {
        match agent
            .post(format!("{API}/scores/classic"))
            .header("Authorization", format!("Bearer {token}"))
            .send_json(serde_json::json!({"score": score}))
        {
            Ok(response) if response.status().as_u16() == 200 => return true,
            Ok(response) if response.status().is_client_error() => return false,
            _ => {}
        }
    }
    false
}

fn settle_pairing(
    agent: &ureq::Agent,
    pending: &mut Option<Pending>,
    token: &mut Option<String>,
    user: &mut Option<User>,
    saved: bool,
    failure: Option<&'static str>,
) -> View {
    // Cancel first so a failed profile request cannot leave an active link behind.
    // Keep the pending request on failure; retrying cancellation will reconcile too.
    if !cancel_pending(agent, pending, token.as_deref()) {
        return View::CancelFailed;
    }
    // Even a consumed request (410) may have committed a link. Keep Offline visible
    // until /me succeeds so provider buttons stay blocked and Check remains available.
    let view = profile(agent, token, user, saved);
    match (view, failure) {
        (View::Offline, _) => View::Offline,
        (_, Some(key)) => View::Failed(key),
        (view, None) => view,
    }
}
fn profile(
    agent: &ureq::Agent,
    token: &mut Option<String>,
    user: &mut Option<User>,
    saved: bool,
) -> View {
    let Some(value) = token.as_deref() else {
        *user = None;
        return View::Guest;
    };
    let Ok(mut response) = agent
        .get(format!("{API}/me"))
        .header("Authorization", format!("Bearer {value}"))
        .call()
    else {
        return View::Offline;
    };
    match response.status().as_u16() {
        200 => match response.body_mut().read_json::<Profile>() {
            Ok(profile) => {
                *user = Some(profile.user);
                View::SignedIn
            }
            Err(_) => View::Offline,
        },
        401 => {
            if saved {
                store::clear();
            }
            *token = None;
            *user = None;
            View::Guest
        }
        _ => View::Offline,
    }
}
fn end_session(
    agent: &ureq::Agent,
    token: &mut Option<String>,
    user: &mut Option<User>,
    saved: bool,
) -> View {
    if let Some(value) = token.as_deref() {
        if !logout(agent, value) || (saved && !store::clear()) {
            return View::LogoutFailed;
        }
    }
    *token = None;
    *user = None;
    View::Guest
}
fn logout(agent: &ureq::Agent, token: &str) -> bool {
    agent
        .post(format!("{API}/auth/logout"))
        .header("Authorization", format!("Bearer {token}"))
        .send_empty()
        .is_ok_and(|r| matches!(r.status().as_u16(), 200 | 401))
}
fn cancel_pending(agent: &ureq::Agent, pending: &mut Option<Pending>, token: Option<&str>) -> bool {
    let Some(flow) = pending.as_ref() else {
        return true;
    };
    let mut request = agent.post(format!("{API}/auth/cancel"));
    if flow.linking {
        if let Some(token) = token {
            request = request.header("Authorization", format!("Bearer {token}"));
        }
    }
    let ok = request
        .send_json(serde_json::json!({"poll_token": flow.poll_token}))
        .is_ok_and(|r| matches!(r.status().as_u16(), 200 | 401 | 410));
    if ok {
        *pending = None;
    }
    ok
}
fn pairing(
    agent: &ureq::Agent,
    inbox: &mpsc::Receiver<Action>,
    updates: &mpsc::Sender<Update>,
    provider: Provider,
    token: Option<&str>,
    pending: &mut Option<Pending>,
    launch: impl FnOnce(&str) -> std::io::Result<()>,
) -> Result<PairResult, PairError> {
    let failed = || PairError::Failed("auth.failed");
    let linking = token.is_some();
    let mut request = agent.post(format!("{API}/auth/start"));
    if let Some(token) = token {
        request = request.header("Authorization", format!("Bearer {token}"));
    }
    let mut response = request.send_json(serde_json::json!({"provider": provider.name(), "intent": if linking { "link" } else { "login" }})).map_err(|_| failed())?;
    if response.status() != 201 {
        return Err(PairError::Failed(status_key(response.status().as_u16())));
    }
    let login: Login = response.body_mut().read_json().map_err(|_| failed())?;
    *pending = Some(Pending {
        poll_token: login.poll_token.clone(),
        linking,
    });
    let prefix = format!("{API}/auth/{}?id=", provider.name());
    if !login
        .login_url
        .strip_prefix(&prefix)
        .is_some_and(valid_token)
        || login.pairing_code.len() != 6
        || !login.pairing_code.bytes().all(|b| b.is_ascii_digit())
        || !valid_token(&login.poll_token)
    {
        return Err(failed());
    }
    let end = Instant::now() + Duration::from_secs(login.expires_in.min(300));
    let mut interval = Duration::from_secs(login.interval.clamp(3, 30));
    if !matches!(inbox.try_recv(), Err(mpsc::TryRecvError::Empty)) {
        return Err(PairError::Cancelled);
    }
    updates
        .send(Update::Pairing(login.pairing_code))
        .map_err(|_| PairError::Cancelled)?;
    launch(&login.login_url).map_err(|_| PairError::Failed("auth.browser"))?;
    loop {
        let wait = interval.min(end.saturating_duration_since(Instant::now()));
        if !matches!(
            inbox.recv_timeout(wait),
            Err(mpsc::RecvTimeoutError::Timeout)
        ) {
            return Err(PairError::Cancelled);
        }
        if Instant::now() >= end {
            return Err(PairError::Failed("auth.expired"));
        }
        let mut request = agent.post(format!("{API}/auth/poll"));
        if let Some(token) = token {
            request = request.header("Authorization", format!("Bearer {token}"));
        }
        let response = request.send_json(serde_json::json!({"poll_token": login.poll_token}));
        let mut response = match response {
            Ok(response) => response,
            Err(_) => {
                interval = (interval * 2).min(Duration::from_secs(30));
                continue;
            }
        };
        match response.status().as_u16() {
            202 => interval = Duration::from_secs(login.interval.clamp(3, 30)),
            429 | 503 => {
                let retry = response
                    .headers()
                    .get("Retry-After")
                    .and_then(|v| v.to_str().ok())
                    .and_then(|v| v.parse::<u64>().ok())
                    .unwrap_or(30);
                interval = Duration::from_secs(retry.clamp(3, 60));
            }
            200 => {
                let result = response.body_mut().read_json().map_err(|_| failed())?;
                *pending = None;
                return Ok(result);
            }
            status => return Err(PairError::Failed(status_key(status))),
        }
    }
}
fn valid_token(value: &str) -> bool {
    value.len() == 43
        && value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}
fn status_key(status: u16) -> &'static str {
    match status {
        401 | 410 => "auth.expired",
        403 => "auth.denied",
        409 => "auth.conflict",
        429 => "auth.rate_limited",
        503 => "auth.unavailable",
        _ => "auth.failed",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use ureq::{
        Body, SendBody,
        http::{Request, Response},
        middleware::MiddlewareNext,
    };
    static CANCELS: AtomicUsize = AtomicUsize::new(0);

    #[test]
    fn score_upload_retries_transient_failures_and_stops_on_unauthorized() {
        use std::sync::Arc;
        let attempts = Arc::new(AtomicUsize::new(0));
        let seen = attempts.clone();
        let agent: ureq::Agent = ureq::Agent::config_builder()
            .middleware(move |req: Request<SendBody>, _: MiddlewareNext| {
                assert_eq!(req.uri().path(), "/scores/classic");
                assert_eq!(req.headers()["authorization"], "Bearer original");
                let attempt = seen.fetch_add(1, Ordering::SeqCst);
                Ok(Response::builder()
                    .status(if attempt == 0 { 503 } else { 200 })
                    .body(Body::builder().data("{\"classic_best\":321}"))
                    .unwrap())
            })
            .build()
            .into();
        assert!(submit_best(&agent, "original", 321));
        assert_eq!(attempts.load(Ordering::SeqCst), 2);
        let agent: ureq::Agent = ureq::Agent::config_builder()
            .middleware(|_: Request<SendBody>, _: MiddlewareNext| {
                Ok(Response::builder()
                    .status(401)
                    .body(Body::builder().data("{}"))
                    .unwrap())
            })
            .build()
            .into();
        assert!(!submit_best(&agent, "expired", 321));
    }
    fn mock(req: Request<SendBody>, _: MiddlewareNext) -> Result<Response<Body>, ureq::Error> {
        let (status, body) = match req.uri().path() {
            "/auth/start" => {
                assert_eq!(req.headers()["authorization"], "Bearer original");
                (
                    201,
                    serde_json::json!({"login_url": format!("{API}/auth/discord?id={}", "a".repeat(43)), "pairing_code":"001234", "poll_token":"b".repeat(43), "expires_in":300, "interval":3}),
                )
            }
            "/auth/poll" => {
                assert_eq!(req.headers()["authorization"], "Bearer original");
                (
                    200,
                    serde_json::json!({"status":"linked","provider":"discord"}),
                )
            }
            "/auth/cancel" => {
                assert_eq!(req.headers()["authorization"], "Bearer original");
                CANCELS.fetch_add(1, Ordering::SeqCst);
                (200, serde_json::json!({"status":"cancelled"}))
            }
            "/me" => match req.headers()["authorization"].to_str().unwrap() {
                "Bearer original" => (
                    200,
                    serde_json::json!({"user":{"id":"same-user","display_name":"Long","providers":["discord","google"]}}),
                ),
                "Bearer offline" => (503, serde_json::Value::Null),
                _ => (401, serde_json::Value::Null),
            },
            "/auth/logout" => (503, serde_json::Value::Null),
            _ => panic!("unexpected request"),
        };
        Ok(Response::builder()
            .status(status)
            .body(Body::builder().data(body.to_string()))
            .unwrap())
    }
    fn test_agent() -> ureq::Agent {
        ureq::Agent::config_builder()
            .middleware(mock)
            .build()
            .into()
    }
    fn user() -> User {
        User {
            id: "same-user".into(),
            display_name: "Long".into(),
            providers: vec!["google".into()],
        }
    }

    #[derive(Clone, Copy)]
    enum Recovery {
        CancelLostResponse,
        FailedPoll,
        RetryCancel,
        LateCancel,
    }

    // Drive the real command loop with HTTP middleware, without opening a browser
    // or touching Credential Manager. The server commits before its reply is lost.
    fn assert_link_recovery(recovery: Recovery) {
        let (commands, inbox) = mpsc::channel();
        let cancel_command = Mutex::new(Some(commands.clone()));
        let profiles = AtomicUsize::new(0);
        let cancels = AtomicUsize::new(0);
        let agent: ureq::Agent = ureq::Agent::config_builder()
            .http_status_as_error(false)
            .middleware(move |req: Request<SendBody>, _: MiddlewareNext| {
                assert_eq!(req.headers()["authorization"], "Bearer original");
                let (status, body) = match req.uri().path() {
                    "/me" => match profiles.fetch_add(1, Ordering::SeqCst) {
                        0 => (200, serde_json::json!({"user": {
                            "id":"same-user", "display_name":"Long", "providers":["google"]
                        }})),
                        1 => (503, serde_json::Value::Null),
                        2 if matches!(recovery, Recovery::LateCancel) => {
                            (503, serde_json::Value::Null)
                        }
                        _ => (200, serde_json::json!({"user": {
                            "id":"same-user", "display_name":"Long", "providers":["discord","google"]
                        }})),
                    },
                    "/auth/start" => (201, serde_json::json!({
                        "login_url":format!("{API}/auth/discord?id={}", "a".repeat(43)),
                        "pairing_code":"001234", "poll_token":"b".repeat(43),
                        "expires_in":300, "interval":3
                    })),
                    "/auth/poll" => {
                        let command = cancel_command.lock().unwrap().take().unwrap();
                        if matches!(recovery, Recovery::FailedPoll) {
                            // A retry after a lost successful reply finds a consumed request.
                            (410, serde_json::Value::Null)
                        } else {
                            command.send(Action::Cancel).unwrap();
                            if matches!(recovery, Recovery::LateCancel) {
                                return Ok(Response::builder()
                                    .status(200)
                                    .body(Body::builder().data("{\"status\":\"linked\"}"))
                                    .unwrap());
                            }
                            return Err(ureq::Error::Io(std::io::Error::new(
                                std::io::ErrorKind::ConnectionReset,
                                "lost link response",
                            )));
                        }
                    }
                    "/auth/cancel" => {
                        let attempt = cancels.fetch_add(1, Ordering::SeqCst);
                        if matches!(recovery, Recovery::RetryCancel) && attempt == 0 {
                            (503, serde_json::Value::Null)
                        } else {
                            (410, serde_json::Value::Null)
                        }
                    }
                    _ => panic!("unexpected request: {}", req.uri().path()),
                };
                Ok(Response::builder()
                    .status(status)
                    .body(Body::builder().data(body.to_string()))
                    .unwrap())
            })
            .build()
            .into();
        let (updates, events) = mpsc::channel();
        let thread = std::thread::spawn(move || {
            run_worker(
                agent,
                Some("original".into()),
                false,
                inbox,
                updates,
                |_| Ok(()),
            );
        });
        let next = || events.recv_timeout(Duration::from_secs(15)).unwrap();
        assert!(matches!(
            next(),
            Update::Settled {
                view: View::SignedIn,
                ..
            }
        ));
        commands.send(Action::Link(Provider::Discord)).unwrap();
        assert!(matches!(next(), Update::Pairing(_)));
        if matches!(recovery, Recovery::RetryCancel) {
            assert!(matches!(
                next(),
                Update::Settled {
                    view: View::CancelFailed,
                    cancelled: true,
                    ..
                }
            ));
            commands.send(Action::Cancel).unwrap();
        }
        if matches!(recovery, Recovery::LateCancel) {
            assert!(matches!(
                next(),
                Update::Settled {
                    view: View::Offline,
                    cancelled: false,
                    ..
                }
            ));
        }
        let Update::Settled {
            view,
            user,
            saved,
            cancelled,
        } = next()
        else {
            panic!("expected completed recovery");
        };
        assert!(matches!(view, View::Offline));
        assert_eq!(cancelled, !matches!(recovery, Recovery::FailedPoll));
        assert_eq!(user.as_ref().unwrap().providers, ["google"]);
        let mut auth = Auth {
            view,
            user,
            saved,
            commands: Some(commands),
            ..default()
        };
        auth.choose(Provider::Discord);
        assert!(matches!(auth.view, View::Offline));
        auth.activate();
        let Update::Settled { view, user, .. } = next() else {
            panic!("expected refreshed profile");
        };
        assert!(matches!(view, View::SignedIn));
        let refreshed = user.unwrap();
        assert_eq!(refreshed.id, "same-user");
        assert_eq!(refreshed.providers, ["discord", "google"]);
        drop(auth);
        thread.join().unwrap();
    }

    #[test]
    fn cancelled_link_with_lost_response_refreshes_and_allows_profile_retry() {
        assert_link_recovery(Recovery::CancelLostResponse);
    }

    #[test]
    fn failed_link_preserves_offline_until_profile_retry_succeeds() {
        assert_link_recovery(Recovery::FailedPoll);
    }

    #[test]
    fn failed_cancellation_retry_also_reconciles_committed_link() {
        assert_link_recovery(Recovery::RetryCancel);
    }

    #[test]
    fn late_cancel_keeps_profile_retry_available() {
        assert_link_recovery(Recovery::LateCancel);
    }

    #[test]
    fn link_keeps_original_session_and_cancellation_reaches_server() {
        let agent = test_agent();
        let (commands, inbox) = mpsc::channel();
        let (updates, events) = mpsc::channel();
        let mut pending = None;
        let result = pairing(
            &agent,
            &inbox,
            &updates,
            Provider::Discord,
            Some("original"),
            &mut pending,
            |_| {
                assert!(matches!(events.try_recv(), Ok(Update::Pairing(code)) if code == "001234"));
                commands.send(Action::Cancel).unwrap();
                Ok(())
            },
        );
        assert!(matches!(result, Err(PairError::Cancelled)));
        let before = CANCELS.load(Ordering::SeqCst);
        assert!(cancel_pending(&agent, &mut pending, Some("original")));
        assert!(pending.is_none());
        assert!(CANCELS.load(Ordering::SeqCst) > before);
        let result = pairing(
            &agent,
            &inbox,
            &updates,
            Provider::Discord,
            Some("original"),
            &mut pending,
            |_| Ok(()),
        );
        assert!(matches!(result, Ok(PairResult::Linked)));
        assert!(pending.is_none());
        let mut token = Some("original".to_string());
        let mut profile_user = None;
        assert!(matches!(
            profile(&agent, &mut token, &mut profile_user, false),
            View::SignedIn
        ));
        assert_eq!(token.as_deref(), Some("original"));
        let linked = profile_user.unwrap();
        assert_eq!(linked.id, "same-user");
        assert_eq!(linked.providers, ["discord", "google"]);
    }
    #[test]
    fn close_blocks_late_results_and_preserves_account_until_cancel_settles() {
        let (commands, inbox) = mpsc::channel();
        let (updates, events) = mpsc::channel();
        let mut app = App::new();
        app.insert_resource(Auth {
            open: true,
            view: View::Busy,
            user: Some(user()),
            commands: Some(commands),
            events: Some(Mutex::new(events)),
            ..default()
        })
        .add_systems(PreUpdate, receive);
        app.world_mut().resource_mut::<Auth>().close();
        assert!(matches!(inbox.try_recv(), Ok(Action::Cancel)));
        updates.send(Update::Pairing("001234".into())).unwrap();
        app.update();
        assert!(matches!(
            app.world().resource::<Auth>().view,
            View::Cancelling
        ));
        updates
            .send(Update::Settled {
                view: View::Failed("auth.failed"),
                user: None,
                saved: false,
                cancelled: false,
            })
            .unwrap();
        app.update();
        assert!(app.world().resource::<Auth>().user.is_some());
        updates
            .send(Update::Settled {
                view: View::SignedIn,
                user: Some(user()),
                saved: true,
                cancelled: true,
            })
            .unwrap();
        app.update();
        assert!(matches!(
            app.world().resource::<Auth>().view,
            View::SignedIn
        ));
        assert!(!app.world().resource::<Auth>().open);
    }
    #[test]
    fn pending_cancel_is_retained_on_failure_and_expired_session_is_forgotten() {
        let fail_agent: ureq::Agent = ureq::Agent::config_builder()
            .middleware(|_: Request<SendBody>, _: MiddlewareNext| {
                Ok(Response::builder()
                    .status(503)
                    .body(Body::builder().data("{}"))
                    .unwrap())
            })
            .build()
            .into();
        let mut pending = Some(Pending {
            poll_token: "b".repeat(43),
            linking: true,
        });
        assert!(!cancel_pending(&fail_agent, &mut pending, Some("original")));
        assert!(pending.is_some());
        let agent = test_agent();
        let mut token = Some("offline".to_string());
        let mut account = Some(user());
        assert!(matches!(
            profile(&agent, &mut token, &mut account, false),
            View::Offline
        ));
        assert!(token.is_some());
        assert!(matches!(
            end_session(&agent, &mut token, &mut account, false),
            View::LogoutFailed
        ));
        assert!(token.is_some());
        token = Some("expired".into());
        assert!(matches!(
            profile(&agent, &mut token, &mut account, false),
            View::Guest
        ));
        assert!(token.is_none());
        assert!(account.is_none());
    }
    #[test]
    fn provider_actions_cannot_replace_linked_identity_or_overlap() {
        let (commands, inbox) = mpsc::channel();
        let mut auth = Auth {
            user: Some(user()),
            commands: Some(commands),
            ..default()
        };
        auth.choose(Provider::Google);
        assert!(inbox.try_recv().is_err());
        auth.choose(Provider::Discord);
        assert!(matches!(
            inbox.try_recv(),
            Ok(Action::Link(Provider::Discord))
        ));
        auth.choose(Provider::Discord);
        assert!(inbox.try_recv().is_err());
        assert!(!valid_token("https://other.example"));
        assert!(!valid_token(&"é".repeat(43)));
        assert_eq!(status_key(409), "auth.conflict");
        assert_eq!(status_key(429), "auth.rate_limited");
    }
}

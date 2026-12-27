//! Chỉ luồng nền giữ token, gọi Worker và truy cập Windows Credential Manager.
use bevy::prelude::*;
use serde::Deserialize;
use std::sync::{Mutex, mpsc};
use std::time::{Duration, Instant};

const API: &str = "https://gridcalm.hoanglonggg79.workers.dev";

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
        })
        .add_systems(PreUpdate, receive);
    }
}

#[derive(Default)]
pub enum View {
    #[default]
    Guest,
    Busy,
    Cancelling,
    Pairing(String),
    SignedIn {
        name: String,
        saved: bool,
    },
    Offline,
    LogoutFailed,
    Failed(&'static str),
}

enum Action {
    Login,
    Cancel,
    Check,
    Logout,
}

#[derive(Resource, Default)]
pub struct Auth {
    pub view: View,
    commands: Option<mpsc::Sender<Action>>,
    events: Option<Mutex<mpsc::Receiver<View>>>,
}

impl Auth {
    pub fn activate(&mut self) {
        let action = match self.view {
            View::Guest | View::Failed(_) => Action::Login,
            View::Pairing(_) => Action::Cancel,
            View::SignedIn { .. } | View::LogoutFailed => Action::Logout,
            View::Offline => Action::Check,
            View::Busy | View::Cancelling => return,
        };
        self.view = if self
            .commands
            .as_ref()
            .is_some_and(|tx| tx.send(action).is_ok())
        {
            if matches!(self.view, View::Pairing(_)) {
                View::Cancelling
            } else {
                View::Busy
            }
        } else {
            View::Failed("auth.failed")
        };
    }
}

fn receive(mut auth: ResMut<Auth>) {
    let Some(events) = &auth.events else { return };
    let next = events.lock().unwrap().try_recv();
    match next {
        // Kết quả /me hoặc /poll có thể đến trước khi worker xử lý lệnh huỷ.
        Ok(view) if matches!(auth.view, View::Cancelling) => {
            if matches!(view, View::Guest | View::LogoutFailed) {
                auth.view = view;
            }
        }
        Ok(view) => auth.view = view,
        Err(mpsc::TryRecvError::Disconnected) => {
            auth.events = None;
            auth.view = View::Failed("auth.failed");
        }
        Err(mpsc::TryRecvError::Empty) => {}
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
struct Session {
    access_token: String,
}
#[derive(Deserialize)]
struct Profile {
    user: User,
}
#[derive(Deserialize)]
struct User {
    display_name: String,
}

fn worker(inbox: mpsc::Receiver<Action>, updates: mpsc::Sender<View>) {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(12)))
        .max_redirects(0)
        .http_status_as_error(false)
        .build()
        .into();
    let mut token = None;
    let mut saved = false;
    let mut action = Action::Check;
    loop {
        let view = match action {
            Action::Check => {
                if token.is_none() {
                    token = store::load().unwrap_or_default();
                    saved = token.is_some();
                }
                profile(&agent, &mut token, saved)
            }
            Action::Login => match login(&agent, &inbox, &updates, |url| open::that(url)) {
                Ok(session) => {
                    if !matches!(inbox.try_recv(), Err(mpsc::TryRecvError::Empty)) {
                        token = Some(session.access_token);
                        saved = false;
                        action = Action::Cancel;
                        continue;
                    }
                    saved = store::save(&session.access_token);
                    token = Some(session.access_token);
                    profile(&agent, &mut token, saved)
                }
                Err(view) => view,
            },
            // Nếu người chơi huỷ trong lúc đọc /me, thu hồi luôn phiên vừa nhận.
            Action::Logout | Action::Cancel => end_session(&agent, &mut token, saved),
        };
        if updates.send(view).is_err() {
            break;
        }
        let Ok(next) = inbox.recv() else { break };
        action = next;
    }
}

fn profile(agent: &ureq::Agent, token: &mut Option<String>, saved: bool) -> View {
    let Some(value) = token.as_deref() else {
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
            Ok(profile) => View::SignedIn {
                name: profile.user.display_name,
                saved,
            },
            Err(_) => View::Offline,
        },
        401 => {
            if saved {
                store::clear();
            }
            *token = None;
            View::Guest
        }
        _ => View::Offline,
    }
}

fn end_session(agent: &ureq::Agent, token: &mut Option<String>, saved: bool) -> View {
    let Some(value) = token.as_deref() else {
        return View::Guest;
    };
    if !logout(agent, value) || (saved && !store::clear()) {
        return View::LogoutFailed;
    }
    *token = None;
    View::Guest
}

fn logout(agent: &ureq::Agent, token: &str) -> bool {
    agent
        .post(format!("{API}/auth/logout"))
        .header("Authorization", format!("Bearer {token}"))
        .send_empty()
        .is_ok_and(|r| matches!(r.status().as_u16(), 200 | 401))
}

fn login(
    agent: &ureq::Agent,
    inbox: &mpsc::Receiver<Action>,
    updates: &mpsc::Sender<View>,
    launch: impl FnOnce(&str) -> std::io::Result<()>,
) -> Result<Session, View> {
    let failed = || View::Failed("auth.failed");
    let mut response = agent
        .post(format!("{API}/auth/start"))
        .send_empty()
        .map_err(|_| failed())?;
    if response.status() != 201 {
        return Err(failed());
    }
    let login: Login = response.body_mut().read_json().map_err(|_| failed())?;
    if !login
        .login_url
        .starts_with(&format!("{API}/auth/google?id="))
        || login.pairing_code.len() != 6
        || !login.pairing_code.bytes().all(|b| b.is_ascii_digit())
    {
        return Err(failed());
    }
    let end = Instant::now() + Duration::from_secs(login.expires_in.min(300));
    let interval = Duration::from_secs(login.interval.clamp(1, 30));
    updates
        .send(View::Pairing(login.pairing_code))
        .map_err(|_| View::Guest)?;
    launch(&login.login_url).map_err(|_| View::Failed("auth.browser"))?;
    let body = serde_json::json!({"poll_token": login.poll_token});
    loop {
        let wait = interval.min(end.saturating_duration_since(Instant::now()));
        if !matches!(
            inbox.recv_timeout(wait),
            Err(mpsc::RecvTimeoutError::Timeout)
        ) {
            return Err(View::Guest);
        }
        if Instant::now() >= end {
            return Err(View::Failed("auth.expired"));
        }
        let mut response = agent
            .post(format!("{API}/auth/poll"))
            .send_json(&body)
            .map_err(|_| failed())?;
        match response.status().as_u16() {
            202 => continue,
            403 => return Err(View::Failed("auth.denied")),
            410 => return Err(View::Failed("auth.expired")),
            200 => return response.body_mut().read_json().map_err(|_| failed()),
            _ => return Err(failed()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ureq::{
        Body, SendBody,
        http::{Request, Response},
        middleware::MiddlewareNext,
    };

    fn mock_worker(
        req: Request<SendBody>,
        _: MiddlewareNext,
    ) -> Result<Response<Body>, ureq::Error> {
        let (status, body) = match (req.method().as_str(), req.uri().path()) {
            ("POST", "/auth/start") => (
                201,
                serde_json::json!({
                    "login_url": format!("{API}/auth/google?id=test"), "pairing_code": "001234",
                    "poll_token": "poll", "expires_in": 300, "interval": 1
                }),
            ),
            ("POST", "/auth/poll") => {
                assert!(
                    req.headers()["content-type"]
                        .to_str()
                        .unwrap()
                        .starts_with("application/json")
                );
                (200, serde_json::json!({"access_token": "session"}))
            }
            ("GET", "/me") => match req.headers()["authorization"].to_str().unwrap() {
                "Bearer session" => (200, serde_json::json!({"user": {"display_name": "Long"}})),
                "Bearer offline" => (503, serde_json::Value::Null),
                _ => (401, serde_json::Value::Null),
            },
            ("POST", "/auth/logout") => match req.headers()["authorization"].to_str().unwrap() {
                "Bearer session" => (200, serde_json::json!({"ok": true})),
                "Bearer offline" => (503, serde_json::Value::Null),
                _ => panic!("unexpected token"),
            },
            _ => panic!("unexpected request"),
        };
        Ok(Response::builder()
            .status(status)
            .body(Body::builder().data(body.to_string()))
            .unwrap())
    }

    #[test]
    fn pairing_preserves_zeroes_and_can_be_cancelled_then_retried() {
        let agent = ureq::Agent::config_builder()
            .middleware(mock_worker)
            .build()
            .into();
        let (commands, inbox) = mpsc::channel();
        let (updates, events) = mpsc::channel();
        let launch = |url: &str| {
            assert_eq!(url, format!("{API}/auth/google?id=test"));
            assert!(matches!(events.try_recv(), Ok(View::Pairing(code)) if code == "001234"));
            Ok(())
        };
        commands.send(Action::Cancel).unwrap();
        assert!(matches!(
            login(&agent, &inbox, &updates, launch),
            Err(View::Guest)
        ));
        let Ok(session) = login(&agent, &inbox, &updates, launch) else {
            panic!("login")
        };
        let mut token = Some(session.access_token);
        assert!(
            matches!(profile(&agent, &mut token, false), View::SignedIn {name, ..} if name == "Long")
        );
        assert!(matches!(
            end_session(&agent, &mut token, false),
            View::Guest
        ));
        assert!(token.is_none());
    }

    #[test]
    fn cancel_ignores_late_profile_until_logout_finishes() {
        let (commands, inbox) = mpsc::channel();
        let (updates, events) = mpsc::channel();
        let mut app = App::new();
        app.insert_resource(Auth {
            view: View::Pairing("001234".into()),
            commands: Some(commands),
            events: Some(Mutex::new(events)),
        })
        .add_systems(PreUpdate, receive);
        app.world_mut().resource_mut::<Auth>().activate();
        assert!(matches!(inbox.try_recv(), Ok(Action::Cancel)));
        updates
            .send(View::SignedIn {
                name: "Long".into(),
                saved: true,
            })
            .unwrap();
        app.update();
        let view = &app.world().resource::<Auth>().view;
        assert!(matches!(view, View::Cancelling));
        updates.send(View::LogoutFailed).unwrap();
        app.update();
        let view = &app.world().resource::<Auth>().view;
        assert!(matches!(view, View::LogoutFailed));
        app.world_mut().resource_mut::<Auth>().activate();
        assert!(matches!(inbox.try_recv(), Ok(Action::Logout)));
    }

    #[test]
    fn cancel_keeps_token_for_retry_when_logout_fails() {
        let agent = ureq::Agent::config_builder()
            .middleware(mock_worker)
            .build()
            .into();
        let mut token = Some("offline".to_owned());
        assert!(matches!(
            end_session(&agent, &mut token, false),
            View::LogoutFailed
        ));
        assert_eq!(token.as_deref(), Some("offline"));
    }

    #[test]
    fn keep_session_when_offline_but_forget_expired_session() {
        let agent = ureq::Agent::config_builder()
            .middleware(mock_worker)
            .build()
            .into();
        let mut token = Some("offline".to_owned());
        assert!(matches!(profile(&agent, &mut token, false), View::Offline));
        assert!(token.is_some());
        token = Some("expired".to_owned());
        assert!(matches!(profile(&agent, &mut token, false), View::Guest));
        assert!(token.is_none());
    }
}

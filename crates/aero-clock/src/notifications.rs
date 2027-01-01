// SPDX-License-Identifier: GPL-3.0-only
use std::collections::HashMap;
use std::os::fd::{FromRawFd, RawFd};
use std::os::unix::net::UnixStream;
use std::time::{Duration, SystemTime};

use cosmic::cosmic_config::{ConfigGet, ConfigSet};
use cosmic::iced::Subscription;
use cosmic::iced::futures::{SinkExt, StreamExt};
use cosmic::iced::stream;
use tokio::sync::mpsc;
use zbus::proxy;

pub const CONFIG_ID: &str = "com.system76.CosmicNotifications";
const APPLET_FD_ENV: &str = "COSMIC_NOTIFICATIONS";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Notification {
    pub id: u32,
    pub app_name: String,
    pub app_icon: String,
    pub summary: String,
    pub body: String,
    pub actions: Vec<(String, String)>,
    pub time: SystemTime,
    pub read: bool,
}

impl Notification {
    #[allow(clippy::too_many_arguments)]
    fn new(
        app_name: &str,
        id: u32,
        app_icon: &str,
        summary: &str,
        body: &str,
        actions: Vec<&str>,
        hints: HashMap<&str, zbus::Variant<'_>>,
        _expire_timeout: i32,
    ) -> Self {
        let actions = actions
            .as_chunks::<2>()
            .0
            .iter()
            .map(|a| (a[0].to_string(), a[1].to_string()))
            .collect();
        let mut image_icon = String::new();
        let mut desktop_entry = String::new();
        for (k, v) in hints {
            match k {
                "image-path" | "image_path" => {
                    if let Ok(s) = String::try_from(v) {
                        image_icon = s;
                    }
                }
                "desktop-entry" => {
                    if let Ok(s) = String::try_from(v) {
                        desktop_entry = s;
                    }
                }
                _ => {}
            }
        }
        let icon = if !image_icon.is_empty() {
            image_icon
        } else if !app_icon.is_empty() {
            app_icon.to_string()
        } else {
            desktop_entry
        };
        Self {
            id,
            app_name: app_name.to_string(),
            app_icon: icon,
            summary: summary.to_string(),
            body: body.to_string(),
            actions,
            time: SystemTime::now(),
            read: false,
        }
    }

    pub fn preferred_action(&self) -> Option<&str> {
        self.actions
            .iter()
            .find(|(id, _)| id.as_str() == "default")
            .map(|(id, _)| id.as_str())
            .or_else(|| self.actions.first().map(|(id, _)| id.as_str()))
    }

    pub fn age_label(&self) -> String {
        let secs = SystemTime::now()
            .duration_since(self.time)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        if secs < 60 {
            "Just now".to_string()
        } else if secs < 3600 {
            format!("{}m ago", secs / 60)
        } else if secs < 86400 {
            format!("{}h ago", secs / 3600)
        } else {
            format!("{}d ago", secs / 86400)
        }
    }
}

pub fn upsert(list: &mut Vec<Notification>, n: Notification) {
    if let Some(existing) = list.iter_mut().find(|x| x.id == n.id) {
        *existing = n;
    } else {
        list.push(n);
    }
}

pub fn remove(list: &mut Vec<Notification>, id: u32) {
    list.retain(|x| x.id != id);
}

pub fn load_do_not_disturb() -> bool {
    cosmic::cosmic_config::Config::new(CONFIG_ID, 1)
        .ok()
        .and_then(|c| c.get::<bool>("do_not_disturb").ok())
        .unwrap_or(false)
}

pub fn save_do_not_disturb(value: bool) {
    if let Ok(cfg) = cosmic::cosmic_config::Config::new(CONFIG_ID, 1)
        && let Err(err) = cfg.set("do_not_disturb", value)
    {
        tracing::warn!("Failed to save do-not-disturb state: {err}");
    }
}

#[derive(Debug, Clone)]
pub enum Input {
    Dismiss(u32),
    Activate { id: u32, action: String },
}

#[derive(Debug, Clone)]
pub enum Event {
    Notification(Notification),
    Closed(u32),
}

#[derive(Debug, Clone)]
pub enum Output {
    Ready(mpsc::Sender<Input>),
    /// All notification signals that arrived in one short window, applied in one update.
    Events(Vec<Event>),
}

type WorkerResult = Result<(), String>;

/// Coalescing window for `Notify`/`NotificationClosed` signals. Close-then-add sequences land
/// in one batch, so the unread puck never passes through an empty-unread intermediate frame.
const BATCH_WINDOW: Duration = Duration::from_millis(16);

fn event_from_notify(msg: &Notify) -> Option<Event> {
    let args = msg.args().ok()?;
    Some(Event::Notification(Notification::new(
        args.app_name,
        args.id,
        args.app_icon,
        args.summary,
        args.body,
        args.actions,
        args.hints,
        args.expire_timeout,
    )))
}

fn event_from_closed(msg: &NotificationClosed) -> Option<Event> {
    let args = msg.args().ok()?;
    Some(Event::Closed(args.id))
}

fn applet_stream() -> Result<UnixStream, String> {
    let raw = std::env::var(APPLET_FD_ENV).map_err(|_| format!("{APPLET_FD_ENV} is not set"))?;
    let fd = raw
        .trim()
        .parse::<RawFd>()
        .map_err(|e| format!("invalid {APPLET_FD_ENV}: {e}"))?;
    let stream = unsafe { UnixStream::from_raw_fd(fd) };
    stream
        .set_nonblocking(true)
        .map_err(|e| format!("notifications socket: {e}"))?;
    Ok(stream)
}

async fn run_connection(
    out: &mut cosmic::iced::futures::channel::mpsc::Sender<Output>,
    rx: &mut mpsc::Receiver<Input>,
) -> WorkerResult {
    let stream = applet_stream()?;
    let conn = zbus::connection::Builder::unix_stream(stream)
        .p2p()
        .build()
        .await
        .map_err(|e| e.to_string())?;
    let applet = AppletProxy::new(&conn).await.map_err(|e| e.to_string())?;
    let session = zbus::Connection::session()
        .await
        .map_err(|e| e.to_string())?;
    let desktop = FreedesktopProxy::new(&session)
        .await
        .map_err(|e| e.to_string())?;
    let mut notify_stream = applet.receive_notify().await.map_err(|e| e.to_string())?;
    let mut closed_stream = desktop
        .receive_notification_closed()
        .await
        .map_err(|e| e.to_string())?;

    let mut pending: Vec<Event> = Vec::new();
    let mut deadline: Option<tokio::time::Instant> = None;
    loop {
        if pending.is_empty() {
            tokio::select! {
                signal = notify_stream.next() => {
                    let Some(msg) = signal else { return Ok(()); };
                    if let Some(event) = event_from_notify(&msg) {
                        pending.push(event);
                        deadline = Some(tokio::time::Instant::now() + BATCH_WINDOW);
                    }
                }
                signal = closed_stream.next() => {
                    let Some(msg) = signal else { return Ok(()); };
                    if let Some(event) = event_from_closed(&msg) {
                        pending.push(event);
                        deadline = Some(tokio::time::Instant::now() + BATCH_WINDOW);
                    }
                }
                command = rx.recv() => {
                    let Some(command) = command else { return Ok(()); };
                    match command {
                        Input::Dismiss(id) => {
                            if let Err(err) = desktop.close_notification(id).await {
                                tracing::warn!("Failed to close notification {id}: {err}");
                            }
                        }
                        Input::Activate { id, action } => {
                            if let Err(err) = applet.invoke_action(id, action).await {
                                tracing::warn!("Failed to invoke notification action {id}: {err}");
                            }
                        }
                    }
                }
            }
            continue;
        }
        let until = deadline.unwrap_or_else(tokio::time::Instant::now);
        tokio::select! {
            _ = tokio::time::sleep_until(until) => {
                let batch = std::mem::take(&mut pending);
                deadline = None;
                if out.send(Output::Events(batch)).await.is_err() {
                    return Ok(());
                }
            }
            signal = notify_stream.next() => {
                let Some(msg) = signal else { return Ok(()); };
                if let Some(event) = event_from_notify(&msg) { pending.push(event); }
            }
            signal = closed_stream.next() => {
                let Some(msg) = signal else { return Ok(()); };
                if let Some(event) = event_from_closed(&msg) { pending.push(event); }
            }
            command = rx.recv() => {
                let Some(command) = command else { return Ok(()); };
                match command {
                    Input::Dismiss(id) => {
                        if let Err(err) = desktop.close_notification(id).await {
                            tracing::warn!("Failed to close notification {id}: {err}");
                        }
                    }
                    Input::Activate { id, action } => {
                        if let Err(err) = applet.invoke_action(id, action).await {
                            tracing::warn!("Failed to invoke notification action {id}: {err}");
                        }
                    }
                }
            }
        }
    }
}

pub fn subscription() -> Subscription<Output> {
    struct NotificationsSubscription;
    Subscription::run_with(
        std::any::TypeId::of::<NotificationsSubscription>(),
        |_| {
            stream::channel(
                64,
                |mut out: cosmic::iced::futures::channel::mpsc::Sender<Output>| async move {
                    let (tx, mut rx) = mpsc::channel(32);
                    if out.send(Output::Ready(tx)).await.is_err() {
                        return;
                    }
                    if let Err(err) = run_connection(&mut out, &mut rx).await {
                        tracing::warn!("Notifications connection ended: {err}");
                    }
                    // The panel supplies a fresh fd only on applet restart; never
                    // wrap the consumed COSMIC_NOTIFICATIONS fd number again.
                    while rx.recv().await.is_some() {}
                },
            )
        },
    )
}

#[proxy(
    default_service = "com.system76.NotificationsApplet",
    interface = "com.system76.NotificationsApplet",
    default_path = "/com/system76/NotificationsApplet"
)]
trait Applet {
    #[zbus(signal)]
    fn notify(
        &self,
        app_name: &str,
        id: u32,
        app_icon: &str,
        summary: &str,
        body: &str,
        actions: Vec<&str>,
        hints: HashMap<&str, zbus::Variant<'_>>,
        expire_timeout: i32,
    ) -> zbus::Result<()>;

    fn invoke_action(&self, id: u32, action: String) -> zbus::Result<()>;
}

#[proxy(
    interface = "org.freedesktop.Notifications",
    default_service = "org.freedesktop.Notifications",
    default_path = "/org/freedesktop/Notifications"
)]
trait Freedesktop {
    fn close_notification(&self, id: u32) -> zbus::Result<()>;

    #[zbus(signal)]
    fn notification_closed(&self, id: u32, reason: u32) -> zbus::Result<()>;
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(id: u32, summary: &str) -> Notification {
        Notification {
            id,
            app_name: "App".into(),
            app_icon: String::new(),
            summary: summary.into(),
            body: String::new(),
            actions: Vec::new(),
            time: SystemTime::now(),
            read: false,
        }
    }

    #[test]
    fn upsert_replaces_same_id_and_removes_closed() {
        let mut list = vec![sample(1, "one"), sample(2, "two")];
        upsert(&mut list, sample(2, "two updated"));
        assert_eq!(list.iter().map(|n| n.summary.as_str()).collect::<Vec<_>>(), ["one", "two updated"]);
        upsert(&mut list, sample(3, "three"));
        assert_eq!(list.len(), 3);
        remove(&mut list, 1);
        assert_eq!(list.iter().map(|n| n.id).collect::<Vec<_>>(), [2, 3]);
    }

    #[test]
    fn preferred_action_uses_default_else_first() {
        let mut n = sample(1, "one");
        assert_eq!(n.preferred_action(), None);
        n.actions = vec![("view".into(), "View".into()), ("default".into(), "Open".into())];
        assert_eq!(n.preferred_action(), Some("default"));
        n.actions = vec![("view".into(), "View".into()), ("dismiss".into(), "Dismiss".into())];
        assert_eq!(n.preferred_action(), Some("view"));
    }
}

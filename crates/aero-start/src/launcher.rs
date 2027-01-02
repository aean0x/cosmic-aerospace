// SPDX-License-Identifier: GPL-3.0-only
use std::any::TypeId;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use cosmic::iced::futures::{SinkExt, StreamExt};
use futures::FutureExt;
use cosmic::iced::{Subscription, stream};
use cosmic::widget::icon;
use pop_launcher::{IconSource, Request, Response, SearchResult};
use pop_launcher_service::{Args, IpcClient};
use tokio::sync::{mpsc, oneshot};

const SEARCH_DEBOUNCE_MS: u64 = 25;
#[derive(Debug, Clone)]
pub enum LauncherRequest { Warmup, Search { seq: u64, query: String }, Activate(u32), Context(u32), ActivateContext(u32, u32), Complete(u32), Interrupt, ServiceIsClosed }
#[derive(Debug, Clone)]
pub enum LauncherEvent {
    Started(mpsc::UnboundedSender<LauncherRequest>),
    SearchResults { seq: u64, results: Vec<SearchResult>, icons: Vec<Option<icon::Handle>>, category_icons: Vec<Option<icon::Handle>> },
    Response(Response), Unavailable, ServiceIsClosed,
}
struct LauncherSubId;
type Client = Option<(IpcClient, oneshot::Sender<()>)>;

/// Binds each pop-launcher `Response::Update` to the search sequence that was
/// dispatched for it. pop-launcher updates carry no query id, so one dispatch
/// is bound at a time and unbound or duplicate updates are dropped.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum BindingState { #[default] Idle, Bound(u64), Delivered(u64) }

#[derive(Debug, Default)]
struct ResultBinding { state: BindingState }

impl ResultBinding {
    fn bind(&mut self, seq: u64) -> bool {
        if self.state == BindingState::Idle { self.state = BindingState::Bound(seq); true } else { false }
    }
    fn claim_update(&mut self) -> Option<u64> {
        match self.state {
            BindingState::Bound(seq) => { self.state = BindingState::Delivered(seq); Some(seq) }
            _ => None,
        }
    }
    fn release(&mut self, seq: u64) -> bool {
        if self.state == BindingState::Delivered(seq) { self.state = BindingState::Idle; true } else { false }
    }
    fn cancel(&mut self) { self.state = BindingState::Idle; }
    fn is_idle(&self) -> bool { self.state == BindingState::Idle }
}

pub fn subscription() -> Subscription<LauncherEvent> {
    Subscription::run_with(TypeId::of::<LauncherSubId>(), |_| {
        stream::channel(32, |mut out: cosmic::iced::futures::channel::mpsc::Sender<LauncherEvent>| async move {
            let ((rtx, mut rrx), (etx, mut erx)) = (mpsc::unbounded_channel(), mpsc::channel(32));
            tokio::spawn(async move {
                let _ = etx.send(LauncherEvent::Started(rtx)).await;
                let (mut client, mut pend): (Client, Option<LauncherRequest>) = (None, None);
                let binding = Arc::new(Mutex::new(ResultBinding::default()));
                let (done_tx, mut done_rx) = mpsc::unbounded_channel::<()>();
                let mut pending_search: Option<(u64, String)> = None;
                loop {
                    if let Some((seq, query)) = pending_search.take() {
                        let busy = !binding.lock().unwrap().is_idle();
                        if busy {
                            pending_search = Some((seq, query));
                        } else if ensure_spawned(&etx, &mut client, &binding, &done_tx).await {
                            let bound = client.is_some() && binding.lock().unwrap().bind(seq);
                            if bound && let Some((ipc, _)) = client.as_mut() && let Err(why) = ipc.send(Request::Search(query)).await {
                                tracing::warn!(?why, "pop-launcher search send failed; tearing down client");
                                teardown(&mut client);
                                binding.lock().unwrap().cancel();
                            }
                        }
                    }
                    let req = match pend.take() { Some(r) => r, None => tokio::select! {
                        r = rrx.recv() => match r { Some(r) => r, None => break },
                        _ = done_rx.recv() => continue,
                    }};
                    let req = if let LauncherRequest::Search { mut seq, mut query } = req {
                        let (mut ov, dl) = (None, tokio::time::Instant::now() + Duration::from_millis(SEARCH_DEBOUNCE_MS));
                        loop {
                            match tokio::time::timeout_at(dl, rrx.recv()).await {
                                Ok(Some(LauncherRequest::Search { seq: s, query: q })) => { seq = s; query = q; }
                                Ok(Some(r @ LauncherRequest::Interrupt)) => { ov = Some(r); break; }
                                Ok(Some(o)) => { pend = Some(o); break; }
                                Ok(None) => return, Err(_) => break,
                            }
                        }
                        ov.unwrap_or(LauncherRequest::Search { seq, query })
                    } else { req };
                    match req {
                        LauncherRequest::Warmup => { ensure_spawned(&etx, &mut client, &binding, &done_tx).await; }
                        LauncherRequest::ServiceIsClosed => { teardown(&mut client); binding.lock().unwrap().cancel(); pending_search = None; }
                        LauncherRequest::Interrupt => {
                            pending_search = None;
                            if let Some((ipc, _)) = client.as_mut() && let Err(why) = ipc.send(Request::Interrupt).await {
                                tracing::warn!(?why, "pop-launcher interrupt failed; tearing down client");
                                teardown(&mut client);
                                binding.lock().unwrap().cancel();
                            }
                        }
                        LauncherRequest::Search { seq, query } => {
                            pending_search = Some((seq, query));
                            let busy = !binding.lock().unwrap().is_idle();
                            if busy && let Some((ipc, _)) = client.as_mut() { let _ = ipc.send(Request::Interrupt).await; }
                            continue;
                        }
                        o => {
                            let ir = match o {
                                LauncherRequest::Activate(id) => Request::Activate(id), LauncherRequest::Context(id) => Request::Context(id),
                                LauncherRequest::ActivateContext(id, context) => Request::ActivateContext { id, context },
                                LauncherRequest::Complete(id) => Request::Complete(id), _ => unreachable!(),
                            };
                            if ensure_spawned(&etx, &mut client, &binding, &done_tx).await && let Some((ipc, _)) = client.as_mut() && let Err(why) = ipc.send(ir).await {
                                tracing::warn!(?why, "pop-launcher send failed; tearing down client");
                                teardown(&mut client);
                                binding.lock().unwrap().cancel();
                            }
                        }
                    }
                }
                teardown(&mut client);
            });
            while let Some(ev) = erx.recv().await { if out.send(ev).await.is_err() { break; } }
        })
    })
}

fn teardown(c: &mut Client) { if let Some((mut ipc, kill)) = c.take() { let _ = kill.send(()); let _ = ipc.child.start_kill(); } }

async fn ensure_spawned(etx: &mpsc::Sender<LauncherEvent>, c: &mut Client, binding: &Arc<Mutex<ResultBinding>>, done_tx: &mpsc::UnboundedSender<()>) -> bool {
    if c.is_some() { return true; }
    match IpcClient::new_with_args(Args { max_files: 20, max_open: 20, max_search: 25 }) {
        Ok((nc, resps)) => {
            let (tx, binding, done, (ktx, krx)) = (etx.clone(), Arc::clone(binding), done_tx.clone(), oneshot::channel::<()>());
            tokio::spawn(async move {
                let l = Box::pin(async move {
                    let mut resps = std::pin::pin!(resps);
                    'responses: while let Some(r) = resps.next().await {
                        match r {
                            Response::Update(mut list) => {
                                let seq = binding.lock().unwrap().claim_update();
                                if let Some(seq) = seq {
                                    let res = tokio::task::spawn_blocking(move || {
                                        list.sort_by_key(|a| a.window.is_none());
                                        let icons = list.iter().map(|i| i.icon.as_ref().map(|s| resolve_icon(s, 32))).collect();
                                        let cats = list.iter().map(|i| i.category_icon.as_ref().map(|s| resolve_icon(s, 14))).collect();
                                        (list, icons, cats)
                                    }).await;
                                    if let Ok((results, icons, category_icons)) = res && tx.send(LauncherEvent::SearchResults { seq, results, icons, category_icons }).await.is_err() { break 'responses; }
                                    // Drop duplicate updates already buffered for this dispatch before releasing the binding.
                                    let mut forward_failed = false;
                                    loop {
                                        match resps.next().now_or_never() {
                                            Some(Some(Response::Update(_))) => continue,
                                            Some(Some(o)) => if tx.send(LauncherEvent::Response(o)).await.is_err() { forward_failed = true; break; },
                                            Some(None) | None => break,
                                        }
                                    }
                                    binding.lock().unwrap().release(seq);
                                    if forward_failed { break 'responses; }
                                }
                                let _ = done.send(());
                            }
                            o => if tx.send(LauncherEvent::Response(o)).await.is_err() { break; }
                        }
                    }
                    binding.lock().unwrap().cancel();
                    let _ = done.send(());
                    let _ = tx.send(LauncherEvent::ServiceIsClosed).await;
                });
                futures::future::select(l, Box::pin(async move { let _ = krx.await; })).await;
            });
            *c = Some((nc, ktx)); true
        }
        Err(why) => { tracing::warn!(%why, "pop-launcher unavailable; falling back to local search"); let _ = etx.send(LauncherEvent::Unavailable).await; false }
    }
}

pub fn resolve_icon(src: &IconSource, sz: u16) -> icon::Handle {
    let icons = aero_common::icons::icon_handle;
    match src {
        IconSource::Name(n) if n.contains('/') => { let p = Path::new(&**n); if p.exists() { icon::from_path(p.to_path_buf()) } else { icons("application-default", sz, &["application-x-executable"]) } }
        IconSource::Name(n) => icons(n, sz, &["application-default", "application-x-executable"]),
        IconSource::Mime(m) => { let g = m.split('/').next().map_or_else(|| "application-x-executable".into(), |p| format!("{p}-x-generic")); icons(&m.as_ref().replace('/', "-"), sz, &[g.as_str(), "application-default", "application-x-executable"]) }
    }
}

#[cfg(test)]
mod result_binding_tests {
    use super::*;

    #[test]
    fn drops_unbound_and_duplicate_updates() {
        let mut b = ResultBinding::default();
        assert_eq!(b.claim_update(), None);
        assert!(b.bind(7));
        assert!(!b.bind(8));
        assert_eq!(b.claim_update(), Some(7));
        assert_eq!(b.claim_update(), None);
        assert!(!b.release(8));
        assert!(b.release(7));
        assert_eq!(b.claim_update(), None);
    }

    #[test]
    fn delivered_search_blocks_rebind_until_release() {
        let mut b = ResultBinding::default();
        assert!(b.bind(1));
        assert_eq!(b.claim_update(), Some(1));
        assert!(!b.bind(2));
        assert!(b.release(1));
        assert!(b.is_idle());
        assert!(b.bind(2));
    }

    #[test]
    fn cancel_releases_an_interrupted_dispatch() {
        let mut b = ResultBinding::default();
        assert!(b.bind(3));
        assert!(!b.is_idle());
        b.cancel();
        assert!(b.is_idle());
        assert_eq!(b.claim_update(), None);
        assert!(b.bind(4));
    }
}

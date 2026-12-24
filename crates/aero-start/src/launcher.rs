// SPDX-License-Identifier: GPL-3.0-only
use std::any::TypeId;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;
use cosmic::iced::futures::{SinkExt, StreamExt};
use cosmic::iced::{Subscription, stream};
use cosmic::widget::icon::{self, IconFallback};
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

pub fn subscription() -> Subscription<LauncherEvent> {
    Subscription::run_with(TypeId::of::<LauncherSubId>(), |_| {
        stream::channel(32, |mut out: cosmic::iced::futures::channel::mpsc::Sender<LauncherEvent>| async move {
            let ((rtx, mut rrx), (etx, mut erx)) = (mpsc::unbounded_channel(), mpsc::channel(32));
            tokio::spawn(async move {
                let _ = etx.send(LauncherEvent::Started(rtx)).await;
                let (mut client, mut pend, latest): (Client, Option<LauncherRequest>, _) = (None, None, Arc::new(AtomicU64::new(0)));
                loop {
                    let req = match pend.take() { Some(r) => r, None => match rrx.recv().await { Some(r) => r, None => break } };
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
                        LauncherRequest::Warmup => { ensure_spawned(&etx, &mut client, &latest).await; }
                        LauncherRequest::ServiceIsClosed => teardown(&mut client),
                        LauncherRequest::Interrupt => {
                            latest.fetch_add(1, Ordering::SeqCst);
                            if let Some((ipc, _)) = client.as_mut() && let Err(why) = ipc.send(Request::Interrupt).await { tracing::warn!(?why, "pop-launcher interrupt failed; tearing down client"); teardown(&mut client); }
                        }
                        o => {
                            let ir = match o {
                                LauncherRequest::Search { seq, query } => { latest.store(seq, Ordering::SeqCst); Request::Search(query) }
                                LauncherRequest::Activate(id) => Request::Activate(id), LauncherRequest::Context(id) => Request::Context(id),
                                LauncherRequest::ActivateContext(id, context) => Request::ActivateContext { id, context },
                                LauncherRequest::Complete(id) => Request::Complete(id), _ => unreachable!(),
                            };
                            if ensure_spawned(&etx, &mut client, &latest).await && let Some((ipc, _)) = client.as_mut() && let Err(why) = ipc.send(ir).await { tracing::warn!(?why, "pop-launcher send failed; tearing down client"); teardown(&mut client); }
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

async fn ensure_spawned(etx: &mpsc::Sender<LauncherEvent>, c: &mut Client, latest: &Arc<AtomicU64>) -> bool {
    if c.is_some() { return true; }
    match IpcClient::new_with_args(Args { max_files: 20, max_open: 20, max_search: 25 }) {
        Ok((nc, resps)) => {
            let (tx, sr, (ktx, krx)) = (etx.clone(), Arc::clone(latest), oneshot::channel::<()>());
            tokio::spawn(async move {
                let l = Box::pin(async move {
                    let mut resps = std::pin::pin!(resps);
                    while let Some(r) = resps.next().await {
                        match r {
                            Response::Update(mut list) => {
                                let seq = sr.load(Ordering::SeqCst);
                                let res = tokio::task::spawn_blocking(move || {
                                    list.sort_by_key(|a| a.window.is_none());
                                    let icons = list.iter().map(|i| i.icon.as_ref().map(|s| resolve_icon(s, 32))).collect();
                                    let cats = list.iter().map(|i| i.category_icon.as_ref().map(|s| resolve_icon(s, 14))).collect();
                                    (list, icons, cats)
                                }).await;
                                if let Ok((results, icons, category_icons)) = res && sr.load(Ordering::SeqCst) == seq && tx.send(LauncherEvent::SearchResults { seq, results, icons, category_icons }).await.is_err() { break; }
                            }
                            o => if tx.send(LauncherEvent::Response(o)).await.is_err() { break; }
                        }
                    }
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
    let mk = |n: String, fb: &[&str]| icon::from_name(n).prefer_svg(true).size(sz).fallback(Some(IconFallback::Names(fb.iter().map(|s| (*s).to_string().into()).collect()))).handle();
    match src {
        IconSource::Name(n) if n.contains('/') => { let p = Path::new(&**n); if p.exists() { icon::from_path(p.to_path_buf()) } else { mk("application-default".into(), &["application-x-executable"]) } }
        IconSource::Name(n) => mk((&**n).into(), &["application-default", "application-x-executable"]),
        IconSource::Mime(m) => { let g = m.split('/').next().map_or_else(|| "application-x-executable".into(), |p| format!("{p}-x-generic")); mk(m.as_ref().replace('/', "-"), &[g.as_str(), "application-default", "application-x-executable"]) }
    }
}

// SPDX-License-Identifier: GPL-3.0-only

use std::any::TypeId;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use cosmic::iced::futures::{SinkExt, StreamExt};
use cosmic::iced::{Subscription, stream};
use cosmic::widget::icon::{self, IconFallback};
use pop_launcher::{IconSource, Response, SearchResult};
use pop_launcher_service::{Args, IpcClient};
use tokio::sync::{mpsc, oneshot};

/// Brief debounce window for rapid typing so burst keystrokes coalesce into a single
/// `pop-launcher` query without adding perceptible latency.
const SEARCH_DEBOUNCE_MS: u64 = 25;

#[derive(Debug, Clone)]
pub enum LauncherRequest {
    /// Pre-spawns `pop-launcher` asynchronously so the first keystroke never stalls.
    Warmup,
    Search {
        seq: u64,
        query: String,
    },
    Activate(u32),
    Context(u32),
    ActivateContext(u32, u32),
    Complete(u32),
    Interrupt,
    ServiceIsClosed,
}

#[derive(Debug, Clone)]
pub enum LauncherEvent {
    Started(mpsc::UnboundedSender<LauncherRequest>),
    /// Pre-sorted search results with icons already resolved off the UI thread.
    SearchResults {
        seq: u64,
        results: Vec<SearchResult>,
        icons: Vec<Option<icon::Handle>>,
        category_icons: Vec<Option<icon::Handle>>,
    },
    Response(pop_launcher::Response),
    Unavailable,
    ServiceIsClosed,
}

struct LauncherSubId;

/// Out-of-process `pop-launcher` subscription using `pop_launcher_service::IpcClient`.
///
/// Design invariants:
/// - **Pre-warmed async spawn:** `LauncherRequest::Warmup` boots `pop-launcher` in the
///   background at startup so typing the first character never stalls the UI thread.
/// - **Non-blocking UI thread:** Uses `mpsc::unbounded_channel` and resolves all
///   `pop_launcher::IconSource` handles on a blocking worker thread before delivering
///   `LauncherEvent::SearchResults` to the UI.
/// - **Debounced & coalesced queries:** Rapid keystrokes wait `SEARCH_DEBOUNCE_MS` and
///   drain superseded `Search` requests so only the latest query hits stdin, tagged with
///   a monotonic `seq` so stale responses are dropped.
/// - **Graceful degradation:** Emits `LauncherEvent::Unavailable` if `pop-launcher` fails to spawn.
pub fn subscription() -> Subscription<LauncherEvent> {
    Subscription::run_with(TypeId::of::<LauncherSubId>(), |_| {
        stream::channel(
            32,
            |mut output: cosmic::iced::futures::channel::mpsc::Sender<LauncherEvent>| async move {
                let (requests_tx, mut requests_rx) = mpsc::unbounded_channel::<LauncherRequest>();
                let (events_tx, mut events_rx) = mpsc::channel::<LauncherEvent>(32);

                tokio::spawn(async move {
                    let _ = events_tx.send(LauncherEvent::Started(requests_tx)).await;
                    let mut client: Option<(IpcClient, oneshot::Sender<()>)> = None;
                    let mut pending_next: Option<LauncherRequest> = None;
                    let latest_seq = Arc::new(AtomicU64::new(0));

                    loop {
                        let req = match pending_next.take() {
                            Some(r) => r,
                            None => match requests_rx.recv().await {
                                Some(r) => r,
                                None => break,
                            },
                        };

                        // Debounce and coalesce burst Search requests so fast typing never builds
                        // a stdin backlog or triggers overlapping plugin scans.
                        let req = if let LauncherRequest::Search {
                            mut seq,
                            query: mut latest_q,
                        } = req
                        {
                            let mut override_req = None;
                            let deadline = tokio::time::Instant::now()
                                + Duration::from_millis(SEARCH_DEBOUNCE_MS);
                            loop {
                                match tokio::time::timeout_at(deadline, requests_rx.recv()).await {
                                    Ok(Some(LauncherRequest::Search { seq: s, query: newer })) => {
                                        seq = s;
                                        latest_q = newer;
                                    }
                                    Ok(Some(
                                        next @ LauncherRequest::Interrupt,
                                    )) => {
                                        override_req = Some(next);
                                        break;
                                    }
                                    Ok(Some(other)) => {
                                        pending_next = Some(other);
                                        break;
                                    }
                                    Ok(None) => return,
                                    Err(_) => break,
                                }
                            }
                            override_req.unwrap_or(LauncherRequest::Search {
                                seq,
                                query: latest_q,
                            })
                        } else {
                            req
                        };

                        match req {
                            LauncherRequest::Warmup => {
                                ensure_spawned(&events_tx, &mut client, &latest_seq).await;
                            }
                            LauncherRequest::ServiceIsClosed => {
                                teardown_client(&mut client);
                            }
                            LauncherRequest::Interrupt => {
                                latest_seq.fetch_add(1, Ordering::SeqCst);
                                if let Some((ipc, _)) = client.as_mut()
                                    && let Err(why) = ipc.send(pop_launcher::Request::Interrupt).await
                                {
                                    tracing::warn!(?why, "pop-launcher Interrupt send failed");
                                    teardown_client(&mut client);
                                }
                            }
                            LauncherRequest::Search { seq, query } => {
                                latest_seq.store(seq, Ordering::SeqCst);
                                send_or_spawn(
                                    &events_tx,
                                    &mut client,
                                    &latest_seq,
                                    pop_launcher::Request::Search(query),
                                )
                                .await;
                            }
                            LauncherRequest::Activate(id) => {
                                send_or_spawn(
                                    &events_tx,
                                    &mut client,
                                    &latest_seq,
                                    pop_launcher::Request::Activate(id),
                                )
                                .await;
                            }
                            LauncherRequest::Context(id) => {
                                send_or_spawn(
                                    &events_tx,
                                    &mut client,
                                    &latest_seq,
                                    pop_launcher::Request::Context(id),
                                )
                                .await;
                            }
                            LauncherRequest::ActivateContext(id, context) => {
                                send_or_spawn(
                                    &events_tx,
                                    &mut client,
                                    &latest_seq,
                                    pop_launcher::Request::ActivateContext { id, context },
                                )
                                .await;
                            }
                            LauncherRequest::Complete(id) => {
                                send_or_spawn(
                                    &events_tx,
                                    &mut client,
                                    &latest_seq,
                                    pop_launcher::Request::Complete(id),
                                )
                                .await;
                            }
                        }
                    }

                    teardown_client(&mut client);
                });

                while let Some(ev) = events_rx.recv().await {
                    if output.send(ev).await.is_err() {
                        break;
                    }
                }
            },
        )
    })
}

fn teardown_client(client: &mut Option<(IpcClient, oneshot::Sender<()>)>) {
    if let Some((mut ipc, kill_tx)) = client.take() {
        let _ = kill_tx.send(());
        let _ = ipc.child.start_kill();
    }
}

async fn ensure_spawned(
    events_tx: &mpsc::Sender<LauncherEvent>,
    client: &mut Option<(IpcClient, oneshot::Sender<()>)>,
    latest_seq: &Arc<AtomicU64>,
) -> bool {
    if client.is_some() {
        return true;
    }
    match IpcClient::new_with_args(Args {
        max_files: 20,
        max_open: 20,
        max_search: 25,
    }) {
        Ok((new_client, responses)) => {
            let tx = events_tx.clone();
            let seq_ref = Arc::clone(latest_seq);
            let (kill_tx, kill_rx) = oneshot::channel::<()>();
            tokio::spawn(async move {
                let listener = Box::pin(async move {
                    let mut responses = std::pin::pin!(responses);
                    while let Some(response) = responses.next().await {
                        match response {
                            Response::Update(mut list) => {
                                let seq = seq_ref.load(Ordering::SeqCst);
                                // Sort and resolve all icons off the UI thread so SearchResults
                                // swaps in O(1) with zero filesystem I/O on the main thread.
                                let resolved = tokio::task::spawn_blocking(move || {
                                    list.sort_by(|a, b| {
                                        i32::from(a.window.is_none())
                                            .cmp(&i32::from(b.window.is_none()))
                                    });
                                    let icons: Vec<Option<icon::Handle>> = list
                                        .iter()
                                        .map(|item| {
                                            item.icon.as_ref().map(|src| resolve_icon(src, 32))
                                        })
                                        .collect();
                                    let category_icons: Vec<Option<icon::Handle>> = list
                                        .iter()
                                        .map(|item| {
                                            item.category_icon
                                                .as_ref()
                                                .map(|src| resolve_icon(src, 14))
                                        })
                                        .collect();
                                    (list, icons, category_icons)
                                })
                                .await;
                                if let Ok((results, icons, category_icons)) = resolved {
                                    // Drop if a newer search already superseded this one while
                                    // icons were resolving.
                                    if seq_ref.load(Ordering::SeqCst) != seq {
                                        continue;
                                    }
                                    if tx
                                        .send(LauncherEvent::SearchResults {
                                            seq,
                                            results,
                                            icons,
                                            category_icons,
                                        })
                                        .await
                                        .is_err()
                                    {
                                        break;
                                    }
                                }
                            }
                            other => {
                                if tx.send(LauncherEvent::Response(other)).await.is_err() {
                                    break;
                                }
                            }
                        }
                    }
                    let _ = tx.send(LauncherEvent::ServiceIsClosed).await;
                });
                let killswitch = Box::pin(async move {
                    let _ = kill_rx.await;
                });
                futures::future::select(listener, killswitch).await;
            });
            *client = Some((new_client, kill_tx));
            true
        }
        Err(why) => {
            tracing::warn!(%why, "pop-launcher binary unavailable; falling back to local catalog search");
            let _ = events_tx.send(LauncherEvent::Unavailable).await;
            false
        }
    }
}

async fn send_or_spawn(
    events_tx: &mpsc::Sender<LauncherEvent>,
    client: &mut Option<(IpcClient, oneshot::Sender<()>)>,
    latest_seq: &Arc<AtomicU64>,
    request: pop_launcher::Request,
) {
    if !ensure_spawned(events_tx, client, latest_seq).await {
        return;
    }

    if let Some((ipc, _)) = client.as_mut()
        && let Err(why) = ipc.send(request).await
    {
        tracing::warn!(%why, "pop-launcher IPC write failed; resetting child");
        teardown_client(client);
    }
}

/// Resolves a `pop_launcher::IconSource` into a `cosmic::widget::icon::Handle`,
/// mirroring `cosmic-launcher/src/app.rs:651-688`.
pub fn resolve_icon(source: &IconSource, size: u16) -> icon::Handle {
    match source {
        IconSource::Name(name) if name.contains('/') => {
            let path = Path::new(&**name);
            if path.exists() {
                icon::from_path(path.to_path_buf())
            } else {
                icon::from_name("application-default")
                    .prefer_svg(true)
                    .size(size)
                    .fallback(Some(IconFallback::Names(vec![
                        "application-x-executable".into(),
                    ])))
                    .handle()
            }
        }
        IconSource::Name(name) => icon::from_name(&**name)
            .prefer_svg(true)
            .size(size)
            .fallback(Some(IconFallback::Names(vec![
                "application-default".into(),
                "application-x-executable".into(),
            ])))
            .handle(),
        IconSource::Mime(mime) => {
            let generic = mime
                .split('/')
                .next()
                .map(|prefix| format!("{prefix}-x-generic"))
                .unwrap_or_else(|| "application-x-executable".to_string());
            icon::from_name(mime.as_ref().replace('/', "-"))
                .prefer_svg(true)
                .size(size)
                .fallback(Some(IconFallback::Names(vec![
                    generic.into(),
                    "application-default".into(),
                    "application-x-executable".into(),
                ])))
                .handle()
        }
    }
}

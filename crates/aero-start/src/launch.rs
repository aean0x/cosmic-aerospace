// SPDX-License-Identifier: GPL-3.0-only

use std::process::{Command, Stdio};
use std::sync::Arc;

use cosmic::desktop::{DesktopEntryData, fde};
use cosmic_launch::gpu;
use pop_launcher::GpuPreference;

#[derive(Clone, Default)]
pub struct LaunchEnv {
    pub session_bus: Option<zbus::Connection>,
    pub gpus: Option<Arc<[gpu::Descriptor]>>,
}

impl std::fmt::Debug for LaunchEnv {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LaunchEnv")
            .field("has_session_bus", &self.session_bus.is_some())
            .field("gpu_count", &self.gpus.as_ref().map(|g| g.len()).unwrap_or(0))
            .finish()
    }
}

#[derive(Debug, Clone)]
pub struct LaunchRequest {
    pub entry: Arc<DesktopEntryData>,
    pub action_name: Option<String>,
    pub gpu_preference: GpuPreference,
}

/// Initializes session D-Bus and caches dual-GPU descriptors asynchronously (never `block_on` in `init`).
pub async fn init_launch_env() -> LaunchEnv {
    let (session, system) =
        futures::future::join(zbus::Connection::session(), zbus::Connection::system()).await;
    let gpus = match system {
        Ok(conn) => gpu::enumerate(&conn)
            .await
            .map(|iter| Arc::from(iter.collect::<Vec<_>>())),
        Err(_) => None,
    };
    LaunchEnv {
        session_bus: session.ok(),
        gpus,
    }
}

/// Maps `pop_launcher::GpuPreference` onto `cosmic_launch::gpu::Preference`.
pub fn select_gpu_preference(
    gpus: &[gpu::Descriptor],
    pref: GpuPreference,
) -> Option<gpu::Preference> {
    match pref {
        GpuPreference::Default => gpu::Preference::Default.select(gpus),
        GpuPreference::NonDefault => gpu::Preference::NonDefault.select(gpus),
        GpuPreference::SpecificIdx(id) => ((id as usize) < gpus.len()).then_some(id as usize),
    }
    .map(gpu::Preference::Id)
}

/// Builds `"Launch using <GPU>"` menu labels when multiple GPUs are present.
pub fn gpu_context_labels(gpus: &[gpu::Descriptor], prefers_dgpu: bool) -> Vec<(usize, String)> {
    if gpus.len() < 2 {
        return Vec::new();
    }
    let pref = if prefers_dgpu {
        gpu::Preference::NonDefault
    } else {
        gpu::Preference::Default
    };
    let default_idx = pref.preferred(gpus);
    gpus.iter()
        .enumerate()
        .map(|(idx, g)| {
            let suffix = if Some(idx) == default_idx {
                " (default)"
            } else {
                ""
            };
            (idx, format!("Launch using {}{suffix}", g.name))
        })
        .collect()
}

/// Resolves an action string so both browse-mode localized action names (`DesktopAction.name`)
/// and `pop-launcher` action keys (e.g. `"new-window"`) match `DesktopEntryData::exec(action)`.
pub fn resolve_action_name(
    entry: &DesktopEntryData,
    raw_action: Option<&str>,
    locales: &[String],
) -> Option<String> {
    let raw = raw_action?;
    if entry.desktop_actions.iter().any(|a| a.name == raw) {
        return Some(raw.to_string());
    }
    if let Some(path) = &entry.path
        && let Ok(de) = fde::DesktopEntry::from_path(path.clone(), Some(locales))
        && let Some(localized) = de.action_entry_localized(raw, "Name", locales)
    {
        return Some(localized.into_owned());
    }
    Some(raw.to_string())
}

pub fn spawn_desktop_entry(
    session_bus: Option<zbus::Connection>,
    gpus: Option<Arc<[gpu::Descriptor]>>,
    req: LaunchRequest,
    token: Option<String>,
    locales: Arc<[String]>,
) {
    tokio::spawn(async move {
        let conn = match session_bus {
            Some(c) => c,
            None => match zbus::Connection::session().await {
                Ok(c) => c,
                Err(err) => {
                    tracing::error!(?err, "Failed to connect to session D-Bus for cosmic_launch");
                    return;
                }
            },
        };

        let mut env_vars = Vec::new();
        if let Some(tok) = token {
            env_vars.push(("XDG_ACTIVATION_TOKEN".to_string(), tok.clone()));
            env_vars.push(("DESKTOP_STARTUP_ID".to_string(), tok));
        }

        let gpu_slice = gpus.as_deref().unwrap_or_default();
        let gpu_id = select_gpu_preference(gpu_slice, req.gpu_preference);
        let resolved_action = resolve_action_name(&req.entry, req.action_name.as_deref(), &locales);

        if req.entry.exec.is_some()
            && let Err(why) = cosmic_launch::spawn(
                &conn,
                &*req.entry,
                resolved_action.as_deref(),
                gpu_slice,
                gpu_id,
                env_vars,
                &[] as &[String],
            )
            .await
        {
            tracing::error!(app_id = %req.entry.id, ?why, "Failed to spawn application from aero-start");
        }
    });
}

pub fn xdg_open(target: String) {
    spawn_detached("xdg-open", &[target.as_str()]);
}

pub fn spawn_detached(program: &str, args: &[&str]) {
    let _ = aero_common::process::spawn_and_reap(
        Command::new(program)
            .args(args)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null()),
    );
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::*;

    fn sample_gpus() -> Vec<gpu::Descriptor> {
        vec![
            gpu::Descriptor {
                name: "Intel Iris Xe".to_string(),
                environment: HashMap::new(),
                default: true,
                discrete: false,
            },
            gpu::Descriptor {
                name: "NVIDIA RTX 4070".to_string(),
                environment: HashMap::from([(
                    "__NV_PRIME_RENDER_OFFLOAD".to_string(),
                    "1".to_string(),
                )]),
                default: false,
                discrete: true,
            },
        ]
    }

    #[test]
    fn select_gpu_preference_maps_default_non_default_and_specific_idx() {
        let gpus = sample_gpus();
        assert_eq!(select_gpu_preference(&gpus, GpuPreference::Default), None);
        assert_eq!(
            select_gpu_preference(&gpus, GpuPreference::NonDefault),
            Some(gpu::Preference::Id(1))
        );
        assert_eq!(
            select_gpu_preference(&gpus, GpuPreference::SpecificIdx(0)),
            Some(gpu::Preference::Id(0))
        );
        assert_eq!(
            select_gpu_preference(&gpus, GpuPreference::SpecificIdx(1)),
            Some(gpu::Preference::Id(1))
        );
        assert_eq!(
            select_gpu_preference(&gpus, GpuPreference::SpecificIdx(9)),
            None
        );
    }

    #[test]
    fn gpu_context_labels_marks_preferred_gpu_and_hides_single_gpu() {
        let gpus = sample_gpus();
        assert!(gpu_context_labels(&gpus[..1], false).is_empty());

        let labels_igpu = gpu_context_labels(&gpus, false);
        assert_eq!(
            labels_igpu,
            vec![
                (0, "Launch using Intel Iris Xe (default)".to_string()),
                (1, "Launch using NVIDIA RTX 4070".to_string()),
            ]
        );

        let labels_dgpu = gpu_context_labels(&gpus, true);
        assert_eq!(
            labels_dgpu,
            vec![
                (0, "Launch using Intel Iris Xe".to_string()),
                (1, "Launch using NVIDIA RTX 4070 (default)".to_string()),
            ]
        );
    }
}

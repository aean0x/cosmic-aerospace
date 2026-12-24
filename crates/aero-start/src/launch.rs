// SPDX-License-Identifier: GPL-3.0-only
use std::process::{Command, Stdio};
use std::sync::Arc;
use cosmic::desktop::{DesktopEntryData, fde};
use cosmic_launch::gpu;
use pop_launcher::GpuPreference;

#[derive(Clone, Default)] pub struct LaunchEnv { pub session_bus: Option<zbus::Connection>, pub gpus: Option<Arc<[gpu::Descriptor]>> }
impl std::fmt::Debug for LaunchEnv {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result { f.debug_struct("LaunchEnv").field("has_session_bus", &self.session_bus.is_some()).field("gpu_count", &self.gpus.as_ref().map_or(0, |g| g.len())).finish() }
}
#[derive(Debug, Clone)] pub struct LaunchRequest { pub entry: Arc<DesktopEntryData>, pub action_name: Option<String>, pub gpu_preference: GpuPreference }

pub async fn init_launch_env() -> LaunchEnv {
    let (sess, sys) = futures::future::join(zbus::Connection::session(), zbus::Connection::system()).await;
    let gpus = match sys { Ok(c) => gpu::enumerate(&c).await.map(|i| Arc::from(i.collect::<Vec<_>>())), Err(_) => None };
    LaunchEnv { session_bus: sess.ok(), gpus }
}
pub fn select_gpu_preference(gpus: &[gpu::Descriptor], pref: GpuPreference) -> Option<gpu::Preference> {
    match pref { GpuPreference::Default => gpu::Preference::Default.select(gpus), GpuPreference::NonDefault => gpu::Preference::NonDefault.select(gpus), GpuPreference::SpecificIdx(i) => ((i as usize) < gpus.len()).then_some(i as usize) }.map(gpu::Preference::Id)
}
pub fn gpu_context_labels(gpus: &[gpu::Descriptor], prefers_dgpu: bool) -> Vec<(usize, String)> {
    if gpus.len() < 2 { return Vec::new(); }
    let def = (if prefers_dgpu { gpu::Preference::NonDefault } else { gpu::Preference::Default }).preferred(gpus);
    gpus.iter().enumerate().map(|(i, g)| (i, format!("Launch using {}{}", g.name, if Some(i) == def { " (default)" } else { "" }))).collect()
}
pub fn resolve_action_name(entry: &DesktopEntryData, raw: Option<&str>, locales: &[String]) -> Option<String> {
    let raw = raw?;
    if entry.desktop_actions.iter().any(|a| a.name == raw) { return Some(raw.into()); }
    if let Some(p) = &entry.path && let Ok(de) = fde::DesktopEntry::from_path(p.clone(), Some(locales)) && let Some(l) = de.action_entry_localized(raw, "Name", locales) { return Some(l.into_owned()); }
    Some(raw.into())
}
pub fn spawn_desktop_entry(bus: Option<zbus::Connection>, gpus: Option<Arc<[gpu::Descriptor]>>, req: LaunchRequest, token: Option<String>, locales: Arc<[String]>) {
    tokio::spawn(async move {
        let conn = match bus { Some(c) => c, None => match zbus::Connection::session().await { Ok(c) => c, Err(e) => { tracing::error!(?e, "D-Bus session failed"); return; } } };
        let env = token.map(|t| vec![("XDG_ACTIVATION_TOKEN".into(), t.clone()), ("DESKTOP_STARTUP_ID".into(), t)]).unwrap_or_default();
        let (gs, act) = (gpus.as_deref().unwrap_or_default(), resolve_action_name(&req.entry, req.action_name.as_deref(), &locales));
        if req.entry.exec.is_some() && let Err(why) = cosmic_launch::spawn(&conn, &*req.entry, act.as_deref(), gs, select_gpu_preference(gs, req.gpu_preference), env, &[] as &[String]).await {
            tracing::error!(app_id = %req.entry.id, ?why, "spawn failed");
        }
    });
}
pub fn xdg_open(target: String) { spawn_detached("xdg-open", &[target.as_str()]); }
pub fn spawn_detached(program: &str, args: &[&str]) { let _ = aero_common::process::spawn_and_reap(Command::new(program).args(args).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null())); }
pub fn needs_shell(raw: &str) -> bool {
    raw.contains(['|', '&', ';', '>', '<', '$', '`', '*', '?', '~', '\n'])
        || raw.split_whitespace().next().is_some_and(|t| t.contains('=') && !t.starts_with('='))
}
pub fn parse_command_tokens(raw: &str) -> Option<(String, Vec<String>)> {
    let (mut out, mut cur, mut quote, mut esc) = (Vec::new(), String::new(), None::<char>, false);
    for ch in raw.trim().chars() {
        if esc { cur.push(ch); esc = false; continue; }
        if ch == '\\' && quote != Some('\'') { esc = true; continue; }
        if let Some(q) = quote { if ch == q { quote = None; } else { cur.push(ch); } continue; }
        if ch == '\'' || ch == '"' { quote = Some(ch); continue; }
        if ch.is_whitespace() { if !cur.is_empty() { out.push(std::mem::take(&mut cur)); } } else { cur.push(ch); }
    }
    if esc { cur.push('\\'); }
    if !cur.is_empty() { out.push(cur); }
    let mut it = out.into_iter();
    Some((it.next()?, it.collect()))
}
pub fn spawn_custom_command(raw: &str) {
    let cmd = raw.trim();
    if cmd.is_empty() { return; }
    if needs_shell(cmd) { spawn_detached("sh", &["-c", cmd]); return; }
    if let Some((prog, args)) = parse_command_tokens(cmd) {
        let refs: Vec<&str> = args.iter().map(String::as_str).collect();
        spawn_detached(&prog, &refs);
    }
}
#[cfg(test)]
mod tests {
    use std::collections::HashMap;
    use super::*;
    fn gpus() -> Vec<gpu::Descriptor> {
        vec![gpu::Descriptor { name: "Intel Iris Xe".into(), environment: HashMap::new(), default: true, discrete: false },
             gpu::Descriptor { name: "NVIDIA RTX 4070".into(), environment: HashMap::from([("__NV_PRIME_RENDER_OFFLOAD".into(), "1".into())]), default: false, discrete: true }]
    }
    #[test] fn select_gpu_preference_maps_default_non_default_and_specific_idx() {
        let g = gpus();
        for (p, w) in [(GpuPreference::Default, None), (GpuPreference::NonDefault, Some(gpu::Preference::Id(1))), (GpuPreference::SpecificIdx(0), Some(gpu::Preference::Id(0))), (GpuPreference::SpecificIdx(1), Some(gpu::Preference::Id(1))), (GpuPreference::SpecificIdx(9), None)] {
            assert_eq!(select_gpu_preference(&g, p), w);
        }
    }
    #[test] fn gpu_context_labels_marks_preferred_gpu_and_hides_single_gpu() {
        let g = gpus();
        assert!(gpu_context_labels(&g[..1], false).is_empty());
        assert_eq!(gpu_context_labels(&g, false), vec![(0, "Launch using Intel Iris Xe (default)".into()), (1, "Launch using NVIDIA RTX 4070".into())]);
        assert_eq!(gpu_context_labels(&g, true), vec![(0, "Launch using Intel Iris Xe".into()), (1, "Launch using NVIDIA RTX 4070 (default)".into())]);
    }
    #[test] fn custom_command_tokenizes_quotes_and_detects_shell_syntax() {
        assert_eq!(parse_command_tokens("foot -e \"htop -d 10\""), Some(("foot".into(), vec!["-e".into(), "htop -d 10".into()])));
        assert_eq!(parse_command_tokens("  "), None);
        assert!(needs_shell("echo hi | wl-copy") && needs_shell("ls ~/Projects") && needs_shell("GDK_BACKEND=wayland firefox") && !needs_shell("foot -e htop"));
    }
}

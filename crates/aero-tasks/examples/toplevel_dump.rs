use cctk::sctk::output::{OutputHandler, OutputState};
use cctk::sctk::registry::{ProvidesRegistryState, RegistryState};
use cctk::wayland_client::{Connection, Dispatch, QueueHandle, globals::registry_queue_init, protocol::wl_output::WlOutput};
use cctk::toplevel_info::{ToplevelInfoHandler, ToplevelInfoState};
use cctk::wayland_protocols::ext::foreign_toplevel_list::v1::client::ext_foreign_toplevel_handle_v1::ExtForeignToplevelHandleV1;
use std::time::Duration;

struct App { registry: RegistryState, output: OutputState, ti: ToplevelInfoState, done: bool }
impl ProvidesRegistryState for App { fn registry(&mut self) -> &mut RegistryState { &mut self.registry } cctk::sctk::registry_handlers!(OutputState); }
impl OutputHandler for App { fn output_state(&mut self) -> &mut OutputState { &mut self.output } fn new_output(&mut self, _: &Connection, _: &QueueHandle<Self>, _: WlOutput) {} fn update_output(&mut self, _: &Connection, _: &QueueHandle<Self>, _: WlOutput) {} fn output_destroyed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: WlOutput) {} }
impl ToplevelInfoHandler for App {
    fn toplevel_info_state(&mut self) -> &mut ToplevelInfoState { &mut self.ti }
    fn new_toplevel(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &ExtForeignToplevelHandleV1) {}
    fn update_toplevel(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &ExtForeignToplevelHandleV1) {}
    fn toplevel_closed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &ExtForeignToplevelHandleV1) {}
    fn info_done(&mut self, _: &Connection, _: &QueueHandle<Self>) { self.done = true; }
    fn finished(&mut self, _: &Connection, _: &QueueHandle<Self>) { self.done = true; }
}
cctk::sctk::delegate_output!(App); cctk::sctk::delegate_registry!(App); cctk::delegate_toplevel_info!(App);
fn main() {
    let conn = aero_common::connect_privileged_wayland().expect("wayland");
    let (globals, mut eq) = registry_queue_init::<App>(&conn).expect("globals");
    let (qh, reg) = (eq.handle(), RegistryState::new(&globals));
    let output = OutputState::new(&globals, &qh);
    let ti = ToplevelInfoState::new(&reg, &qh);
    let mut app = App { registry: reg, output, ti, done: false };
    for _ in 0..5 { let _ = eq.roundtrip(&mut app); }
    std::thread::sleep(Duration::from_millis(300));
    let _ = eq.roundtrip(&mut app);
    for t in app.ti.toplevels() {
        let states: Vec<String> = t.state.iter().map(|s| format!("{:?}", s)).collect();
        println!("app_id={:?} title={:?} state={:?} ws={} out={} geom={:?}", t.app_id, t.title, states, t.workspace.len(), t.output.len(), t.geometry.values().next());
    }
    let _ = conn.flush();
}

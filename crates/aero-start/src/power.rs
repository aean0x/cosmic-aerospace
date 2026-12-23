// SPDX-License-Identifier: GPL-3.0-only

use zbus::proxy;

#[proxy(
    interface = "com.system76.CosmicSession",
    default_service = "com.system76.CosmicSession",
    default_path = "/com/system76/CosmicSession"
)]
trait CosmicSession {
    fn exit(&self) -> zbus::Result<()>;
}

#[proxy(
    interface = "org.freedesktop.login1.Manager",
    default_service = "org.freedesktop.login1",
    default_path = "/org/freedesktop/login1"
)]
trait Login1Manager {
    fn power_off(&self, interactive: bool) -> zbus::Result<()>;
    fn reboot(&self, interactive: bool) -> zbus::Result<()>;
    fn suspend(&self, interactive: bool) -> zbus::Result<()>;
    fn lock_sessions(&self) -> zbus::Result<()>;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PowerAction {
    PowerOff,
    Reboot,
    Suspend,
    Lock,
    LogOff,
}

pub fn trigger_power_action(action: PowerAction) {
    tokio::spawn(async move {
        let res: anyhow::Result<()> = async {
            match action {
                PowerAction::LogOff => {
                    let conn = zbus::Connection::session().await?;
                    let proxy = CosmicSessionProxy::new(&conn).await?;
                    proxy.exit().await?;
                }
                PowerAction::PowerOff => {
                    let conn = zbus::Connection::system().await?;
                    let proxy = Login1ManagerProxy::new(&conn).await?;
                    proxy.power_off(true).await?;
                }
                PowerAction::Reboot => {
                    let conn = zbus::Connection::system().await?;
                    let proxy = Login1ManagerProxy::new(&conn).await?;
                    proxy.reboot(true).await?;
                }
                PowerAction::Suspend => {
                    let conn = zbus::Connection::system().await?;
                    let proxy = Login1ManagerProxy::new(&conn).await?;
                    proxy.suspend(true).await?;
                }
                PowerAction::Lock => {
                    let conn = zbus::Connection::system().await?;
                    let proxy = Login1ManagerProxy::new(&conn).await?;
                    proxy.lock_sessions().await?;
                }
            }
            Ok(())
        }
        .await;
        if let Err(err) = res {
            tracing::error!(?action, ?err, "Power action failed");
        }
    });
}

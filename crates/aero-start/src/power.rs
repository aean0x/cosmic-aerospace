// SPDX-License-Identifier: GPL-3.0-only

use zbus::proxy;

#[proxy(interface = "com.system76.CosmicSession", default_service = "com.system76.CosmicSession", default_path = "/com/system76/CosmicSession")]
trait CosmicSession {
    fn exit(&self) -> zbus::Result<()>;
}

#[proxy(interface = "org.freedesktop.login1.Manager", default_service = "org.freedesktop.login1", default_path = "/org/freedesktop/login1")]
trait Login1Manager {
    fn power_off(&self, interactive: bool) -> zbus::Result<()>;
    fn reboot(&self, interactive: bool) -> zbus::Result<()>;
    fn suspend(&self, interactive: bool) -> zbus::Result<()>;
    fn lock_sessions(&self) -> zbus::Result<()>;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PowerAction { PowerOff, Reboot, Suspend, Lock, LogOff }

pub fn trigger_power_action(action: PowerAction) {
    tokio::spawn(async move {
        let res: anyhow::Result<()> = async {
            if action == PowerAction::LogOff {
                CosmicSessionProxy::new(&zbus::Connection::session().await?).await?.exit().await?;
            } else {
                let p = Login1ManagerProxy::new(&zbus::Connection::system().await?).await?;
                match action {
                    PowerAction::PowerOff => p.power_off(true).await?,
                    PowerAction::Reboot => p.reboot(true).await?,
                    PowerAction::Suspend => p.suspend(true).await?,
                    PowerAction::Lock => p.lock_sessions().await?,
                    PowerAction::LogOff => unreachable!(),
                }
            }
            Ok(())
        }.await;
        if let Err(err) = res { tracing::error!(?action, ?err, "Power action failed"); }
    });
}

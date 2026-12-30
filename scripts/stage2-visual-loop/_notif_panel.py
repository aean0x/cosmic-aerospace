#!/usr/bin/env python3
"""Launch cosmic-notifications and cosmic-panel with the shared p2p socketpair."""
import os
import socket
import subprocess
import sys
import time

notif_bin, panel_bin, log_dir = sys.argv[1:4]
panel_a, daemon_b = socket.socketpair()
panel_a.set_inheritable(True)
daemon_env = os.environ.copy()
daemon_env["DAEMON_NOTIFICATIONS_FD"] = str(daemon_b.fileno())
log_path = os.path.join(log_dir, "notifications.log")
with open(log_path, "wb") as log:
    daemon = subprocess.Popen(
        [notif_bin],
        env=daemon_env,
        pass_fds=(daemon_b.fileno(),),
        stdin=subprocess.DEVNULL,
        stdout=log,
        stderr=subprocess.STDOUT,
    )
with open(os.path.join(log_dir, "notifications.pid"), "w") as pid_file:
    pid_file.write(str(daemon.pid))
daemon_b.close()
time.sleep(0.8)
panel_env = os.environ.copy()
panel_env["PANEL_NOTIFICATIONS_FD"] = str(panel_a.fileno())
os.execvpe(panel_bin, [panel_bin], panel_env)

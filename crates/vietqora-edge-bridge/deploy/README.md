# VIETQORA Edge Bridge deployment

## Linux systemd

1. Copy the release binary to `/opt/vietqora/vietqora-edge-bridge`.
2. Create a dedicated `vietqora` service account and `/var/lib/vietqora`.
3. Install `vietqora-edge-bridge.service` into `/etc/systemd/system/`.
4. Run `systemctl daemon-reload && systemctl enable --now vietqora-edge-bridge`.

The service stores its SQLite WAL archive under `/var/lib/vietqora` and restarts
on transient adapter or network failures.

## Windows Service

Install the release binary with a service wrapper such as WinSW or NSSM. Use:

- executable: `C:\Program Files\VIETQORA\vietqora-edge-bridge.exe`
- argument: `C:\ProgramData\VIETQORA\edge.sqlite`
- startup: automatic
- restart on non-zero exit: 5 seconds
- service account: a dedicated least-privilege local account

Keep the SQLite directory writable only by the service account and protect the
configuration file containing the Edge Bearer token with ACLs.

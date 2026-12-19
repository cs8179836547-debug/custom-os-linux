# system-services/

Background daemons, logging, monitoring, and service supervision implemented in Rust:
- `xeno-svcd/`: Service supervisor (`daemon`, `start`, `stop`, `status`), `xeno-logd` (`run-logger`), and `xeno-monitord` (`run-monitor`) with non-root privilege separation (`xenosvc`, UID `1000`).

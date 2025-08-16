# SimpleDuckDNS (one-shot)

A tiny one-shot DuckDNS updater. It resolves your public IPv4 via OpenDNS and updates DuckDNS, then exits. Use Windows Task Scheduler (or your OS scheduler) to run it periodically, e.g., every 30 minutes.

## Build

- Rust stable
- `cargo build --release`
- Binary at `target/release/SimpleDuckDNS`

## Usage

Set token/domain via flags or env vars:

- Flags:
  - `SimpleDuckDNS --token <TOKEN> --domain <DOMAIN>`
- Env:
  - `DUCKDNS_TOKEN=<TOKEN> DUCKDNS_DOMAIN=<DOMAIN> SimpleDuckDNS`

No console window is shown on Windows (subsystem=windows).

## Windows Task Scheduler – run every 30 minutes

1. Open Task Scheduler
2. Action: Create Task…
3. General tab:
   - Name: `SimpleDuckDNS`
   - Select: `Run whether user is logged on or not`
   - Check: `Run with highest privileges` (optional)
4. Triggers tab:
   - New…
   - Begin the task: `At startup` or `At log on`
   - New… (second trigger)
   - Begin the task: `On a schedule`
   - Settings: `Daily`, Recur every: `1` day
   - Advanced settings: `Repeat task every: 30 minutes` for `Indefinitely`
5. Actions tab:
   - New…
   - Action: `Start a program`
   - Program/script: full path to `SimpleDuckDNS.exe`
   - Add arguments: `--token YOUR_TOKEN --domain YOUR_DOMAIN`
     - Example: `--token 123abc456 --domain myduckdomain`
6. Conditions tab:
   - Uncheck `Start the task only if the computer is on AC power` (optional)
7. Settings tab:
   - Check `Allow task to be run on demand`
   - If task is already running, then the following rule applies: `Stop the existing instance`
8. OK and provide credentials if asked

## Notes
- The app uses a tiny UDP DNS query to OpenDNS to detect your public IPv4.
- If DNS lookup fails, the app logs an error and exits with success (non-fatal).
- To prefer DuckDNS auto-detection, you could modify the code to omit the `ip` query parameter.


//! Local data for the Activity page. No device or history endpoints on the LAN.
use super::{App, ipc::send};
use anyhow::{Result, ensure};
use cineso::server::activity::{Activity, Record};
use rusqlite::{Connection, params};
use serde_json::json;
use std::{collections::BTreeMap, net::IpAddr};
use wry::WebView;

const HISTORY_LIMIT: usize = 100;

#[derive(Default)]
pub(super) struct Dashboard {
    pub live: Activity,
    pub names: BTreeMap<IpAddr, String>,
    pub history: Vec<Record>,
    pub awake: bool,
    pub power_error: bool,
}

impl Dashboard {
    pub fn load(db: &Connection) -> Result<Self> {
        db.execute_batch("CREATE TABLE IF NOT EXISTS device_names(ip TEXT PRIMARY KEY, name TEXT NOT NULL);
            CREATE TABLE IF NOT EXISTS stream_history(id INTEGER PRIMARY KEY, entry TEXT NOT NULL);")?;
        let mut data = Self::default();
        let mut query = db.prepare("SELECT ip,name FROM device_names")?;
        for row in query.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))? {
            let (ip, name) = row?;
            if let Ok(ip) = ip.parse() {
                data.names.insert(ip, name);
            }
        }
        data.history = history(db)?;
        Ok(data)
    }

    pub fn rename(&mut self, db: &Connection, ip: &str, name: &str) -> Result<()> {
        let ip: IpAddr = ip.parse()?;
        ensure!(
            self.live.devices.contains_key(&ip)
                || self.names.contains_key(&ip)
                || self.history.iter().any(|r| r.ip == ip),
            "Choose a known device."
        );
        let name = name.trim();
        ensure!(
            name.chars().count() <= 48 && !name.chars().any(char::is_control),
            "Use a name up to 48 characters."
        );
        if name.is_empty() {
            db.execute("DELETE FROM device_names WHERE ip=?1", [ip.to_string()])?;
            self.names.remove(&ip);
        } else {
            db.execute(
                "INSERT OR REPLACE INTO device_names VALUES(?1,?2)",
                params![ip.to_string(), name],
            )?;
            self.names.insert(ip, name.into());
        }
        Ok(())
    }

    pub fn clear(&mut self, db: &Connection) -> Result<()> {
        db.execute("DELETE FROM stream_history", [])?;
        self.history.clear();
        Ok(())
    }

    fn save(&mut self, db: &Connection, records: &[Record]) -> Result<()> {
        let tx = db.unchecked_transaction()?;
        for record in records {
            tx.execute(
                "INSERT INTO stream_history(entry) VALUES(?1)",
                [serde_json::to_string(record)?],
            )?;
        }
        tx.execute("DELETE FROM stream_history WHERE id NOT IN (SELECT id FROM stream_history ORDER BY id DESC LIMIT ?1)",[HISTORY_LIMIT])?;
        tx.commit()?;
        self.history = history(db)?;
        Ok(())
    }

    // This method always runs on the UI thread. Only request system wakefulness.
    pub fn power(&mut self, enabled: bool) {
        use windows_sys::Win32::System::Power::{
            ES_CONTINUOUS, ES_SYSTEM_REQUIRED, SetThreadExecutionState,
        };
        let needed = enabled && !self.live.sessions.is_empty();
        if self.awake == needed {
            self.power_error = false;
            return;
        }
        let flags = if needed {
            ES_CONTINUOUS | ES_SYSTEM_REQUIRED
        } else {
            ES_CONTINUOUS
        };
        self.power_error = unsafe { SetThreadExecutionState(flags) } == 0;
        if !self.power_error {
            self.awake = needed;
        }
    }
}

fn history(db: &Connection) -> Result<Vec<Record>> {
    let mut q = db.prepare("SELECT entry FROM stream_history ORDER BY id DESC LIMIT ?1")?;
    let mut records = vec![];
    for row in q.query_map([HISTORY_LIMIT], |r| r.get::<_, String>(0))? {
        if let Ok(item) = serde_json::from_str(&row?) {
            records.push(item);
        }
    }
    Ok(records)
}

impl App {
    fn accept_sample(&mut self, mut sample: Activity, stopped: bool) -> bool {
        let finished = std::mem::take(&mut sample.finished);
        let changed = !finished.is_empty() && self.s.keep_history;
        self.dashboard.live = if stopped { Activity::default() } else { sample };
        self.dashboard.power(self.s.prevent_sleep);
        if changed && let Err(err) = self.dashboard.save(&self.db, &finished) {
            self.error = format!("Could not save streaming history. {err}");
        }
        changed
    }

    pub(super) fn stop_sharing(&mut self) {
        if let Some(server) = self.server.take() {
            self.accept_sample(server.stop(), true);
        }
    }

    pub(super) fn pulse(&mut self, view: &Option<WebView>) {
        let Some(server) = &self.server else { return };
        let changed = self.accept_sample(server.sample(), false);
        if view.is_some() {
            let d = &self.dashboard;
            // Avoid serializing and redrawing the library on the sampling clock.
            send(
                view,
                "activity",
                json!({"live":d.live,"awake":d.awake,"powerError":d.power_error,
                "history":changed.then_some(&d.history),"error":self.error}),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn names_survive_restart_and_history_is_bounded_and_clearable() {
        let db = Connection::open_in_memory().unwrap();
        let mut dash = Dashboard::load(&db).unwrap();
        let ip = "192.168.1.20";
        assert!(dash.rename(&db, ip, "Unknown").is_err());
        dash.live.devices.insert(ip.parse().unwrap(), 0);
        assert!(dash.rename(&db, ip, &"A".repeat(49)).is_err());
        dash.rename(&db, ip, " Lounge TV ").unwrap();
        let records = (0..108)
            .map(|n| Record {
                ip: ip.parse().unwrap(),
                title_id: String::new(),
                title: format!("Film {n}"),
                started: n,
                quality: "1080p".into(),
                duration: 30,
                bytes: 1024,
            })
            .collect::<Vec<_>>();
        dash.save(&db, &records).unwrap();
        let mut dash = Dashboard::load(&db).unwrap();
        assert_eq!(dash.names[&records[0].ip], "Lounge TV");
        assert_eq!(dash.history.len(), HISTORY_LIMIT);
        assert_eq!(dash.history[0].title, "Film 107");
        dash.clear(&db).unwrap();
        assert!(Dashboard::load(&db).unwrap().history.is_empty());
        dash.rename(&db, ip, "").unwrap();
        assert!(Dashboard::load(&db).unwrap().names.is_empty());
    }
}

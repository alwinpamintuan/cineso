//! Assemble private libraries separately from the movie/series index. Never send clips to the catalog.
use super::{Library, Movie, Video, digest};
use crate::{
    config::Settings,
    media::{artwork, reels},
};
use anyhow::{Context, Result, ensure};
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::{
    collections::{BTreeMap, HashMap},
    path::Path,
    sync::LazyLock,
};
use time::{Date, OffsetDateTime};

#[derive(Default, Clone, Serialize, Deserialize, Debug)]
#[serde(default, deny_unknown_fields)]
pub struct Note {
    pub title: String,
    pub description: String,
    pub location: String,
    pub date: String,
    pub group: String,
    pub favorite: bool,
    pub cover: String,
    pub background: String,
    pub logo: String,
    pub year: String,
}
pub fn date(raw: &str) -> Option<String> {
    static DATE: LazyLock<regex::Regex> =
        LazyLock::new(|| regex::Regex::new(r"((?:19|20)\d{2})[-_.]?(\d{2})[-_.]?(\d{2})").unwrap());
    let m = DATE.captures(raw)?;
    Date::from_calendar_date(
        m[1].parse().ok()?,
        m[2].parse::<u8>().ok()?.try_into().ok()?,
        m[3].parse().ok()?,
    )
    .ok()
    .map(|x| x.to_string())
}
pub fn today() -> String {
    let mut t = windows_sys::Win32::Foundation::SYSTEMTIME::default();
    unsafe { windows_sys::Win32::System::SystemInformation::GetLocalTime(&mut t) };
    format!("{:04}-{:02}-{:02}", t.wYear, t.wMonth, t.wDay)
}
pub fn anniversary(day: &str, now: &str) -> bool {
    day.len() == 10 && now.len() == 10 && day < now && day.get(4..) == now.get(4..)
}
impl Note {
    pub fn validate(&self) -> Result<()> {
        ensure!(
            [&self.title, &self.location, &self.group]
                .iter()
                .all(|v| v.chars().count() <= 180)
                && self.description.chars().count() <= 5000,
            "Shorten the title, album, location or description."
        );
        ensure!(
            self.date.is_empty() || date(&self.date).as_ref() == Some(&self.date),
            "Use a valid recording date."
        );
        ensure!(
            self.year.is_empty() || (self.year.len() == 4 && self.year.parse::<u16>().is_ok()),
            "Choose a four-digit year."
        );
        for key in [&self.cover, &self.background, &self.logo] {
            ensure!(
                key.is_empty() || key.strip_prefix("art:").is_some_and(artwork::valid),
                "Choose a local cover."
            );
        }
        Ok(())
    }
    pub fn put(&self, db: &Connection, id: &str) -> Result<()> {
        self.validate()?;
        db.execute(
            "INSERT OR REPLACE INTO notes VALUES(?1,?2)",
            params![id, serde_json::to_string(self)?],
        )?;
        Ok(())
    }
    pub fn get(db: &Connection, id: &str) -> Result<Self> {
        let raw: Option<String> = db
            .query_row("SELECT entry FROM notes WHERE id=?1", [id], |r| r.get(0))
            .optional()?;
        Ok(if let Some(s) = raw {
            serde_json::from_str(&s)?
        } else {
            Self::default()
        })
    }
    fn apply(&self, m: &mut Movie) {
        for (field, text) in [
            ("name", &self.title),
            ("description", &self.description),
            ("location", &self.location),
            ("date", &self.date),
            ("group", &self.group),
            ("poster", &self.cover),
            ("background", &self.background),
            ("logo", &self.logo),
            ("releaseInfo", &self.year),
        ] {
            if !text.is_empty() {
                m.meta[field] = json!(text)
            }
        }
        if self.favorite {
            m.meta["favorite"] = json!(true)
        }
        if !self.location.is_empty() {
            m.meta["description"] = json!(
                [
                    self.location.as_str(),
                    m.meta["description"].as_str().unwrap_or_default()
                ]
                .into_iter()
                .filter(|x| !x.is_empty())
                .collect::<Vec<_>>()
                .join("\n")
            );
        }
    }
}
fn recorded(v: &Video) -> (String, String) {
    let tag = v
        .media
        .as_ref()
        .map(|m| m.recorded.as_str())
        .unwrap_or_default();
    if let Some(d) = date(tag) {
        return (d, tag.to_owned());
    }
    if let Some(d) = date(&v.name) {
        return (d, v.name.clone());
    }
    let time = OffsetDateTime::from_unix_timestamp(v.modified as i64)
        .unwrap_or(OffsetDateTime::UNIX_EPOCH);
    (time.date().to_string(), time.to_string())
}
fn describe(m: &mut Movie, note: &Note) {
    let v = &m.versions[0];
    let (day, order) = recorded(v);
    let day = if note.date.is_empty() {
        day
    } else {
        note.date.clone()
    };
    let folder = v
        .path
        .parent()
        .filter(|dir| *dir != v.root)
        .and_then(|dir| dir.strip_prefix(&v.root).ok())
        .map(|s| s.to_string_lossy().replace('\\', " / "));
    m.meta["date"] = json!(day);
    m.meta["order"] = json!(order);
    m.meta["releaseInfo"] = json!(&day[..4]);
    m.meta["folder"] = json!(folder);
    if m.meta["personal"] == "memories" {
        m.meta["group"] = json!(folder.unwrap_or(day));
    } else if m.meta["personal"] == "videos" {
        m.meta["name"] = json!(
            v.path
                .strip_prefix(&v.root)
                .unwrap_or(&v.path)
                .to_string_lossy()
                .replace('\\', " / ")
        );
    }
    if let Some(media) = &v.media {
        m.meta["runtime"] = json!(format!("{:.0} sec", media.duration));
        m.meta["portrait"] = json!(media.portrait);
    }
}
pub fn order(m: &Movie) -> (&str, &str, &str) {
    (
        m.meta["date"].as_str().unwrap_or_default(),
        m.meta["order"].as_str().unwrap_or_default(),
        &m.versions[0].name,
    )
}
fn album(
    db: &Connection,
    source: &str,
    name: &str,
    mut clips: Vec<&Movie>,
    notes: &HashMap<String, Note>,
) -> Result<Movie> {
    clips.sort_by_key(|m| order(m));
    let id = format!("cp_album_{}", &digest(&format!("{source}\0{name}"))[..24]);
    let mut m = clips[0].clone();
    m.versions.clear();
    m.id = id.clone();
    m.meta = json!({"id":id,"name":name,"type":"series","personal":"memories","album":true,"group":name,
        "date":m.meta["date"],"releaseInfo":m.meta["releaseInfo"],"poster":m.meta["poster"],"background":m.meta["background"],
        "description":format!("{} clips",clips.len()),"posterShape":"landscape"});
    for clip in clips {
        // Keep resume IDs fixed when a clip is removed or an older one is added.
        db.execute("INSERT OR IGNORE INTO slots(album,clip,number) SELECT ?1,?2,coalesce(max(number),0)+1 FROM slots WHERE album=?1",params![id,clip.id])?;
        let n: u32 = db.query_row(
            "SELECT number FROM slots WHERE album=?1 AND clip=?2",
            params![id, clip.id],
            |row| row.get(0),
        )?;
        let mut v = clip.versions[0].clone();
        v.episodes = vec![(1, n)];
        m.episode_info.push(json!({"season":1,"episode":n,"title":clip.meta["name"],"thumbnail":clip.meta["poster"],"overview":clip.meta["description"],"runtime":clip.meta["runtime"],"released":format!("{}T00:00:00Z",clip.meta["date"].as_str().unwrap_or_default())}));
        m.versions.push(v);
    }
    if let Some(note) = notes.get(&id) {
        note.apply(&mut m)
    }
    Ok(m)
}

pub fn snapshot(mut raw: Library, s: &Settings, db: &Connection, dir: &Path) -> Result<Library> {
    let tx = db.unchecked_transaction()?;
    let mut notes = HashMap::new();
    {
        let mut q = tx.prepare("SELECT id,entry FROM notes")?;
        for row in q.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))? {
            let (id, json) = row?;
            notes.insert(id, serde_json::from_str::<Note>(&json)?);
        }
    }
    raw.artwork = dir.join("artwork");
    for path in s.folders().filter(|p| s.personal(p)) {
        raw.private.insert(
            path.clone(),
            Library {
                artwork: raw.artwork.clone(),
                ..Default::default()
            },
        );
    }
    let blank = Note::default();
    for mut m in std::mem::take(&mut raw.movies) {
        let note = notes.get(&m.id).unwrap_or(&blank);
        if let Some(personal) = raw.private.get_mut(&m.versions[0].source) {
            ensure!(
                m.query.is_none() && m.ids.is_empty() && m.versions.len() == 1,
                "Personal library must be isolated"
            );
            describe(&mut m, note);
            note.apply(&mut m);
            personal.movies.push(m);
        } else {
            ensure!(!m.meta["personal"].is_string(), "Unexpected private item");
            note.apply(&mut m);
            raw.movies.push(m);
        }
    }
    for (path, lib) in &mut raw.private {
        let mut groups: BTreeMap<&str, Vec<&Movie>> = BTreeMap::new();
        for m in &lib.movies {
            if let Some(group) = m.meta["group"].as_str() {
                groups.entry(group).or_default().push(m);
            }
        }
        let mut albums = Vec::new();
        for (name, clips) in groups {
            let mut a = album(&tx, path, name, clips, &notes)?;
            if let Some(reel) = reels::existing(dir, &a) {
                a.meta["reelId"] = json!(reel.id);
                albums.push(reel);
            }
            albums.push(a)
        }
        lib.movies.extend(albums);
        lib.movies.sort_by(|a, b| order(b).cmp(&order(a)));
    }
    tx.commit()?;
    Ok(raw)
}
impl Library {
    pub fn items(&self) -> impl Iterator<Item = &Movie> {
        self.movies
            .iter()
            .chain(self.private.values().flat_map(|lib| &lib.movies))
    }
    pub fn item(&self, id: &str) -> Result<&Movie> {
        self.items()
            .find(|m| m.id == id)
            .context("Select a current title and try again.")
    }
}

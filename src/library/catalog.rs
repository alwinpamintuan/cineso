use crate::library::{Movie, digest, norm};
use anyhow::{Context, Result, ensure};
use reqwest::blocking::Client;
use rusqlite::{Connection, OptionalExtension, params};
use serde_json::{Value, json};
use std::{
    fs,
    path::Path,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

pub fn client() -> Result<Client> {
    Ok(Client::builder()
        .timeout(Duration::from_secs(6))
        .user_agent(concat!("Cineso/", env!("CARGO_PKG_VERSION")))
        .build()?)
}

fn get(client: &Client, path: &str) -> Result<Value> {
    use std::io::Read;
    Ok(serde_json::from_reader(
        client
            .get(format!("https://catalog.nuvio.tv/{path}.json"))
            .send()?
            .error_for_status()?
            .take(3_000_000),
    )?)
}

fn valid(id: &str) -> bool {
    id.strip_prefix("tt")
        .or_else(|| id.strip_prefix("tmdb:"))
        .is_some_and(|s| !s.is_empty() && s.bytes().all(|c| c.is_ascii_digit()))
}

fn fetch(client: &Client, title: &str, year: &str, kind: &str) -> Result<Value> {
    let primary = search(client, title, title, year, kind)?;
    if primary.is_null()
        && !year.is_empty()
        && let Some((_, subtitle)) = title.rsplit_once(" - ")
        && subtitle.len() >= 4
    {
        return search(client, subtitle, title, year, kind)
            .map(|v| if v.is_null() { json!({}) } else { v });
    }
    Ok(if primary.is_null() {
        json!({})
    } else {
        primary
    })
}

pub fn candidates(query: &str, kind: &str) -> Result<Vec<Value>> {
    use percent_encoding::{NON_ALPHANUMERIC, utf8_percent_encode};
    ensure!(
        matches!(kind, "movie" | "series") && (1..=180).contains(&query.chars().count()),
        "Enter a movie or show name."
    );
    let response = get(
        &client()?,
        &format!(
            "catalog/{kind}/popular-{}/search={}",
            if kind == "series" { "series" } else { "movies" },
            utf8_percent_encode(query, NON_ALPHANUMERIC)
        ),
    )?;
    Ok(response["metas"]
        .as_array()
        .context("No catalog results")?
        .iter()
        .filter(|m| m["type"] == kind && m["id"].as_str().is_some_and(valid))
        .take(18)
        .map(
            |m| json!({"id":m["id"],"name":m["name"],"year":m["releaseInfo"],"poster":m["poster"]}),
        )
        .collect())
}

fn search(client: &Client, query: &str, title: &str, year: &str, kind: &str) -> Result<Value> {
    use percent_encoding::{NON_ALPHANUMERIC, utf8_percent_encode};
    let search = get(
        client,
        &format!(
            "catalog/{kind}/popular-{}/search={}",
            if kind == "series" { "series" } else { "movies" },
            utf8_percent_encode(query, NON_ALPHANUMERIC)
        ),
    )?;
    let choices = search["metas"]
        .as_array()
        .context("Catalog response missing movies")?;
    let mut matches = choices.iter().filter(|v| {
        v["type"] == kind
            && v["name"].as_str().is_some_and(|s| norm(s) == norm(title))
            && (year.is_empty()
                || v["releaseInfo"]
                    .as_str()
                    .is_some_and(|s| s.starts_with(year)))
    });
    let Some(item) = matches.next() else {
        return Ok(Value::Null);
    };
    if matches.next().is_some() {
        return Ok(Value::Null);
    }
    let id = item["id"].as_str().context("No movie ID")?;
    ensure!(valid(id), "Unexpected movie ID");
    let ids = vec![id.to_owned()];
    let mut data = item.clone();
    if let Ok(result) = get(client, &format!("meta/{kind}/{id}"))
        && result["meta"]["id"] == id
        && let Some(d) = result["meta"].as_object()
    {
        data.as_object_mut().unwrap().extend(d.clone());
    }
    compact(data, ids)
}

fn compact(mut data: Value, mut ids: Vec<String>) -> Result<Value> {
    if let Some(imdb) = data["imdb_id"].as_str().filter(|id| id.starts_with("tt")) {
        ids.push(imdb.to_owned());
    }
    if let Some(links) = data["links"].as_array() {
        for link in links.iter().filter(|l| l["category"] == "source") {
            if let Some(url) = link["url"].as_str() {
                let url = url.trim_end_matches('/');
                if let Some(n) = url
                    .strip_prefix("https://www.themoviedb.org/movie/")
                    .or_else(|| url.strip_prefix("https://www.themoviedb.org/tv/"))
                {
                    ids.push(format!("tmdb:{n}"))
                }
                if let Some(n) = url.strip_prefix("https://www.imdb.com/title/") {
                    ids.push(n.into())
                }
            }
        }
    }
    ids.retain(|i| valid(i));
    ids.sort();
    ids.dedup();
    if let Some(extra) = data.get_mut("app_extras").and_then(Value::as_object_mut) {
        extra.retain(|key, _| key == "cast");
        if let Some(people) = extra.get_mut("cast").and_then(Value::as_array_mut) {
            people.truncate(32);
        }
    }
    data["_ids"] = json!(ids);
    data.as_object_mut()
        .unwrap()
        .retain(|k, _| FIELDS.contains(&k.as_str()) || k == "_ids");
    Ok(data)
}

const FIELDS: &[&str] = &[
    "name",
    "poster",
    "background",
    "logo",
    "description",
    "genres",
    "cast",
    "app_extras",
    "trailers",
    "director",
    "status",
    "ageRating",
    "country",
    "language",
    "releaseInfo",
    "released",
    "runtime",
    "imdbRating",
    "videos",
];

fn apply(movie: &mut Movie, value: &Value) {
    if let Some(ids) = value["_ids"].as_array() {
        movie.ids = ids
            .iter()
            .filter_map(Value::as_str)
            .filter(|s| valid(s))
            .map(str::to_owned)
            .collect();
    }
    for &key in FIELDS {
        if key == "videos" {
            if let Some(items) = value[key].as_array() {
                movie.episode_info = items.clone();
            }
        } else if !value[key].is_null() {
            movie.meta[key] = value[key].clone()
        }
    }
}

fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64
}

fn save(db: &Connection, key: &str, v: &Value) -> Result<()> {
    db.execute(
        "INSERT OR REPLACE INTO matches VALUES(?1,?2,?3)",
        params![key, now(), v.to_string()],
    )?;
    Ok(())
}

pub fn restore(db: &Connection, old: &Path, movie: &mut Movie) -> Result<bool> {
    if movie.meta["personal"].is_string() {
        return Ok(false);
    }
    let manual: Option<String> = db
        .query_row(
            "SELECT metadata FROM matches WHERE query=?1",
            [&movie.id],
            |r| r.get(0),
        )
        .optional()?;
    if let Some(raw) = manual {
        apply(movie, &serde_json::from_str(&raw)?);
        movie.manual = true;
        return Ok(false);
    }
    let Some((title, year)) = &movie.query else {
        return Ok(false);
    };
    let key = cache_key(movie.kind(), title, year)?;
    let entry: Option<(i64, String)> = db
        .query_row(
            "SELECT stamp,metadata FROM matches WHERE query=?1",
            [&key],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?;
    if let Some((stamp, s)) = entry {
        let v = serde_json::from_str(&s)?;
        apply(movie, &v);
        return Ok((!movie.ids.is_empty() && v.get("_credits").is_none())
            || now() - stamp > if movie.ids.is_empty() { 21600 } else { 604800 });
    }
    if movie.kind() == "series" {
        return Ok(true);
    }
    let previous = format!(
        "[{}, {}]",
        serde_json::to_string(title)?,
        serde_json::to_string(year)?
    );
    let file = old.join(format!("{}.json", digest(&previous)));
    if let Ok(bytes) = fs::read(file)
        && let Ok(mut v) = serde_json::from_slice::<Value>(&bytes)
        && v["_ids"].is_array()
    {
        // Honor the original migration cache period before the first network refresh.
        v["_credits"] = json!(false);
        save(db, &key, &v)?;
        apply(movie, &v);
        return Ok(false);
    }
    Ok(true)
}

fn cache_key(kind: &str, t: &str, y: &str) -> Result<String> {
    let key = serde_json::to_string(&(t, y))?;
    Ok(if kind == "series" {
        format!("series:{key}")
    } else {
        key
    })
}

pub fn update(db: &Connection, client: &Client, movie: &mut Movie) -> Result<()> {
    if movie.meta["personal"].is_string() {
        return Ok(());
    }
    let Some((t, y)) = &movie.query else {
        return Ok(());
    };
    let mut v = fetch(client, t, y, movie.kind())?;
    v["_credits"] = json!(true);
    if !movie.ids.is_empty() && v["_ids"].is_null() {
        return Ok(());
    }
    save(db, &cache_key(movie.kind(), t, y)?, &v)?;
    apply(movie, &v);
    Ok(())
}

pub fn manual(db: &Connection, local: &str, id: &str, kind: &str) -> Result<String> {
    if id.is_empty() {
        db.execute("DELETE FROM matches WHERE query=?1", [local])?;
        return Ok("Automatic matching restored".into());
    }
    ensure!(
        valid(id) && id.len() <= 24,
        "Use an IMDb ID like tt0133093 or a TMDB ID like tmdb:603."
    );
    let mut v = get(&client()?, &format!("meta/{kind}/{id}"))
        .context("Could not find that ID. Check the ID and network.")?;
    let data = v["meta"].take();
    ensure!(
        data["type"] == kind && data["name"].is_string(),
        "No matching title of this type was found."
    );
    let name = data["name"].as_str().unwrap().to_owned();
    let mut ids = vec![id.to_owned()];
    if let Some(alias) = data["id"].as_str() {
        ids.push(alias.into());
    }
    save(db, local, &compact(data, ids)?)?;
    Ok(format!("Matched {name}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn imdb_alias_can_come_from_metadata_without_source_links() {
        let data = compact(json!({"imdb_id":"tt0133093"}), vec!["tmdb:603".into()]).unwrap();
        let ids = data["_ids"].as_array().unwrap();
        assert!(ids.contains(&json!("tt0133093")));
        assert!(ids.contains(&json!("tmdb:603")));
    }

    #[test]
    #[ignore]
    fn live() {
        let options = candidates("The Matrix", "movie").unwrap();
        assert!(options.iter().any(|m| m["name"] == "The Matrix"
            && m["year"].as_str().unwrap_or_default().starts_with("1999")));
        let anime = fetch(
            &client().unwrap(),
            "Demon Slayer Kimetsu no Yaiba - Infinity Castle",
            "2025",
            "movie",
        )
        .unwrap();
        assert!(
            anime["_ids"]
                .as_array()
                .unwrap()
                .contains(&json!("tt32820897"))
        );
        let db = Connection::open_in_memory().unwrap();
        db.execute_batch(
            "CREATE TABLE matches(query TEXT PRIMARY KEY,stamp INTEGER,metadata TEXT);",
        )
        .unwrap();
        assert!(
            manual(&db, "local", "tmdb:1003596", "movie")
                .unwrap()
                .contains("Doomsday")
        );
        assert!(manual(&db, "local", "", "movie").is_ok());
        let v = fetch(&client().unwrap(), "Avengers Doomsday", "2026", "movie").unwrap();
        assert!(
            v["_ids"]
                .as_array()
                .unwrap()
                .contains(&json!("tmdb:1003596"))
        );
        assert!(v["_ids"].as_array().unwrap().contains(&json!("tt21357150")));
        assert!(
            v["poster"]
                .as_str()
                .unwrap()
                .starts_with("https://image.tmdb.org/")
        );
    }
}

/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! The pages that were visited. Each address has one row, which leaves when it gets too old.

use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap};
use std::path::Path;

use rusqlite::{Connection, ErrorCode, OpenFlags, OptionalExtension, Result, params};
use serde_json::{Value, json};
use url::Url;

const DAY: u64 = 24 * 60 * 60 * 1000;

/// A page can create addresses without end, so the oldest rows leave beyond this number.
const MOST_PAGES: usize = 50_000;

/// How many pages and sites the interface gets without a question.
const SHOWN_PAGES: usize = 40;
const SHOWN_SITES: usize = 16;

/// An icon of 32 pixels is far smaller, so a longer one is not worth its place.
const LARGEST_ICON: usize = 16 * 1024;

pub(crate) struct History {
    database: Connection,
    /// Goes up when a row changes, so the interface knows that an answer is old.
    change: u64,
    /// What the interface shows, for the change it was read at.
    shown: Option<(u64, Value)>,
    expired_at: u64,
    /// The last write failed, so the pages may be gone after a restart.
    pub(crate) unsaved: bool,
    /// The file could not be opened, so nothing of this run is kept.
    lost: bool,
    /// The file could not be understood, so it is kept under another name.
    pub(crate) damaged: bool,
}

impl Default for History {
    fn default() -> Self {
        Self::from_database(Connection::open_in_memory().and_then(prepare))
            .expect("A database in memory cannot fail")
    }
}

/// How long a page stays after its last visit, as the interface names it.
pub(crate) fn range(name: Option<&str>) -> u64 {
    DAY * match name {
        Some("week") => 7,
        Some("month") => 30,
        Some("year") => 365,
        _ => 91,
    }
}

fn prepare(database: Connection) -> Result<Connection> {
    // Pages that the person removes must not stay readable in the file.
    database.execute_batch(
        "PRAGMA journal_mode = WAL; PRAGMA synchronous = NORMAL; PRAGMA cache_size = -512;
         PRAGMA secure_delete = ON;
         CREATE TABLE IF NOT EXISTS page (
             url TEXT PRIMARY KEY, title TEXT NOT NULL, site TEXT NOT NULL,
             time INTEGER NOT NULL, visits INTEGER NOT NULL
         ) WITHOUT ROWID;
         CREATE INDEX IF NOT EXISTS page_time ON page (time);
         CREATE INDEX IF NOT EXISTS page_site ON page (site, visits, time);
         CREATE TABLE IF NOT EXISTS icon (
             place TEXT PRIMARY KEY, site TEXT NOT NULL, picture TEXT NOT NULL, time INTEGER NOT NULL
         ) WITHOUT ROWID;",
    )?;
    Ok(database)
}

/// The name of a site as the interface compares it, or nothing for a file.
fn site_of(url: &str) -> String {
    Url::parse(url)
        .ok()
        .filter(|url| matches!(url.scheme(), "http" | "https"))
        .and_then(|url| {
            let host = url.host_str()?;
            Some(host.strip_prefix("www.").unwrap_or(host).to_owned())
        })
        .unwrap_or_default()
}

/// The host and port of a web page, which share one icon.
fn place_of(url: &str) -> Option<String> {
    let url = Url::parse(url)
        .ok()
        .filter(|url| matches!(url.scheme(), "http" | "https"))?;
    let port = url
        .port()
        .map(|port| format!(":{port}"))
        .unwrap_or_default();
    Some(format!("{}{port}", url.host_str()?))
}

impl History {
    fn from_database(database: Result<Connection>) -> Result<Self> {
        Ok(Self {
            database: database?,
            change: 1,
            shown: None,
            expired_at: 0,
            unsaved: false,
            lost: false,
            damaged: false,
        })
    }

    /// `old` holds the pages of a profile from before this store. With `shared`, another copy of
    /// the browser uses the profile, so its pages are read and nothing is written.
    pub(crate) fn open(path: Option<&Path>, old: &[Value], shared: bool) -> Self {
        let open = |path: &Path| {
            Connection::open(path)
                .and_then(prepare)
                .and_then(|database| {
                    database.query_row("SELECT count(*) FROM page", [], |_| Ok(()))?;
                    Ok(database)
                })
        };
        let mut history = match path {
            Some(path) if shared => {
                let mut copy = Self::default();
                let pages = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)
                    .and_then(|database| read(&database, SHOWN_PAGES * 25));
                match pages {
                    Ok(pages) => copy.import(&pages),
                    Err(error) => log::warn!("Could not read the shared history: {error}"),
                }
                copy
            },
            Some(path) => {
                let mut damaged = false;
                let database = open(path).or_else(|error| {
                    // A full disk or a file in use is no damage, so the history stays where it is.
                    if !matches!(
                        error.sqlite_error_code(),
                        Some(ErrorCode::DatabaseCorrupt | ErrorCode::NotADatabase)
                    ) {
                        return Err(error);
                    }
                    log::error!("Could not open the history: {error}. A new one takes its place");
                    let name = format!("damaged-{}.sqlite", super::chrome::now_millis());
                    let kept = path.with_extension(name);
                    // The log belongs to its database, and a new one must not take it over.
                    for end in ["", "-wal", "-shm"] {
                        let with_end = |path: &Path| {
                            let mut name = path.as_os_str().to_owned();
                            name.push(end);
                            name
                        };
                        let moved = std::fs::rename(with_end(path), with_end(&kept));
                        damaged |= end.is_empty() && moved.is_ok();
                    }
                    open(path)
                });
                let mut history = Self::from_database(database).unwrap_or_else(|error| {
                    log::error!("Could not make a history: {error}");
                    Self {
                        unsaved: true,
                        lost: true,
                        ..Default::default()
                    }
                });
                history.damaged = damaged;
                history
            },
            None => Self::default(),
        };
        history.import(old);
        history
    }

    fn import(&mut self, pages: &[Value]) {
        self.write(|database| {
            let mut insert = database.prepare_cached(
                "INSERT INTO page VALUES (?1, ?2, ?3, ?4, 1)
                 ON CONFLICT (url) DO UPDATE SET time = max(time, excluded.time)",
            )?;
            for page in pages {
                if let Some(url) = page["url"].as_str() {
                    insert.execute(params![
                        url,
                        page["title"].as_str().unwrap_or_default(),
                        site_of(url),
                        page["time"].as_i64().unwrap_or_default(),
                    ])?;
                }
            }
            Ok(())
        });
    }

    fn write(&mut self, action: impl FnOnce(&Connection) -> Result<()>) {
        let result = self.database.unchecked_transaction().and_then(|writes| {
            action(&writes)?;
            writes.commit()
        });
        self.unsaved = self.lost || result.is_err();
        if let Err(error) = result {
            log::warn!("Could not save the history: {error}");
        }
        self.change += 1;
    }

    /// Record a visit. With `instead`, that address leaves, unless the new one was there already.
    pub(crate) fn visit(&mut self, url: &str, title: &str, now: u64, instead: Option<&str>) {
        self.write(|database| {
            if let Some(instead) = instead {
                database.execute(
                    "DELETE FROM page WHERE url = ?1 AND NOT EXISTS (SELECT 1 FROM page WHERE url = ?2)",
                    [instead, url],
                )?;
            }
            database
                .prepare_cached(
                    "INSERT INTO page VALUES (?1, ?2, ?3, ?4, 1)
                     ON CONFLICT (url) DO UPDATE SET time = excluded.time, visits = visits + 1,
                         title = CASE excluded.title WHEN '' THEN title ELSE excluded.title END",
                )?
                .execute(params![url, title, site_of(url), now as i64])?;
            let extra = count(database)?.saturating_sub(MOST_PAGES);
            if extra > 0 {
                database.execute(
                    "DELETE FROM page WHERE url IN (SELECT url FROM page ORDER BY time LIMIT ?1)",
                    [extra as i64],
                )?;
            }
            Ok(())
        });
    }

    pub(crate) fn rename(&mut self, url: &str, title: &str) {
        self.write(|database| {
            database
                .execute("UPDATE page SET title = ?2 WHERE url = ?1", [url, title])
                .map(|_| ())
        });
    }

    pub(crate) fn remove(&mut self, url: &str) {
        self.write(|database| {
            database
                .execute("DELETE FROM page WHERE url = ?1", [url])
                .map(|_| ())
        });
    }

    /// Remove all pages of the site that `url` belongs to.
    pub(crate) fn remove_site(&mut self, url: &str) {
        let site = site_of(url);
        self.write(|database| {
            database.execute("DELETE FROM page WHERE site = ?1", [&site])?;
            database
                .execute("DELETE FROM icon WHERE site = ?1", [&site])
                .map(|_| ())
        });
    }

    /// Keep the icon of a site, for tabs that come back before their page loads.
    pub(crate) fn keep_icon(&mut self, url: &str, picture: &str, now: u64) {
        let Some(place) = place_of(url) else { return };
        if picture.len() > LARGEST_ICON || self.icon(url).is_some_and(|known| known == picture) {
            return;
        }
        let change = self.change;
        self.write(|database| {
            database
                .prepare_cached("INSERT OR REPLACE INTO icon VALUES (?1, ?2, ?3, ?4)")?
                .execute(params![place, site_of(url), picture, now as i64])
                .map(|_| ())
        });
        self.change = change;
    }

    pub(crate) fn icon(&self, url: &str) -> Option<String> {
        let place = place_of(url)?;
        self.database
            .prepare_cached("SELECT picture FROM icon WHERE place = ?1")
            .and_then(|mut icons| icons.query_row([place], |row| row.get(0)).optional())
            .unwrap_or_default()
    }

    pub(crate) fn clear(&mut self) {
        self.write(|database| database.execute_batch("DELETE FROM page; DELETE FROM icon;"));
        // The log beside the file holds the removed pages until it is cut.
        if let Err(error) = self
            .database
            .execute_batch("VACUUM; PRAGMA wal_checkpoint(TRUNCATE);")
        {
            log::warn!("Could not shrink the history: {error}");
        }
    }

    /// Remove the pages that nobody opened for `range` milliseconds, at the start and once a day.
    pub(crate) fn expire(&mut self, range: u64, now: u64) {
        if now.saturating_sub(self.expired_at) < DAY {
            return;
        }
        self.expired_at = now;
        let oldest = now.saturating_sub(range) as i64;
        self.write(|database| {
            database.execute("DELETE FROM page WHERE time < ?1", [oldest])?;
            database
                .execute(
                    "DELETE FROM icon WHERE time < ?1 AND site NOT IN (SELECT site FROM page)",
                    [oldest],
                )
                .map(|_| ())
        });
    }

    pub(crate) fn title(&self, url: &str) -> Option<String> {
        self.database
            .prepare_cached("SELECT title FROM page WHERE url = ?1")
            .and_then(|mut titles| titles.query_row([url], |row| row.get(0)).optional())
            .unwrap_or_default()
    }

    /// The newest pages and the sites that were visited most.
    pub(crate) fn shown(&mut self) -> &Value {
        if self.shown.as_ref().is_none_or(|(at, _)| *at != self.change) {
            let shown = (|| -> Result<Value> {
                Ok(json!({
                    "change": self.change,
                    "count": count(&self.database)?,
                    "pages": read(&self.database, SHOWN_PAGES)?,
                    "sites": most_visited(&self.database)?,
                }))
            })()
            .unwrap_or_else(|error| {
                log::warn!("Could not read the history: {error}");
                json!({"change": self.change, "count": 0, "pages": [], "sites": []})
            });
            self.shown = Some((self.change, shown));
        }
        &self.shown.as_ref().expect("It was read above").1
    }

    /// The newest `most` pages that hold all words of `text`, and how many there are.
    pub(crate) fn find(&self, text: &str, most: usize) -> Value {
        let text = text.to_lowercase();
        let words: Vec<_> = text.split_whitespace().collect();
        let found = if words.is_empty() {
            read(&self.database, most).and_then(|pages| Ok((pages, count(&self.database)?)))
        } else {
            self.find_words(&words, most)
        };
        let (pages, count) = found.unwrap_or_else(|error| {
            log::warn!("Could not search the history: {error}");
            Default::default()
        });
        json!({"change": self.change, "count": count, "pages": pages})
    }

    fn find_words(&self, words: &[&str], most: usize) -> Result<(Vec<Value>, usize)> {
        // The table is read in its own order, because the order of time jumps all over the file.
        let mut statement = self
            .database
            .prepare_cached("SELECT url, title, time FROM page NOT INDEXED")?;
        let mut rows = statement.query([])?;
        let (mut newest, mut found) = (BinaryHeap::new(), 0);
        let (mut url, mut title) = (String::new(), String::new());
        while let Some(row) = rows.next()? {
            lowercase_into(row.get_ref(0)?.as_str()?, &mut url);
            lowercase_into(row.get_ref(1)?.as_str()?, &mut title);
            if words
                .iter()
                .all(|word| title.contains(word) || url.contains(word))
            {
                found += 1;
                let time: i64 = row.get(2)?;
                let full = newest.len() >= most;
                if full &&
                    newest
                        .peek()
                        .is_none_or(|Reverse((oldest, _))| time <= *oldest)
                {
                    continue;
                }
                newest.push(Reverse((time, row.get::<_, String>(0)?)));
                if full {
                    newest.pop();
                }
            }
        }
        let mut statement = self
            .database
            .prepare_cached("SELECT url, title, time, site FROM page WHERE url = ?1")?;
        let (mut pages, mut sites) = (Vec::new(), HashMap::new());
        for Reverse((_, url)) in newest.into_sorted_vec() {
            pages.push(statement.query_row([url], |row| page(&self.database, row, &mut sites))?);
        }
        Ok((pages, found))
    }
}

fn lowercase_into(text: &str, lowercase: &mut String) {
    lowercase.clear();
    if text.is_ascii() {
        lowercase.push_str(text);
        lowercase.make_ascii_lowercase();
    } else {
        lowercase.push_str(&text.to_lowercase());
    }
}

fn count(database: &Connection) -> Result<usize> {
    database
        .prepare_cached("SELECT count(*) FROM page")?
        .query_row([], |row| row.get(0))
}

fn read(database: &Connection, most: usize) -> Result<Vec<Value>> {
    let mut statement = database
        .prepare_cached("SELECT url, title, time, site FROM page ORDER BY time DESC LIMIT ?1")?;
    let mut rows = statement.query([most as i64])?;
    let (mut pages, mut sites) = (Vec::new(), HashMap::new());
    while let Some(row) = rows.next()? {
        pages.push(page(database, row, &mut sites)?);
    }
    Ok(pages)
}

/// One row for the interface. `ofSite` is the number of pages that "Remove this site" removes.
fn page(
    database: &Connection,
    row: &rusqlite::Row,
    sites: &mut HashMap<String, usize>,
) -> Result<Value> {
    let site: String = row.get(3)?;
    let of_site = match sites.get(&site) {
        Some(known) => *known,
        None => {
            let known = database
                .prepare_cached("SELECT count(*) FROM page WHERE site = ?1")?
                .query_row([&site], |row| row.get(0))?;
            sites.insert(site, known);
            known
        },
    };
    Ok(json!({
        "url": row.get::<_, String>(0)?, "title": row.get::<_, String>(1)?,
        "time": row.get::<_, i64>(2)?, "ofSite": of_site,
    }))
}

fn most_visited(database: &Connection) -> Result<Vec<Value>> {
    let mut statement = database.prepare_cached(
        "SELECT (SELECT url FROM page AS one WHERE one.site = page.site LIMIT 1), count(*) FROM page
         WHERE site <> '' GROUP BY site ORDER BY sum(visits) DESC, max(time) DESC LIMIT ?1",
    )?;
    let sites = statement.query_map([SHOWN_SITES as i64], |row| {
        Ok((row.get::<_, String>(0)?, row.get::<_, usize>(1)?))
    })?;
    Ok(sites
        .filter_map(|site| {
            let (url, of_site) = site.ok()?;
            let origin = Url::parse(&url).ok()?.origin().ascii_serialization();
            Some(json!({"url": format!("{origin}/"), "ofSite": of_site}))
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn urls(found: &Value) -> Vec<&str> {
        let pages = found["pages"].as_array().unwrap();
        pages
            .iter()
            .map(|page| page["url"].as_str().unwrap())
            .collect()
    }

    #[test]
    fn a_page_expires_after_its_last_visit() {
        let mut history = History::default();
        history.visit("https://a.example/", "A", 0, None);
        history.visit("https://b.example/", "B", 0, None);
        history.visit("https://a.example/", "", 5 * DAY, None);
        history.expire(range(Some("week")), 8 * DAY);
        assert_eq!(urls(history.shown()), ["https://a.example/"]);
        assert_eq!(history.title("https://a.example/").as_deref(), Some("A"));
        // The next check comes a day later.
        history.expire(range(Some("week")), 8 * DAY + 1);
        history.expire(range(Some("week")), 20 * DAY);
        assert_eq!(history.shown()["count"], 0);
    }

    #[test]
    fn search_finds_all_words_in_title_and_address() {
        let mut history = History::default();
        history.visit("https://a.example/Bridge", "Über Brücken", 1, None);
        history.visit("https://b.example/", "Bridge", 2, None);
        assert_eq!(
            urls(&history.find("über bridge", 9)),
            ["https://a.example/Bridge"]
        );
        let found = history.find("bridge", 1);
        assert_eq!(
            (urls(&found), &found["count"]),
            (vec!["https://b.example/"], &json!(2))
        );
    }

    #[test]
    fn a_history_that_cannot_open_stays_in_place_and_is_reported() {
        let folder = tempfile::tempdir().unwrap();
        // A folder in the place of the file is an error, but it is no damage.
        let path = folder.path().join("history.sqlite");
        std::fs::create_dir(&path).unwrap();
        let mut history = History::open(Some(&path), &[], false);
        history.visit("https://a.example/", "", 1, None);
        assert!(history.unsaved && !history.damaged && path.is_dir());
    }

    #[test]
    fn a_site_counts_and_leaves_as_one() {
        let mut history = History::default();
        for (time, path) in ["1", "2", "3"].into_iter().enumerate() {
            history.visit(
                &format!("https://www.a.example/{path}"),
                "",
                time as u64,
                None,
            );
        }
        history.visit("https://b.example/", "", 9, None);
        assert_eq!(history.shown()["pages"][1]["ofSite"], 3);
        assert_eq!(
            history.shown()["sites"],
            json!([
                {"url": "https://www.a.example/", "ofSite": 3},
                {"url": "https://b.example/", "ofSite": 1},
            ])
        );
        history.remove_site("https://a.example/other");
        assert_eq!(urls(history.shown()), ["https://b.example/"]);
    }

    #[test]
    fn an_icon_leaves_with_its_pages() {
        let mut history = History::default();
        history.visit("https://a.example/", "A", 0, None);
        history.keep_icon("https://a.example/", "data:a", 0);
        history.keep_icon("https://a.example:81/", "data:b", 0);
        assert_eq!(
            history.icon("https://a.example/x").as_deref(),
            Some("data:a")
        );
        history.expire(range(Some("week")), 2 * DAY);
        assert_eq!(
            history.icon("https://a.example:81/").as_deref(),
            Some("data:b")
        );
        history.remove_site("https://a.example/");
        assert!(history.icon("https://a.example/").is_none());
        history.keep_icon("https://b.example/", &"x".repeat(LARGEST_ICON + 1), 0);
        assert!(history.icon("https://b.example/").is_none());
        history.keep_icon("https://b.example/", "data:b", 0);
        history.clear();
        assert!(history.icon("https://b.example/").is_none());
    }

    #[test]
    fn a_page_that_moves_by_itself_takes_one_place() {
        let mut history = History::default();
        history.visit("https://a.example/#1", "", 1, None);
        history.visit("https://a.example/#2", "", 2, Some("https://a.example/#1"));
        assert_eq!(urls(history.shown()), ["https://a.example/#2"]);
    }

    #[test]
    fn old_pages_move_to_the_file_and_stay() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("history.sqlite");
        let old = [
            json!({"url": "https://a.example/", "title": "A", "time": 5}),
            json!({}),
        ];
        drop(History::open(Some(&path), &old, false));
        assert_eq!(History::open(Some(&path), &[], false).shown()["count"], 1);

        std::fs::write(
            &path,
            "This is not a database, and it is long enough to be read.",
        )
        .unwrap();
        let mut history = History::open(Some(&path), &[], false);
        history.visit("https://b.example/", "", 1, None);
        assert_eq!(
            (history.damaged, history.unsaved, &history.shown()["count"]),
            (true, false, &json!(1))
        );
        drop(history);
        assert!(!History::open(Some(&path), &[], false).damaged);
    }
}

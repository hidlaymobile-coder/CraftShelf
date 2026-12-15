use crate::geometry::*;
use serde_json::Value as V;
use sha2::{Digest, Sha256};
use std::os::windows::fs::MetadataExt;
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    fs::{self, File},
    io::{Read, Write},
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    thread,
    time::Duration,
};
pub type R<T> = Result<T, Box<dyn std::error::Error>>;
pub const API: &str = "https://getcadcraft.com/api/v1/library/items";
pub type Shared = Arc<Mutex<State>>;
#[derive(Default)]
pub struct State {
    pub busy: bool,
    pub pause: bool,
    pub stop: bool,
    pub text: String,
    pub done: usize,
    pub total: usize,
    pub made: usize,
    pub kept: usize,
    pub errors: usize,
    pub bytes: usize,
    pub groups: BTreeMap<String, usize>,
}
pub fn clean(s: &str) -> String {
    let mut t = String::new();
    for c in s.chars() {
        if c.is_ascii_alphanumeric() || c == '_' {
            t.push(c)
        } else if !t.ends_with('-') {
            t.push('-')
        }
        if t.len() == 50 {
            break;
        }
    }
    t
}
fn check(s: &Shared) -> R<()> {
    loop {
        {
            let g = s.lock().unwrap();
            if g.stop {
                return Err("Stopped. Completed files are saved.".into());
            }
            if !g.pause {
                return Ok(());
            }
        }
        thread::sleep(Duration::from_millis(150))
    }
}
fn dir(p: &Path) -> R<()> {
    fs::create_dir_all(p)?;
    if fs::symlink_metadata(p)?.file_attributes() & 1024 != 0 {
        return Err("Linked output directory".into());
    }
    Ok(())
}
fn write(p: &Path, data: &[u8]) -> R<()> {
    let tmp = p.with_extension(format!("{}.part", std::process::id()));
    let mut f = File::create_new(&tmp)?;
    let res = f.write_all(data);
    drop(f);
    if let Err(e) = res.and_then(|_| fs::rename(&tmp, p)) {
        let _ = fs::remove_file(tmp);
        return Err(e.into());
    }
    Ok(())
}
fn read(p: &Path) -> R<Vec<u8>> {
    if fs::symlink_metadata(p)?.file_attributes() & 1024 != 0 {
        return Err("Linked file".into());
    }
    let mut b = vec![];
    File::open(p)?.take(33554433).read_to_end(&mut b)?;
    if b.len() > 33554432 {
        return Err("File exceeds 32 MiB".into());
    }
    Ok(b)
}
fn walk(p: &Path, out: &mut Vec<PathBuf>, depth: u8) -> R<()> {
    if depth > 12 {
        return Ok(());
    }
    for e in fs::read_dir(p)? {
        let e = e?;
        if fs::symlink_metadata(e.path())?.file_attributes() & 1024 != 0 {
            continue;
        }
        let t = e.file_type()?;
        if t.is_dir() {
            walk(&e.path(), out, depth + 1)?
        } else if t.is_file() && e.file_name() == "item.json" {
            out.push(e.path())
        }
    }
    Ok(())
}
pub fn agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .proxy(
            std::env::var("HTTPS_PROXY")
                .ok()
                .and_then(|p| ureq::Proxy::new(&p).ok())
                .or_else(ureq::Proxy::try_from_env),
        )
        .https_only(true)
        .max_redirects(0)
        .timeout_global(Some(Duration::from_secs(50)))
        .build()
        .into()
}
pub fn get(a: &ureq::Agent, url: &str, s: &Shared) -> R<Vec<u8>> {
    for n in 0..4 {
        check(s)?;
        match a
            .get(url)
            .header("Accept", "application/json")
            .header("User-Agent", "CraftShelf/1.0 personal CAD library")
            .config()
            .http_status_as_error(false)
            .build()
            .call()
        {
            Ok(mut r) => {
                let code = r.status().as_u16();
                if code == 200 {
                    return Ok(r.body_mut().with_config().limit(33554432).read_to_vec()?);
                }
                if code == 429 || code == 401 || code == 403 {
                    return Err(
                        format!("HTTP {code}. Server requested a stop. Retry later.").into(),
                    );
                }
                if !(500..600).contains(&code) || n == 3 {
                    return Err(format!("HTTP {code}").into());
                }
            }
            Err(e) if n == 3 => return Err(e.into()),
            _ => (),
        }
        for _ in 0..(20 << n) {
            check(s)?;
            thread::sleep(Duration::from_millis(100))
        }
    }
    Err("Network failure".into())
}
fn category(x: &V) -> &str {
    x["category"].as_str().unwrap_or("Other")
}
pub fn valid(u: &str) -> bool {
    u.len() == 36
        && u.bytes().enumerate().all(|(i, c)| {
            if [8, 13, 18, 23].contains(&i) {
                c == 45
            } else {
                c.is_ascii_hexdigit()
            }
        })
}
pub enum Job {
    Scan,
    Local,
    Download(HashSet<String>),
}
struct Batch {
    names: HashSet<String>,
    page: usize,
    count: usize,
}
fn export(a: &V, hash: &str, dest: &Path, map: &mut HashMap<String, Batch>) -> R<usize> {
    if a["format"] != "cadcraft-library-item" {
        return Err("Unknown format".into());
    }
    let group = format!("Group-{}", clean(category(a)));
    let path = dest.join(&group);
    if !map.contains_key(&group) {
        dir(&path)?;
        let mut b = Batch {
            names: HashSet::new(),
            page: 0,
            count: 0,
        };
        for e in fs::read_dir(&path)? {
            let e = e?;
            if !e.file_type()?.is_dir() {
                continue;
            }
            let Some(i) = e
                .file_name()
                .to_string_lossy()
                .strip_prefix("Batch-")
                .and_then(|v| v.parse::<usize>().ok())
            else {
                continue;
            };
            let mut n = 0;
            for f in fs::read_dir(e.path())? {
                let f = f?;
                n += 1;
                if f.metadata()?.len() > 0 {
                    b.names.insert(f.file_name().to_string_lossy().into_owned());
                }
            }
            if i >= b.page {
                b.page = i;
                b.count = n
            }
        }
        map.insert(group.clone(), b);
    }
    let b = map.get_mut(&group).unwrap();
    let nm = format!(
        "{}-{}",
        clean(a["name"].as_str().unwrap_or("Item")),
        &hash[..10]
    );
    if ["glb", "dxf"]
        .iter()
        .any(|e| b.names.contains(&format!("{nm}.{e}")))
    {
        return Ok(0);
    }
    let (ext, data) = if let Some(buf) = glb(a, &nm) {
        ("glb", buf)
    } else {
        ("dxf", dxf(a, &nm).ok_or("No supported geometry")?)
    };
    if b.page == 0 || b.count >= 180 {
        b.page = b.page.checked_add(1).ok_or("Batch overflow")?;
        b.count = 0
    }
    let folder = path.join(format!("Batch-{:04}", b.page));
    dir(&folder)?;
    let name = format!("{nm}.{ext}");
    write(&folder.join(&name), &data)?;
    b.names.insert(name);
    b.count += 1;
    Ok(data.len())
}
fn input(a: &ureq::Agent, x: &V, library: &Path, s: &Shared) -> R<Vec<u8>> {
    let u = x["uuid"]
        .as_str()
        .filter(|u| valid(u))
        .ok_or("Invalid UUID")?;
    let v = x["version"].as_u64().ok_or("Invalid version")?;
    let mut p = library.to_owned();
    for part in ["Items", u, &v.to_string()] {
        p.push(part);
        dir(&p)?
    }
    let f = p.join("item.json");
    let h = p.join("item.sha256");
    if f.is_file() {
        let bytes = read(&f)?;
        if h.is_file() && format!("{:x}", Sha256::digest(&bytes)).as_bytes() != read(&h)? {
            return Err("Checksum mismatch".into());
        }
        return Ok(bytes);
    }
    let id = x["item_url"]
        .as_str()
        .and_then(|url| url.strip_prefix("https://getcadcraft.com/library/file/"))
        .and_then(|v| v.strip_suffix("/item.json"))
        .and_then(|v| v.parse::<u64>().ok());
    let url = if let Some(id) = id {
        format!("https://getcadcraft.com/library/file/{id}/item.json?dynamic=1")
    } else {
        format!("{API}/{u}/{v}/item.json?dynamic=1")
    };
    let bytes = get(a, &url, s)?;
    let item: V = serde_json::from_slice(&bytes)?;
    if item["uuid"] != u || item["version"] != v || item["format"] != "cadcraft-library-item" {
        return Err("Wrong response identity".into());
    }
    write(&f, &bytes)?;
    write(&h, format!("{:x}", Sha256::digest(&bytes)).as_bytes())?;
    thread::sleep(Duration::from_millis(450));
    Ok(bytes)
}
pub fn run(job: Job, lib: PathBuf, dest: PathBuf, s: Shared) -> R<()> {
    let a = agent();
    let cache = lib.join("CraftShelf-index.json");
    if matches!(job, Job::Scan) {
        dir(&lib)?;
        let mut rows = BTreeMap::new();
        let mut page = 1;
        loop {
            let data = get(
                &a,
                &format!("{API}?page={page}&per=100&openings=1&kind=all"),
                &s,
            )?;
            let root: V = serde_json::from_slice(&data)?;
            let d = &root["data"];
            let total = d["total"]
                .as_u64()
                .filter(|n| *n <= 100000)
                .ok_or("Invalid catalog count")?;
            let items = d["items"].as_array().ok_or("Catalog unavailable")?;
            if items.is_empty() || d["page"] != page {
                return Err("Unexpected catalog page".into());
            }
            for x in items {
                if let Some(u) = x["uuid"].as_str().filter(|u| valid(u)) {
                    if x["visibility"] == "public" && x["status"] != "withdrawn" {
                        rows.insert(u.to_owned(), x.clone());
                    }
                }
            }
            {
                let mut g = s.lock().unwrap();
                g.done = rows.len();
                g.total = total as usize;
                g.text = format!("Catalog page {page}");
            }
            if page
                * d["per"]
                    .as_u64()
                    .filter(|n| *n > 0 && *n <= 1000)
                    .ok_or("Invalid page size")?
                >= total
            {
                break;
            }
            page += 1;
            thread::sleep(Duration::from_millis(350))
        }
        let mut groups = BTreeMap::new();
        for x in rows.values() {
            *groups.entry(category(x).to_owned()).or_default() += 1
        }
        write(
            &cache,
            &serde_json::to_vec(&rows.into_values().collect::<Vec<_>>())?,
        )?;
        let mut g = s.lock().unwrap();
        g.groups = groups;
        g.text = format!(
            "{} unique listings • {} reported. Choose categories below.",
            g.done, g.total
        );
        return Ok(());
    }
    dir(&dest)?;
    let mut paths = vec![];
    let mut rows = vec![];
    if let Job::Download(cats) = job {
        rows = serde_json::from_slice::<Vec<V>>(&read(&cache)?)?;
        rows.retain(|x| cats.contains(category(x)))
    } else {
        walk(&lib, &mut paths, 0)?
    }
    let total = paths.len() + rows.len();
    if total == 0 {
        return Err("No items found. Choose the old Library folder or scan the catalog.".into());
    }
    let mut batches = HashMap::new();
    let mut log = File::create_new(
        dest.join(format!(
            "Report-{}.txt",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)?
                .as_millis()
        )),
    )?;
    let mut failures = 0;
    for i in 0..total {
        check(&s)?;
        let local = !paths.is_empty();
        let result = (|| -> R<usize> {
            let bytes = if local {
                read(&paths[i])?
            } else {
                input(&a, &rows[i], &lib, &s)?
            };
            failures = 0;
            let hash = format!("{:x}", Sha256::digest(&bytes));
            if local {
                let h = paths[i].with_extension("sha256");
                if h.exists() && read(&h)? != hash.as_bytes() {
                    return Err("Checksum mismatch".into());
                }
            }
            let x: V = serde_json::from_slice(&bytes)?;
            s.lock().unwrap().text = x["name"].as_str().unwrap_or("Converting").to_owned();
            let size = export(&x, &hash, &dest, &mut batches)?;
            writeln!(
                log,
                "{} | {} | {} | {}",
                &hash[..10],
                x["name"],
                x["license"],
                x["provenance"]
            )?;
            Ok(size)
        })();
        let mut g = s.lock().unwrap();
        g.total = total;
        g.done = i + 1;
        match result {
            Ok(0) => g.kept += 1,
            Ok(n) => {
                g.made += 1;
                g.bytes += n
            }
            Err(e) => {
                g.errors += 1;
                let id = if local {
                    paths[i].display().to_string()
                } else {
                    rows[i]["uuid"].to_string()
                };
                writeln!(log, "Skipped {id:?}: {e}")?;
                failures += 1;
                if e.to_string().contains("Server requested") || (!local && failures >= 5) {
                    return Err(e);
                }
            }
        }
    }
    s.lock().unwrap().text = "Finished. Open output and choose a Batch folder in BIMCraft.".into();
    Ok(())
}

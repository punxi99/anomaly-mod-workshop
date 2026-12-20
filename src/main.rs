#![windows_subsystem = "windows"]
use anyhow::{Context, Result, bail, ensure};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
#[cfg(windows)]
use std::os::windows::{fs::MetadataExt, process::CommandExt};
use std::{
    collections::{BTreeMap as Map, BTreeSet as Set},
    env,
    fs::{self, File},
    io::{self, Read, Write},
    path::{Path, PathBuf},
    process::Command,
};
use tempfile::{NamedTempFile, tempdir};
mod exchange;
mod install;
#[cfg(any(test, target_os = "macos"))]
mod native;
#[cfg(target_os = "macos")]
mod platform_mac;
mod ui;
fn native_mode(path: &Path) -> bool {
    cfg!(target_os = "macos") && !path.join("bin/AnomalyCoopDX11AVX.exe").is_file()
}

type Ids = Set<String>;
type Files = Map<String, Option<String>>;
#[cfg(windows)]
const ROOT: &str = r"C:\RayLinkGames\Anomaly\game";
const STATE: &str = ".anomaly-community-mods-v1";
const PACK: &[u8] = include_bytes!("../assets/pack.gz");
const REPO: &str = "https://raw.githubusercontent.com/punxi99/anomaly-mod-workshop";
const MODS: [(&str, &str, u64); 7] = [
    ("bhs", "Body Health System Redux", 6612076),
    ("sort", "Sorting Plus", 25883),
    ("skills", "Haruka Skill System", 131011),
    ("fdda", "Food, Drug and Drinks Animations", 195488634),
    ("sound", "Soundscape Overhaul 3.0", 355695647),
    ("sss", "Screen Space Shaders", 160300234),
    ("taskboard", "iTheon PDA Taskboard", 32719),
];
fn catalog() -> String {
    hash(PACK)[..12].to_uppercase()
}
fn hash(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}
fn valid(h: &str) -> bool {
    h.len() == 64 && h.bytes().all(|b| b.is_ascii_hexdigit())
}
fn digest(p: &Path) -> Result<String> {
    let mut h = Sha256::new();
    io::copy(
        &mut File::open(p).with_context(|| p.display().to_string())?,
        &mut h,
    )?;
    Ok(format!("{:x}", h.finalize()))
}
fn current(p: &Path) -> Result<Option<String>> {
    if p.try_exists()? {
        Ok(Some(digest(p)?))
    } else {
        Ok(None)
    }
}
#[cfg(target_os = "macos")]
fn settings() -> PathBuf {
    PathBuf::from(env::var_os("HOME").expect("HOME"))
        .join("Library/Application Support/Anomaly Workshop")
}
#[cfg(windows)]
fn settings() -> PathBuf {
    PathBuf::from(env::var_os("LOCALAPPDATA").unwrap()).join("RayLinkModSetup")
}
fn json<T: serde::de::DeserializeOwned>(p: &Path) -> Result<T> {
    let b = fs::read(p)?;
    Ok(serde_json::from_slice(
        b.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&b),
    )?)
}
fn atomic(p: &Path, mut src: impl Read) -> Result<()> {
    let dir = p.parent().context("Нет родительской папки")?;
    fs::create_dir_all(dir)?;
    let mut f = NamedTempFile::new_in(dir)?;
    io::copy(&mut src, &mut f)?;
    f.as_file().sync_all()?;
    f.persist(p)?;
    Ok(())
}
fn save(p: &Path, data: &impl Serialize) -> Result<()> {
    atomic(p, serde_json::to_vec(data)?.as_slice())
}
fn links(p: &Path) -> Result<()> {
    for path in p.ancestors() {
        if path.as_os_str().is_empty() {
            continue;
        }
        match fs::symlink_metadata(path) {
            Ok(m) => ensure!(
                {
                    #[cfg(windows)]
                    {
                        m.file_attributes() & 1024 == 0
                    }
                    #[cfg(target_os = "macos")]
                    {
                        !m.is_symlink()
                    }
                },
                "Переадресация пути {}",
                path.display()
            ),
            Err(e) if e.kind() == io::ErrorKind::NotFound => (),
            Err(e) => return Err(e.into()),
        }
    }
    Ok(())
}
fn shared(p: &str) -> bool {
    let s = p.to_lowercase();
    let q = s.as_str();
    if q == "meshes/dynamics/weapons/wpn_eat/food/wpn_eat_plate.ogf.bak" {
        return true;
    }
    if p.len() > 220
        || matches!(q, "configs/axr_options.ltx" | "configs/localization.ltx")
        || !q.contains('/')
    {
        return false;
    }
    let dirs =
        "anims configs levels materials meshes particles scripts shaders sounds textures spawns";
    let exts = "ogg script dds ltx ogf xml thm ps h anm omf vs ini s snd_env lua ppe json pg pe ds hs bmp tga spawn level geom cform xr ogm seq anm2 object bones details ai graph hom dm wav";
    dirs.split_whitespace()
        .any(|a| Some(a) == q.split('/').next())
        && exts
            .split_whitespace()
            .any(|a| Some(a) == q.rsplit('.').next())
        && q.split('/').all(|c| {
            let n = c.split('.').next().unwrap();
            !c.is_empty()
                && !c.starts_with('.')
                && !c.ends_with(['.', ' '])
                && !c
                    .chars()
                    .any(|x| x.is_control() || "\\:*?\"<>|".contains(x))
                && !matches!(n, "con" | "prn" | "aux" | "nul")
                && !((n.starts_with("lpt") || n.starts_with("com"))
                    && n.chars().count() == 4
                    && n.chars().last().unwrap().is_numeric())
        })
}
fn game(root: &Path, p: &str) -> Result<PathBuf> {
    ensure!(shared(p), "Недопустимый путь {p}");
    let dest = root.join("gamedata").join(p);
    links(&dest)?;
    Ok(dest)
}
fn check_ids(ids: &Ids) -> Result<()> {
    ensure!(
        ids.iter().all(|id| MODS.iter().any(|m| m.0 == id)),
        "Неизвестный мод"
    );
    Ok(())
}
fn encode(ids: &Ids) -> Result<String> {
    check_ids(ids)?;
    ensure!(!ids.is_empty(), "Выберите моды");
    Ok(format!(
        "RLM1-{}-{}",
        catalog(),
        MODS.iter()
            .filter(|m| ids.contains(m.0))
            .map(|m| m.0.to_uppercase())
            .collect::<Vec<_>>()
            .join(".")
    ))
}
fn decode(raw: &str) -> Result<Ids> {
    let s = raw.trim().to_uppercase();
    let body = s
        .strip_prefix(&format!("RLM1-{}-", catalog()))
        .context("Неверный код или другая версия каталога")?;
    let ids: Ids = body.split('.').map(str::to_lowercase).collect();
    ensure!(ids.len() == body.split('.').count(), "Повтор мода");
    check_ids(&ids)?;
    Ok(ids)
}
#[derive(Deserialize)]
struct Asset {
    r#mod: String,
    path: String,
    src: String,
    sha: String,
    original: Option<String>,
    #[serde(default)]
    easy: bool,
}
#[derive(Deserialize)]
struct Archive {
    name: String,
    file: String,
    id: u32,
    sha: String,
}
#[derive(Deserialize)]
struct Pack {
    engine: String,
    archives: Vec<Archive>,
    files: Vec<Asset>,
}
fn pack() -> Pack {
    serde_json::from_reader(flate2::read::GzDecoder::new(PACK)).unwrap()
}
fn baseline() -> Result<Map<String, String>> {
    Ok(serde_json::from_reader(flate2::read::GzDecoder::new(
        &include_bytes!("../assets/baseline.gz")[..],
    ))?)
}
#[derive(Serialize, Deserialize, Clone)]
struct Change {
    path: String,
    before: Option<String>,
    after: Option<String>,
}
struct Job {
    root: PathBuf,
    cache: PathBuf,
    ids: Ids,
    pack: Pack,
    log: Box<dyn Fn(&str) + Send>,
}
impl Job {
    fn say(&self, s: impl AsRef<str>) {
        (self.log)(s.as_ref())
    }
    fn installed(&self) -> Result<Ids> {
        let mut ids: Ids = MODS.iter().map(|m| m.0.to_owned()).collect();
        for a in &self.pack.files {
            if ids.contains(&a.r#mod)
                && current(&game(&self.root, &a.path)?)?.as_ref() != Some(&a.sha)
            {
                ids.remove(&a.r#mod);
            }
        }
        Ok(ids)
    }
}
fn options(rest: &[String]) -> Result<Option<Ids>> {
    let mut only: Option<Ids> = None;
    let mut i = 0;
    while i < rest.len() {
        let s = rest[i].as_str();
        if s == "--only" {
            ensure!(only.is_none(), "Параметр --only указан дважды");
            let list = rest.get(i + 1).context("--only требует список модов")?;
            ensure!(!list.starts_with("--"), "--only требует список модов");
            let ids: Ids = list
                .split(',')
                .map(|s| s.trim().to_lowercase())
                .filter(|s| !s.is_empty())
                .collect();
            ensure!(!ids.is_empty(), "--only требует хотя бы один мод");
            check_ids(&ids)?;
            only = Some(ids);
            i += 2;
        } else if s == "--taskboard" {
            i += 1;
        } else if s.starts_with("--") {
            bail!("Неизвестный параметр {s}");
        } else {
            i += 1;
        }
    }
    Ok(only)
}
fn main() -> Result<()> {
    let a: Vec<_> = env::args().collect();
    if a.len() == 1 {
        return ui::start();
    }
    ensure!(a.len() >= 5, "action game cache log [option]");
    links(Path::new(&a[4])).context("Журнал не должен проходить через символические ссылки")?;
    let log = std::sync::Mutex::new(File::create(&a[4])?);
    let only = options(&a[5..])?;
    ensure!(
        only.is_none() || matches!(a[1].as_str(), "check" | "download" | "install"),
        "--only доступен только для check, download, install"
    );
    let ids: Ids = match only {
        Some(ids) => ids,
        None => MODS
            .iter()
            .filter(|m| m.0 != "taskboard" || a.iter().any(|s| s == "--taskboard"))
            .map(|m| m.0.into())
            .collect(),
    };
    let j = Job {
        root: PathBuf::from(&a[2]),
        cache: PathBuf::from(&a[3]),
        ids,
        pack: pack(),
        log: Box::new(move |s| {
            let _ = writeln!(log.lock().unwrap(), "{s}");
        }),
    };
    let arg = a
        .get(5)
        .map(Path::new)
        .filter(|p| !p.to_string_lossy().starts_with("--"));
    let r = j.run(&a[1], arg);
    if let Err(e) = &r {
        j.say(format!("Ошибка — {e:#}"))
    }
    r.map(|_| ())
}
#[cfg(test)]
mod tests;

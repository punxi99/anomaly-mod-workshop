use super::*;
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Channel {
    tag: String,
    catalog: String,
    index_bytes: u64,
    index_sha256: String,
}
#[derive(Deserialize)]
pub struct Index {
    format: u32,
    catalog: String,
    groups: Map<String, String>,
    overrides: Vec<Custom>,
}
#[derive(Deserialize)]
struct Custom {
    path: String,
    sha: Option<String>,
    size: u64,
}
#[derive(Deserialize, Serialize)]
struct Manifest {
    format: String,
    catalog: Option<String>,
    mods: Option<Vec<String>>,
    files: Vec<Change>,
}
pub struct Plan {
    pub targets: Files,
    pub custom: Map<String, u64>,
    pub ids: Ids,
    pub remote: String,
}
impl Plan {
    pub fn new(pack: &Pack, ids: Ids) -> Result<Self> {
        check_ids(&ids)?;
        let mut targets = Files::new();
        for a in &pack.files {
            if ids.contains(&a.r#mod) {
                targets.insert(a.path.clone(), Some(a.sha.clone()));
            }
        }
        Ok(Self {
            targets,
            ids,
            custom: Map::new(),
            remote: String::new(),
        })
    }
    pub fn index(pack: &Pack, index: Index, url: String) -> Result<Self> {
        ensure!(
            index.format == 1 && index.catalog == catalog() && index.groups.contains_key("host"),
            "Индекс не подходит для b73"
        );
        let ids = index
            .groups
            .keys()
            .filter(|x| *x != "host")
            .cloned()
            .collect();
        let mut plan = Self::new(pack, ids)?;
        plan.remote = url;
        let mut known: Map<_, _> = plan
            .targets
            .keys()
            .map(|s| (s.to_lowercase(), s.clone()))
            .collect();
        for f in index.overrides {
            ensure!(
                shared(&f.path)
                    && f.size <= 33554432
                    && f.sha.as_ref().map_or(f.size == 0, |h| valid(h)),
                "Повреждён индекс"
            );
            let key = known.entry(f.path.to_lowercase()).or_insert(f.path).clone();
            ensure!(
                plan.custom.insert(key.clone(), f.size).is_none(),
                "Повтор пути"
            );
            plan.targets.insert(key, f.sha);
        }
        let owners: Map<_, _> = pack
            .files
            .iter()
            .filter(|a| plan.ids.contains(&a.r#mod))
            .map(|a| (a.path.as_str(), a.r#mod.as_str()))
            .collect();
        for (id, want) in index.groups {
            let mut body = String::new();
            for (p, h) in &plan.targets {
                if *owners.get(p.as_str()).unwrap_or(&"host") == id {
                    body.push_str(p);
                    body.push('\0');
                    body.push_str(h.as_deref().unwrap_or("-"));
                    body.push('\n');
                }
            }
            ensure!(hash(body.as_bytes()) == want, "Ошибка SHA-256 группы {id}");
        }
        Ok(plan)
    }
}
#[cfg(target_os = "macos")]
pub fn tool(name: &str) -> Command {
    Command::new(match name {
        "tar.exe" => "/usr/bin/tar",
        "curl.exe" => "/usr/bin/curl",
        _ => unreachable!(),
    })
}
#[cfg(windows)]
pub fn tool(name: &str) -> Command {
    let mut cmd = Command::new(
        PathBuf::from(env::var_os("SystemRoot").unwrap())
            .join("System32")
            .join(name),
    );
    cmd.creation_flags(0x08000000);
    cmd
}
fn get(url: &str, dest: &Path, max: u64, session: Option<(&Path, &str)>) -> Result<()> {
    let mut c = tool("curl.exe");
    c.args([
        "-q",
        "-fsSL",
        "--proto",
        "=https",
        "--connect-timeout",
        "15",
        "--max-time",
        "900",
        "--retry",
        "2",
        "--max-filesize",
        &max.to_string(),
        "-A",
        "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AnomalyWorkshop/2",
    ]);
    if let Some((jar, r)) = session {
        c.arg("-b").arg(jar).arg("-c").arg(jar).args(["-e", r]);
    }
    let o = c.arg("-o").arg(dest).arg(url).output()?;
    ensure!(
        o.status.success(),
        "Ошибка загрузки {url} — {}",
        String::from_utf8_lossy(&o.stderr)
    );
    ensure!(dest.metadata()?.len() <= max, "Превышен размер файла");
    Ok(())
}
pub fn verified(url: &str, dest: &Path, size: u64, sha: &str) -> Result<()> {
    ensure!(valid(sha), "Неверная сумма");
    get(url, dest, size.max(1), None)?;
    ensure!(
        dest.metadata()?.len() == size && digest(dest)? == sha,
        "Несовпадение SHA-256 у {url}"
    );
    Ok(())
}
impl Job {
    pub fn published(&self) -> Result<Plan> {
        let dir = tempdir()?;
        let p = dir.path().join("channel.json");
        self.say("Проверяю выпуск на GitHub…");
        get(
            &format!("{REPO}/main/packages/b73/channel.json"),
            &p,
            8192,
            None,
        )?;
        let c: Channel = json(&p)?;
        let v = c
            .tag
            .strip_prefix('v')
            .unwrap_or("")
            .split('.')
            .collect::<Vec<_>>();
        ensure!(
            v.len() == 3
                && v.iter().all(|n| !n.is_empty()
                    && n.len() <= 5
                    && n.bytes().all(|x| x.is_ascii_digit()))
                && c.catalog == catalog()
                && (1..=2097152).contains(&c.index_bytes),
            "Обновите мастерскую. Канал несовместим."
        );
        self.say(format!("Сборка хоста {} · RayLink b73", c.tag));
        let base = format!("{REPO}/{}/packages/b73", c.tag);
        verified(
            &format!("{base}/index.json"),
            &p,
            c.index_bytes,
            &c.index_sha256,
        )?;
        Plan::index(&self.pack, json(&p)?, base)
    }
    pub fn fetch(&self, a: &Archive) -> Result<PathBuf> {
        let (_, name, size) = MODS.iter().find(|m| m.0 == a.name).unwrap();
        let dest = self.cache.join(&a.file);
        links(&dest)?;
        if current(&dest)?.as_ref() == Some(&a.sha) {
            self.say(format!("Кэш проверен · {name}"));
            return Ok(dest);
        }
        fs::create_dir_all(&self.cache)?;
        let tmp = tempfile::tempdir_in(&self.cache)?;
        let p = tmp.path().join("archive");
        self.say(format!("Скачиваю {name}…"));
        if a.id == 0 {
            verified(
                "https://codeload.github.com/lTheon/iTheon-PDA-Taskboard/zip/0144d3066a86db3af07f943edc06d7dba658359a",
                &p,
                *size,
                &a.sha,
            )?;
        } else {
            let url = format!("https://www.moddb.com/addons/start/{}", a.id);
            let jar = tmp.path().join("cookies");
            get(&url, &p, 4194304, Some((&jar, "https://www.moddb.com/")))?;
            let html = fs::read_to_string(&p)?;
            let prefix = format!("/downloads/mirror/{}/", a.id);
            let mirror = html
                .split(['"', '\''])
                .find(|s| {
                    s.starts_with(&prefix)
                        && s[prefix.len()..]
                            .bytes()
                            .all(|c| c.is_ascii_hexdigit() || c == b'/')
                })
                .context("ModDB не вернул зеркало. Поместите оригинальный архив в кэш.")?;
            get(
                &format!("https://www.moddb.com{mirror}"),
                &p,
                *size,
                Some((&jar, &url)),
            )?;
            ensure!(
                p.metadata()?.len() == *size && digest(&p)? == a.sha,
                "Архив не совпадает с каталогом · {name}"
            );
        }
        fs::rename(p, &dest)?;
        Ok(dest)
    }
    pub fn export(&self, path: &Path) -> Result<()> {
        let dir = path
            .parent()
            .context("Укажите полный путь ZIP")?
            .canonicalize()?;
        ensure!(
            !dir.starts_with(self.root.canonicalize()?) && !path.exists(),
            "Выберите новое имя ZIP вне игры"
        );
        let mut base: Map<_, _> = baseline()?
            .into_iter()
            .filter(|(p, _)| shared(p))
            .map(|(p, h)| (p.to_lowercase(), (p, h)))
            .collect();
        let mut local = Map::new();
        let game_dir = self.root.join("gamedata");
        for ent in walkdir::WalkDir::new(&game_dir) {
            let e = ent?;
            links(e.path())?;
            if !e.file_type().is_file() {
                continue;
            }
            let p = e
                .path()
                .strip_prefix(&game_dir)?
                .to_string_lossy()
                .replace('\\', "/");
            if shared(&p) {
                local.insert(p.to_lowercase(), (p, digest(e.path())?));
            }
        }
        let missing = base.keys().filter(|k| !local.contains_key(*k)).count();
        ensure!(
            missing * 2 < base.len(),
            "Не найдено {missing} файлов b73. Проверьте папку игры перед экспортом."
        );
        let ids: Ids = self
            .pack
            .files
            .iter()
            .filter(|a| {
                let k = a.path.to_lowercase();
                local.get(&k).is_some_and(|x| x.1 == a.sha)
                    && base.get(&k).is_none_or(|x| x.1 != a.sha)
            })
            .map(|a| a.r#mod.clone())
            .collect();
        for a in &self.pack.files {
            if ids.contains(&a.r#mod) {
                base.insert(a.path.to_lowercase(), (a.path.clone(), a.sha.clone()));
            }
        }
        let mut tmp = NamedTempFile::new_in(&dir)?;
        let mut z = ZipWriter::new(&mut tmp);
        let mut files = vec![];
        for (k, (p, h)) in local {
            let old = base.remove(&k).map(|x| x.1);
            if old.as_ref() == Some(&h) {
                continue;
            }
            let b = fs::read(game(&self.root, &p)?)?;
            ensure!(hash(&b) == h, "Изменён {p}");
            z.start_file(format!("gamedata/{p}"), SimpleFileOptions::default())?;
            z.write_all(&b)?;
            files.push(Change {
                path: p,
                before: old,
                after: Some(h),
            });
        }
        for (_, (p, h)) in base {
            files.push(Change {
                path: p,
                before: Some(h),
                after: None,
            });
        }
        self.say(format!(
            "Модов {} · правок и удалений {}",
            ids.len(),
            files.len()
        ));
        z.start_file("manifest.json", SimpleFileOptions::default())?;
        serde_json::to_writer(
            &mut z,
            &Manifest {
                format: "raylink-b73-v2".into(),
                catalog: Some(catalog()),
                mods: Some(ids.into_iter().collect()),
                files,
            },
        )?;
        z.finish()?;
        tmp.persist_noclobber(path)?;
        Ok(())
    }
    pub fn import(&self, path: &Path, stage: &Path) -> Result<Plan> {
        let mut z = ZipArchive::new(File::open(path)?)?;
        ensure!(z.len() <= 50000, "Слишком большой ZIP");
        let mut raw = vec![];
        z.by_name("manifest.json")?
            .take(8000001)
            .read_to_end(&mut raw)?;
        ensure!(raw.len() <= 8000000, "Слишком большой манифест");
        let m: Manifest = serde_json::from_slice(&raw)?;
        let mods = match m.format.as_str() {
            "raylink-b73-v1" => vec![],
            "raylink-b73-v2" if m.catalog == Some(catalog()) => m.mods.context("Нет каталога")?,
            _ => bail!("Несовместимый ZIP"),
        };
        let n = mods.len();
        let mut plan = Plan::new(&self.pack, mods.into_iter().collect())?;
        ensure!(n == plan.ids.len(), "Дубликат мода");
        let mut known: Map<_, _> = plan
            .targets
            .keys()
            .map(|p| (p.to_lowercase(), p.clone()))
            .collect();
        let base: Map<_, _> = baseline()?
            .into_iter()
            .map(|(p, h)| (p.to_lowercase(), h))
            .collect();
        let mut count = 1;
        let mut total = 0;
        for c in m.files {
            ensure!(shared(&c.path), "Недопустимый путь {}", c.path);
            let k = c.path.to_lowercase();
            let p = known.entry(k.clone()).or_insert(c.path.clone()).clone();
            ensure!(
                plan.custom.insert(p.clone(), 0).is_none()
                    && c.before.as_ref()
                        == plan
                            .targets
                            .get(&p)
                            .and_then(Option::as_ref)
                            .or(base.get(&k))
                    && c.after != c.before,
                "Конфликт манифеста {p}"
            );
            if let Some(h) = &c.after {
                let f = z.by_name(&format!("gamedata/{}", c.path))?;
                let len = f.size();
                ensure!(len <= 1 << 30 && valid(h), "Неверный размер или сумма");
                total += len;
                ensure!(total <= 16u64 << 30, "Слишком большой ZIP");
                let dest = stage.join(&p);
                atomic(&dest, f.take(len + 1))?;
                ensure!(
                    dest.metadata()?.len() == len && digest(&dest)? == *h,
                    "Повреждён {p}"
                );
                count += 1;
            }
            plan.targets.insert(p, c.after);
        }
        ensure!(count == z.len(), "Лишние файлы ZIP");
        Ok(plan)
    }
}

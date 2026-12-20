//! Native Apple engine. Separate profile, immutable mod directories, atomic load order.
use super::*;
use serde_json::json;
#[derive(Deserialize)]
struct Data {
    files: Vec<Entry>,
}
#[derive(Deserialize)]
struct Entry {
    path: String,
    size: u64,
    required: bool,
}
pub fn validate(root: &Path) -> Result<()> {
    let data: Data = serde_json::from_slice(include_bytes!("../assets/native.json"))?;
    ensure!(
        root.is_absolute() && root.join("db").is_dir(),
        "Выберите папку Anomaly 1.5.3 с каталогом db"
    );
    for f in data.files.iter().filter(|e| e.required) {
        let p = root.join(&f.path);
        ensure!(
            p.metadata().is_ok_and(|m| m.is_file() && m.len() == f.size),
            "Проверьте Anomaly 1.5.3 · отсутствует или отличается {}",
            f.path
        );
    }
    Ok(())
}
#[derive(Serialize, Deserialize, Default, Clone, PartialEq, Debug)]
struct List {
    schema: u8,
    mods: Vec<Item>,
}
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
struct Item {
    id: String,
    enabled: bool,
}
impl List {
    fn read(path: &Path) -> Result<Self> {
        links(path)?;
        if !path.try_exists()? {
            return Ok(Self {
                schema: 1,
                mods: vec![],
            });
        }
        let v: Self = json(path)?;
        ensure!(
            v.schema == 1
                && v.mods
                    .iter()
                    .all(|i| MODS.iter().any(|m| i.id == folder(m.0))),
            "Неизвестный формат профиля мастерской"
        );
        Ok(v)
    }
    fn write(&self, dir: &Path) -> Result<()> {
        let p = dir.join("modlist.json");
        links(&p)?;
        save(&p, self)
    }
    fn replace(&self, dir: &Path) -> Result<()> {
        let p = dir.join("modlist.json");
        let old = Self::read(&p)?;
        if self == &old {
            return Ok(());
        }
        let backup = dir.parent().unwrap().join("previous.json");
        links(&backup)?;
        let previous = Self::read(&backup).unwrap_or_default();
        save(&backup, &old)?;
        if let Err(e) = save(&p, self) {
            let _ = save(&backup, &previous);
            return Err(e);
        }
        Ok(())
    }
    fn ids(&self) -> Ids {
        MODS.iter()
            .filter(|m| self.mods.iter().any(|i| i.id == folder(m.0) && i.enabled))
            .map(|m| m.0.to_owned())
            .collect()
    }
}
fn folder(id: &str) -> String {
    format!("workshop-{}-{id}", catalog().to_lowercase())
}
impl Job {
    fn check_mod(&self, dir: &Path, id: &str) -> Result<()> {
        let meta = dir.join("mod.json");
        links(&meta)?;
        ensure!(meta.is_file(), "Мод {id} ещё не установлен");
        let m: serde_json::Value = json(&meta)?;
        ensure!(
            m["schema"] == 1 && m["id"] == folder(id),
            "Повреждён mod.json · {id}"
        );
        ensure!(
            self.pack
                .archives
                .iter()
                .find(|a| a.name == id)
                .is_some_and(|a| m["source"]["sha256"] == a.sha.as_str()),
            "mod.json ссылается на другой архив · {id}"
        );
        let content = dir.join("content");
        let files: Vec<_> = self.pack.files.iter().filter(|a| a.r#mod == id).collect();
        for f in &files {
            let dest = game(&content, &f.path)?;
            ensure!(
                current(&dest)?.as_ref() == Some(&f.sha),
                "Изменён файл {} · {}",
                id,
                f.path
            );
        }
        let root = content.join("gamedata");
        let mut extra = vec![];
        for e in walkdir::WalkDir::new(&root) {
            let e = e?;
            links(e.path())?;
            if !e.file_type().is_file() {
                continue;
            }
            let rel = e
                .path()
                .strip_prefix(&root)?
                .to_string_lossy()
                .replace('\\', "/");
            if !files.iter().any(|f| f.path == rel) {
                extra.push(rel);
            }
        }
        ensure!(
            extra.is_empty(),
            "Лишние файлы в моде {} · {}",
            id,
            extra.join(", ")
        );
        ensure!(
            m["file_count"].as_u64() == Some(files.len() as u64),
            "Не совпало число файлов · {id}"
        );
        Ok(())
    }
    fn add_mod(&self, dir: &Path, id: &str, name: &str) -> Result<()> {
        let slug = folder(id);
        let dest = dir.join(&slug);
        links(&dest)?;
        if dest.try_exists()? {
            match self.check_mod(&dest, id) {
                Ok(()) => return Ok(()),
                Err(e) => {
                    let stamp = std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .map_or(0, |d| d.as_millis());
                    self.say(format!("Пересобираю {id} · {e:#}"));
                    fs::rename(&dest, dir.join(format!("{slug}.broken-{stamp}")))?;
                }
            }
        }
        let temp = tempfile::Builder::new()
            .prefix("staging-")
            .tempdir_in(dir.parent().unwrap())?;
        let content = temp.path().join("content/gamedata");
        fs::create_dir_all(&content)?;
        let plan = exchange::Plan::new(&self.pack, Ids::from([id.to_owned()]))?;
        let files: Vec<_> = plan
            .targets
            .iter()
            .map(|(p, h)| Change {
                path: p.clone(),
                before: None,
                after: h.clone(),
            })
            .collect();
        self.prepare(&content, &files, &plan)?;
        let mut size = 0;
        for f in &files {
            size += content.join(&f.path).metadata()?.len();
        }
        let sha = &self
            .pack
            .archives
            .iter()
            .find(|a| a.name == id)
            .unwrap()
            .sha;
        let stamp = Command::new("/bin/date")
            .args(["-u", "+%Y-%m-%dT%H:%M:%SZ"])
            .output()
            .ok()
            .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_owned())
            .unwrap_or_default();
        let meta = json!({"schema":1,"id":slug,"name":name,"version":catalog(),"source":{"kind":"archive","sha256":sha},"installed_at":stamp,"file_count":files.len(),"size_bytes":size});
        save(&temp.path().join("mod.json"), &meta)?;
        fs::rename(temp.path(), dest)?;
        Ok(())
    }
    pub fn profile(&self, action: &str, state: &Path) -> Result<Option<String>> {
        let dir = state.join("Mods");
        links(&dir)?;
        let list = |dir: &Path| List::read(&dir.join("modlist.json"));
        match action {
            "installed" => return Ok(Some(encode(&list(&dir)?.ids())?)),
            "check" => {
                let active = list(&dir)?;
                for id in &self.ids {
                    self.check_mod(&dir.join(folder(id)), id)?;
                }
                self.say(format!(
                    "Проверено модов {} · активно {}",
                    self.ids.len(),
                    active.ids().len()
                ));
            }
            "install" => {
                check_ids(&self.ids)?;
                fs::create_dir_all(&dir)?;
                let mut new = List {
                    schema: 1,
                    mods: vec![],
                };
                for (id, name, _) in MODS {
                    if self.ids.contains(id) {
                        self.add_mod(&dir, id, name).with_context(|| {
                            format!("Мод {name} недоступен. Активный список не изменён, уже подготовленные файлы сохранены")
                        })?;
                        new.mods.push(Item {
                            id: folder(id),
                            enabled: true,
                        });
                    }
                }
                new.replace(&dir)?;
                self.say(format!(
                    "Профиль сохранён · включено модов {}",
                    new.mods.len()
                ));
            }
            "restore" => {
                let prev = state.join("previous.json");
                ensure!(prev.is_file(), "Нет предыдущего набора");
                let old = List::read(&prev)?;
                for id in old.ids() {
                    self.check_mod(&dir.join(folder(&id)), &id)?;
                }
                old.write(&dir)?;
                self.say("Восстановлен предыдущий набор модов");
            }
            "status" => {
                let ids = list(&dir)?.ids();
                self.say(format!(
                    "Активный набор · {}",
                    if ids.is_empty() {
                        "без модов".into()
                    } else {
                        ids.into_iter().collect::<Vec<_>>().join(", ")
                    }
                ));
            }
            #[cfg(target_os = "macos")]
            "play" | "clean" => {
                fs::create_dir_all(&dir)?;
                if action == "play" {
                    for id in list(&dir)?.ids() {
                        self.check_mod(&dir.join(folder(&id)), &id)?;
                    }
                }
                crate::platform_mac::launch(&self.root, state, action == "clean")?;
                self.say("Запущена Anomaly 1.5.3");
            }
            _ => bail!("Эта операция доступна только в папке RayLink b73"),
        }
        Ok(None)
    }
}

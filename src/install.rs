use super::*;
#[cfg(target_os = "macos")]
pub use crate::platform_mac::{Lock, closed, lock};
use exchange::{Plan, tool};
#[cfg(windows)]
pub use win::{Lock, closed, lock};
#[cfg(windows)]
mod win {
    use super::*;
    use windows_sys::Win32::{
        Foundation::*,
        System::{Diagnostics::ToolHelp::*, Threading::*},
    };
    pub struct Lock(HANDLE);
    impl Drop for Lock {
        fn drop(&mut self) {
            unsafe {
                ReleaseMutex(self.0);
                CloseHandle(self.0);
            }
        }
    }
    pub fn lock(name: &str) -> Result<Lock> {
        unsafe {
            let n: Vec<u16> = name.encode_utf16().chain([0]).collect();
            let h = CreateMutexW(std::ptr::null(), 0, n.as_ptr());
            ensure!(!h.is_null(), "Нет доступа к блокировке");
            if !matches!(WaitForSingleObject(h, 500), WAIT_OBJECT_0 | WAIT_ABANDONED) {
                CloseHandle(h);
                bail!("Мастерская уже занята")
            }
            Ok(Lock(h))
        }
    }
    pub fn closed() -> Result<()> {
        unsafe {
            let h = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
            ensure!(h != INVALID_HANDLE_VALUE, "Не удалось проверить процессы");
            let mut e: PROCESSENTRY32W = std::mem::zeroed();
            e.dwSize = std::mem::size_of_val(&e) as u32;
            let mut ok = Process32FirstW(h, &mut e);
            let mut running = false;
            while ok != 0 {
                if String::from_utf16_lossy(&e.szExeFile)
                    .trim_end_matches('\0')
                    .eq_ignore_ascii_case("AnomalyCoopDX11AVX.exe")
                {
                    running = true;
                    break;
                }
                ok = Process32NextW(h, &mut e);
            }
            CloseHandle(h);
            ensure!(!running, "Сначала закройте Anomaly");
            Ok(())
        }
    }
}
#[derive(Serialize, Deserialize)]
struct Record {
    transaction: String,
    files: Vec<Change>,
    #[serde(default)]
    receipt: Option<Change>,
}
#[cfg(target_os = "macos")]
fn move_cache(_: &Path, _: &Job) -> Result<()> {
    Ok(())
}
#[cfg(windows)]
fn move_cache(root: &Path, job: &Job) -> Result<()> {
    let Ok(cfg) = fs::read_to_string(root.join("fsgame_a.ltx")) else {
        return Ok(());
    };
    let Some(line) = cfg
        .lines()
        .find(|l| l.trim_start().starts_with("$app_data_root$"))
    else {
        return Ok(());
    };
    let path = PathBuf::from(line.rsplit('|').next().unwrap().trim());
    if path.starts_with(root)
        || path.starts_with(PathBuf::from(env::var_os("APPDATA").unwrap()).join("RayLink/profiles"))
    {
        let old = path.join("shaders_cache");
        if old.is_dir() {
            ensure!(
                !path
                    .components()
                    .any(|c| c == std::path::Component::ParentDir),
                "Некорректный профиль"
            );
            links(&old)?;
            fs::rename(
                old,
                path.join(format!("shaders_cache.before-mods-{}", stamp())),
            )?;
            job.say("Кэш шейдеров сохранён рядом с профилем");
        }
    }
    Ok(())
}
fn stamp() -> String {
    format!(
        "{:032x}",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    )
}
impl Job {
    fn validate(&self) -> Result<Lock> {
        ensure!(
            self.root.is_absolute()
                && self.root.join("fsgame.ltx").is_file()
                && self.root.join("gamedata").is_dir(),
            "Выберите папку game установленной Anomaly b73"
        );
        links(&self.root.join("gamedata"))?;
        links(&self.root.join(STATE))?;
        ensure!(
            digest(&self.root.join("bin/AnomalyCoopDX11AVX.exe"))? == self.pack.engine,
            "Движок не совпадает с RayLink b73"
        );
        let name = self
            .root
            .canonicalize()?
            .to_string_lossy()
            .trim_start_matches(r"\\?\")
            .to_uppercase();
        lock(&format!(
            "RayLinkCommunityMods-{}",
            hash(name.as_bytes()).to_uppercase()
        ))
    }
    pub(crate) fn prepare(&self, stage: &Path, changes: &[Change], plan: &Plan) -> Result<()> {
        let needed: Ids = changes
            .iter()
            .filter(|c| c.after.is_some() && !plan.custom.contains_key(&c.path))
            .map(|c| c.path.clone())
            .collect();
        for a in &self.pack.archives {
            let list: Vec<_> = self
                .pack
                .files
                .iter()
                .filter(|f| f.r#mod == a.name && needed.contains(&f.path))
                .collect();
            if list.is_empty() {
                continue;
            }
            let archive = self.fetch(a)?;
            let tmp = tempdir()?;
            let private = tmp.path().join("archive.bin");
            fs::copy(&archive, &private)?;
            ensure!(
                digest(&private)? == a.sha,
                "Архив изменился при установке · {}",
                a.file
            );
            let outdir = tmp.path().join("out");
            fs::create_dir(&outdir)?;
            self.say(format!("Распаковка {} · {} файлов", a.name, list.len()));
            let out = tool("tar.exe")
                .arg("-xf")
                .arg(&private)
                .arg("-C")
                .arg(&outdir)
                .output()?;
            ensure!(
                out.status.success(),
                "Ошибка распаковки {}",
                String::from_utf8_lossy(&out.stderr)
            );
            for f in list {
                let src = outdir.canonicalize()?.join(&f.src);
                links(&src)?;
                let dest = stage.join(&f.path);
                fs::create_dir_all(dest.parent().unwrap())?;
                if f.easy {
                    let mut b = fs::read(&src)?;
                    let s = b"local easyhealing=false";
                    while let Some(i) = b.windows(s.len()).position(|v| v == s) {
                        b.splice(i..i + s.len(), b"local easyhealing=true".iter().copied());
                    }
                    fs::write(&dest, b)?;
                } else {
                    fs::copy(&src, &dest)?;
                }
                ensure!(
                    digest(&dest)? == f.sha,
                    "Содержимое архива не совпало · {}",
                    f.path
                );
            }
        }
        if !plan.remote.is_empty() {
            for c in changes {
                if let (Some(size), Some(h)) = (plan.custom.get(&c.path), &c.after) {
                    self.say(format!("Правка хоста · {}", c.path));
                    let dest = stage.join(&c.path);
                    fs::create_dir_all(dest.parent().unwrap())?;
                    exchange::verified(&format!("{}/files/{h}", plan.remote), &dest, *size, h)?;
                }
            }
        }
        Ok(())
    }
    fn restore(&self, state: &Path, pending: bool) -> Result<()> {
        let file = state.join(if pending {
            "rust-pending.json"
        } else {
            "rust-last.json"
        });
        links(&file)?;
        ensure!(file.is_file(), "Нет операции Rust для отката");
        let record: Record = json(&file)?;
        let id = &record.transaction;
        ensure!(
            id.len() == 32 && id.bytes().all(|c| c.is_ascii_hexdigit()),
            "Повреждён журнал"
        );
        let dir = state.join(format!("before-sync-{id}"));
        let receipt = state.join("host-files.json");
        links(&receipt)?;
        let saved = dir.join("receipt.json");
        if let Some(c) = &record.receipt {
            let now = current(&receipt)?;
            ensure!(
                now == c.before || now == c.after,
                "После установки изменился журнал хоста"
            );
            if let Some(h) = &c.before {
                links(&saved)?;
                ensure!(digest(&saved)? == *h, "Повреждена копия журнала");
            }
        }
        for c in &record.files {
            let p = game(&self.root, &c.path)?;
            let now = current(&p)?;
            if now == c.before {
                continue;
            }
            ensure!(now == c.after, "Файл изменён после установки · {}", c.path);
            if let Some(h) = &c.before {
                let backup = dir.join(&c.path);
                links(&backup)?;
                ensure!(digest(&backup)? == *h, "Повреждена копия · {}", c.path);
            }
        }
        closed()?;
        for c in &record.files {
            let p = game(&self.root, &c.path)?;
            let now = current(&p)?;
            if now == c.before {
                continue;
            }
            ensure!(now == c.after, "Файл изменился · {}", c.path);
            if c.before.is_some() {
                atomic(&p, File::open(dir.join(&c.path))?)?
            } else {
                fs::remove_file(&p)?
            }
            ensure!(current(&p)? == c.before, "Проверьте {}", c.path);
        }
        if let Some(c) = &record.receipt {
            if current(&receipt)? != c.before {
                if c.before.is_some() {
                    atomic(&receipt, File::open(saved)?)?
                } else {
                    fs::remove_file(receipt)?;
                }
            }
        }
        self.shaders(&record.files);
        fs::remove_file(file)?;
        self.say("Предыдущие версии файлов восстановлены.");
        Ok(())
    }
    fn shaders(&self, changes: &[Change]) {
        if changes.iter().any(|c| c.path.starts_with("shaders/")) {
            if let Err(e) = move_cache(&self.root, self) {
                self.say(format!("Проверьте кэш шейдеров · {e}"))
            }
        }
    }
    fn apply(
        &self,
        state: &Path,
        stage: &Path,
        files: Vec<Change>,
        new_receipt: Option<Files>,
    ) -> Result<()> {
        let transaction = stamp();
        let dir = state.join(format!("before-sync-{transaction}"));
        fs::create_dir_all(state)?;
        fs::create_dir(&dir)?;
        for c in &files {
            if let Some(want) = &c.after {
                ensure!(
                    digest(&stage.join(&c.path))? == *want,
                    "Нет проверенного файла {}",
                    c.path
                );
            }
            if let Some(h) = &c.before {
                let p = game(&self.root, &c.path)?;
                let backup = dir.join(&c.path);
                fs::create_dir_all(backup.parent().unwrap())?;
                fs::copy(p, &backup)?;
                ensure!(
                    digest(&backup)? == *h,
                    "Исходный файл изменился · {}",
                    c.path
                );
            }
        }
        closed()?;
        self.say(format!("Резервная копия · {}", dir.display()));
        let target = state.join("host-files.json");
        let receipt = if let Some(new) = &new_receipt {
            links(&target)?;
            let before = current(&target)?;
            if before.is_some() {
                fs::copy(&target, dir.join("receipt.json"))?;
            }
            Some(Change {
                path: "host-files.json".into(),
                before,
                after: Some(hash(&serde_json::to_vec(new)?)),
            })
        } else {
            None
        };
        let record = Record {
            transaction,
            files,
            receipt,
        };
        let pending = state.join("rust-pending.json");
        let last = state.join("rust-last.json");
        links(&pending)?;
        links(&last)?;
        save(&pending, &record)?;
        let result = (|| -> Result<()> {
            for (i, c) in record.files.iter().enumerate() {
                if i % 200 == 0 {
                    self.say(format!("Запись · {} / {}", i + 1, record.files.len()));
                }
                let p = game(&self.root, &c.path)?;
                ensure!(current(&p)? == c.before, "Файл изменился · {}", c.path);
                if c.after.is_some() {
                    atomic(&p, File::open(stage.join(&c.path))?)?
                } else {
                    fs::remove_file(&p)?
                }
                ensure!(current(&p)? == c.after, "Ошибка записи · {}", c.path);
            }
            if let Some(r) = &new_receipt {
                save(&target, r)?;
            }
            fs::rename(&pending, last)?;
            Ok(())
        })();
        if let Err(e) = result {
            self.say("Установка прервана, возвращаю файлы");
            self.restore(state, true)?;
            return Err(e);
        }
        self.shaders(&record.files);
        self.say(format!("Обновлено файлов · {}", record.files.len()));
        Ok(())
    }
    pub fn run(&self, action: &str, arg: Option<&Path>) -> Result<Option<String>> {
        check_ids(&self.ids)?;
        if action == "archive" {
            self.import_archive(arg.context("Выберите архив")?)?;
            return Ok(None);
        }
        if action == "download"
            || (!native_mode(&self.root) && matches!(action, "install" | "check"))
        {
            ensure!(!self.ids.is_empty(), "Выберите хотя бы один мод");
        }
        if action == "download" {
            let wanted: Vec<_> = self
                .pack
                .archives
                .iter()
                .filter(|a| self.ids.contains(&a.name))
                .collect();
            let mut failed = Vec::new();
            for a in &wanted {
                if let Err(e) = self.fetch(a) {
                    self.say(format!("{} · {e:#}", a.file));
                    failed.push(a.file.as_str());
                }
            }
            ensure!(
                failed.is_empty(),
                "Готово {} из {}. Не загружены: {}",
                wanted.len() - failed.len(),
                wanted.len(),
                failed.join(", ")
            );
            self.say(format!("Архивы готовы · {}", wanted.len()));
            return Ok(None);
        }
        #[cfg(target_os = "macos")]
        if native_mode(&self.root) {
            native::validate(&self.root)?;
            let key = hash(self.root.canonicalize()?.to_string_lossy().as_bytes());
            let _guard = lock(&key)?;
            let state = settings().join("Profiles").join(&key[..16]);
            links(&state)?;
            if !matches!(action, "check" | "installed" | "status") {
                closed()?;
            }
            self.say(format!("Проверено 67 архивов · {}", state.display()));
            return self.profile(action, &state);
        }
        let _lock = self.validate()?;
        let state = self.root.join(STATE);
        ensure!(
            !state.join("pending.json").exists() && !state.join("host-pending.json").exists(),
            "Завершите прерванную операцию в мастерской v1.2"
        );
        let dry = matches!(action, "audit" | "check" | "installed");
        if !dry {
            closed()?
        }
        if state.join("rust-pending.json").exists() {
            ensure!(!dry, "Сначала восстановите прерванную установку");
            self.restore(&state, true)?;
            return Ok(None);
        }
        if action == "restore" {
            self.restore(&state, false)?;
            return Ok(None);
        }
        if action == "installed" {
            return Ok(Some(encode(&self.installed()?)?));
        }
        if action == "export" {
            self.export(arg.context("Выберите ZIP")?)?;
            return Ok(None);
        }
        let stage = tempdir()?;
        let plan = match action {
            "audit" | "sync" => self.published()?,
            "check" | "install" => Plan::new(&self.pack, self.ids.clone())?,
            "import" => self.import(arg.context("Выберите ZIP")?, stage.path())?,
            _ => bail!("Неизвестная операция"),
        };
        let receipt = state.join("host-files.json");
        links(&receipt)?;
        let mut received: Files = if matches!(action, "sync" | "import") && receipt.exists() {
            json(&receipt)?
        } else {
            Files::new()
        };
        let base: Map<_, _> = baseline()?
            .into_iter()
            .map(|(p, h)| (p.to_lowercase(), h))
            .collect();
        let refs: Map<_, _> = self
            .pack
            .files
            .iter()
            .map(|a| (a.path.as_str(), a))
            .collect();
        let legacy: Map<String, String> =
            serde_json::from_slice(include_bytes!("../assets/legacy.json"))?;
        let mut changes = vec![];
        self.say(format!("Сверяю SHA-256 · {} файлов", plan.targets.len()));
        for (p, after) in &plan.targets {
            let before = current(&game(&self.root, p)?)?;
            if before == *after {
                continue;
            }
            let f = refs.get(p.as_str());
            if matches!(action, "check" | "install") {
                ensure!(
                    before.is_none() || before.as_ref() == f.and_then(|a| a.original.as_ref()),
                    "Конфликт с местной правкой · {p}"
                );
            }
            if action == "import" {
                ensure!(
                    before.as_ref() == base.get(&p.to_lowercase())
                        || before.as_ref() == f.map(|a| &a.sha)
                        || received.get(p) == Some(&before)
                        || legacy.get(p).is_some_and(|h| Some(h) == before.as_ref()),
                    "Конфликт с местной правкой · {p}"
                );
            }
            changes.push(Change {
                path: p.clone(),
                before,
                after: after.clone(),
            });
        }
        self.say(format!(
            "Проверено {} · различий {}",
            plan.targets.len(),
            changes.len()
        ));
        for c in changes.iter().take(6) {
            self.say(format!(
                "{} {}",
                if c.after.is_none() {
                    "Удалить"
                } else if c.before.is_none() {
                    "Добавить"
                } else {
                    "Заменить"
                },
                c.path
            ));
        }
        if dry || changes.is_empty() {
            return Ok(None);
        }
        self.prepare(stage.path(), &changes, &plan)?;
        let next = if matches!(action, "sync" | "import") {
            received.extend(plan.targets);
            Some(received)
        } else {
            None
        };
        self.apply(&state, stage.path(), changes, next)?;
        Ok(None)
    }
}

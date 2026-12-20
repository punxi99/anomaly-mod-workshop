use super::*;
pub struct Lock {
    _file: File,
}
pub fn lock(name: &str) -> Result<Lock> {
    let dir = settings().join("Locks");
    links(&dir)?;
    fs::create_dir_all(&dir)?;
    let p = dir.join(hash(name.as_bytes()));
    links(&p)?;
    let f = File::options()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(p)?;
    f.try_lock().context("Мастерская уже занята")?;
    Ok(Lock { _file: f })
}
pub fn closed() -> Result<()> {
    let out = Command::new("/bin/ps")
        .args(["-ax", "-o", "comm="])
        .output()?;
    ensure!(out.status.success(), "Не удалось проверить процессы");
    for line in String::from_utf8_lossy(&out.stdout).lines() {
        let lower = line.trim().to_lowercase();
        ensure!(
            !lower.ends_with("/anomaly")
                && lower != "anomaly"
                && !lower.contains("anomalycoopdx11avx"),
            "Закройте игру перед установкой"
        );
    }
    Ok(())
}
pub fn defaults() -> PathBuf {
    if let Ok(s) = fs::read_to_string(settings().join("folder.txt")) {
        if Path::new(&s).is_dir() {
            return s.into();
        }
    }
    if let Some(shared) = env::var_os("RAYLINK_DATA") {
        return shared.into();
    }
    let p = env::var_os("SILICONAPPLE_ROOT")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            settings()
                .parent()
                .unwrap()
                .join("stalker-anomaly-silicon-apple")
        });
    p.join("Anomaly")
}
pub fn raylink(root: &Path) -> bool {
    let Some(base) = env::var_os("RAYLINK_DATA") else { return false };
    let Ok(data) = Path::new(&base).canonicalize() else { return false };
    root.canonicalize().is_ok_and(|p| p == data)
}
fn executable(p: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    p.metadata()
        .is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
}
pub fn launch(root: &Path, state: &Path, clean: bool) -> Result<()> {
    let home = PathBuf::from(env::var_os("HOME").context("HOME")?);
    let bundled = "Contents/Resources/anomaly.app/Contents/MacOS/anomaly";
    let mut options = vec![];
    if let Some(engine) = env::var_os("SILICONAPPLE_ENGINE") {
        options.push(PathBuf::from(engine));
    }
    for dir in [PathBuf::from("/Applications"), home.join("Applications")] {
        options.push(dir.join("stalker-anomaly-silicon-apple.app").join(bundled));
        options.push(dir.join("anomaly.app/Contents/MacOS/anomaly"));
    }
    let shared = raylink(root);
    let engine = if shared {
        let raw = PathBuf::from(env::var_os("RAYLINK_ENGINE").context("Не задан путь к RayLink")?);
        let p = raw
            .canonicalize()
            .with_context(|| format!("Не найден RayLink · {}", raw.display()))?;
        ensure!(executable(&p), "RayLink не исполняемый · {}", p.display());
        p
    } else {
        options
            .into_iter()
            .filter_map(|p| p.canonicalize().ok())
            .find(|p| executable(p))
            .context(
                "Установите stalker-anomaly-silicon-apple.app в «Программы» и откройте его один раз",
            )?
    };
    let log_path = state.join("launch.log");
    links(&log_path)?;
    let log = File::create(&log_path)?;
    let mut cmd = Command::new(engine);
    cmd.current_dir(state)
        .env("ANOMALY_MODS_ROOT", state.join("Mods"))
        .arg("--data-root")
        .arg(root)
        .stdout(log.try_clone()?)
        .stderr(log);
    if shared {
        cmd.env_remove("ANOMALY_STATE_ROOT")
           .env_remove("ANOMALY_NO_LAUNCHER")
           .env_remove("ANOMALY_OVERLAY");
    } else {
        cmd.env("ANOMALY_STATE_ROOT", state).arg("--no-launcher");
    }
    if clean {
        cmd.arg("--mods-off");
    } else if !shared {
        cmd.args(["--graphics-profile", "none"]);
    }
    let mut child = cmd.spawn()?;
    std::thread::sleep(std::time::Duration::from_secs(2));
    ensure!(
        child.try_wait()?.is_none(),
        "Движок завершился. Проверьте {}",
        state.join("launch.log").display()
    );
    std::thread::spawn(move || {
        let _ = child.wait();
    });
    Ok(())
}

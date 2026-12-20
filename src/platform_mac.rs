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
    let engine = options.into_iter().find(|p| p.is_file()).context(
        "Установите stalker-anomaly-silicon-apple.app в «Программы» и откройте его один раз",
    )?;
    let log = File::create(state.join("launch.log"))?;
    let mut cmd = Command::new(engine);
    cmd.current_dir(state)
        .env("ANOMALY_STATE_ROOT", state)
        .env("ANOMALY_MODS_ROOT", state.join("Mods"))
        .arg("--data-root")
        .arg(root)
        .arg("--no-launcher")
        .stdout(log.try_clone()?)
        .stderr(log);
    if clean {
        cmd.arg("--mods-off");
    } else {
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

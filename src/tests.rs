use super::*;
fn test_job(p: &Path) -> Job {
    Job {
        root: p.into(),
        cache: p.join("cache"),
        pack: pack(),
        ids: Ids::new(),
        log: Box::new(|s| println!("{s}")),
    }
}
#[test]
fn codes() -> Result<()> {
    let ids = decode("rlm1-de2d6bf76ce1-sort.bhs")?;
    assert_eq!(encode(&ids)?, "RLM1-DE2D6BF76CE1-BHS.SORT");
    for s in [
        "RLM1-DE2D6BF76CE1-SORT.sort",
        "RLM1-000-SORT",
        "RLM1-DE2D6BF76CE1-X",
    ] {
        assert!(decode(s).is_err())
    }
    Ok(())
}
#[test]
fn paths() {
    for p in [
        "scripts/../win.script",
        "configs/axr_options.ltx",
        "CONFIGS/LOCALIZATION.LTX",
        "scripts/file.lua:stream.lua",
        "scripts/con.lua",
        "scripts/unsafe.dll",
        "scripts/x\\abc.script",
    ] {
        assert!(!shared(p), "{p}")
    }
    for a in pack().files {
        assert!(shared(&a.path), "{}", a.path)
    }
}
#[test]
fn compatible() -> Result<()> {
    let tmp = tempdir()?;
    let job = test_job(tmp.path());
    let zip = job.import(Path::new("tests/v1.zip"), tmp.path())?;
    let idx = exchange::Plan::index(
        &job.pack,
        json(Path::new("tests/index.json"))?,
        String::new(),
    )?;
    assert_eq!(idx.targets.len(), 2780);
    assert_eq!(idx.custom.len(), 8);
    assert_eq!(zip.targets, idx.targets);
    let mut bad: serde_json::Value = json(Path::new("tests/index.json"))?;
    bad["groups"]["host"] = "bad".into();
    assert!(exchange::Plan::index(&job.pack, serde_json::from_value(bad)?, String::new()).is_err());
    Ok(())
}
#[test]
fn export_guard() -> Result<()> {
    let tmp = tempdir()?;
    let job = test_job(tmp.path());
    fs::create_dir(job.root.join("gamedata"))?;
    let other = tempdir()?;
    assert!(job.export(&other.path().join("bad.zip")).is_err());
    Ok(())
}
#[test]
fn damaged_zip_is_rejected() -> Result<()> {
    let tmp = tempdir()?;
    let j = test_job(tmp.path());
    let stage = tmp.path().join("stage");
    fs::create_dir(&stage)?;
    let p = tmp.path().join("test.zip");
    let after = "a".repeat(64);
    let mut w = zip::ZipWriter::new(File::create(&p)?);
    w.start_file("manifest.json", zip::write::SimpleFileOptions::default())?;
    w.write_all(
        format!(
            r#"{{"format":"raylink-b73-v1","files":[{{"path":"scripts/../../outside.lua","before":null,"after":"{after}"}}]}}"#
        )
        .as_bytes(),
    )?;
    w.finish()?;
    let before = stage.read_dir()?.count();
    let e = match j.import(&p, &stage) {
        Err(e) => e.to_string(),
        Ok(_) => panic!("импорт с недопустимым путём принят"),
    };
    assert!(e.contains("Недопустимый путь"), "{e}");
    assert!(!tmp.path().join("outside.lua").exists());
    assert_eq!(stage.read_dir()?.count(), before);
    Ok(())
}
#[test]
fn archive_import_rejects_other_version() -> Result<()> {
    let tmp = tempdir()?;
    let j = test_job(tmp.path());
    let (_, name, size) = MODS[0];
    let p = tmp.path().join("другой.zip");
    let mut raw = vec![0u8; size as usize];
    raw[0] = 1;
    fs::write(&p, &raw)?;
    let e = j.import_archive(&p).unwrap_err().to_string();
    assert!(e.contains("SHA-256 отличается") && e.contains(name), "{e}");
    assert!(!j.cache.join("bhs.zip").exists());
    let small = tmp.path().join("чужой.bin");
    fs::write(&small, b"")?;
    let e = j.import_archive(&small).unwrap_err().to_string();
    assert!(e.contains("не совпадает по размеру"), "{e}");
    Ok(())
}
#[test]
fn download_queue_continues_after_error() -> Result<()> {
    let tmp = tempdir()?;
    let blocker = tmp.path().join("cache");
    fs::write(&blocker, b"")?;
    let mut j = test_job(tmp.path());
    j.cache = blocker;
    j.ids = Ids::from(["sort".to_string(), "taskboard".to_string()]);
    let lines = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    let sink = lines.clone();
    j.log = Box::new(move |s: &str| sink.lock().unwrap().push(s.to_owned()));
    let e = j.run("download", None).unwrap_err().to_string();
    let log = lines.lock().unwrap().clone();
    assert!(e.contains("Готово 0 из 2"), "{e}");
    assert!(e.contains("sort.7z") && e.contains("itheon-pda-source.zip"), "{e}");
    let first = log.iter().position(|l| l.contains("sort.7z"));
    let second = log.iter().position(|l| l.contains("itheon-pda-source.zip"));
    assert!(
        matches!((first, second), (Some(a), Some(b)) if a < b),
        "второй архив не обработан после ошибки первого: {log:?}"
    );
    Ok(())
}
#[test]
fn cli_only_is_strict() {
    let args = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    assert!(options(&args(&["--only", "sort"])).unwrap().is_some());
    assert_eq!(options(&args(&["--only", "SORT, bhs"])).unwrap().unwrap().len(), 2);
    for bad in [
        vec!["--only"],
        vec!["--only", ""],
        vec!["--only", ",,,"],
        vec!["--only", "sort", "--only", "bhs"],
        vec!["--only", "sort", "--nope"],
        vec!["--only", "unknown"],
    ] {
        assert!(options(&args(&bad)).is_err(), "{bad:?}");
    }
    assert!(options(&args(&["/tmp/host.zip"])).unwrap().is_none());
}
#[test]
#[ignore = "uses ModDB and GitHub"]
fn fresh_download() -> Result<()> {
    let tmp = tempdir()?;
    let job = test_job(tmp.path());
    for a in job
        .pack
        .archives
        .iter()
        .filter(|a| matches!(a.name.as_str(), "taskboard" | "sort"))
    {
        let p = job.fetch(a)?;
        assert_eq!(digest(&p)?, a.sha)
    }
    Ok(())
}
#[test]
#[ignore = "uses an installed Anomaly 1.5.3 data directory and archive cache"]
fn native_profile_roundtrip() -> Result<()> {
    let tmp = tempdir()?;
    let root = PathBuf::from(env::var_os("TEST_ANOMALY").context("TEST_ANOMALY")?);
    native::validate(&root)?;
    let mut j = test_job(&root);
    j.cache = PathBuf::from(env::var_os("TEST_CACHE").context("TEST_CACHE")?);
    let profile = tmp.path().canonicalize()?.join("Изолированный профиль");
    j.ids = Ids::from(["sort".to_string(), "taskboard".to_string()]);
    j.profile("install", &profile)?;
    j.profile("check", &profile)?;
    let code = j.profile("installed", &profile)?;
    assert_eq!(code, Some(encode(&j.ids)?));
    j.ids.clear();
    j.profile("install", &profile)?;
    let ls: serde_json::Value = json(&profile.join("Mods/modlist.json"))?;
    assert_eq!(ls["mods"].as_array().unwrap().len(), 0);
    j.profile("restore", &profile)?;
    assert_eq!(j.profile("installed", &profile)?, code);
    Ok(())
}
#[test]
fn rejects_partial_game() -> Result<()> {
    let d = tempdir()?;
    fs::create_dir(d.path().join("db"))?;
    assert!(native::validate(d.path()).is_err());
    Ok(())
}

#[test]
#[ignore = "requires verified Mac archives and local game data"]
fn mac_catalog_install() -> Result<()> {
    let tmp = tempdir()?;
    let root = PathBuf::from(env::var_os("TEST_ANOMALY").context("TEST_ANOMALY")?);
    native::validate(&root)?;
    let mut job = test_job(&root);
    job.cache = PathBuf::from(env::var_os("TEST_CACHE").context("TEST_CACHE")?);
    let state = tmp.path().canonicalize()?.join("Тест рабочего профиля");
    for (id, _, _) in MODS {
        if id == "sss" && !job.cache.join("sss.zip").is_file() { continue; }
        job.ids.insert(id.into());
    }
    job.profile("install", &state)?;
    job.profile("check", &state)?;
    assert_eq!(job.profile("installed", &state)?, Some(encode(&job.ids)?));
    Ok(())
}

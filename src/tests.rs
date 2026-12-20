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
    let p = tmp.path().join("test.zip");
    let mut w = zip::ZipWriter::new(File::create(&p)?);
    w.start_file("manifest.json", zip::write::SimpleFileOptions::default())?;
    w.write_all(br#"{"format":"raylink-b73-v1","files":[{"path":"scripts/../../outside.lua","before":null,"after":null}]}"#)?;
    w.finish()?;
    assert!(j.import(&p, tmp.path()).is_err());
    Ok(())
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

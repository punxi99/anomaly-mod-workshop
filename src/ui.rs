use super::*;
use eframe::egui::{self as eg, Color32 as C, RichText as R, Ui};
use std::sync::mpsc::{self, Receiver};
const GOLD: C = C::from_rgb(240, 185, 97);
const DIM: C = C::from_rgb(164, 179, 179);
const PANEL: C = C::from_rgb(28, 36, 39);
const BG: C = C::from_rgb(17, 23, 26);
const OK: C = C::from_rgb(131, 216, 179);
const ERR: C = C::from_rgb(255, 144, 122);
const TABS: [&str; 3] = ["Сборка хоста", "Каталог модов", "Набор друга"];
fn primary(u: &mut Ui, label: &str) -> bool {
    u.add_sized(
        [215., 39.],
        eg::Button::new(R::new(label).strong().color(BG))
            .fill(GOLD)
            .corner_radius(6),
    )
    .clicked()
}
fn panel(u: &mut Ui, add: impl FnOnce(&mut Ui)) {
    eg::Frame::new()
        .fill(PANEL)
        .corner_radius(10)
        .inner_margin(18)
        .show(u, |u| {
            u.set_min_width(u.available_width());
            add(u);
        });
}
fn selected() -> Ids {
    let path = settings().join("selection.txt");
    if let Ok(t) = fs::read_to_string(path) {
        return t
            .trim_start_matches('\u{feff}')
            .lines()
            .filter(|s| MODS.iter().any(|m| m.0 == *s))
            .map(String::from)
            .collect();
    }
    #[cfg(target_os = "macos")]
    {
        Ids::new()
    }
    #[cfg(windows)]
    {
        let task = pack()
            .files
            .iter()
            .filter(|f| f.r#mod == "taskboard")
            .all(|f| {
                game(Path::new(ROOT), &f.path)
                    .and_then(|p| digest(&p))
                    .is_ok_and(|h| h == f.sha)
            });
        MODS.iter()
            .filter(|m| task || m.0 != "taskboard")
            .map(|m| m.0.into())
            .collect()
    }
}
enum Event {
    Log(String),
    End(Result<Option<String>>),
}
struct App {
    folder: String,
    ids: Ids,
    moddb: Map<String, u32>,
    tab: usize,
    code: String,
    log: Vec<String>,
    rx: Option<Receiver<Event>>,
    confirm: Option<(&'static str, Option<PathBuf>)>,
    status: String,
    color: C,
    icon: eg::TextureHandle,
}
impl App {
    fn note(&mut self, text: &str, color: C) {
        self.color = color;
        self.status = text.lines().next().unwrap_or("").chars().take(78).collect();
        self.log.push(text.into());
    }
    fn store(&mut self, delta: Option<(&str, bool)>) {
        let result = (|| -> Result<()> {
            let _lock = install::lock(r"Local\RayLinkModSetup.Selection.v1")?;
            if let Some((id, v)) = delta {
                self.ids = selected();
                if v {
                    self.ids.insert(id.into());
                } else {
                    self.ids.remove(id);
                }
            }
            atomic(
                &settings().join("selection.txt"),
                self.ids
                    .iter()
                    .cloned()
                    .collect::<Vec<_>>()
                    .join("\r\n")
                    .as_bytes(),
            )
        })();
        if let Err(e) = result {
            self.note(&format!("Не удалось сохранить выбор · {e}"), ERR)
        }
    }
    fn start(&mut self, act: &'static str, path: Option<PathBuf>) {
        let (tx, rx) = mpsc::channel();
        self.rx = Some(rx);
        self.log.clear();
        self.note("Выполняется…", GOLD);
        let report = tx.clone();
        let j = Job {
            root: PathBuf::from(self.folder.trim()),
            cache: settings().join("downloads"),
            ids: self.ids.clone(),
            pack: pack(),
            log: Box::new(move |s| {
                let _ = report.send(Event::Log(s.into()));
            }),
        };
        std::thread::spawn(move || {
            let _ = tx.send(Event::End(j.run(act, path.as_deref())));
        });
    }
    fn poll(&mut self, ctx: &eg::Context) {
        while let Some(r) = &self.rx {
            match r.try_recv() {
                Ok(Event::Log(s)) => self.note(&s, GOLD),
                Ok(Event::End(v)) => {
                    self.rx = None;
                    match v {
                        Ok(Some(s)) => {
                            self.code = s.clone();
                            ctx.copy_text(s);
                            self.note("Код скопирован", OK)
                        }
                        Ok(None) => {
                            self.color = OK;
                            if self.status.starts_with("Добавить ")
                                || self.status.starts_with("Заменить ")
                                || self.status.starts_with("Удалить ")
                            {
                                self.status = self
                                    .log
                                    .iter()
                                    .find(|s| s.starts_with("Проверено "))
                                    .cloned()
                                    .unwrap_or_default();
                            }
                        }
                        Err(e) => self.note(&format!("Ошибка · {e:#}"), ERR),
                    }
                }
                Err(mpsc::TryRecvError::Empty) => {
                    ctx.request_repaint_after(std::time::Duration::from_millis(100));
                    break;
                }
                Err(_) => {
                    self.rx = None;
                    self.note("Выполнение прервано. Проверьте журнал.", ERR);
                }
            }
        }
    }
    fn body(&mut self, u: &mut Ui) {
        let native = native_mode(Path::new(self.folder.trim()));
        #[cfg(target_os = "macos")]
        let shared = native && platform_mac::raylink(Path::new(self.folder.trim()));
        #[cfg(not(target_os = "macos"))]
        let shared = false;
        u.horizontal(|u| {
            u.add(eg::Image::new(&self.icon).fit_to_exact_size(eg::vec2(48., 48.)));
            u.vertical(|u| {
                u.heading(R::new("Anomaly Mod Workshop").strong().size(23.));
                u.label(
                    R::new(if native {
                        if shared {
                            "RAYLINK   /   1.5.3      •      APPLE SILICON"
                        } else {
                            "ANOMALY   /   1.5.3      •      APPLE SILICON"
                        }
                    } else {
                        "RAYLINK   /   b73      •      RUST   2.0   BETA"
                    })
                    .size(12.)
                    .color(GOLD),
                );
            });
            u.with_layout(eg::Layout::right_to_left(eg::Align::Center), |u| {
                if self.rx.is_some() {
                    u.spinner();
                } else if u.button("Откатить изменения").clicked() {
                    self.confirm = Some(("restore", None));
                }
            });
        });
        u.add_space(12.);
        u.horizontal(|u| {
            u.label(R::new("Папка игры").color(DIM));
            u.add_sized(
                [u.available_width() - 108., 30.],
                eg::TextEdit::singleline(&mut self.folder),
            );
            if u.button("Выбрать…").clicked() {
                if let Some(p) = rfd::FileDialog::new().pick_folder() {
                    let dir = if p.join("Anomaly/db").is_dir() {
                        p.join("Anomaly")
                    } else {
                        p
                    };
                    self.folder = dir.display().to_string();
                    #[cfg(target_os = "macos")]
                    if let Err(e) = atomic(&settings().join("folder.txt"), self.folder.as_bytes()) {
                        self.note(&e.to_string(), ERR)
                    }
                }
            }
        });
        u.add_space(12.);
        u.horizontal(|u| {
            let tabs = if native {
                ["Игра", "Каталог модов", "Код набора"]
            } else {
                TABS
            };
            for (i, t) in tabs.iter().enumerate() {
                let on = self.tab == i;
                if u.add_sized(
                    [157., 34.],
                    eg::Button::new(R::new(*t).color(if on { GOLD } else { DIM }).strong())
                        .fill(if on { PANEL } else { BG }),
                )
                .clicked()
                {
                    self.tab = i;
                }
            }
        });
        u.add_space(5.);
        panel(u, |u| match self.tab {
            0 if native => {
                u.colored_label(
                    OK,
                    if shared {
                        "MACOS   /   ОБЩИЕ ДАННЫЕ С RAYLINK"
                    } else {
                        "MACOS   /   ОТДЕЛЬНЫЙ ПРОФИЛЬ"
                    },
                );
                u.add_space(8.);
                u.heading(
                    R::new(if shared {
                        "RayLink · Anomaly 1.5.3"
                    } else {
                        "Anomaly 1.5.3"
                    })
                    .size(25.),
                );
                u.label(if shared {
                    "Данные игры и движок берутся из сборки RayLink. Моды мастерская держит в своём профиле."
                } else {
                    "Выберите папку Anomaly с каталогом db. Для запуска нужен установленный движок Anomaly для Apple Silicon."
                });
                u.add_space(12.);
                u.horizontal_wrapped(|u| {
                    if primary(u, "Играть с профилем") {
                        self.start("play", None)
                    }
                    if u.button("Запустить без модов").clicked() {
                        self.start("clean", None)
                    }
                    if u.button("Проверить игру").clicked() {
                        self.start("status", None)
                    }
                });
                u.add_space(10.);
                u.colored_label(DIM, if shared {
                    "Сохранения и настройки общие с RayLink: ~/Library/Application Support/Anomaly/appdata/savedgames. Моды мастерская держит отдельно, в своём профиле."
                } else {
                    "В каталоге выберите моды и сохраните профиль. Сохранения мастерской хранятся отдельно. Синхронизация хоста и ZIP доступны только для сборки RayLink b73."
                });
            }
            0 => {
                u.colored_label(OK, "GITHUB   /   punxi99 · anomaly-mod-workshop");
                u.add_space(10.);
                u.heading(R::new("Та же сборка, что у хоста").size(25.));
                u.add_space(4.);
                u.label("Мастерская сверит файлы игры с опубликованным набором. Совпадающие файлы останутся на месте. Галочки каталога здесь не учитываются.");
                u.add_space(14.);
                u.horizontal(|u| {
                    if primary(u, "Установить как у хоста") {
                        self.confirm = Some(("sync", None))
                    }
                    if u.button("Проверить без установки").clicked() {
                        self.start("audit", None)
                    }
                });
                u.add_space(6.);
                u.colored_label(DIM,"Перед установкой закройте игру. Личные настройки и сохранения исключены из синхронизации.");
            }
            1 => {
                u.horizontal(|u| {
                    u.heading(format!("Выбрано {} из 7", self.ids.len()));
                    if u.small_button("Все").clicked() {
                        self.ids = MODS.iter().map(|m| m.0.into()).collect();
                        self.store(None)
                    }
                    if u.small_button("Все без SSS").clicked() {
                        self.ids = MODS
                            .iter()
                            .filter(|m| m.0 != "sss")
                            .map(|m| m.0.into())
                            .collect();
                        self.store(None)
                    }
                    if u.small_button("Снять выбор").clicked() {
                        self.ids.clear();
                        self.store(None)
                    }
                });
                if native {
                    u.colored_label(GOLD,"Моды из каталога b73 не проверены на Metal. Начните без Screen Space Shaders.");
                }
                for (id, name, size) in MODS {
                    u.horizontal(|u| {
                        let mut sel = self.ids.contains(id);
                        if u.checkbox(&mut sel, name).changed() {
                            self.store(Some((id, sel)))
                        }
                        u.with_layout(eg::Layout::right_to_left(eg::Align::Center), |u| {
                            u.colored_label(
                                DIM,
                                if size < 1000000 {
                                    format!("{} КБ", size / 1000)
                                } else {
                                    format!("{:.1} МБ", size as f32 / 1e6)
                                },
                            );
                            if let Some(n) = self.moddb.get(id).filter(|n| **n != 0) {
                                u.hyperlink_to(
                                    R::new("ModDB").size(13.),
                                    format!("https://www.moddb.com/addons/start/{n}"),
                                );
                            }
                        });
                    });
                    if id == "sss" {
                        u.colored_label(
                            ERR,
                            "Для Screen Space Shaders нужен оригинальный архив 160 300 234 байта. Другие версии несовместимы с каталогом b73 — импортируйте его кнопкой «Добавить архив…».",
                        );
                    }
                }
                u.add_space(6.);
                u.horizontal(|u| {
                    if primary(
                        u,
                        if native {
                            "Сохранить профиль"
                        } else {
                            "Установить выбранные"
                        },
                    ) {
                        self.confirm = Some((if native { "profile" } else { "install" }, None))
                    }
                    if u.button("Проверить").clicked() {
                        self.start("check", None)
                    }
                    if u.button("Скачать в кэш").clicked() {
                        self.start("download", None)
                    }
                    if u.button("Добавить архив…").clicked() {
                        if let Some(p) = rfd::FileDialog::new()
                            .set_title("Оригинальный архив мода")
                            .add_filter("Архив мода", &["zip", "7z"])
                            .pick_file()
                        {
                            self.start("archive", Some(p))
                        }
                    }
                });
                u.add_space(6.);
                u.colored_label(DIM, "Если автоматическая загрузка недоступна, скачайте архив со страницы мода в браузере и нажмите «Добавить архив…» — мастерская сверит SHA-256 и сохранит файл в кэш.");
            }
            _ => {
                u.heading("Код набора");
                u.label("Код меняет галочки в каталоге. Установка запускается отдельно.");
                u.horizontal(|u| {
                    u.add_sized(
                        [u.available_width() - 127., 30.],
                        eg::TextEdit::singleline(&mut self.code).hint_text("RLM1-…"),
                    );
                    if u.button("Применить").clicked() {
                        match decode(&self.code) {
                            Ok(ids) => {
                                self.ids = ids;
                                self.store(None);
                                self.tab = 1
                            }
                            Err(e) => self.note(&e.to_string(), ERR),
                        }
                    }
                });
                u.horizontal(|u| {
                    if u.button("Код выбранных").clicked() {
                        match encode(&self.ids) {
                            Ok(s) => {
                                self.code = s.clone();
                                u.ctx().copy_text(s);
                                self.note("Код скопирован", OK)
                            }
                            Err(e) => self.note(&e.to_string(), ERR),
                        }
                    }
                    if u.button("Код установленных").clicked() {
                        self.start("installed", None)
                    }
                });
                u.add_space(10.);
                u.separator();
                if native {
                    return;
                }
                u.heading("Доработки хоста");
                u.horizontal(|u| {
                    if u.button("Создать ZIP…").clicked() {
                        if let Some(p) = rfd::FileDialog::new()
                            .set_file_name("RayLink-b73-host.zip")
                            .save_file()
                        {
                            self.start("export", Some(p))
                        }
                    }
                    if u.button("Применить ZIP…").clicked() {
                        if let Some(p) = rfd::FileDialog::new()
                            .add_filter("ZIP", &["zip"])
                            .pick_file()
                        {
                            self.confirm = Some(("import", Some(p)))
                        }
                    }
                });
            }
        });
    }
}
impl eframe::App for App {
    fn update(&mut self, ctx: &eg::Context, _: &mut eframe::Frame) {
        self.poll(ctx);
        #[cfg(feature = "preview")]
        if let Ok(dir) = env::var("WORKSHOP_PREVIEW") {
            if let Some(image) = ctx.input(|i| {
                i.events.iter().find_map(|e| {
                    if let eg::Event::Screenshot { image, .. } = e {
                        Some(image.clone())
                    } else {
                        None
                    }
                })
            }) {
                let bytes: Vec<_> = image.pixels.iter().flat_map(|p| p.to_array()).collect();
                image::save_buffer(
                    Path::new(&dir).join(format!("tab{}.png", self.tab)),
                    &bytes,
                    image.width() as u32,
                    image.height() as u32,
                    image::ColorType::Rgba8,
                )
                .unwrap();
                if self.tab == 2 {
                    ctx.send_viewport_cmd(eg::ViewportCommand::Close)
                } else {
                    self.tab += 1
                }
            }
            if ctx.cumulative_pass_nr() % 5 == 3 {
                ctx.send_viewport_cmd(eg::ViewportCommand::Screenshot(Default::default()));
            }
            ctx.request_repaint();
        }
        if self.rx.is_some() && ctx.input(|i| i.viewport().close_requested()) {
            ctx.send_viewport_cmd(eg::ViewportCommand::CancelClose);
        }
        eg::CentralPanel::default()
            .frame(eg::Frame::new().fill(BG).inner_margin(22))
            .show(ctx, |u| {
                eg::ScrollArea::vertical().id_salt("main").show(u, |u| {
                    u.add_enabled_ui(self.rx.is_none() && self.confirm.is_none(), |u| {
                        self.body(u)
                    });
                    u.add_space(12.);
                    u.horizontal(|u| {
                        u.label(R::new("ЖУРНАЛ").color(DIM).size(12.));
                        if u.small_button("Скопировать").clicked() {
                            ctx.copy_text(self.log.join("\n"));
                        }
                    });
                    u.label(R::new(&self.status).color(self.color).strong());
                    eg::ScrollArea::vertical()
                        .id_salt("log")
                        .max_height(u.available_height().max(105.))
                        .stick_to_bottom(true)
                        .show(u, |u| {
                            for line in &self.log {
                                u.label(R::new(line).color(DIM).size(14.));
                            }
                        });
                });
            });
        if let Some((act, ref arg)) = self.confirm.clone() {
            eg::Window::new("Подтверждение").collapsible(false).resizable(false).anchor(eg::Align2::CENTER_CENTER,[0.,0.]).fixed_size([450.,160.]).show(ctx,|u|{
u.label(match act{"profile"=>"Заменить активный набор выбранными модами? Снятые галочки отключат моды в профиле. Файлы игры останутся без изменений.","restore" if native_mode(Path::new(self.folder.trim()))=>"Восстановить предыдущий набор модов мастерской?","restore"=>"Вернуть файлы до последней операции Rust? Более поздние ручные изменения блокируют откат.","sync"=>"Применить опубликованный набор? Отличающиеся файлы будут заменены, включая местные правки. Удаления из индекса тоже применятся.","import"=>"Применить ZIP доверенного хоста? В нём могут быть игровые скрипты и удаления файлов.",_=>"Установить выбранные моды? Конфликтующие локальные правки остановят установку."});u.colored_label(GOLD,&self.folder);if let Some(p)=arg{u.label(p.display().to_string());}
u.horizontal(|u|{if primary(u,"Продолжить"){self.confirm=None;self.start(if act=="profile"{"install"}else{act},arg.clone())}if u.button("Отмена").clicked(){self.confirm=None}});});
        }
    }
}
pub fn start() -> Result<()> {
    let png = image::load_from_memory(include_bytes!("../assets/workshop-mark.png"))?.into_rgba8();
    let (w, h) = png.dimensions();
    let icon = eg::IconData {
        rgba: png.into_raw(),
        width: w,
        height: h,
    };
    let opt = eframe::NativeOptions {
        viewport: eg::ViewportBuilder::default()
            .with_inner_size([835., 665.])
            .with_min_inner_size([635., 520.])
            .with_icon(icon.clone()),
        ..Default::default()
    };
    eframe::run_native(
        "Anomaly Mod Workshop · b73",
        opt,
        Box::new(move |cc| {
            let ctx = &cc.egui_ctx;
            let mut fonts = eg::FontDefinitions::default();
            #[cfg(target_os = "macos")]
            if let Ok(bytes) = fs::read("/System/Library/Fonts/Supplemental/Arial.ttf") {
                fonts
                    .font_data
                    .insert("arial".into(), eg::FontData::from_owned(bytes).into());
                fonts
                    .families
                    .get_mut(&eg::FontFamily::Proportional)
                    .unwrap()
                    .insert(0, "arial".into());
            }
            #[cfg(windows)]
            if let Ok(b) = fs::read(r"C:\Windows\Fonts\segoeui.ttf") {
                fonts
                    .font_data
                    .insert("segoe".into(), eg::FontData::from_owned(b).into());
                fonts
                    .families
                    .get_mut(&eg::FontFamily::Proportional)
                    .unwrap()
                    .insert(0, "segoe".into());
            }
            ctx.set_fonts(fonts);
            let mut v = eg::Visuals::dark();
            v.override_text_color = Some(C::from_rgb(235, 240, 236));
            v.widgets.inactive.bg_fill = C::from_rgb(47, 60, 64);
            v.selection.bg_fill = C::from_rgb(72, 107, 99);
            ctx.set_visuals(v);
            ctx.style_mut(|s| {
                s.spacing.item_spacing = eg::vec2(9., 6.);
                s.spacing.button_padding = eg::vec2(10., 6.);
                for t in [eg::TextStyle::Body, eg::TextStyle::Button] {
                    s.text_styles.insert(t, eg::FontId::proportional(16.));
                }
            });
            let icon = ctx.load_texture(
                "mark",
                eg::ColorImage::from_rgba_unmultiplied([w as usize, h as usize], &icon.rgba),
                Default::default(),
            );
            Ok(Box::new(App {
                #[cfg(windows)]
                folder: ROOT.into(),
                #[cfg(target_os = "macos")]
                folder: platform_mac::defaults().display().to_string(),
                ids: selected(),
                moddb: pack().archives.iter().map(|a| (a.name.clone(), a.id)).collect(),
                tab: 0,
                code: String::new(),
                log: vec![],
                rx: None,
                confirm: None,
                status: "Готово к проверке".into(),
                color: OK,
                icon,
            }))
        }),
    )
    .map_err(|e| anyhow::anyhow!("{e}"))
}

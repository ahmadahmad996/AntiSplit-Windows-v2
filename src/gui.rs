//! Windows desktop interface (egui), styled after Windows 10 / 11 (Fluent).
use crate::adb;
use crate::apktools::{self, ApkEdit, Change, Report};
use crate::i18n;
use crate::merge::{self, Bundle, DeviceProfile, Kind, MergeOptions};
use crate::rtl;
use crate::sign::{self, Key};
use eframe::egui::{self, Align, Color32, Layout, RichText};
use egui_phosphor::bold as ic;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

#[derive(PartialEq, Clone, Copy)]
enum Tab {
    Merge,
    Edit,
    Sign,
    Info,
    Detect,
    Adb,
    Settings,
}

#[derive(Default)]
struct Shared {
    log: Vec<String>,
    busy: bool,
    bundle: Option<Bundle>,
    selected: Vec<bool>,
    bundle_pairip: bool,
    last_output: Option<PathBuf>,
    info: Option<Bundle>,
    devices: Vec<adb::Device>,
    adb_path: Option<PathBuf>,
    specs_note: String,
    new_profile: Option<DeviceProfile>,
    /// decoded app icon waiting to become a texture
    icon: Option<egui::ColorImage>,
    report: Option<(String, Report)>,
}

pub struct App {
    tab: Tab,
    fitted: bool,
    s: Arc<Mutex<Shared>>,
    sign: bool,
    open_folder: bool,
    out_dir: Option<PathBuf>,
    profile: DeviceProfile,
    langs_text: String,
    level: u32,
    custom_key: Option<(PathBuf, PathBuf)>,
    device_idx: usize,
    lang: usize,
    dark: bool,
    icon_tex: Option<egui::TextureHandle>,
    // editor
    edit: Option<ApkEdit>,
    edit_sel: Option<String>,
    edit_text: String,
    edit_is_text: bool,
    edit_filter: String,
    edit_add_path: String,
}

// ------------------------------------------------------------------ settings

fn settings_path() -> Option<PathBuf> {
    std::env::var_os("APPDATA").map(|a| PathBuf::from(a).join("AntiSplit").join("settings.ini"))
}

fn load_settings() -> (usize, bool) {
    let txt = settings_path().and_then(|p| std::fs::read_to_string(p).ok()).unwrap_or_default();
    let mut lang = None;
    let mut dark = true;
    for l in txt.lines() {
        if let Some(v) = l.strip_prefix("lang=") {
            lang = Some(i18n::index_of(v.trim()));
        }
        if let Some(v) = l.strip_prefix("theme=") {
            dark = v.trim() != "light";
        }
    }
    let lang = lang.unwrap_or_else(|| {
        // first start: follow the Windows display language when we have it
        let sys = std::env::var("LANG").unwrap_or_default();
        i18n::index_of(sys.get(..2).unwrap_or("en"))
    });
    (lang, dark)
}

fn save_settings(lang: usize, dark: bool) {
    if let Some(p) = settings_path() {
        let _ = std::fs::create_dir_all(p.parent().unwrap());
        let _ = std::fs::write(p, format!("lang={}\ntheme={}\n", i18n::LANGS[lang].0, if dark { "dark" } else { "light" }));
    }
}

// ------------------------------------------------------------------ look

pub fn run(initial: Vec<PathBuf>) -> eframe::Result<()> {
    let mut vp = egui::ViewportBuilder::default()
        .with_title("AntiSplit for Windows")
        .with_inner_size([1100.0, 700.0])
        .with_min_inner_size([720.0, 460.0])
        .with_maximized(true)
        .with_drag_and_drop(true);
    if let Ok(img) = image::load_from_memory(include_bytes!("../assets/icon.ico")) {
        let rgba = img.to_rgba8();
        vp = vp.with_icon(egui::IconData { width: rgba.width(), height: rgba.height(), rgba: rgba.into_raw() });
    }
    let opts = eframe::NativeOptions { viewport: vp, ..Default::default() };
    eframe::run_native(
        "AntiSplit for Windows",
        opts,
        Box::new(move |cc| {
            fonts(&cc.egui_ctx);
            let mut app = App::new();
            style(&cc.egui_ctx, app.dark);
            if !initial.is_empty() {
                app.load(cc.egui_ctx.clone(), initial);
            }
            Ok(Box::new(app))
        }),
    )
}

fn fonts(ctx: &egui::Context) {
    let mut f = egui::FontDefinitions::default();
    let dir = std::env::var_os("WINDIR").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("C:\\Windows")).join("Fonts");
    let mut ui_fonts = vec![];
    // bold Windows UI fonts; Segoe UI covers Latin, Cyrillic and Arabic, Arial / Tahoma fill gaps
    for name in ["segoeuib.ttf", "seguisb.ttf", "arialbd.ttf", "tahomabd.ttf", "segoeui.ttf", "tahoma.ttf", "arial.ttf"] {
        if let Ok(d) = std::fs::read(dir.join(name)) {
            f.font_data.insert(name.into(), egui::FontData::from_owned(d));
            ui_fonts.push(name.to_string());
        }
    }
    let mut mono = vec![];
    if let Ok(d) = std::fs::read(dir.join("consolab.ttf")) {
        f.font_data.insert("consolab".into(), egui::FontData::from_owned(d));
        mono.push("consolab".to_string());
    }
    egui_phosphor::add_to_fonts(&mut f, egui_phosphor::Variant::Bold);
    let prop = f.families.entry(egui::FontFamily::Proportional).or_default();
    for (i, n) in ui_fonts.iter().enumerate() {
        prop.insert(i, n.clone());
    }
    let m = f.families.entry(egui::FontFamily::Monospace).or_default();
    for (i, n) in mono.iter().enumerate() {
        m.insert(i, n.clone());
    }
    m.extend(ui_fonts.iter().cloned());
    m.push("phosphor".into());
    ctx.set_fonts(f);
}

struct Pal {
    bg: Color32,
    card: Color32,
    stroke: Color32,
    text: Color32,
    weak: Color32,
    accent: Color32,
    on_accent: Color32,
    hover: Color32,
}

fn pal(dark: bool) -> Pal {
    if dark {
        Pal {
            bg: Color32::from_rgb(32, 32, 32),
            card: Color32::from_rgb(43, 43, 43),
            stroke: Color32::from_rgb(58, 58, 58),
            text: Color32::from_rgb(255, 255, 255),
            weak: Color32::from_rgb(190, 190, 190),
            accent: Color32::from_rgb(96, 205, 255),
            on_accent: Color32::BLACK,
            hover: Color32::from_rgb(55, 55, 55),
        }
    } else {
        Pal {
            bg: Color32::from_rgb(243, 243, 243),
            card: Color32::from_rgb(255, 255, 255),
            stroke: Color32::from_rgb(222, 222, 222),
            text: Color32::from_rgb(26, 26, 26),
            weak: Color32::from_rgb(90, 90, 90),
            accent: Color32::from_rgb(0, 95, 184),
            on_accent: Color32::WHITE,
            hover: Color32::from_rgb(234, 234, 234),
        }
    }
}

fn style(ctx: &egui::Context, dark: bool) {
    let p = pal(dark);
    let mut v = if dark { egui::Visuals::dark() } else { egui::Visuals::light() };
    v.panel_fill = p.bg;
    v.window_fill = p.card;
    v.extreme_bg_color = if dark { Color32::from_rgb(28, 28, 28) } else { Color32::WHITE };
    v.faint_bg_color = if dark { Color32::from_rgb(38, 38, 38) } else { Color32::from_rgb(249, 249, 249) };
    v.override_text_color = Some(p.text);
    v.hyperlink_color = p.accent;
    v.selection.bg_fill = p.accent.linear_multiply(if dark { 0.45 } else { 0.3 });
    v.selection.stroke = egui::Stroke::new(1.0_f32, p.accent);
    let r = egui::Rounding::same(6.0);
    v.window_rounding = egui::Rounding::same(8.0);
    v.menu_rounding = r;
    for w in [&mut v.widgets.inactive, &mut v.widgets.hovered, &mut v.widgets.active, &mut v.widgets.noninteractive, &mut v.widgets.open] {
        w.rounding = r;
    }
    v.widgets.noninteractive.bg_stroke = egui::Stroke::new(1.0_f32, p.stroke);
    v.widgets.inactive.bg_fill = p.card;
    v.widgets.inactive.weak_bg_fill = p.card;
    v.widgets.inactive.bg_stroke = egui::Stroke::new(1.0_f32, p.stroke);
    v.widgets.hovered.bg_fill = p.hover;
    v.widgets.hovered.weak_bg_fill = p.hover;
    v.widgets.hovered.bg_stroke = egui::Stroke::new(1.0_f32, p.accent.linear_multiply(0.6));
    v.widgets.active.bg_fill = p.hover;
    v.widgets.active.weak_bg_fill = p.hover;
    let theme = if dark { egui::Theme::Dark } else { egui::Theme::Light };
    // fixed theme: do not follow the Windows setting behind the user's back
    ctx.set_theme(if dark { egui::ThemePreference::Dark } else { egui::ThemePreference::Light });
    let mut st = (*ctx.style_of(theme)).clone();
    st.visuals = v;
    st.spacing.item_spacing = egui::vec2(10.0, 10.0);
    st.spacing.button_padding = egui::vec2(14.0, 7.0);
    st.spacing.interact_size.y = 32.0;
    st.spacing.icon_width = 20.0;
    for (t, f) in st.text_styles.iter_mut() {
        f.size = match t {
            egui::TextStyle::Heading => 24.0,
            egui::TextStyle::Small => 13.5,
            egui::TextStyle::Monospace => 14.5,
            _ => 16.5,
        };
    }
    ctx.set_style_of(theme, st);
}

fn card<R>(ui: &mut egui::Ui, dark: bool, f: impl FnOnce(&mut egui::Ui) -> R) -> R {
    let p = pal(dark);
    egui::Frame::none()
        .fill(p.card)
        .stroke(egui::Stroke::new(1.0_f32, p.stroke))
        .rounding(8.0)
        .inner_margin(egui::Margin::same(14.0))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            f(ui)
        })
        .inner
}

fn row<R>(rtl: bool, ui: &mut egui::Ui, f: impl FnOnce(&mut egui::Ui) -> R) -> R {
    let l = if rtl { Layout::right_to_left(Align::Center) } else { Layout::left_to_right(Align::Center) };
    let h = ui.spacing().interact_size.y;
    ui.allocate_ui_with_layout(egui::vec2(ui.available_width(), h), l.with_main_wrap(true), f).inner
}

fn decode_icon(bytes: &[u8]) -> Option<egui::ColorImage> {
    let img = image::load_from_memory(bytes).ok()?.to_rgba8();
    Some(egui::ColorImage::from_rgba_unmultiplied([img.width() as usize, img.height() as usize], img.as_raw()))
}

impl App {
    fn new() -> App {
        let (lang, dark) = load_settings();
        let s = Shared { adb_path: adb::find_adb(), ..Default::default() };
        App {
            fitted: false,
            tab: Tab::Merge,
            s: Arc::new(Mutex::new(s)),
            sign: true,
            open_folder: true,
            out_dir: None,
            profile: DeviceProfile { abi: "arm64_v8a".into(), density: "xxhdpi".into(), languages: vec!["en".into(), "ar".into()] },
            langs_text: "en, ar".into(),
            level: 6,
            custom_key: None,
            device_idx: 0,
            lang,
            dark,
            icon_tex: None,
            edit: None,
            edit_sel: None,
            edit_text: String::new(),
            edit_is_text: false,
            edit_filter: String::new(),
            edit_add_path: "assets/".into(),
        }
    }

    fn rtl(&self) -> bool {
        i18n::is_rtl(self.lang)
    }

    /// Translated, display-ready text.
    fn t(&self, k: &str) -> String {
        rtl::vis(i18n::get(k, self.lang), self.rtl())
    }

    fn tf(&self, k: &str, a: &[String]) -> String {
        let mut s = i18n::get(k, self.lang).to_string();
        for (i, v) in a.iter().enumerate() {
            s = s.replace(&format!("{{{i}}}"), v);
        }
        rtl::vis(&s, self.rtl())
    }

    /// Dynamic text (file names, app labels) prepared for display.
    fn d(&self, s: &str) -> String {
        rtl::vis(s, false)
    }

    /// Icon + label in reading order.
    fn il(&self, icon: &str, k: &str) -> String {
        if self.rtl() { format!("{}  {icon}", self.t(k)) } else { format!("{icon}  {}", self.t(k)) }
    }

    fn accent_btn(&self, text: String) -> egui::Button<'static> {
        let p = pal(self.dark);
        egui::Button::new(RichText::new(text).size(17.5).color(p.on_accent)).fill(p.accent).min_size(egui::vec2(280.0, 42.0))
    }

    fn log(&self, m: impl Into<String>) {
        self.s.lock().unwrap().log.push(m.into());
    }

    fn spawn(&self, ctx: egui::Context, job: impl FnOnce(Arc<Mutex<Shared>>, &(dyn Fn(String) + Sync)) -> anyhow::Result<()> + Send + 'static) {
        let s = self.s.clone();
        {
            let mut g = s.lock().unwrap();
            if g.busy {
                return;
            }
            g.busy = true;
        }
        std::thread::spawn(move || {
            let s2 = s.clone();
            let c2 = ctx.clone();
            let logf = move |m: String| {
                s2.lock().unwrap().log.push(m);
                c2.request_repaint();
            };
            let r = job(s.clone(), &logf);
            let mut g = s.lock().unwrap();
            if let Err(e) = r {
                g.log.push(format!("ERROR: {e:#}"));
            }
            g.busy = false;
            ctx.request_repaint();
        });
    }

    fn set_icon_from(s: &Arc<Mutex<Shared>>, paths: &[PathBuf]) {
        let img = apktools::app_icon(paths).and_then(|b| decode_icon(&b));
        s.lock().unwrap().icon = Some(img.unwrap_or_else(|| egui::ColorImage::new([1, 1], Color32::TRANSPARENT)));
    }

    fn load(&mut self, ctx: egui::Context, inputs: Vec<PathBuf>) {
        self.tab = Tab::Merge;
        self.spawn(ctx, move |s, log| {
            log(format!("Opening {}", inputs.iter().map(|p| p.display().to_string()).collect::<Vec<_>>().join(", ")));
            let b = merge::load(&inputs, log)?;
            let paths: Vec<PathBuf> = b.apks.iter().map(|a| a.path.clone()).collect();
            let refs: Vec<&merge::SplitApk> = b.apks.iter().collect();
            let pairip = merge::has_pairip(&refs);
            if pairip {
                log("WARNING: Pairip (Google Play integrity protection) detected".into());
            }
            {
                let mut g = s.lock().unwrap();
                g.selected = vec![true; b.apks.len()];
                g.bundle_pairip = pairip;
                g.bundle = Some(b);
            }
            Self::set_icon_from(&s, &paths);
            Ok(())
        });
    }

    fn key(&self) -> anyhow::Result<Key> {
        match &self.custom_key {
            Some((k, c)) => Key::from_files(k, c),
            None => Key::builtin(),
        }
    }

    fn app_header(&self, ui: &mut egui::Ui, b: &Bundle) {
        let p = pal(self.dark);
        let Some(base) = b.base() else {
            ui.colored_label(Color32::LIGHT_RED, self.t("no_base"));
            return;
        };
        card(ui, self.dark, |ui| {
            row(self.rtl(), ui, |ui| {
                if let Some(t) = &self.icon_tex {
                    if t.size()[0] > 1 {
                        ui.add(egui::Image::new(t).fit_to_exact_size(egui::vec2(64.0, 64.0)).rounding(14.0));
                    } else {
                        ui.label(RichText::new(ic::ANDROID_LOGO).size(52.0).color(p.accent));
                    }
                } else {
                    ui.add(egui::Spinner::new().size(40.0));
                }
                let lay = if self.rtl() { Layout::top_down(Align::Max) } else { Layout::top_down(Align::Min) };
                ui.with_layout(lay, |ui| {
                    ui.spacing_mut().item_spacing.y = 4.0;
                    let title = if base.info.label.is_empty() || base.info.label.starts_with('@') { base.info.package.clone() } else { base.info.label.clone() };
                    ui.label(RichText::new(self.d(&title)).size(21.0).color(p.text));
                    ui.label(RichText::new(&base.info.package).color(p.accent));
                    ui.label(RichText::new(format!("v{} ({})  ·  SDK {} – {}", base.info.version_name, base.info.version_code, base.info.min_sdk, base.info.target_sdk)).color(p.weak));
                });
            });
        });
    }

    // ------------------------------------------------------------------ merge

    fn do_merge(&mut self, ctx: egui::Context) {
        let (output, picked) = {
            let g = self.s.lock().unwrap();
            let Some(b) = &g.bundle else { return };
            let default_dir = self
                .out_dir
                .clone()
                .or_else(|| b.source[0].parent().map(|p| if b.source[0].is_dir() { b.source[0].clone() } else { p.to_path_buf() }))
                .unwrap_or_default();
            let name = format!("{}_antisplit.apk", b.display_name());
            let out = if self.out_dir.is_some() {
                Some(default_dir.join(name))
            } else {
                rfd::FileDialog::new().set_directory(&default_dir).set_file_name(&name).add_filter("APK", &["apk"]).save_file()
            };
            (out, g.selected.clone())
        };
        let Some(output) = output else { return };
        let key = if self.sign {
            match self.key() {
                Ok(k) => Some(k),
                Err(e) => {
                    self.log(format!("ERROR: {e:#}"));
                    return;
                }
            }
        } else {
            None
        };
        let opts = MergeOptions { sign: self.sign, compression: self.level, sign_pairip: true };
        let open = self.open_folder;
        self.spawn(ctx, move |s, log| {
            let apks: Vec<merge::SplitApk> = {
                let g = s.lock().unwrap();
                let b = g.bundle.as_ref().ok_or_else(|| anyhow::anyhow!("nothing loaded"))?;
                b.apks.iter().zip(&picked).filter(|(_, p)| **p).map(|(a, _)| a.clone()).collect()
            };
            let refs: Vec<&merge::SplitApk> = apks.iter().collect();
            let t = std::time::Instant::now();
            merge::merge(&refs, &output, &opts, key.as_ref(), log)?;
            log(format!("Finished in {:.1} s", t.elapsed().as_secs_f32()));
            s.lock().unwrap().last_output = Some(output.clone());
            if open {
                reveal(&output);
            }
            Ok(())
        });
    }

    fn ui_merge(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let p = pal(self.dark);
        row(self.rtl(), ui, |ui| {
            if ui.button(self.il(ic::PACKAGE, "open_bundle")).clicked() {
                if let Some(f) = rfd::FileDialog::new().add_filter("Split APK", &["apks", "xapk", "apkm", "zip"]).add_filter("*", &["*"]).pick_file() {
                    self.load(ctx.clone(), vec![f]);
                }
            }
            if ui.button(self.il(ic::FILES, "select_apks")).clicked() {
                if let Some(f) = rfd::FileDialog::new().add_filter("APK", &["apk"]).pick_files() {
                    self.load(ctx.clone(), f);
                }
            }
            if ui.button(self.il(ic::FOLDER_OPEN, "open_folder")).clicked() {
                if let Some(d) = rfd::FileDialog::new().pick_folder() {
                    self.load(ctx.clone(), vec![d]);
                }
            }
        });
        ui.label(RichText::new(self.t("drag_tip")).color(p.weak));

        let has = self.s.lock().unwrap().bundle.is_some();
        if !has {
            ui.add_space(40.0);
            ui.vertical_centered(|ui| {
                ui.label(RichText::new(ic::DOWNLOAD).size(64.0).color(p.accent));
                ui.label(RichText::new(self.t("drop_big")).size(26.0).color(p.accent));
                ui.label(RichText::new(self.t("supported")).color(p.weak));
            });
            ui.add_space(30.0);
            row(self.rtl(), ui, |ui| {
                ui.add_enabled(false, self.accent_btn(self.il(ic::ARROWS_MERGE, "merge_btn")));
                ui.label(RichText::new(self.t("open_first")).color(p.weak));
            });
            return;
        }
        {
            let g = self.s.lock().unwrap();
            self.app_header(ui, g.bundle.as_ref().unwrap());
            if g.bundle_pairip {
                ui.label(RichText::new(if self.rtl() { format!("{}  {}", self.t("pairip_yes"), ic::SHIELD_WARNING) } else { format!("{}  {}", ic::SHIELD_WARNING, self.t("pairip_yes")) }).color(Color32::from_rgb(255, 170, 60)));
            }
        }
        let busy;
        {
            let mut g = self.s.lock().unwrap();
            busy = g.busy;
            let Shared { bundle, selected, .. } = &mut *g;
            let b = bundle.as_ref().unwrap();
            let count = selected.iter().filter(|s| **s).count();
            row(self.rtl(), ui, |ui| {
                if ui.button(self.il(ic::CHECK, "select_all")).clicked() {
                    selected.iter_mut().for_each(|s| *s = true);
                }
                if ui.button(self.il(ic::DEVICE_MOBILE, "select_device")).clicked() {
                    let mut pr = self.profile.clone();
                    pr.languages = self.langs_text.split([',', ' ']).filter(|s| !s.is_empty()).map(|s| s.to_string()).collect();
                    *selected = merge::select_for_device(&b.apks, &pr);
                }
                ui.label(RichText::new(self.tf("selected_of", &[count.to_string(), selected.len().to_string()])).color(p.weak));
            });
            card(ui, self.dark, |ui| {
                egui::ScrollArea::vertical().max_height(250.0).id_salt("splits").auto_shrink([false, true]).show(ui, |ui| {
                    egui::Grid::new("splits_grid").striped(true).num_columns(4).spacing([18.0, 8.0]).show(ui, |ui| {
                        for (i, a) in b.apks.iter().enumerate() {
                            let base = a.kind == Kind::Base;
                            let color = match a.kind {
                                Kind::Base => p.accent,
                                Kind::Abi => Color32::from_rgb(230, 160, 40),
                                Kind::Density => Color32::from_rgb(90, 150, 240),
                                Kind::Language => Color32::from_rgb(170, 110, 230),
                                Kind::Feature => p.weak,
                            };
                            let mut cells: Vec<Box<dyn FnOnce(&mut egui::Ui) + '_>> = vec![];
                            let sel = &mut selected[i];
                            cells.push(Box::new(move |ui: &mut egui::Ui| {
                                ui.add_enabled(!base, egui::Checkbox::without_text(sel));
                            }));
                            let name = a.name.clone();
                            cells.push(Box::new(move |ui: &mut egui::Ui| {
                                ui.label(name);
                            }));
                            let kl = a.kind.label();
                            cells.push(Box::new(move |ui: &mut egui::Ui| {
                                ui.label(RichText::new(kl).color(color));
                            }));
                            let size = format!("{:.2} MB", a.size as f64 / 1048576.0);
                            cells.push(Box::new(move |ui: &mut egui::Ui| {
                                ui.label(size);
                            }));
                            if self.rtl() {
                                cells.reverse();
                            }
                            for c in cells {
                                c(ui);
                            }
                            ui.end_row();
                        }
                    });
                });
            });
        }
        row(self.rtl(), ui, |ui| {
            { let l = self.t("sign_result"); ui.checkbox(&mut self.sign, l) };
            { let l = self.t("show_explorer"); ui.checkbox(&mut self.open_folder, l) };
        });
        row(self.rtl(), ui, |ui| {
            let where_ = match &self.out_dir {
                Some(d) => d.display().to_string(),
                None => self.t("ask_every"),
            };
            ui.label(RichText::new(self.t("save_to")).color(p.weak));
            ui.label(where_);
            if ui.small_button(self.il(ic::FOLDER, "change")).clicked() {
                self.out_dir = rfd::FileDialog::new().pick_folder();
            }
            if self.out_dir.is_some() && ui.small_button(self.t("ask_every")).clicked() {
                self.out_dir = None;
            }
        });
        row(self.rtl(), ui, |ui| {
            let label = if busy { self.t("working") } else { self.il(ic::ARROWS_MERGE, "merge_btn") };
            if ui.add_enabled(!busy, self.accent_btn(label)).clicked() {
                self.do_merge(ctx.clone());
            }
            if busy {
                ui.add(egui::Spinner::new());
            }
        });
    }

    // ------------------------------------------------------------------ editor

    fn open_edit(&mut self, ctx: &egui::Context, path: PathBuf) {
        match ApkEdit::open(&path) {
            Ok(e) => {
                self.log(format!("Opened {} ({} files)", path.display(), e.entries.len()));
                self.edit = Some(e);
                self.edit_sel = None;
                self.edit_text.clear();
                self.icon_tex = None;
                let p2 = path.clone();
                let s = self.s.clone();
                let c = ctx.clone();
                std::thread::spawn(move || {
                    Self::set_icon_from(&s, &[p2]);
                    c.request_repaint();
                });
            }
            Err(e) => self.log(format!("ERROR: {e:#}")),
        }
    }

    fn select_entry(&mut self, name: String) {
        let Some(e) = &self.edit else { return };
        match e.read(&name) {
            Ok(d) => match apktools::as_text(&name, &d) {
                Some(t) => {
                    self.edit_text = t;
                    self.edit_is_text = true;
                }
                None => {
                    self.edit_text.clear();
                    self.edit_is_text = false;
                }
            },
            Err(err) => {
                self.edit_text = format!("{err:#}");
                self.edit_is_text = false;
            }
        }
        self.edit_sel = Some(name);
    }

    fn ui_edit(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let p = pal(self.dark);
        let busy = self.s.lock().unwrap().busy;
        row(self.rtl(), ui, |ui| {
            if ui.button(self.il(ic::FOLDER_OPEN, "open_apk")).clicked() {
                if let Some(f) = rfd::FileDialog::new().add_filter("APK", &["apk", "zip", "jar"]).pick_file() {
                    self.open_edit(ctx, f);
                }
            }
            if self.edit.is_some() {
                { let l = self.t("sign_result"); ui.checkbox(&mut self.sign, l) };
                if ui.add_enabled(!busy, self.accent_btn(self.il(ic::FLOPPY_DISK, "save_apk"))).clicked() {
                    self.save_edit(ctx);
                }
                if busy {
                    ui.add(egui::Spinner::new());
                }
            }
        });
        if self.edit.is_none() {
            ui.add_space(50.0);
            ui.vertical_centered(|ui| {
                ui.label(RichText::new(ic::FILE_CODE).size(64.0).color(p.accent));
                ui.label(RichText::new(self.t("edit_title")).size(26.0).color(p.accent));
                ui.label(RichText::new(self.t("edit_hint")).color(p.weak));
            });
            return;
        }
        let (n_files, n_changes, file_name) = {
            let e = self.edit.as_ref().unwrap();
            (e.names().len(), e.changes.len(), e.path.file_name().unwrap_or_default().to_string_lossy().to_string())
        };
        row(self.rtl(), ui, |ui| {
            if let Some(t) = &self.icon_tex {
                if t.size()[0] > 1 {
                    ui.add(egui::Image::new(t).fit_to_exact_size(egui::vec2(36.0, 36.0)).rounding(8.0));
                }
            }
            ui.label(RichText::new(self.d(&file_name)).size(18.0));
            ui.label(RichText::new(self.tf("files_n", &[n_files.to_string()])).color(p.weak));
            if n_changes > 0 {
                ui.label(RichText::new(self.tf("changes_n", &[n_changes.to_string()])).color(p.accent));
            }
        });

        let list_w = 340.0;
        let avail_h = ui.available_height();
        let rtl = self.rtl();
        let list = |this: &mut App, ui: &mut egui::Ui| {
            ui.allocate_ui_with_layout(egui::vec2(list_w, avail_h), Layout::top_down(Align::Min), |ui| {
                card(ui, this.dark, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(ic::MAGNIFYING_GLASS);
                        let h = this.t("search");
                        ui.add(egui::TextEdit::singleline(&mut this.edit_filter).hint_text(h).desired_width(f32::INFINITY));
                    });
                    let names = this.edit.as_ref().unwrap().names();
                    let filter = this.edit_filter.to_ascii_lowercase();
                    let mut clicked = None;
                    egui::ScrollArea::vertical().id_salt("entries").auto_shrink([false, false]).max_height(avail_h - 90.0).show(ui, |ui| {
                        for n in names.iter().filter(|n| filter.is_empty() || n.to_ascii_lowercase().contains(&filter)) {
                            let ch = this.edit.as_ref().unwrap().changes.get(n);
                            let icon = if n.ends_with(".xml") { ic::FILE_CODE } else if n.ends_with(".so") || n.ends_with(".dex") { ic::CPU } else if n.starts_with("META-INF/") { ic::SIGNATURE } else { ic::FILE };
                            let mut txt = RichText::new(format!("{icon}  {n}")).size(14.5);
                            match ch {
                                Some(Change::Delete) => txt = txt.strikethrough().color(Color32::from_rgb(220, 80, 80)),
                                Some(Change::Put(_)) => txt = txt.color(p.accent),
                                None => {}
                            }
                            let sel = this.edit_sel.as_deref() == Some(n.as_str());
                            if ui.add(egui::SelectableLabel::new(sel, txt)).clicked() {
                                clicked = Some(n.clone());
                            }
                        }
                    });
                    if let Some(c) = clicked {
                        this.select_entry(c);
                    }
                });
            });
        };
        let editor = |this: &mut App, ui: &mut egui::Ui| {
            ui.allocate_ui_with_layout(egui::vec2(ui.available_width(), avail_h), Layout::top_down(Align::Min), |ui| {
                card(ui, this.dark, |ui| {
                    let Some(sel) = this.edit_sel.clone() else {
                        ui.label(RichText::new(this.t("edit_hint")).color(p.weak));
                        this.add_file_row(ui);
                        return;
                    };
                    ui.label(RichText::new(&sel).color(p.accent));
                    row(this.rtl(), ui, |ui| {
                        if this.edit_is_text && ui.button(this.il(ic::CHECK, "apply")).clicked() {
                            let e = this.edit.as_mut().unwrap();
                            let cur = e.read(&sel).unwrap_or_default();
                            match apktools::from_text(&cur, &this.edit_text) {
                                Ok(data) => {
                                    if sel == "AndroidManifest.xml" {
                                        match crate::axml::info(&data) {
                                            Ok(i) => this.s.lock().unwrap().log.push(format!("Manifest OK: {} v{} ({})", i.package, i.version_name, i.version_code)),
                                            Err(err) => this.s.lock().unwrap().log.push(format!("WARNING: manifest check: {err}")),
                                        }
                                    }
                                    e.changes.insert(sel.clone(), Change::Put(data));
                                    this.s.lock().unwrap().log.push(format!("Changed {sel}"));
                                }
                                Err(err) => this.s.lock().unwrap().log.push(format!("ERROR: {err:#}")),
                            }
                        }
                        if ui.button(this.il(ic::EXPORT, "extract")).clicked() {
                            let data = this.edit.as_ref().unwrap().read(&sel);
                            let fname = sel.rsplit('/').next().unwrap_or("file").to_string();
                            if let (Ok(d), Some(out)) = (data, rfd::FileDialog::new().set_file_name(&fname).save_file()) {
                                match std::fs::write(&out, d) {
                                    Ok(_) => this.log(format!("Saved {}", out.display())),
                                    Err(e) => this.log(format!("ERROR: {e}")),
                                }
                            }
                        }
                        if ui.button(this.il(ic::SWAP, "replace")).clicked() {
                            if let Some(f) = rfd::FileDialog::new().pick_file() {
                                match std::fs::read(&f) {
                                    Ok(d) => {
                                        this.edit.as_mut().unwrap().changes.insert(sel.clone(), Change::Put(d));
                                        this.log(format!("Replaced {sel}"));
                                        this.select_entry(sel.clone());
                                    }
                                    Err(e) => this.log(format!("ERROR: {e}")),
                                }
                            }
                        }
                        if ui.button(this.il(ic::TRASH, "delete")).clicked() {
                            this.edit.as_mut().unwrap().changes.insert(sel.clone(), Change::Delete);
                            this.log(format!("Deleted {sel}"));
                        }
                        if this.edit.as_ref().unwrap().changes.contains_key(&sel) && ui.button(this.il(ic::ARROW_COUNTER_CLOCKWISE, "revert")).clicked() {
                            this.edit.as_mut().unwrap().changes.remove(&sel);
                            this.select_entry(sel.clone());
                        }
                    });
                    this.add_file_row(ui);
                    if this.edit_is_text {
                        egui::ScrollArea::both().id_salt("editor").auto_shrink([false, false]).show(ui, |ui| {
                            ui.add(egui::TextEdit::multiline(&mut this.edit_text).code_editor().desired_width(f32::INFINITY).desired_rows(30));
                        });
                    } else {
                        ui.label(RichText::new(this.t("binary_file")).color(p.weak));
                    }
                });
            });
        };
        ui.horizontal_top(|ui| {
            if rtl {
                // files on the right in right-to-left languages
                ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
                    list(self, ui);
                    editor(self, ui);
                });
            } else {
                list(self, ui);
                editor(self, ui);
            }
        });
    }

    fn add_file_row(&mut self, ui: &mut egui::Ui) {
        row(self.rtl(), ui, |ui| {
            ui.add(egui::TextEdit::singleline(&mut self.edit_add_path).desired_width(200.0));
            if ui.button(self.il(ic::FILE_PLUS, "add_file")).clicked() {
                if let Some(f) = rfd::FileDialog::new().pick_file() {
                    let fname = f.file_name().unwrap_or_default().to_string_lossy().to_string();
                    let target = if self.edit_add_path.is_empty() || self.edit_add_path.ends_with('/') { format!("{}{fname}", self.edit_add_path) } else { self.edit_add_path.clone() };
                    let target = target.trim_start_matches('/').replace('\\', "/");
                    match std::fs::read(&f) {
                        Ok(d) => {
                            self.edit.as_mut().unwrap().changes.insert(target.clone(), Change::Put(d));
                            self.log(format!("Added {target}"));
                        }
                        Err(e) => self.log(format!("ERROR: {e}")),
                    }
                }
            }
        });
    }

    fn save_edit(&mut self, ctx: &egui::Context) {
        let Some(e) = self.edit.clone() else { return };
        let stem = e.path.file_stem().unwrap_or_default().to_string_lossy().to_string();
        let Some(out) = rfd::FileDialog::new()
            .set_directory(e.path.parent().unwrap_or(Path::new(".")))
            .set_file_name(format!("{stem}_edited.apk"))
            .add_filter("APK", &["apk"])
            .save_file()
        else {
            return;
        };
        if out == e.path {
            self.log("ERROR: choose a different file name than the original");
            return;
        }
        let key = if self.sign {
            match self.key() {
                Ok(k) => Some(k),
                Err(err) => {
                    self.log(format!("ERROR: {err:#}"));
                    return;
                }
            }
        } else {
            None
        };
        let (sign_it, level, open) = (self.sign, self.level, self.open_folder);
        self.spawn(ctx.clone(), move |s, log| {
            log(format!("Saving {} ({} changes)…", out.display(), e.changes.len()));
            e.save(&out, sign_it, key.as_ref(), level, log)?;
            let size = std::fs::metadata(&out).map(|m| m.len()).unwrap_or(0);
            log(format!("Done: {} ({:.1} MB)", out.display(), size as f64 / 1048576.0));
            s.lock().unwrap().last_output = Some(out.clone());
            if open {
                reveal(&out);
            }
            Ok(())
        });
    }

    // ------------------------------------------------------------------ sign

    fn ui_sign(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let p = pal(self.dark);
        ui.heading(self.t("sign_title"));
        ui.label(RichText::new(self.t("sign_desc")).color(p.weak));
        card(ui, self.dark, |ui| {
            ui.label(RichText::new(self.il(ic::KEY, "key_title")).size(18.0));
            match &self.custom_key {
                None => {
                    ui.label(self.t("builtin_key"));
                }
                Some((k, c)) => {
                    ui.label(format!("{}\n{}", k.display(), c.display()));
                }
            }
            row(self.rtl(), ui, |ui| {
                if ui.button(self.il(ic::KEY, "own_key")).clicked() {
                    if let Some(k) = rfd::FileDialog::new().set_title("Private key (.pk8)").add_filter("PKCS#8", &["pk8"]).pick_file() {
                        if let Some(c) = rfd::FileDialog::new().set_title("Certificate (.pem / .der)").add_filter("Certificate", &["pem", "der", "crt", "x509"]).pick_file() {
                            match Key::from_files(&k, &c) {
                                Ok(key) => {
                                    self.log(format!("Loaded key, certificate SHA-256 {}", sign::cert_sha256(&key)));
                                    self.custom_key = Some((k, c));
                                }
                                Err(e) => self.log(format!("ERROR: {e:#}")),
                            }
                        }
                    }
                }
                if self.custom_key.is_some() && ui.button(self.t("use_builtin")).clicked() {
                    self.custom_key = None;
                }
            });
        });
        let busy = self.s.lock().unwrap().busy;
        if ui.add_enabled(!busy, self.accent_btn(self.il(ic::SEAL_CHECK, "choose_sign"))).clicked() {
            if let Some(input) = rfd::FileDialog::new().add_filter("APK", &["apk"]).pick_file() {
                let stem = input.file_stem().unwrap_or_default().to_string_lossy().to_string();
                if let Some(out) = rfd::FileDialog::new()
                    .set_directory(input.parent().unwrap_or(Path::new(".")))
                    .set_file_name(format!("{stem}_signed.apk"))
                    .add_filter("APK", &["apk"])
                    .save_file()
                {
                    match self.key() {
                        Ok(key) => {
                            let open = self.open_folder;
                            self.spawn(ctx.clone(), move |s, log| {
                                log(format!("Signing {}", input.display()));
                                sign::sign_apk(&input, &out, &key, log)?;
                                log(format!("Done: {}", out.display()));
                                s.lock().unwrap().last_output = Some(out.clone());
                                if open {
                                    reveal(&out);
                                }
                                Ok(())
                            });
                        }
                        Err(e) => self.log(format!("ERROR: {e:#}")),
                    }
                }
            }
        }
    }

    // ------------------------------------------------------------------ info

    fn load_info(&mut self, ctx: egui::Context, f: Vec<PathBuf>) {
        self.icon_tex = None;
        self.spawn(ctx, move |s, log| {
            let b = merge::load(&f, log)?;
            let paths: Vec<PathBuf> = b.apks.iter().map(|a| a.path.clone()).collect();
            s.lock().unwrap().info = Some(b);
            Self::set_icon_from(&s, &paths);
            Ok(())
        });
    }

    fn ui_info(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let p = pal(self.dark);
        ui.heading(self.t("info_title"));
        if ui.button(self.il(ic::MAGNIFYING_GLASS, "open_any")).clicked() {
            if let Some(f) = rfd::FileDialog::new().add_filter("Android package", &["apk", "apks", "xapk", "apkm", "zip"]).pick_file() {
                self.load_info(ctx.clone(), vec![f]);
            }
        }
        let g = self.s.lock().unwrap();
        let Some(b) = &g.info else { return };
        self.app_header(ui, b);
        egui::ScrollArea::vertical().id_salt("info").auto_shrink([false, false]).show(ui, |ui| {
            let Some(base) = b.base() else { return };
            let i = &base.info;
            card(ui, self.dark, |ui| {
                egui::Grid::new("info_grid").num_columns(2).striped(true).spacing([24.0, 8.0]).show(ui, |ui| {
                    for (k, v) in [
                        ("package", i.package.clone()),
                        ("version_name", i.version_name.clone()),
                        ("version_code", i.version_code.clone()),
                        ("min_sdk", i.min_sdk.clone()),
                        ("target_sdk", i.target_sdk.clone()),
                        ("label", i.label.clone()),
                        ("apk_files", b.apks.len().to_string()),
                        ("total_size", format!("{:.2} MB", b.apks.iter().map(|a| a.size).sum::<u64>() as f64 / 1048576.0)),
                    ] {
                        if self.rtl() {
                            ui.label(self.d(&v));
                            ui.label(RichText::new(self.t(k)).color(p.accent));
                        } else {
                            ui.label(RichText::new(self.t(k)).color(p.accent));
                            ui.label(self.d(&v));
                        }
                        ui.end_row();
                    }
                });
            });
            card(ui, self.dark, |ui| {
                ui.label(RichText::new(self.t("splits")).size(18.0));
                for a in &b.apks {
                    ui.label(format!("{}  —  {} {}", a.name, a.kind.label(), a.qualifier));
                }
            });
            card(ui, self.dark, |ui| {
                ui.label(RichText::new(format!("{} ({})", self.t("permissions"), i.permissions.len())).size(18.0));
                for perm in &i.permissions {
                    ui.label(RichText::new(perm).size(14.5));
                }
            });
        });
    }

    // ------------------------------------------------------------------ detect

    fn ui_detect(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let p = pal(self.dark);
        ui.heading(self.t("detect_title"));
        ui.label(RichText::new(self.t("detect_desc")).color(p.weak));
        let busy = self.s.lock().unwrap().busy;
        row(self.rtl(), ui, |ui| {
            if ui.add_enabled(!busy, self.accent_btn(self.il(ic::SHIELD_CHECK, "scan_btn"))).clicked() {
                if let Some(f) = rfd::FileDialog::new().add_filter("Android package", &["apk", "apks", "xapk", "apkm", "zip"]).pick_file() {
                    self.scan(ctx.clone(), vec![f]);
                }
            }
            if busy {
                ui.add(egui::Spinner::new());
            }
        });
        let report = self.s.lock().unwrap().report.clone();
        let Some((name, r)) = report else { return };
        egui::ScrollArea::vertical().id_salt("detect").auto_shrink([false, false]).show(ui, |ui| {
            card(ui, self.dark, |ui| {
                row(self.rtl(), ui, |ui| {
                    if let Some(t) = &self.icon_tex {
                        if t.size()[0] > 1 {
                            ui.add(egui::Image::new(t).fit_to_exact_size(egui::vec2(48.0, 48.0)).rounding(10.0));
                        }
                    }
                    ui.label(RichText::new(self.d(&name)).size(19.0));
                });
                let (icon, text, color) = if r.pairip {
                    (ic::SHIELD_WARNING, self.t("pairip_yes"), Color32::from_rgb(255, 150, 40))
                } else {
                    (ic::SHIELD_CHECK, self.t("pairip_no"), Color32::from_rgb(60, 190, 110))
                };
                let line = if self.rtl() { format!("{text}  {icon}") } else { format!("{icon}  {text}") };
                ui.label(RichText::new(line).size(22.0).color(color));
                for e in &r.pairip_evidence {
                    ui.label(RichText::new(e).color(p.weak).size(14.0));
                }
            });
            let section = |ui: &mut egui::Ui, title: String, icon: &str, items: &[String], empty: String| {
                card(ui, self.dark, |ui| {
                    let head = if self.rtl() { format!("{title}  {icon}") } else { format!("{icon}  {title}") };
                    ui.label(RichText::new(head).size(18.0).color(p.accent));
                    if items.is_empty() {
                        ui.label(RichText::new(empty).color(p.weak));
                    }
                    for it in items {
                        ui.label(self.d(it));
                    }
                });
            };
            section(ui, self.t("protections"), ic::LOCK, &r.protections, self.t("nothing"));
            section(ui, self.t("encryption"), ic::KEY, &r.encryption, self.t("none"));
            section(ui, self.t("signatures"), ic::SIGNATURE, &r.signatures, self.t("none"));
            section(ui, self.t("framework"), ic::CPU, &r.frameworks, "Java / Kotlin".into());
            if !r.notes.is_empty() {
                section(ui, self.t("tab_info"), ic::INFO, &r.notes, String::new());
            }
        });
    }

    fn scan(&mut self, ctx: egui::Context, f: Vec<PathBuf>) {
        self.icon_tex = None;
        self.spawn(ctx, move |s, log| {
            let name = f[0].file_name().unwrap_or_default().to_string_lossy().to_string();
            log(format!("Scanning {name}…"));
            let is_apk = f.len() == 1 && f[0].extension().map_or(false, |e| e.eq_ignore_ascii_case("apk"));
            let (paths, _keep) = if is_apk {
                (f.clone(), None)
            } else {
                let b = merge::load(&f, log)?;
                (b.apks.iter().map(|a| a.path.clone()).collect::<Vec<_>>(), Some(b))
            };
            let r = apktools::detect(&paths, log)?;
            log(format!("Scan finished: pairip = {}, {} protection marker(s)", if r.pairip { "YES" } else { "no" }, r.protections.len()));
            s.lock().unwrap().report = Some((name, r));
            Self::set_icon_from(&s, &paths);
            Ok(())
        });
    }

    // ------------------------------------------------------------------ adb

    fn ui_adb(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let p = pal(self.dark);
        ui.heading(self.t("adb_title"));
        let (adb_path, devices, busy, note, last) = {
            let g = self.s.lock().unwrap();
            (g.adb_path.clone(), g.devices.clone(), g.busy, g.specs_note.clone(), g.last_output.clone())
        };
        let Some(adb_p) = adb_path else {
            ui.colored_label(Color32::from_rgb(230, 160, 40), self.t("adb_missing"));
            if ui.add_enabled(!busy, egui::Button::new(self.il(ic::DOWNLOAD, "download_tools"))).clicked() {
                self.spawn(ctx.clone(), |s, log| {
                    log("Downloading platform-tools…".into());
                    let p = adb::download_platform_tools()?;
                    log(format!("adb ready: {}", p.display()));
                    s.lock().unwrap().adb_path = Some(p);
                    Ok(())
                });
            }
            return;
        };
        ui.label(RichText::new(format!("adb: {}", adb_p.display())).color(p.weak));
        ui.label(RichText::new(self.t("usb_hint")).color(p.weak));
        if ui.add_enabled(!busy, egui::Button::new(self.il(ic::ARROWS_CLOCKWISE, "refresh"))).clicked() {
            let a = adb_p.clone();
            self.spawn(ctx.clone(), move |s, log| {
                let d = adb::devices(&a)?;
                log(format!("{} device(s) found", d.len()));
                s.lock().unwrap().devices = d;
                Ok(())
            });
        }
        if devices.is_empty() {
            ui.label(self.t("no_devices"));
            return;
        }
        if self.device_idx >= devices.len() {
            self.device_idx = 0;
        }
        let dname = |d: &adb::Device| format!("{} {} ({})", d.model, d.serial, d.state);
        egui::ComboBox::from_label(self.t("device")).selected_text(dname(&devices[self.device_idx])).show_ui(ui, |ui| {
            for (i, d) in devices.iter().enumerate() {
                ui.selectable_value(&mut self.device_idx, i, dname(d));
            }
        });
        let serial = devices[self.device_idx].serial.clone();
        row(self.rtl(), ui, |ui| {
            if ui.add_enabled(!busy, egui::Button::new(self.il(ic::DEVICE_MOBILE, "read_profile"))).clicked() {
                let a = adb_p.clone();
                let sr = serial.clone();
                self.spawn(ctx.clone(), move |s, log| {
                    let sp = adb::specs(&a, &sr)?;
                    let note = format!("ABI {} · {} · {} · SDK {}", sp.abi, sp.density, sp.language, sp.sdk);
                    log(format!("Device profile: {note}"));
                    let mut g = s.lock().unwrap();
                    g.specs_note = note;
                    g.new_profile = Some(DeviceProfile { abi: sp.abi, density: sp.density, languages: vec![sp.language] });
                    Ok(())
                });
            }
            if ui.add_enabled(!busy, egui::Button::new(self.il(ic::PACKAGE, "install_apk"))).clicked() {
                if let Some(f) = rfd::FileDialog::new().add_filter("APK", &["apk"]).pick_file() {
                    self.install(ctx.clone(), adb_p.clone(), serial.clone(), vec![f]);
                }
            }
        });
        if !note.is_empty() {
            ui.label(RichText::new(note).color(p.accent));
        }
        if let Some(l) = last {
            let txt = format!("{}: {}", self.t("install_last"), l.file_name().unwrap_or_default().to_string_lossy());
            if ui.add_enabled(!busy, egui::Button::new(txt)).clicked() {
                self.install(ctx.clone(), adb_p.clone(), serial.clone(), vec![l]);
            }
        }
        let loaded: Option<Vec<PathBuf>> = {
            let g = self.s.lock().unwrap();
            g.bundle.as_ref().map(|b| b.apks.iter().zip(&g.selected).filter(|(_, s)| **s).map(|(a, _)| a.path.clone()).collect())
        };
        if let Some(paths) = loaded {
            if ui.add_enabled(!busy && !paths.is_empty(), egui::Button::new(self.tf("install_splits", &[paths.len().to_string()]))).clicked() {
                self.install(ctx.clone(), adb_p, serial, paths);
            }
        }
    }

    fn install(&self, ctx: egui::Context, adb: PathBuf, serial: String, files: Vec<PathBuf>) {
        self.spawn(ctx, move |_, log| {
            log(format!("Installing {} file(s) on {serial}…", files.len()));
            let out = adb::install(&adb, &serial, &files)?;
            log(out.trim().to_string());
            Ok(())
        });
    }

    // ------------------------------------------------------------------ settings

    fn ui_settings(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let p = pal(self.dark);
        ui.heading(self.t("settings_title"));
        card(ui, self.dark, |ui| {
            row(self.rtl(), ui, |ui| {
                ui.label(self.t("theme"));
                let mut dark = self.dark;
                ui.selectable_value(&mut dark, true, if self.rtl() { format!("{}  {}", self.t("dark"), ic::MOON) } else { format!("{}  {}", ic::MOON, self.t("dark")) });
                ui.selectable_value(&mut dark, false, if self.rtl() { format!("{}  {}", self.t("light"), ic::SUN) } else { format!("{}  {}", ic::SUN, self.t("light")) });
                if dark != self.dark {
                    self.dark = dark;
                    style(ctx, dark);
                    save_settings(self.lang, dark);
                }
            });
            row(self.rtl(), ui, |ui| {
                ui.label(self.t("language"));
                self.lang_combo(ui, ctx, "lang_settings");
            });
        });
        card(ui, self.dark, |ui| {
            ui.label(RichText::new(self.il(ic::DEVICE_MOBILE, "device_profile")).size(18.0));
            row(self.rtl(), ui, |ui| {
                ui.label(self.t("arch"));
                egui::ComboBox::from_id_salt("abi").selected_text(self.profile.abi.clone()).show_ui(ui, |ui| {
                    for a in merge::ABIS {
                        ui.selectable_value(&mut self.profile.abi, a.to_string(), a);
                    }
                });
                ui.label(self.t("density"));
                egui::ComboBox::from_id_salt("dpi").selected_text(self.profile.density.clone()).show_ui(ui, |ui| {
                    for d in merge::DENSITIES {
                        ui.selectable_value(&mut self.profile.density, d.to_string(), d);
                    }
                });
            });
            row(self.rtl(), ui, |ui| {
                ui.label(self.t("langs_keep"));
                ui.add(egui::TextEdit::singleline(&mut self.langs_text).desired_width(220.0));
            });
        });
        card(ui, self.dark, |ui| {
            row(self.rtl(), ui, |ui| {
                ui.label(self.t("compression"));
                ui.add(egui::Slider::new(&mut self.level, 0..=9));
            });
        });
        ui.label(RichText::new(self.t("about")).color(p.weak));
        ui.label(RichText::new("AntiSplit.exe --help").monospace().color(p.weak));
    }

    fn lang_combo(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, id: &str) {
        let before = self.lang;
        egui::ComboBox::from_id_salt(id)
            .selected_text(format!("{}  {}", ic::TRANSLATE, rtl::vis(i18n::LANGS[self.lang].1, false)))
            .width(150.0)
            .show_ui(ui, |ui| {
                for (i, (_, name)) in i18n::LANGS.iter().enumerate() {
                    ui.selectable_value(&mut self.lang, i, rtl::vis(name, false));
                }
            });
        if self.lang != before {
            save_settings(self.lang, self.dark);
            ctx.request_repaint();
        }
    }

    fn ui_log(&mut self, ui: &mut egui::Ui) {
        let p = pal(self.dark);
        ui.add_space(8.0);
        row(self.rtl(), ui, |ui| {
            ui.label(RichText::new(self.il(ic::TERMINAL_WINDOW, "log")).size(18.0));
            if ui.small_button(self.il(ic::COPY, "copy")).clicked() {
                let t = self.s.lock().unwrap().log.join("\n");
                ui.output_mut(|o| o.copied_text = t);
            }
            if ui.small_button(self.il(ic::BROOM, "clear")).clicked() {
                self.s.lock().unwrap().log.clear();
            }
        });
        ui.separator();
        egui::ScrollArea::vertical().stick_to_bottom(true).auto_shrink([false, false]).show(ui, |ui| {
            let g = self.s.lock().unwrap();
            for l in &g.log {
                let c = if l.starts_with("ERROR") {
                    Color32::from_rgb(232, 72, 72)
                } else if l.starts_with("WARNING") {
                    Color32::from_rgb(230, 150, 30)
                } else if l.starts_with("Done") || l.starts_with("Manifest OK") {
                    Color32::from_rgb(40, 170, 90)
                } else {
                    p.weak
                };
                ui.add(egui::Label::new(RichText::new(self.d(l)).monospace().size(13.5).color(c)).wrap());
            }
        });
    }
}

fn reveal(p: &Path) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let _ = std::process::Command::new("explorer").raw_arg(format!("/select,\"{}\"", p.display())).spawn();
    }
    #[cfg(not(windows))]
    let _ = p;
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let dropped: Vec<PathBuf> = ctx.input(|i| i.raw.dropped_files.iter().filter_map(|f| f.path.clone()).collect());
        if !dropped.is_empty() {
            let single_apk = dropped.len() == 1 && dropped[0].extension().map_or(false, |e| e.eq_ignore_ascii_case("apk"));
            match self.tab {
                Tab::Edit if single_apk => self.open_edit(ctx, dropped[0].clone()),
                Tab::Info => self.load_info(ctx.clone(), dropped),
                Tab::Detect => self.scan(ctx.clone(), dropped),
                _ => {
                    self.icon_tex = None;
                    self.load(ctx.clone(), dropped)
                }
            }
        }
        {
            let mut g = self.s.lock().unwrap();
            if let Some(p) = g.new_profile.take() {
                self.langs_text = p.languages.join(", ");
                self.profile = p;
            }
            if let Some(img) = g.icon.take() {
                self.icon_tex = Some(ctx.load_texture("app_icon", img, egui::TextureOptions::LINEAR));
            }
        }
        // fit small / high-DPI screens: shrink the zoom until ~760x700 logical points fit
        if !self.fitted {
            if let Some(m) = ctx.input(|i| i.viewport().monitor_size) {
                self.fitted = true;
                let z = ctx.zoom_factor();
                let need = (m.x * z / 1000.0).min(m.y * z / 700.0).clamp(0.6, 1.0);
                if need < z { ctx.set_zoom_factor(need); }
            }
        }
        let p = pal(self.dark);
        let rtl = self.rtl();

        egui::TopBottomPanel::top("top")
            .frame(egui::Frame::none().fill(p.card).inner_margin(egui::Margin::symmetric(14.0, 10.0)).stroke(egui::Stroke::new(1.0_f32, p.stroke)))
            .show(ctx, |ui| {
                let l = if rtl { Layout::right_to_left(Align::Center) } else { Layout::left_to_right(Align::Center) };
                ui.allocate_ui_with_layout(egui::vec2(ui.available_width(), 40.0), l, |ui| {
                    ui.label(RichText::new(ic::ARROWS_MERGE).size(26.0).color(p.accent));
                    ui.label(RichText::new("AntiSplit").size(23.0).color(p.text));
                    let end = if rtl { Layout::left_to_right(Align::Center) } else { Layout::right_to_left(Align::Center) };
                    ui.with_layout(end, |ui| {
                        let icon = if self.dark { ic::SUN } else { ic::MOON };
                        if ui.add(egui::Button::new(RichText::new(icon).size(20.0))).on_hover_text(self.t("theme")).clicked() {
                            self.dark = !self.dark;
                            style(ctx, self.dark);
                            save_settings(self.lang, self.dark);
                        }
                        self.lang_combo(ui, ctx, "lang_top");
                    });
                });
                ui.add_space(4.0);
                // tabs get a row of their own so they never hide behind the controls
                row(rtl, ui, |ui| {
                    for (t, icon, k) in [
                        (Tab::Merge, ic::ARROWS_MERGE, "tab_merge"),
                        (Tab::Edit, ic::FILE_CODE, "tab_edit"),
                        (Tab::Sign, ic::SEAL_CHECK, "tab_sign"),
                        (Tab::Info, ic::INFO, "tab_info"),
                        (Tab::Detect, ic::SHIELD_CHECK, "tab_detect"),
                        (Tab::Adb, ic::DEVICE_MOBILE, "tab_adb"),
                        (Tab::Settings, ic::GEAR_SIX, "tab_settings"),
                    ] {
                        let txt = RichText::new(self.il(icon, k)).size(15.0);
                        let txt = if self.tab == t { txt.color(p.accent) } else { txt };
                        if ui.add(egui::SelectableLabel::new(self.tab == t, txt)).clicked() {
                            self.tab = t;
                        }
                    }
                });
            });

        // log sits beside the content, opposite the file lists
        let side = if rtl { egui::SidePanel::left("log") } else { egui::SidePanel::right("log") };
        side.resizable(true)
            .default_width(340.0)
            .min_width(240.0)
            .frame(egui::Frame::none().fill(p.card).inner_margin(egui::Margin::same(12.0)).stroke(egui::Stroke::new(1.0_f32, p.stroke)))
            .show(ctx, |ui| self.ui_log(ui));

        egui::CentralPanel::default().frame(egui::Frame::none().fill(p.bg).inner_margin(egui::Margin::same(18.0))).show(ctx, |ui| {
            let lay = if rtl { Layout::top_down(Align::Max) } else { Layout::top_down(Align::Min) };
            if self.tab == Tab::Edit {
                ui.with_layout(lay, |ui| self.ui_edit(ui, ctx));
                return;
            }
            // every other tab scrolls, so bottom buttons are reachable on any resolution
            egui::ScrollArea::vertical().id_salt("page").auto_shrink([false, false]).show(ui, |ui| {
            ui.with_layout(lay, |ui| match self.tab {
                Tab::Merge => self.ui_merge(ui, ctx),
                Tab::Edit => {}
                Tab::Sign => self.ui_sign(ui, ctx),
                Tab::Info => self.ui_info(ui, ctx),
                Tab::Detect => self.ui_detect(ui, ctx),
                Tab::Adb => self.ui_adb(ui, ctx),
                Tab::Settings => self.ui_settings(ui, ctx),
            });
            });
        });
    }
}

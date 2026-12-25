mod engine;
mod fx;
use eframe::egui::{self, Color32};
use engine::*;
use std::{path::PathBuf, sync::{Arc, atomic::{AtomicUsize, Ordering}}};

struct App { layers: Vec<Layer>, images: Images, undo: Vec<Vec<Layer>>, sel: usize, t: f32, play: bool, len: f32,
    next: u32, dir: PathBuf, tex: Option<egui::TextureHandle>, dirty: bool, done: Arc<AtomicUsize>, msg: String }

pub fn run(opts: eframe::NativeOptions, dir: PathBuf) -> eframe::Result {
    let app = App { layers: vec![], images: Default::default(), undo: vec![], sel: 0, t: 0., play: false, len: 5.,
        next: 1, dir, tex: None, dirty: true, done: Default::default(), msg: String::new() };
    eframe::run_native("RustCut", opts, Box::new(|_| Ok(Box::new(app))))
}

#[cfg(target_os = "android")]
#[no_mangle]
fn android_main(a: winit::platform::android::activity::AndroidApp) {
    use winit::platform::android::EventLoopBuilderExtAndroid;
    let dir = a.external_data_path().unwrap_or_default();
    let opts = eframe::NativeOptions { event_loop_builder: Some(Box::new(move |b| { b.with_android_app(a); })), ..Default::default() };
    let _ = run(opts, dir);
}

impl App {
    fn snapshot(&mut self) {
        self.undo.push(self.layers.clone());
        if self.undo.len() > 30 { self.undo.remove(0); }
    }
    fn add(&mut self, name: &str, kind: Kind) {
        self.snapshot();
        let mut l = Layer::new(self.next, format!("{name} {}", self.next), kind);
        l.end = self.len;
        self.layers.push(l);
        self.sel = self.layers.len() - 1;
        self.next += 1;
        self.dirty = true;
    }
    fn load(&mut self, path: &str) -> bool {
        let Ok(i) = image::open(path) else { self.msg = format!("Image नहीं खुली: {path}"); return false };
        let i = i.thumbnail(720, 720).to_rgba8();
        self.images.insert(path.into(), Arc::new(Img { w: i.width() as usize, h: i.height() as usize, px: i.into_raw() }));
        true
    }
    fn open(&mut self) {
        let Ok(s) = std::fs::read_to_string(self.dir.join("project.json")) else { self.msg = "कोई project नहीं मिला".into(); return };
        let Ok(layers) = serde_json::from_str::<Vec<Layer>>(&s) else { self.msg = "Project file खराब है".into(); return };
        self.snapshot();
        for l in &layers { if let Kind::Image(p) = &l.kind { self.load(p); } }
        self.next = layers.iter().map(|l| l.id).max().unwrap_or(0) + 1;
        self.len = layers.iter().map(|l| l.end).fold(5., f32::max);
        self.layers = layers;
        self.dirty = true;
    }
    fn export(&mut self, ctx: egui::Context) {
        let (layers, images, out, done) = (self.layers.clone(), self.images.clone(), self.dir.join("export"), self.done.clone());
        let total = (self.len * 30.) as usize;
        self.msg = format!("Export: {} ({total} frames)", out.display());
        done.store(1, Ordering::Relaxed);
        std::thread::spawn(move || {
            let _ = std::fs::remove_dir_all(&out);
            let _ = std::fs::create_dir_all(&out);
            for f in 0..total {
                let i = render(&layers, &images, f as f32 / 30., 1280, 720);
                let _ = image::save_buffer(out.join(format!("f{f:05}.png")), &i.px, 1280, 720, image::ExtendedColorType::Rgba8);
                done.store(1 + f * 100 / total, Ordering::Relaxed);
                ctx.request_repaint();
            }
            // PC पर ffmpeg हो तो MP4 भी बन जाएगा
            let _ = std::process::Command::new("ffmpeg").current_dir(&out)
                .args(["-y", "-framerate", "30", "-i", "f%05d.png", "-pix_fmt", "yuv420p", "video.mp4"]).status();
            done.store(0, Ordering::Relaxed);
            ctx.request_repaint();
        });
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        if self.play {
            self.t = (self.t + ctx.input(|i| i.stable_dt).min(0.1)) % self.len;
            self.dirty = true;
            ctx.request_repaint();
        }
        if self.dirty {
            // छोटा preview = कम RAM, कम lag
            let i = render(&self.layers, &self.images, self.t, 384, 216);
            let c = egui::ColorImage::from_rgba_unmultiplied([i.w, i.h], &i.px);
            match &mut self.tex { Some(t) => t.set(c, Default::default()), None => self.tex = Some(ctx.load_texture("p", c, Default::default())) }
            self.dirty = false;
        }
        egui::TopBottomPanel::top("top").show(ctx, |ui| {
            ui.add_space(if cfg!(target_os = "android") { 32. } else { 4. });
            ui.horizontal_wrapped(|ui| {
                ui.menu_button("+ Layer", |ui| {
                    for (n, k) in [("Solid", Kind::Solid([60, 200, 255])), ("3D Null", Kind::Null), ("Adjustment", Kind::Adjust)] {
                        if ui.button(n).clicked() { self.add(n, k); ui.close_menu(); }
                    }
                    for f in std::fs::read_dir(&self.dir).into_iter().flatten().flatten() {
                        let p = f.path();
                        let ext = p.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
                        if ["png", "jpg", "jpeg"].contains(&ext.as_str()) && ui.button(f.file_name().to_string_lossy()).clicked() {
                            let path = p.to_string_lossy().into_owned();
                            if self.load(&path) { self.add("Photo", Kind::Image(path)) }
                            ui.close_menu();
                        }
                    }
                });
                if ui.button("Undo").clicked() { if let Some(l) = self.undo.pop() { self.layers = l; self.dirty = true; } }
                if ui.button("Save").clicked() {
                    let r = std::fs::write(self.dir.join("project.json"), serde_json::to_string(&self.layers).unwrap_or_default());
                    self.msg = if r.is_ok() { "Saved".into() } else { "Save नहीं हुआ".into() };
                }
                if ui.button("Open").clicked() { self.open() }
                let p = self.done.load(Ordering::Relaxed);
                if p > 0 { ui.label(format!("{}%", p - 1)); } else if ui.button("Export").clicked() { self.export(ctx.clone()) }
            });
            if let Some(t) = &self.tex {
                let w = ui.available_width().min(ctx.screen_rect().height() * 0.7);
                ui.image((t.id(), egui::vec2(w, w * 9. / 16.)));
            }
            ui.horizontal(|ui| {
                if ui.button(if self.play { "Pause" } else { "Play" }).clicked() { self.play = !self.play }
                self.dirty |= ui.add(egui::Slider::new(&mut self.t, 0.0..=self.len).suffix(" s")).changed();
            });
            ui.add(egui::Slider::new(&mut self.len, 1.0..=60.0).text("Video length"));
            if !self.msg.is_empty() { ui.small(&self.msg); }
        });
        egui::CentralPanel::default().show(ctx, |ui| egui::ScrollArea::vertical().show(ui, |ui| {
            for (i, l) in self.layers.iter().enumerate().rev() {
                if ui.selectable_label(i == self.sel, &l.name).clicked() { self.sel = i }
            }
            if self.sel >= self.layers.len() { return }
            ui.separator();
            let before = self.layers.clone();
            let others: Vec<(u32, String)> = self.layers.iter().enumerate().filter(|x| x.0 != self.sel).map(|x| (x.1.id, x.1.name.clone())).collect();
            let (t, len) = (self.t, self.len);
            let mut changed = false;
            let l = &mut self.layers[self.sel];
            if let Kind::Solid(c) = &mut l.kind { changed |= ui.color_edit_button_srgb(c).changed(); }
            egui::ComboBox::from_label("Parent").selected_text(others.iter().find(|o| Some(o.0) == l.parent).map_or("None", |o| &o.1)).show_ui(ui, |ui| {
                changed |= ui.selectable_value(&mut l.parent, None, "None").changed();
                for o in &others { changed |= ui.selectable_value(&mut l.parent, Some(o.0), &o.1).changed(); }
            });
            changed |= ui.add(egui::Slider::new(&mut l.start, 0.0..=len).text("Start")).changed();
            changed |= ui.add(egui::Slider::new(&mut l.end, 0.0..=len).text("End")).changed();
            for (p, (name, lo, hi, _)) in PROPS.iter().enumerate() {
                ui.horizontal(|ui| {
                    let mut v = l.value(p, t);
                    if ui.add(egui::Slider::new(&mut v, *lo..=*hi).text(*name)).changed() {
                        if l.keys[p].is_empty() { l.base[p] = v } else { l.key(p, t, v) }
                        changed = true;
                    }
                    if ui.button(format!("+Key {}", l.keys[p].len())).clicked() { l.key(p, t, v); changed = true; }
                    if !l.keys[p].is_empty() && ui.button("x").clicked() { l.keys[p].clear(); l.base[p] = v; changed = true; }
                });
            }
            ui.menu_button("+ Effect", |ui| egui::ScrollArea::vertical().max_height(300.).show(ui, |ui| {
                for (id, n) in fx::NAMES.iter().enumerate() {
                    if ui.button(*n).clicked() { l.fx.push((id, 0.5)); changed = true; ui.close_menu(); }
                }
            }));
            let mut remove = None;
            for (i, (id, a)) in l.fx.iter_mut().enumerate() {
                ui.horizontal(|ui| {
                    changed |= ui.add(egui::Slider::new(a, 0.0..=1.0).text(*fx::NAMES.get(*id).unwrap_or(&"?"))).changed();
                    if ui.button("x").clicked() { remove = Some(i) }
                });
            }
            if let Some(i) = remove { l.fx.remove(i); changed = true; }
            let delete = ui.button(egui::RichText::new("Delete layer").color(Color32::RED)).clicked();
            // drag के शुरू में ही एक undo point
            if delete || (changed && !ctx.input(|i| i.pointer.any_down() && !i.pointer.any_pressed())) {
                self.undo.push(before);
                if self.undo.len() > 30 { self.undo.remove(0); }
            }
            if delete { self.layers.remove(self.sel); self.sel = 0; }
            self.dirty |= changed || delete;
        }));
    }
}

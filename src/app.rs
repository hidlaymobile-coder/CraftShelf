use crate::engine::*;
use eframe::egui::{self as e, Color32 as C, RichText as T};
use std::{collections::HashSet, path::PathBuf, time::Duration};
const MINT: C = C::from_rgb(90, 225, 191);
fn card() -> e::Frame {
    e::Frame::new()
        .fill(C::from_rgb(29, 39, 53))
        .corner_radius(12)
        .inner_margin(15)
}
fn action(ui: &mut e::Ui, label: &str) -> bool {
    ui.add(
        e::Button::new(T::new(label).color(C::from_rgb(9, 32, 34)).strong())
            .fill(MINT)
            .min_size(e::vec2(144., 34.)),
    )
    .clicked()
}
struct App {
    state: Shared,
    lib: PathBuf,
    out: PathBuf,
    query: String,
    picks: HashSet<String>,
}
impl App {
    fn launch(&self, job: Job) {
        let s = self.state.clone();
        let l = self.lib.clone();
        let o = self.out.clone();
        {
            let mut g = s.lock().unwrap();
            let groups = std::mem::take(&mut g.groups);
            *g = State {
                busy: true,
                text: "Preparing files…".into(),
                groups,
                ..Default::default()
            };
        }
        std::thread::spawn(move || {
            let r = std::panic::catch_unwind(|| run(job, l, o, s.clone()));
            let mut g = s.lock().unwrap_or_else(|p| p.into_inner());
            g.busy = false;
            g.pause = false;
            match r {
                Ok(Ok(())) => (),
                Ok(Err(err)) => g.text = err.to_string(),
                _ => g.text = "Interrupted. Check your files.".into(),
            }
        });
    }
}
impl eframe::App for App {
    fn ui(&mut self, ui: &mut e::Ui, _: &mut eframe::Frame) {
        let mut job = None;
        let mut g = self.state.lock().unwrap_or_else(|p| p.into_inner());
        if g.busy {
            ui.ctx().request_repaint_after(Duration::from_millis(180))
        }
        ui.spacing_mut().item_spacing = e::vec2(10., 9.);
        ui.spacing_mut().button_padding = e::vec2(10., 6.);
        e::CentralPanel::default().frame(e::Frame::new().fill(C::from_rgb(14,21,32)).inner_margin(22)).show(ui,|ui|{
ui.horizontal(|ui|{ui.label(T::new("CraftShelf").size(29.).strong().color(MINT));ui.label(T::new("   /   BIMCraft library manager").size(16.));});
ui.add_space(4.);
card().show(ui,|ui|{
ui.set_width(ui.available_width());
ui.add_enabled_ui(!g.busy,|ui|{
ui.horizontal(|ui|{if ui.button("Library folder…").clicked(){if let Some(p)=rfd::FileDialog::new().pick_folder(){self.lib=p;g.groups.clear();self.picks.clear()}}ui.label(self.lib.display().to_string());});
ui.horizontal(|ui|{if ui.button("Output folder…").clicked(){if let Some(p)=rfd::FileDialog::new().pick_folder(){self.out=p.join("BIMCraft-Ready")}}ui.label(self.out.display().to_string());});
});
ui.horizontal_wrapped(|ui|{
ui.add_enabled_ui(!g.busy,|ui|{if action(ui,"Convert saved items"){job=Some(Job::Local)}if ui.button("Load online catalog").clicked(){job=Some(Job::Scan)}});
if ui.button("Open output").clicked(){if let Ok(p)=std::path::absolute(&self.out){let _=std::process::Command::new(std::path::PathBuf::from(std::env::var_os("SystemRoot").unwrap_or_default()).join("explorer.exe")).arg(p).spawn();}else{g.text="Convert items first to create the output folder.".into()}}
});
});
card().show(ui,|ui|{
ui.set_width(ui.available_width());
ui.horizontal_wrapped(|ui|{for(label,n)in [("Created",g.made),("Existing",g.kept),("Skipped",g.errors)]{ui.label(T::new(format!("{n}")).size(20.).color(MINT));ui.label(label);ui.separator();}ui.label(format!("{:.1} MB written",g.bytes as f64/1e6));
if g.busy{if ui.button(if g.pause{"Resume"}else{"Pause"}).clicked(){g.pause=!g.pause}if ui.button("Stop").clicked(){g.stop=true}}});
ui.add(e::ProgressBar::new(g.done as f32/g.total.max(1)as f32).fill(MINT).text(format!("{} / {}",g.done,g.total)));
ui.label(if g.pause{"Paused after current request".to_owned()}else{g.text.chars().take(140).collect()});
});
ui.add_space(3.);
if g.groups.is_empty(){
ui.heading("Start with your existing downloads");
ui.label("1    Choose your previous downloader’s Library folder, then Convert saved items.");
ui.label("2    Open output, then open a category to find its Batch folders.");
ui.label("3    In BIMCraft select Library → Files… → Choose a folder… and pick one Batch.");
ui.add_space(10.);ui.colored_label(MINT,"Need more models?");ui.label("Load the online catalog to search and download by category. Your saved files stay in place.");
}else{
let q=self.query.to_lowercase();let filtered:Vec<_>=g.groups.iter().filter(|(k,_)|k.to_lowercase().contains(&q)).collect();
let n:usize=g.groups.iter().filter(|(k,_)|self.picks.contains(*k)).map(|(_,v)|*v).sum();
ui.horizontal_wrapped(|ui|{ui.label("Search");ui.text_edit_singleline(&mut self.query);if ui.button("Select visible").clicked(){self.picks.extend(filtered.iter().map(|(k,_)|(*k).clone()))}if ui.button("Clear").clicked(){self.picks.clear()}});
ui.horizontal_wrapped(|ui|{ui.add_enabled_ui(!g.busy&&n>0,|ui|if action(ui,"Download + convert"){job=Some(Job::Download(self.picks.clone()))});ui.label(format!("{} categories    /    {n} listings",self.picks.len()));});
e::ScrollArea::vertical().show(ui,|ui|{for(k,count)in filtered{let mut on=self.picks.contains(k);if ui.checkbox(&mut on,format!("{}      ·      {count}",k.replace('/',"   /   "))).changed(){if on{self.picks.insert(k.clone());}else{self.picks.remove(k);}}}});
}
});
        drop(g);
        if let Some(j) = job {
            self.launch(j);
            ui.ctx().request_repaint()
        }
    }
}
pub fn start() -> eframe::Result {
    let home = std::env::current_exe()
        .unwrap()
        .parent()
        .unwrap()
        .to_owned();
    eframe::run_native(
        "CraftShelf  |  BIMCraft",
        eframe::NativeOptions {
            viewport: e::ViewportBuilder::default()
                .with_inner_size([890., 710.])
                .with_min_inner_size([720., 580.]),
            ..Default::default()
        },
        Box::new(move |cc| {
            cc.egui_ctx.set_visuals(e::Visuals::dark());
            Ok(Box::new(App {
                state: Default::default(),
                lib: home.join("Library"),
                out: home.join("BIMCraft-Ready"),
                query: String::new(),
                picks: Default::default(),
            }))
        }),
    )
}

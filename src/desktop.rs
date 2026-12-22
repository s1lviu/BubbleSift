use super::*;
use crate::filter::{Direction, Kind, Matches, Sort};
use eframe::egui::{self, Align, Color32 as C, Frame, Layout, Margin, RichText as T, Ui, vec2};
use std::collections::HashSet;

pub(crate) const INK: C = C::from_rgb(27, 39, 55);
pub(crate) const MUTED: C = C::from_rgb(77, 98, 117);
pub(crate) const GREEN: C = C::from_rgb(0, 104, 89);
pub(crate) const MINT: C = C::from_rgb(221, 246, 236);
const BG: C = C::from_rgb(243, 246, 249);
const WARN: C = C::from_rgb(159, 64, 21);

pub fn run(opts: Options) -> Result<()> {
    let win = egui::ViewportBuilder::default()
        .with_inner_size([1070., 765.])
        .with_min_inner_size([950., 640.])
        .with_title("BubbleSift");
    eframe::run_native(
        "BubbleSift",
        eframe::NativeOptions {
            viewport: win,
            ..Default::default()
        },
        Box::new(move |cc| {
            let ctx = &cc.egui_ctx;
            let mut v = egui::Visuals::light();
            v.override_text_color = Some(INK);
            v.text_edit_bg_color = Some(C::from_rgb(235, 240, 244));
            v.selection.bg_fill = MINT;
            v.selection.stroke.color = GREEN;
            v.widgets.active.fg_stroke.color = GREEN;
            v.widgets.inactive.weak_bg_fill = BG;
            v.widgets.hovered.weak_bg_fill = MINT;
            v.panel_fill = BG;
            ctx.set_visuals(v);
            ctx.style_mut(|s| {
                s.spacing.item_spacing = vec2(8., 6.);
                s.spacing.button_padding = vec2(11., 7.);
                s.spacing.interact_size.y = 30.;
                for f in s.text_styles.values_mut() {
                    f.size += 1.
                }
            });
            Ok(Box::new(Desk::new(opts)))
        }),
    )
    .map_err(|e| anyhow::anyhow!("{e}"))
}

struct Desk {
    opts: Options,
    lib: Option<Library>,
    access_denied: bool,
    min: String,
    result: Matches,
    selection: HashSet<i64>,
    helper: review::Helper,
    assist_error: Option<String>,
    notice: String,
    error: String,
    last: Option<usize>,
    group_active: bool,
    group_clicks: bool,
    focused: bool,
    reset_scroll: bool,
}

impl Desk {
    fn new(opts: Options) -> Self {
        let mut s = Self {
            min: if opts.filter.min_mb == 0.0 {
                String::new()
            } else {
                opts.filter.min_mb.to_string()
            },
            opts,
            lib: None,
            access_denied: false,
            result: Matches::default(),
            selection: HashSet::new(),
            helper: Default::default(),
            assist_error: None,
            notice: String::new(),
            error: String::new(),
            last: None,
            group_active: false,
            group_clicks: false,
            focused: true,
            reset_scroll: true,
        };
        s.reload();
        s
    }

    fn check_assist(&mut self, open_settings: bool) {
        self.assist_error = None;
        self.group_clicks = false;
        if self.opts.assist {
            match review::check_access(open_settings) {
                Ok(clicks) => self.group_clicks = clicks,
                Err(e) => self.assist_error = Some(e.to_string()),
            }
        }
    }

    fn reload(&mut self) {
        self.helper.stop();
        self.last = None;
        self.group_active = false;
        self.lib = None;
        self.result = Matches::default();
        self.error.clear();
        self.notice.clear();
        self.access_denied = false;
        match Library::load(self.opts.names) {
            Ok(lib) => {
                self.lib = Some(lib);
                self.check_assist(false);
                self.refilter();
            }
            Err(e) => {
                self.access_denied = e
                    .downcast_ref::<io::Error>()
                    .is_some_and(|err| err.kind() == io::ErrorKind::PermissionDenied);
                self.error = e.to_string();
                self.selection.clear()
            }
        }
    }

    fn parse(&mut self) -> Result<Matches> {
        let f = &mut self.opts.filter;
        f.min_mb = if self.min.trim().is_empty() {
            0.0
        } else {
            self.min
                .trim()
                .replace(',', ".")
                .parse()
                .context("Use a number in MB.")?
        };
        f.apply(&self.lib.as_ref().unwrap().messages)
    }
    fn refilter(&mut self) {
        if self.lib.is_none() {
            return;
        }
        self.reset_scroll = true;
        self.error.clear();
        self.result = match self.parse() {
            Ok(found) => found,
            Err(e) => {
                self.error = e.to_string();
                Matches::default()
            }
        };
        if !self.selection.is_empty() {
            let msgs = &self.lib.as_ref().unwrap().messages;
            let ids: HashSet<_> = self.result.hits.iter().map(|h| msgs[h.index].id).collect();
            self.selection.retain(|i| ids.contains(i));
        }
    }

    fn open(&mut self, index: usize) {
        let Some(lib) = &self.lib else { return };
        self.group_active = false;
        let m = &lib.messages[index];
        match self.helper.open(lib, m, self.opts.assist) {
            Ok(()) => {
                self.selection.remove(&m.id);
                self.last = Some(index);
                self.notice = format!(
                    "Opened {}   ·   {}   ·   Verify the bubble in Messages.",
                    m.title(),
                    m.when.format("%Y-%m-%d %H:%M")
                );
            }
            Err(e) => {
                self.last = None;
                self.check_assist(false);
                self.notice = format!("{e:#}")
            }
        }
    }

    fn returned(&mut self) {
        if self.lib.is_none() || self.group_active {
            self.reload();
            return;
        }
        self.check_assist(false);
        let Some(i) = self.last.take() else { return };
        let report = self.helper.poll();
        self.helper.stop();
        if let Some(lib) = &self.lib {
            match lib.db.current(&lib.messages[i]) {
                Ok(false) => {
                    self.reload();
                    self.notice =
                        "The last item changed or left the active list. Results refreshed.".into()
                }
                Ok(true) => {
                    self.notice = report
                        .unwrap_or("Last item still indexed. Refresh if iCloud is catching up.")
                        .into()
                }
                Err(e) => self.notice = format!("Could not verify the last item. {e}"),
            }
        }
    }

    fn header(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            let (r, _) = ui.allocate_exact_size(vec2(38., 38.), egui::Sense::hover());
            ui.painter().rect_filled(r, 11., GREEN);
            ui.painter().rect_filled(
                r.shrink2(vec2(7., 10.)).translate(vec2(0., -2.)),
                8.,
                C::WHITE,
            );
            ui.painter()
                .circle_filled(r.center() + vec2(-6., 7.), 3.8, C::WHITE);
            for x in [-6., 0., 6.] {
                ui.painter()
                    .circle_filled(r.center() + vec2(x, -2.), 1.8, GREEN);
            }
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 0.;
                ui.label(T::new("BubbleSift").size(23.).strong());
                ui.label(
                    T::new("Messages for Mac   /   Local index")
                        .size(12.)
                        .color(MUTED),
                );
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if self.lib.is_none() {
                    ui.colored_label(MUTED, "Messages not connected");
                    return;
                }
                if ui.button("Refresh").clicked() {
                    self.reload();
                }
                if ui
                    .checkbox(&mut self.opts.names, "Reveal names")
                    .on_hover_text(
                        "Show file names and chat labels, which may contain phone numbers.",
                    )
                    .changed()
                {
                    self.reload()
                }
            });
        });
        ui.add_space(12.);
        if self.lib.is_none() {
            return;
        }
        Frame::new()
            .fill(C::WHITE)
            .corner_radius(12)
            .inner_margin(Margin::symmetric(18, 12))
            .show(ui, |ui| {
                ui.columns(3, |cols| {
                    let count = self.result.hits.len();
                    let stats = [
                        (
                            "Matching attachment size",
                            if self.result.bytes == 0 {
                                "0 B".to_string()
                            } else {
                                size(self.result.bytes)
                            },
                        ),
                        ("Matching messages", count.to_string()),
                        ("Distinct attachments", self.result.count.to_string()),
                    ];
                    for (col, (title, value)) in cols.iter_mut().zip(stats) {
                        col.label(T::new(title).color(MUTED).size(13.));
                        col.label(T::new(value).color(GREEN).size(25.).strong());
                    }
                });
            });
        ui.add_space(9.);
    }

    fn filters(&mut self, ui: &mut Ui) {
        let mut changed = false;
        Frame::new().fill(C::WHITE).corner_radius(12)
            .inner_margin(Margin::symmetric(14,10)).show(ui,|ui|{
            let f=&mut self.opts.filter;
            ui.horizontal(|ui|{
                ui.label(T::new("Direction").color(MUTED));
                for k in [Direction::Sent,Direction::Received,Direction::Both] {
                    changed |= ui.selectable_value(&mut f.direction,k,k.label()).changed();
                }
                if let Some(id)=f.chat && ui.button(format!("Chat #{id}  ×")).clicked(){
                    f.chat=None; changed=true
                }
                ui.with_layout(Layout::right_to_left(Align::Center),|ui|{
                    if ui.button("Reset").clicked(){
                        *f=Filter::default();
                        self.min.clear();
                        changed=true
                    }
                    egui::ComboBox::from_id_salt("sort").selected_text(format!("{:?}",f.sort)).width(102.).show_ui(ui,|ui|{
                        for s in [Sort::Largest,Sort::Oldest,Sort::Newest]{
                            changed|=ui.selectable_value(&mut f.sort,s,format!("{s:?}")).changed();
                        }
                    });
                });
            });
            ui.separator();
            ui.horizontal(|ui|{
                ui.label(T::new("File type").color(MUTED));
                for k in [Kind::Attachments,Kind::Video,Kind::Photo,Kind::Audio,Kind::File,Kind::Plain,Kind::All] {
                    if ui.selectable_value(&mut f.kind,k,k.label()).changed() {
                        changed=true;
                        if k==Kind::Plain {f.cloud=false;self.min.clear();}
                    }
                }
            });
            ui.separator();
            ui.horizontal(|ui|{
                changed|=crate::calendar::picker(ui,"Since",&mut f.since);
                changed|=crate::calendar::picker(ui,"Before",&mut f.before);
                ui.add_space(8.);
                ui.add_enabled_ui(f.kind!=Kind::Plain,|ui|{
                    ui.horizontal(|ui|{
                        ui.label(T::new("Min MB").color(MUTED));
                        let min=egui::TextEdit::singleline(&mut self.min).desired_width(57.).hint_text("0")
                            .margin(Margin::symmetric(6,7));
                        changed|=ui.add(min).changed();
                        ui.add_space(6.);
                        let cloud=ui.checkbox(&mut f.cloud,"Has iCloud record");
                        changed|=cloud.on_hover_text("Count only attachments whose local metadata includes an iCloud record ID.\nThis does not verify the file on the server or the space you can reclaim.").changed();
                    });
                });
            });
        });
        if changed {
            self.selection.clear();
            self.refilter()
        }
        ui.add_space(8.);
    }

    fn setup(&mut self, ui: &mut Ui) {
        ui.add_space(((ui.available_height() - 445.) / 2.).max(0.));
        ui.horizontal(|ui| {
            ui.add_space((ui.available_width() - 748.) / 2.);
            Frame::new().fill(C::WHITE).corner_radius(16).inner_margin(30).show(ui, |ui| {
                ui.vertical(|ui| {
                    ui.set_width(672.);
                    if !self.access_denied {
                        ui.heading("Messages unavailable");
                        ui.label(&self.error);
                        if ui.button("Try again").clicked() {
                            self.reload();
                        }
                        return;
                    }
                    ui.label(T::new("Connect Messages").size(27.).strong());
                    ui.label(T::new("Choose the Messages folder so BubbleSift can list attachments and their sizes.").size(16.));
                    ui.label(T::new("The index opens read-only. Scanning stays on this Mac and never deletes messages.").color(MUTED));
                    ui.add_space(10.);
                    ui.horizontal(|ui| {
                        ui.monospace("~/Library/Messages");
                        if ui.small_button("Copy path").on_hover_text("In the folder picker, press Shift + Command + G and paste this path.").clicked() {
                            ui.ctx().copy_text("~/Library/Messages".into());
                        }
                    });
                    ui.horizontal(|ui| {
                        #[cfg(target_os = "macos")]
                        if ui.add(egui::Button::new(T::new("Choose Messages Folder...").color(C::WHITE).strong()).fill(GREEN).min_size(vec2(213., 39.))).clicked() {
                            match choose_messages_folder() {
                                Ok(true) => self.retry_access(),
                                Ok(false) => self.notice.clear(),
                                Err(e) => self.notice = e.to_string(),
                            }
                        }
                        if ui.button("Check again").clicked() {
                            self.retry_access();
                        }
                    });
                    if !self.notice.is_empty() {
                        ui.colored_label(WARN, &self.notice);
                    }
                    ui.add_space(12.);
                    ui.separator();
                    ui.add_space(9.);
                    ui.label(T::new("Still blocked?").strong().size(17.));
                    ui.label("1.   Open System Settings > Privacy & Security > Files & Folders.");
                    ui.label("2.   Find BubbleSift or click + to add it from Applications. Allow only the Messages folder.");
                    ui.label("3.   Return here. BubbleSift checks access automatically.");
                    ui.add_space(5.);
                    ui.horizontal(|ui| {
                        if ui.button("Open Files & Folders").clicked() && !std::process::Command::new("/usr/bin/open")
                            .args(["-b", "com.apple.systempreferences", "x-apple.systempreferences:com.apple.preference.security?Privacy_FilesAndFolders"])
                            .status().is_ok_and(|s| s.success()) {
                            self.notice = "Could not open Settings. Follow the steps below.".into();
                        }
                        show_in_finder(ui);
                    });
                });
            });
        });
    }

    fn retry_access(&mut self) {
        self.reload();
        if self.access_denied {
            self.notice =
                "macOS still blocks access. Follow the steps below or reopen BubbleSift if prompted."
                    .into();
        }
    }

    fn results(&mut self, ui: &mut Ui) {
        if !self.error.is_empty() {
            ui.colored_label(WARN, &self.error);
            return;
        }
        let Some(lib) = &self.lib else { return };
        let hits = &self.result.hits;
        if hits.is_empty() {
            ui.add_space(22.);
            ui.vertical_centered(|ui| {
                ui.heading("No messages match");
                ui.label("Try an earlier start date, a later cutoff or a smaller minimum.");
            });
            return;
        }
        let mut open = None;
        let mut chat = None;
        let mut all = self.selection.len() == hits.len();
        let widths = [157., 146., ui.available_width() - 662., 91., 84.];
        ui.horizontal(|ui| {
            ui.add_space(6.);
            if ui
                .checkbox(&mut all, "")
                .on_hover_text("Select matches for manual review")
                .changed()
            {
                self.selection.clear();
                self.notice.clear();
                if all {
                    self.selection
                        .extend(hits.iter().map(|h| lib.messages[h.index].id))
                }
            }
            for (w, head) in [widths[0], widths[4], widths[1], widths[2], widths[3]]
                .into_iter()
                .zip(["DATE & TIME", "DIRECTION", "CHAT", "ITEM", "SIZE"])
            {
                ui.add_sized(
                    [w, 20.],
                    egui::Label::new(T::new(head).small().strong().color(MUTED)).halign(Align::Min),
                );
            }
        });
        let mut scroll = egui::ScrollArea::vertical().auto_shrink([false, false]);
        if self.reset_scroll {
            scroll = scroll.vertical_scroll_offset(0.);
            self.reset_scroll = false
        }
        scroll.show_rows(ui, 38., hits.len(), |ui, range| {
            for n in range {
                let hit = &hits[n];
                let m = &lib.messages[hit.index];
                let mut selected = self.selection.contains(&m.id);
                let (r, _) =
                    ui.allocate_exact_size(vec2(ui.available_width(), 38.), egui::Sense::hover());
                ui.painter()
                    .rect_filled(r, 6., if selected { MINT } else { C::WHITE });
                ui.scope_builder(
                    egui::UiBuilder::new()
                        .max_rect(r)
                        .layout(Layout::left_to_right(Align::Center)),
                    |ui| {
                        ui.add_space(6.);
                        if ui.checkbox(&mut selected, "").changed() {
                            self.notice.clear();
                            if selected {
                                self.selection.insert(m.id);
                            } else {
                                self.selection.remove(&m.id);
                            }
                        }
                        cell(
                            ui,
                            widths[0],
                            format!("{}", m.when.format("%Y-%m-%d  %H:%M")),
                            INK,
                        );
                        cell(
                            ui,
                            widths[4],
                            m.direction().to_owned(),
                            if m.sent {
                                GREEN
                            } else {
                                C::from_rgb(62, 87, 169)
                            },
                        );
                        if cell(ui, widths[1], m.title(), GREEN)
                            .on_hover_text(format!("Filter chat #{}", m.chat))
                            .clicked()
                        {
                            chat = Some(m.chat)
                        }
                        let hint = if m.files.is_empty() {
                            "No visible attachment".into()
                        } else {
                            m.files
                                .iter()
                                .take(20)
                                .map(|f| {
                                    format!(
                                        "{}  {}  {}  {}",
                                        f.kind.label(),
                                        size(f.size),
                                        if f.cloud { "Has iCloud record" } else { "" },
                                        f.name
                                    )
                                })
                                .collect::<Vec<_>>()
                                .join("\n")
                        };
                        cell(ui, widths[2], m.details_for(&self.opts.filter), INK)
                            .on_hover_text(hint);
                        cell(ui, widths[3], size(hit.bytes), INK);
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.add_space(6.);
                            if ui
                                .add_enabled(self.assist_error.is_none(), egui::Button::new("Open"))
                                .on_hover_text(
                                    "Jump to this message. Opening a chat can mark it read.",
                                )
                                .clicked()
                            {
                                open = Some(hit.index)
                            }
                        });
                    },
                );
            }
        });
        if let Some(id) = chat {
            self.opts.filter.chat = Some(id);
            self.selection.clear();
            self.refilter()
        }
        if let Some(i) = open {
            self.open(i)
        }
    }

    fn footer(&mut self, ui: &mut Ui) {
        let multiple = self.selection.len() > 1;
        ui.horizontal(|ui| {
            if ui
                .checkbox(&mut self.opts.assist, "UI Assist")
                .on_hover_text("Preview a message or select a group in one conversation.")
                .changed()
            {
                self.helper.stop();
                self.notice.clear();
                self.check_assist(false);
            }
            if self.opts.assist && self.assist_error.is_none() {
                ui.colored_label(
                    GREEN,
                    if self.group_clicks {
                        "Auto ready"
                    } else {
                        "Ready"
                    },
                );
            }
            if ui.button("Clear").clicked() {
                self.selection.clear();
                self.group_active = false;
                self.helper.stop();
                self.notice.clear()
            }
            ui.label(T::new(format!("{} selected", self.selection.len())).color(MUTED));
            if !self.selection.is_empty()
                && let Some(lib) = &self.lib
            {
                let bytes = if self.selection.len() == self.result.hits.len() {
                    self.result.bytes
                } else {
                    self.opts
                        .filter
                        .totals(
                            self.result
                                .hits
                                .iter()
                                .map(|h| &lib.messages[h.index])
                                .filter(|m| self.selection.contains(&m.id)),
                        )
                        .1
                };
                if bytes > 0 {
                    ui.label(T::new(size(bytes)).strong().color(GREEN));
                }
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if multiple
                    && self.opts.assist
                    && let Some(lib) = &self.lib
                    && ui
                        .add_enabled(
                            self.assist_error.is_none(),
                            egui::Button::new(
                                T::new("Select in Messages").color(C::WHITE).strong(),
                            )
                            .fill(GREEN)
                            .min_size(vec2(165., 34.)),
                        )
                        .on_hover_text(
                            "Review nearby messages together. Opening the chat can mark it read.",
                        )
                        .clicked()
                {
                    self.last = None;
                    match self.helper.select_group(lib, &self.selection) {
                        Ok(()) => {
                            self.group_active = true;
                            self.notice =
                                "Wait for green outlines in Messages. No deletion requested."
                                    .into();
                        }
                        Err(e) => self.notice = e.to_string(),
                    }
                }
                let next = self
                    .lib
                    .as_ref()
                    .filter(|_| !self.selection.is_empty())
                    .and_then(|lib| {
                        self.result
                            .hits
                            .iter()
                            .find(|h| self.selection.contains(&lib.messages[h.index].id))
                            .map(|h| h.index)
                    });
                if ui
                    .add_enabled(
                        next.is_some() && self.assist_error.is_none(),
                        if multiple && self.opts.assist {
                            egui::Button::new("Open next selected")
                        } else {
                            egui::Button::new(T::new("Open next selected").strong().color(C::WHITE))
                                .fill(GREEN)
                                .min_size(vec2(178., 34.))
                        },
                    )
                    .clicked()
                    && let Some(i) = next
                {
                    self.open(i)
                }
            });
        });
        if self.assist_error.is_some() {
            ui.horizontal_wrapped(|ui| {
                if ui
                    .add(egui::Button::new(T::new("Open Settings").color(C::WHITE)).fill(GREEN))
                    .on_hover_text(
                        "Open Privacy & Security for UI Assist. You choose the permissions.",
                    )
                    .clicked()
                {
                    self.check_assist(true);
                }
                show_in_finder(ui);
                if ui.button("Recheck").clicked() {
                    self.check_assist(false);
                }
                if let Some(error) = &self.assist_error {
                    ui.colored_label(WARN, error);
                }
            });
            return;
        }
        let guide = if multiple && self.opts.assist && !self.group_clicks {
            ui.horizontal_wrapped(|ui| {
                if ui.button("Request Auto").on_hover_text("Ask macOS for control of all applications. This is optional and gives broad access to your Mac.").clicked() {
                    self.last = None;
                    self.group_active = false;
                    self.notice = match self.helper.request_clicks() {
                        Ok(()) => "Check the macOS prompt. After granting access, return here and click Recheck.".into(),
                        Err(e) => e.to_string(),
                    };
                }
                if ui.button("Open Settings").clicked() {
                    self.check_assist(true);
                }
                if ui.button("Recheck").clicked() {
                    self.notice.clear();
                    self.check_assist(false);
                }
                ui.label(T::new("Guided selection. Auto can allow control of your entire Mac.").color(MUTED).size(13.));
            });
            "Choose nearby messages from one chat. Select the outlines in Messages, then press Delete and confirm once."
        } else if multiple && self.opts.assist {
            "Choose nearby messages from one chat. Wait for green outlines, check the selection, then press Delete and confirm once."
        } else if multiple {
            "Turn on UI Assist to select several visible messages in one chat. You confirm deletion in Messages."
        } else if self.opts.assist {
            "Click Open. If several bubbles match, click Preview beside one. Check the highlight before requesting Delete."
        } else {
            "Open one result, select the exact bubble in Messages and press Delete. Deletions sync across your devices. Sizes are estimates."
        };
        ui.label(T::new(guide).color(MUTED).size(13.));
        if !self.notice.is_empty() {
            ui.label(T::new(&self.notice).strong().color(GREEN));
        }
    }
}
#[cfg(target_os = "macos")]
fn choose_messages_folder() -> Result<bool> {
    use objc2::MainThreadMarker;
    use objc2_app_kit::{NSModalResponseCancel, NSModalResponseOK, NSOpenPanel};
    use objc2_foundation::{NSString, NSURL};

    // Keep the user's choice in the same process that opens the database.
    let panel = NSOpenPanel::openPanel(
        MainThreadMarker::new().context("Open the folder picker on the main thread.")?,
    );
    let folder = messages_folder()?;
    let url =
        NSURL::from_directory_path(&folder).context("Could not locate the Messages folder.")?;
    panel.setCanChooseDirectories(true);
    panel.setCanChooseFiles(false);
    panel.setCanCreateDirectories(false);
    panel.setAllowsMultipleSelection(false);
    panel.setResolvesAliases(false);
    panel.setDirectoryURL(Some(&url));
    panel.setMessage(Some(&NSString::from_str(
        "Choose ~/Library/Messages. If you see the Messages folder open, click Choose Messages.",
    )));
    panel.setPrompt(Some(&NSString::from_str("Choose Messages")));
    let response = panel.runModal();
    if response == NSModalResponseCancel {
        return Ok(false);
    }
    ensure!(
        response == NSModalResponseOK,
        "Could not open the folder picker. Use System Settings below."
    );
    let selected = panel.URL().and_then(|u| u.to_file_path());
    ensure!(
        selected.as_ref() == Some(&folder),
        "Choose ~/Library/Messages. No other folder will be scanned."
    );
    Ok(true)
}

fn show_in_finder(ui: &mut Ui) {
    if let Ok(exe) = std::env::current_exe()
        && let Some(path) = exe
            .ancestors()
            .find(|p| p.extension().is_some_and(|ext| ext == "app"))
        && ui
            .button("Show in Finder")
            .on_hover_text("Locate BubbleSift.app to add it in Settings.")
            .clicked()
    {
        let _ = std::process::Command::new("/usr/bin/open")
            .arg("-R")
            .arg(path)
            .status();
    }
}

fn cell(ui: &mut Ui, w: f32, s: String, color: C) -> egui::Response {
    ui.add_sized(
        [w, 30.],
        egui::Label::new(T::new(s).color(color))
            .truncate()
            .halign(Align::Min)
            .sense(egui::Sense::click()),
    )
}
impl eframe::App for Desk {
    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        let focused = ctx.input(|i| i.focused);
        if focused && !self.focused {
            self.returned()
        }
        self.focused = focused;
        if self.lib.is_some() {
            egui::TopBottomPanel::bottom("review")
                .default_height(82.)
                .frame(
                    Frame::new()
                        .fill(C::WHITE)
                        .inner_margin(Margin::symmetric(23, 13)),
                )
                .show(ctx, |ui| self.footer(ui));
        }
        egui::CentralPanel::default()
            .frame(
                Frame::new()
                    .fill(BG)
                    .inner_margin(Margin::symmetric(22, 16)),
            )
            .show(ctx, |ui| {
                self.header(ui);
                if self.lib.is_none() {
                    self.setup(ui);
                    return;
                }
                self.filters(ui);
                self.results(ui)
            });
    }
}

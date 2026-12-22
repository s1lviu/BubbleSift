use chrono::{Datelike, Local, Months, NaiveDate};
use eframe::egui::{self, RichText, Ui, vec2};

use crate::desktop::{GREEN, INK, MINT, MUTED};

#[derive(Clone, Copy, PartialEq)]
enum Page {
    Days,
    Months,
    Years,
}

fn grid_day(first: NaiveDate, slot: u32) -> Option<NaiveDate> {
    let n = slot.checked_sub(first.weekday().num_days_from_monday())? + 1;
    first.with_day(n)
}

pub fn picker(ui: &mut Ui, caption: &str, value: &mut Option<NaiveDate>) -> bool {
    let old = *value;
    let today = Local::now().date_naive();
    let help = if caption == "Since" {
        "On or after this day"
    } else {
        "Earlier than this day"
    };
    ui.label(RichText::new(caption).color(MUTED));
    let label = old
        .map(|d| d.format("%d %b %Y").to_string())
        .unwrap_or("Any date".into());
    let button = ui
        .add_sized([128., 31.], egui::Button::new(label))
        .on_hover_text(help);
    let c = button.rect.right_center() - vec2(13., 0.);
    ui.painter().add(egui::Shape::convex_polygon(
        vec![c + vec2(-5., -3.), c + vec2(5., -3.), c + vec2(0., 3.)],
        MUTED,
        egui::Stroke::NONE,
    ));
    let id = button.id.with("month");
    let mut state = ui
        .data_mut(|d| d.get_temp::<(NaiveDate, Page)>(id))
        .unwrap_or((today, Page::Days));
    if button.clicked() {
        state = (old.unwrap_or(today), Page::Days)
    }
    let (mut current, mut page) = state;
    current = current.with_day(1).unwrap();
    egui::Popup::from_toggle_button_response(&button)
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
        .gap(4.)
        .width(293.)
        .show(|ui| {
            ui.set_width(280.);
            ui.spacing_mut().item_spacing = vec2(4., 4.);
            ui.spacing_mut().button_padding = vec2(3., 4.);
            ui.label(RichText::new(help).color(MUTED).small());
            ui.horizontal(|ui| {
                let step = Months::new(if page == Page::Years {
                    144
                } else if page == Page::Months {
                    12
                } else {
                    1
                });
                if ui.add_sized([32., 30.], egui::Button::new("◀")).clicked() {
                    current = current.checked_sub_months(step).unwrap_or(current)
                }
                if ui
                    .add_sized(
                        [125., 30.],
                        egui::Button::new(current.format("%B").to_string()),
                    )
                    .clicked()
                {
                    page = if page == Page::Months {
                        Page::Days
                    } else {
                        Page::Months
                    }
                }
                if ui
                    .add_sized([75., 30.], egui::Button::new(current.year().to_string()))
                    .clicked()
                {
                    page = if page == Page::Years {
                        Page::Days
                    } else {
                        Page::Years
                    }
                }
                if ui.add_sized([32., 30.], egui::Button::new("▶")).clicked() {
                    current = current.checked_add_months(step).unwrap_or(current)
                }
            });
            ui.separator();
            match page {
                Page::Days => {
                    ui.horizontal(|ui| {
                        for d in ["Mo", "Tu", "We", "Th", "Fr", "Sa", "Su"] {
                            ui.add_sized(
                                [36., 22.],
                                egui::Label::new(RichText::new(d).small().color(MUTED)),
                            );
                        }
                    });
                    for week in 0..6 {
                        ui.horizontal(|ui| {
                            for n in 0..7 {
                                let Some(day) = grid_day(current, week * 7 + n) else {
                                    ui.allocate_space(vec2(36., 30.));
                                    continue;
                                };
                                let active = old == Some(day);
                                let mut b = egui::Button::new(
                                    RichText::new(day.day().to_string()).color(if active {
                                        egui::Color32::WHITE
                                    } else {
                                        INK
                                    }),
                                );
                                if active {
                                    b = b.fill(GREEN);
                                } else if day == today {
                                    b = b.fill(MINT);
                                }
                                if ui.add_sized([36., 30.], b).clicked() {
                                    *value = Some(day);
                                    ui.close()
                                }
                            }
                        });
                    }
                }
                Page::Years | Page::Months => {
                    let years = page == Page::Years;
                    for row in 0..4 {
                        ui.horizontal(|ui| {
                            for column in 0..3 {
                                let i = row * 3 + column;
                                let d = if years {
                                    current.with_year(current.year().div_euclid(12) * 12 + i)
                                } else {
                                    current.with_month(i as u32 + 1)
                                };
                                if let Some(d) = d {
                                    let text =
                                        d.format(if years { "%Y" } else { "%b" }).to_string();
                                    if ui
                                        .add_sized(
                                            [89., 40.],
                                            egui::Button::new(text).selected(d == current),
                                        )
                                        .clicked()
                                    {
                                        current = d;
                                        page = if years { Page::Months } else { Page::Days }
                                    }
                                }
                            }
                        });
                    }
                }
            }
            ui.separator();
            ui.horizontal(|ui| {
                if ui
                    .add_sized([136., 29.], egui::Button::new("Clear date"))
                    .clicked()
                {
                    *value = None;
                    ui.close()
                }
                if ui
                    .add_sized([136., 29.], egui::Button::new("Today"))
                    .clicked()
                {
                    *value = Some(today);
                    ui.close()
                }
            });
        });
    ui.data_mut(|d| d.insert_temp(id, (current, page)));
    old != *value
}

#[test]
fn monday_first_and_leap_day() {
    let feb = NaiveDate::from_ymd_opt(2024, 2, 1).unwrap();
    assert_eq!(grid_day(feb, 2), None);
    assert_eq!(grid_day(feb, 3), Some(feb));
    assert_eq!(grid_day(feb, 31), feb.with_day(29));
    assert_eq!(grid_day(feb, 32), None);
    let months = NaiveDate::from_ymd_opt(2025, 2, 1).unwrap();
    assert_eq!((0..42).filter_map(|n| grid_day(months, n)).count(), 28);
}

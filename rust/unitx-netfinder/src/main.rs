#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod discovery;
mod icons;
mod info;

use discovery::{Address, Browser};
use eframe::egui::{
    self, Align2, Color32, FontId, Frame, Rect, RichText, Sense, StrokeKind, Ui, pos2, vec2,
};
use icons::{Action, BLUE, INK, LINE, MUTED, PALE};
use std::time::{Duration, Instant};

const TITLE: &str = "UnitX NetFinder";
const WHITE: Color32 = Color32::WHITE;

fn main() -> eframe::Result {
    if std::env::args_os()
        .nth(1)
        .is_some_and(|arg| arg == "--version" || arg == "-V")
    {
        println!("{} {}", env!("CARGO_PKG_NAME"), env!("CARGO_PKG_VERSION"));
        return Ok(());
    }

    let icon = eframe::icon_data::from_png_bytes(include_bytes!("../assets/icon-256.png"))
        .expect("bundled NetFinder icon");
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_app_id(env!("CARGO_PKG_NAME"))
            .with_icon(icon)
            .with_inner_size([724., 422.])
            .with_min_inner_size([590., 330.]),
        ..Default::default()
    };
    eframe::run_native(
        TITLE,
        options,
        Box::new(|cc| {
            cc.egui_ctx.set_theme(egui::Theme::Light);
            cc.egui_ctx.global_style_mut(|s| {
                s.visuals.override_text_color = Some(INK);
                s.spacing.button_padding = vec2(12., 7.);
                s.spacing.scroll.floating = true;
            });
            Ok(Box::new(App::new()))
        }),
    )
}

struct App {
    browser: Result<Browser, String>,
    notice: Option<(Instant, String)>,
    dialog: Option<Dialog>,
}

impl App {
    fn new() -> Self {
        let browser = mdns_sd::ServiceDaemon::new()
            .and_then(Browser::start)
            .map_err(|e| e.to_string());
        Self {
            browser,
            notice: None,
            dialog: None,
        }
    }

    fn perform(&mut self, ctx: &egui::Context, action: Action, address: Address) {
        let message = match action {
            Action::Copy => {
                ctx.copy_text(address.url);
                "Адрес скопирован".into()
            }
            Action::Info => {
                self.dialog = Some(Dialog::request(address, false));
                return;
            }
            Action::Open => match webbrowser::open(&address.url) {
                Ok(()) => return,
                Err(e) => format!("Не удалось открыть браузер: {e}"),
            },
        };
        self.notice = Some((Instant::now(), message));
    }
}

impl eframe::App for App {
    fn logic(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        if let Ok(browser) = &mut self.browser
            && let Err(error) = browser.poll()
        {
            self.browser = Err(error);
        }
        if self
            .notice
            .as_ref()
            .is_some_and(|(t, _)| t.elapsed() > Duration::from_secs(3))
        {
            self.notice = None;
        }
        ctx.request_repaint_after(Duration::from_millis(250));
    }

    fn ui(&mut self, ui: &mut Ui, _: &mut eframe::Frame) {
        ui.spacing_mut().item_spacing = egui::Vec2::ZERO;
        ui.painter().rect_filled(ui.max_rect(), 0, WHITE);
        if header(ui) {
            *self = Self::new();
        }
        let area = ui.available_rect_before_wrap();
        let bottom = area.bottom() - 38.;
        let addresses = self
            .browser
            .as_ref()
            .map(Browser::addresses)
            .unwrap_or_default();
        let p = ui.painter();
        let y = bottom + 19.;
        let (status, dot) = match &self.browser {
            Ok(_) => ("Поиск активен", Color32::from_rgb(15, 161, 113)),
            Err(_) => ("Ошибка поиска", Color32::from_rgb(203, 54, 60)),
        };
        p.hline(area.x_range(), bottom, (1., LINE));
        p.circle_filled(pos2(area.left() + 24., y), 4., dot);
        let text = self.notice.as_ref().map_or(status, |(_, s)| s.as_str());
        p.text(
            pos2(area.left() + 36., y),
            Align2::LEFT_CENTER,
            text,
            FontId::proportional(13.),
            MUTED,
        );
        p.text(
            pos2(area.right() - 20., y),
            Align2::RIGHT_CENTER,
            format!("Адресов: {}", addresses.len()),
            FontId::proportional(13.),
            MUTED,
        );

        let body = Rect::from_min_max(area.min, pos2(area.right(), bottom));
        let clicked = ui
            .scope_builder(egui::UiBuilder::new().max_rect(body), |ui| {
                if addresses.is_empty() {
                    empty(ui, self.browser.as_ref().err());
                    return None;
                }
                let mut clicked = None;
                egui::ScrollArea::vertical().show(ui, |ui| {
                    for address in addresses {
                        if let Some(action) = row(ui, address) {
                            clicked = Some((action, address.clone()));
                        }
                    }
                });
                clicked
            })
            .inner;
        if let Some((action, address)) = clicked {
            self.perform(ui.ctx(), action, address);
        }
        if let Some(dialog) = &mut self.dialog
            && dialog.show(ui.ctx())
        {
            self.dialog = None;
        }
    }
}

fn button(ui: &Ui, rect: Rect, id: egui::Id, label: &str) -> egui::Response {
    let response = ui
        .interact(rect, id, Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label));
    let active = response.hovered() || response.has_focus();
    ui.painter().rect(
        rect,
        7,
        if active { PALE } else { WHITE },
        (1., if active { BLUE } else { LINE }),
        StrokeKind::Inside,
    );
    response
}

fn header(ui: &mut Ui) -> bool {
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 74.), Sense::hover());
    let p = ui.painter();
    let y = r.center().y;
    icons::logo(p, pos2(r.left() + 39., y));
    p.text(
        pos2(r.left() + 70., y - 9.),
        Align2::LEFT_CENTER,
        TITLE,
        FontId::proportional(21.),
        INK,
    );
    p.text(
        pos2(r.left() + 71., y + 13.),
        Align2::LEFT_CENTER,
        "mDNS   ·   DNS-SD",
        FontId::proportional(12.),
        MUTED,
    );
    let rect = Rect::from_center_size(pos2(r.right() - 80., y), vec2(120., 36.));
    let refresh = button(ui, rect, ui.scope_id().with("refresh"), "Обновить");
    icons::refresh(p, pos2(rect.left() + 22., y));
    p.text(
        pos2(rect.left() + 40., y),
        Align2::LEFT_CENTER,
        "Обновить",
        FontId::proportional(14.),
        BLUE,
    );
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 34.), Sense::hover());
    let p = ui.painter();
    p.rect_filled(r, 0, Color32::from_rgb(243, 247, 252));
    for y in [r.top(), r.bottom()] {
        p.hline(r.x_range(), y, (1., LINE));
    }
    for (x, label) in [
        (r.left() + 20., "Веб-адрес"),
        (device_x(r), "Устройство"),
        (r.right() - 106., "Действия"),
    ] {
        p.text(
            pos2(x, r.center().y),
            Align2::LEFT_CENTER,
            label,
            FontId::proportional(13.),
            MUTED,
        );
    }
    refresh.clicked()
}

fn device_x(r: Rect) -> f32 {
    r.left() + (r.width() * 0.38).max(231.)
}

fn row(ui: &mut Ui, address: &Address) -> Option<Action> {
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 64.), Sense::hover());
    let y = r.center().y;
    let x = device_x(r);
    let buttons = r.right() - 138.;
    let p = ui.painter();
    p.hline(r.x_range(), r.bottom(), (1., LINE));
    let text = |start, end, dy, size, color, s: &str| {
        let clip = Rect::from_min_max(pos2(start, r.top()), pos2(end, r.bottom()));
        let painted = p.with_clip_rect(clip).text(
            pos2(start, y + dy),
            Align2::LEFT_CENTER,
            s,
            FontId::proportional(size),
            color,
        );
        if painted.right() > end {
            ui.interact(
                clip.intersect(painted),
                ui.scope_id().with((r.top().to_bits(), s)),
                Sense::hover(),
            )
            .on_hover_text(s);
        }
    };
    text(r.left() + 20., x - 10., 0., 16., INK, &address.url);
    text(x, buttons - 8., -10., 15., INK, &address.name);
    text(x, buttons - 8., 10., 13., MUTED, &address.host);
    let mut clicked = None;
    for (i, action) in [Action::Copy, Action::Info, Action::Open]
        .into_iter()
        .enumerate()
    {
        let c = pos2(buttons + 17. + 42. * i as f32, y);
        let rect = Rect::from_center_size(c, vec2(34., 34.));
        let id = ui
            .scope_id()
            .with((&address.url, &address.host, &address.name, i));
        let response = button(ui, rect, id, action.label()).on_hover_text(action.label());
        action.draw(
            p,
            c,
            if action == Action::Open || response.hovered() {
                BLUE
            } else {
                MUTED
            },
        );
        if response.clicked() {
            clicked = Some(action);
        }
    }
    clicked
}

fn empty(ui: &mut Ui, error: Option<&String>) {
    let center = ui.max_rect().center();
    let p = ui.painter();
    if let Some(error) = error {
        ui.vertical_centered(|ui| {
            ui.add_space(40.);
            ui.heading("Не удалось запустить поиск mDNS");
            ui.add_space(10.);
            ui.label(error);
        });
    } else {
        let t = ui.input(|i| i.time);
        icons::radar(p, center - vec2(0., 29.), (t * 1.1) as f32);
        p.text(
            center + vec2(0., 43.),
            Align2::CENTER_CENTER,
            "Ищем устройства…",
            FontId::proportional(18.),
            INK,
        );
        p.text(
            center + vec2(0., 68.),
            Align2::CENTER_CENTER,
            "Поиск идёт во всех подключённых локальных сетях.",
            FontId::proportional(14.),
            MUTED,
        );
        ui.ctx().request_repaint_after(Duration::from_millis(65));
    }
}

type Reply = Result<info::Fields, info::Error>;

struct Dialog {
    address: Address,
    pending: Option<std::thread::JoinHandle<Reply>>,
    result: Option<Reply>,
    unverified: bool,
}

impl Dialog {
    fn request(address: Address, unverified: bool) -> Self {
        let url = address.url.clone();
        let pending = std::thread::spawn(move || info::request(&url, unverified));
        Self {
            address,
            pending: Some(pending),
            result: None,
            unverified,
        }
    }

    fn show(&mut self, ctx: &egui::Context) -> bool {
        if self.pending.as_ref().is_some_and(|task| task.is_finished()) {
            self.result = Some(
                self.pending
                    .take()
                    .unwrap()
                    .join()
                    .unwrap_or_else(|_| Err(info::Error::Message("Ошибка запроса.".into()))),
            );
        }
        egui::Modal::new(egui::Id::unique("info"))
            .frame(Frame::new().fill(WHITE).inner_margin(20).corner_radius(12))
            .show(ctx, |ui| {
                ui.set_width(380.);
                ui.spacing_mut().item_spacing = vec2(12., 7.);
                ui.heading("Информация об устройстве");
                ui.label(RichText::new(&self.address.url).color(BLUE));
                ui.label(&self.address.host);
                ui.separator();
                let available = (ctx.content_rect().height() - 208.).max(80.);
                egui::ScrollArea::vertical().max_height(available).show(ui, |ui| {
                    if self.unverified {
                        ui.label("Сертификат HTTPS не проверен.");
                    }
                    match &self.result {
                        None => {
                            ui.horizontal(|ui| {
                                ui.spinner();
                                ui.label("Запрашиваем данные…");
                            });
                        }
                        Some(Ok(fields)) => {
                            egui::Grid::new("fields")
                                .min_row_height(17.)
                                .max_col_width(230.)
                                .spacing([18., 5.])
                                .show(ui, |ui| {
                                    for (label, value) in fields {
                                        ui.label(RichText::new(*label).color(MUTED));
                                        ui.add(egui::Label::new(value).wrap());
                                        ui.end_row();
                                    }
                                });
                        }
                        Some(Err(info::Error::Certificate)) => {
                            ui.label("Не удалось проверить сертификат HTTPS. Продолжайте только в том случае, если доверяете устройству.");
                            if ui.button("Запросить один раз без проверки").clicked() {
                                *self = Self::request(self.address.clone(), true);
                            }
                        }
                        Some(Err(info::Error::Message(error))) => {
                            ui.label(error);
                        }
                    }
                });
                ui.separator();
                if ui.button("Закрыть").clicked() {
                    ui.close();
                }
            })
            .should_close()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Event, Modifiers, PointerButton, RawInput};

    #[test]
    fn address_buttons() {
        let mut devices = discovery::Devices::default();
        devices.resolved(
            "ODNFC-LAN._https._tcp.local.",
            "odnfc-1.local.",
            8443,
            std::iter::once([192, 168, 0, 42].into()),
        );
        let address = &devices.0[0];
        let ctx = egui::Context::default();
        let output = ctx.run_ui(
            RawInput {
                screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(724., 422.))),
                ..Default::default()
            },
            |ui| {
                row(ui, address);
            },
        );
        output.drop_without_applying_deltas();
        for (index, action) in [Action::Copy, Action::Info, Action::Open]
            .iter()
            .enumerate()
        {
            let pos = pos2(724. - 121. + index as f32 * 42., 32.);
            let mut selected = None;
            for pressed in [true, false] {
                let input = RawInput {
                    screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(724., 422.))),
                    events: vec![
                        Event::PointerMoved(pos),
                        Event::PointerButton {
                            pos,
                            button: PointerButton::Primary,
                            pressed,
                            modifiers: Modifiers::NONE,
                        },
                    ],
                    ..Default::default()
                };
                let output = ctx.run_ui(input, |ui| {
                    selected = row(ui, address).or(selected);
                });
                output.drop_without_applying_deltas();
            }
            assert_eq!(selected.as_ref(), Some(action));
        }
    }
}

// SPDX-License-Identifier: GPL-3.0-only
use std::sync::LazyLock;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use aero_common::prelude::*;
use crate::notifications;
use cosmic::cosmic_config::{self, ConfigGet, CosmicConfigEntry};
use cosmic::iced::core::text::{Ellipsize, EllipsizeHeightLimit, LineHeight, Wrapping};
use cosmic::iced::futures::{SinkExt, channel::mpsc};
use cosmic::iced::stream;
use cosmic::widget::calendar::{CalendarModel, calendar};
use cosmic::widget::text;
use jiff::ZonedDateTime;
use jiff::civil::{Date, Weekday};

const COSMIC_TIME_CONFIG_ID: &str = "com.system76.CosmicAppletTime";
const POPUP_W: u32 = 372;
const POPUP_MAX_H: f32 = 680.0;
static CLOCK_POPUP_AUTOSIZE_ID: LazyLock<widget::Id> = LazyLock::new(|| widget::Id::new("aero-clock-popup-autosize"));
aero_common::define_config_watch!(NotificationsDndWatch, "do_not_disturb", bool, |cfg| cfg.get("do_not_disturb").unwrap_or(false));

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DateOrder { MdySlash, DmyDot, DmySlash, YmdDash }
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct LocalePrefs { date_order: DateOrder, default_24h: bool, default_first_day: Weekday }

fn detect_system_locale_raw() -> String {
    ["LC_TIME", "LC_ALL", "LANG"].into_iter().find_map(|v| std::env::var(v).ok().map(|s| s.trim().to_string()).filter(|s| !s.is_empty())).unwrap_or_default()
}
fn parse_locale_prefs(raw: &str) -> LocalePrefs {
    let norm = raw.trim().split('.').next().unwrap_or("").split('@').next().unwrap_or("").replace('-', "_");
    let mut parts = norm.split('_');
    let (lang, region) = (parts.next().unwrap_or("").to_ascii_lowercase(), parts.next().unwrap_or("").to_ascii_uppercase());
    if lang.is_empty() || matches!(lang.as_str(), "c" | "posix") {
        return LocalePrefs { date_order: DateOrder::YmdDash, default_24h: true, default_first_day: Weekday::Monday };
    }
    let date_order = match (lang.as_str(), region.as_str()) {
        (_, "US" | "PH" | "AS" | "GU" | "VI" | "UM") => DateOrder::MdySlash,
        (_, "CA" | "JP" | "CN" | "TW" | "HK" | "KR" | "SE" | "LT" | "HU" | "ZA") | ("ja" | "zh" | "ko" | "sv" | "lt" | "hu" | "eu", _) => DateOrder::YmdDash,
        ("de" | "ru" | "pl" | "cs" | "sk" | "fi" | "nb" | "nn" | "no" | "tr" | "uk" | "be" | "bg" | "hr" | "sr" | "sl" | "et" | "lv" | "ro" | "is" | "da", _)
        | (_, "DE" | "AT" | "CH" | "RU" | "PL" | "CZ" | "SK" | "FI" | "NO" | "TR" | "UA") => DateOrder::DmyDot,
        _ => DateOrder::DmySlash,
    };
    LocalePrefs {
        date_order,
        default_24h: !matches!(region.as_str(), "US" | "CA" | "AU" | "NZ" | "PH" | "IN"),
        default_first_day: if matches!(region.as_str(), "US" | "CA" | "JP" | "BR" | "IL" | "MX" | "PH" | "TW" | "KR") { Weekday::Sunday } else { Weekday::Monday },
    }
}
fn format_time(hour: i8, minute: i8, second: i8, military: bool, show_sec: bool) -> String {
    let (h, m, s) = (hour.clamp(0, 23), minute.clamp(0, 59), second.clamp(0, 59));
    if military { if show_sec { format!("{h:02}:{m:02}:{s:02}") } else { format!("{h:02}:{m:02}") } }
    else { let (h12, suf) = (if h % 12 == 0 { 12 } else { h % 12 }, if h < 12 { "AM" } else { "PM" }); if show_sec { format!("{h12}:{m:02}:{s:02} {suf}") } else { format!("{h12}:{m:02} {suf}") } }
}
fn format_date(d: Date, ord: DateOrder) -> String {
    let (y, m, day) = (d.year(), d.month(), d.day());
    match ord { DateOrder::MdySlash => format!("{m:02}/{day:02}/{y:04}"), DateOrder::DmyDot => format!("{day:02}.{m:02}.{y:04}"), DateOrder::DmySlash => format!("{day:02}/{m:02}/{y:04}"), DateOrder::YmdDash => format!("{y:04}-{m:02}-{day:02}") }
}
fn weekday_from_cosmic_index(idx: u8) -> Weekday {
    [Weekday::Monday, Weekday::Tuesday, Weekday::Wednesday, Weekday::Thursday, Weekday::Friday, Weekday::Saturday].get(idx as usize).copied().unwrap_or(Weekday::Sunday)
}
fn duration_until_next_minute(now: SystemTime) -> Duration {
    let since = now.duration_since(UNIX_EPOCH).unwrap_or_default();
    Duration::from_secs(60).saturating_sub(Duration::new(since.as_secs() % 60, since.subsec_nanos())).max(Duration::from_millis(50))
}
fn mark_all_read(list: &mut [notifications::Notification]) {
    for n in list { n.read = true; }
}
fn upsert_received(list: &mut Vec<notifications::Notification>, mut n: notifications::Notification, popup_open: bool) {
    n.read = popup_open;
    notifications::upsert(list, n);
}
/// Bake the white puck and its soft glow directly into one tiny bitmap.
fn render_notification_puck_rgba(core_px: f32, glow_px: f32, scale: f32) -> Vec<u8> {
    let side = (((core_px + glow_px * 2.0) * scale).round() as u32).max(1);
    let mut out = vec![0u8; (side * side * 4) as usize];
    let (cx, cy) = (side as f32 * 0.5, side as f32 * 0.5);
    let (core_r, glow_span) = (core_px * 0.5 * scale, (glow_px * scale).max(0.001));
    let glow_end = core_r + glow_span;
    for y in 0..side {
        for x in 0..side {
            let dist = (x as f32 + 0.5 - cx).hypot(y as f32 + 0.5 - cy);
            if dist >= glow_end + 0.5 { continue; }
            let core_a = (core_r - dist + 0.5).clamp(0.0, 1.0);
            let glow_t = if dist <= core_r { 1.0 } else { (1.0 - (dist - core_r) / glow_span).clamp(0.0, 1.0) };
            let a = 1.0 - (1.0 - core_a) * (1.0 - 0.32 * glow_t * glow_t);
            if a > 0.002 {
                let i = ((y * side + x) * 4) as usize;
                out[i..i + 4].copy_from_slice(&[255, 255, 255, (a * 255.0).round() as u8]);
            }
        }
    }
    out
}
fn notification_puck_handle(small_icons: bool) -> image::Handle {
    static HANDLES: LazyLock<[image::Handle; 2]> = LazyLock::new(|| {
        let build = |core: f32| {
            let (glow, scale) = (2.0, 4.0);
            let side = (((core + glow * 2.0) * scale).round() as u32).max(1);
            image::Handle::from_rgba(side, side, render_notification_puck_rgba(core, glow, scale))
        };
        [build(4.0), build(4.8)]
    });
    HANDLES[usize::from(!small_icons)].clone()
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CosmicTimeConfig { pub military_time: Option<bool>, pub show_seconds: bool, pub first_day_of_week: Option<u8> }
impl CosmicTimeConfig {
    fn load() -> Self { cosmic_config::Config::new(COSMIC_TIME_CONFIG_ID, 1).ok().and_then(|c| Self::get_entry(&c).ok()).unwrap_or_default() }
}
impl CosmicConfigEntry for CosmicTimeConfig {
    const VERSION: u64 = 1;
    fn write_entry(&self, _: &cosmic_config::Config) -> Result<(), cosmic_config::Error> { Ok(()) }
    fn get_entry(cfg: &cosmic_config::Config) -> Result<Self, (Vec<cosmic_config::Error>, Self)> {
        Ok(Self { military_time: cfg.get("military_time").ok(), show_seconds: cfg.get("show_seconds").unwrap_or(false), first_day_of_week: cfg.get("first_day_of_week").ok() })
    }
    fn update_keys<T: AsRef<str>>(&mut self, cfg: &cosmic_config::Config, keys: &[T]) -> (Vec<cosmic_config::Error>, Vec<&'static str>) {
        let mut ch = Vec::new();
        for k in keys {
            match k.as_ref() {
                "military_time" => { self.military_time = cfg.get("military_time").ok(); ch.push("military_time"); }
                "show_seconds" => { self.show_seconds = cfg.get("show_seconds").unwrap_or(false); ch.push("show_seconds"); }
                "first_day_of_week" => { self.first_day_of_week = cfg.get("first_day_of_week").ok(); ch.push("first_day_of_week"); }
                _ => {}
            }
        }
        (Vec::new(), ch)
    }
}

#[derive(Debug, Clone)]
pub enum Message {
    Tick, TogglePopup, PopupClosed(window::Id), SelectDate(Date), PrevMonth, NextMonth,
    OpenDateTimeSettings, TimeConfigChanged(CosmicTimeConfig), PanelHeightChanged(u32),
    NotificationEvent(notifications::Output), DismissNotification(u32), ActivateNotification(u32),
    ClearNotifications, SetDoNotDisturb(bool), DndChanged(bool),
    Surface(surface::Action<Message>), Pointer(window::Id, bool, Option<bool>), MainLeftPress(window::Id, bool),
}

pub struct AeroClock {
    core: app::Core, now: ZonedDateTime, popup: Option<window::Id>, calendar_model: CalendarModel,
    time_config: CosmicTimeConfig, locale: LocalePrefs, panel_height: u32,
    notifications: Vec<notifications::Notification>,
    notifications_tx: Option<tokio::sync::mpsc::Sender<notifications::Input>>,
    do_not_disturb: bool,
    is_dark: bool,
    hovered: bool, pressed: bool,
}

impl AeroClock {
    fn military_time(&self) -> bool { self.time_config.military_time.unwrap_or(self.locale.default_24h) }
    fn first_day(&self) -> Weekday { self.time_config.first_day_of_week.map(weekday_from_cosmic_index).unwrap_or(self.locale.default_first_day) }
    fn time_str(&self, sec: bool) -> String { format_time(self.now.hour(), self.now.minute(), self.now.second(), self.military_time(), sec) }
    fn slot_w(&self, pm: &PanelMetrics) -> f32 {
        pm.clock_w + if self.time_config.show_seconds { 16.0 } else { 0.0 } + if !self.military_time() && pm.clock_single_line { 12.0 } else { 0.0 }
    }
    fn centered_line(content: String, sz: f32, lh: f32) -> Element<'static, Message> {
        let mk = |s: String, dy: f32, c: Color| -> Element<'static, Message> {
            container(text::text(s).size(sz).font(segoe_ui()).line_height(LineHeight::Absolute(lh.into())).wrapping(Wrapping::None).class(cosmic::theme::Text::Color(c)))
                .padding(Padding::new(0.0).top(dy)).width(Length::Fill).align_x(Horizontal::Center).into()
        };
        stack(vec![mk(content.clone(), 1.0, Color::from_rgba(0.0, 0.0, 0.0, 0.65)), mk(content, 0.0, Color::WHITE)]).width(Length::Fill).into()
    }
    fn notification_icon(icon: &str) -> Option<Element<'static, Message>> {
        if icon.is_empty() { return None; }
        let path = icon.strip_prefix("file://").unwrap_or(icon);
        let path = std::path::Path::new(path);
        let sized = if path.is_absolute() && path.exists() {
            widget::icon::from_path(path.to_path_buf()).icon()
        } else {
            widget::icon::from_name(icon).size(16).icon()
        };
        Some(sized.size(16).into())
    }

    fn notification_item<'a>(&self, n: &'a notifications::Notification, p: PopupColors) -> Element<'a, Message> {
        let mut meta_items: Vec<Element<'a, Message>> = Vec::new();
        if let Some(icon) = Self::notification_icon(&n.app_icon) { meta_items.push(icon); }
        meta_items.push(ui::txt1(&n.app_name, 11.5, p.heading, true, true));
        meta_items.push(ui::txt1(n.age_label(), 11.0, p.text_muted, false, false));
        let mut body_items: Vec<Element<'a, Message>> = vec![row::with_children(meta_items).spacing(4).align_y(Vertical::Center).into()];
        if !n.summary.is_empty() { body_items.push(ui::txt1(&n.summary, 12.0, p.text, true, true)); }
        if !n.body.is_empty() {
            body_items.push(
                widget::text::text(n.body.clone()).size(11.5).font(segoe_ui())
                    .class(cosmic::theme::Text::Color(p.text)).wrapping(Wrapping::Word)
                    .ellipsize(Ellipsize::End(EllipsizeHeightLimit::Lines(2))).width(Length::Fill).into()
            );
        }
        let click: Element<'a, Message> = mouse_area(column::with_children(body_items).spacing(1).width(Length::Fill))
            .on_press(Message::ActivateNotification(n.id)).into();
        let close = widget::button::custom(widget::icon::from_name("window-close-symbolic").size(13).symbolic(true).icon())
            .padding([2, 2]).on_press(Message::DismissNotification(n.id)).class(cosmic::theme::Button::Text);
        container(row::with_children(vec![click, close.into()]).spacing(4).align_y(Vertical::Center).width(Length::Fill))
            .width(Length::Fill).padding([5, 6])
            .class(inner_card_class())
            .into()
    }

    fn notifications_section(&self, p: PopupColors) -> Element<'_, Message> {
        let mut rows: Vec<Element<'_, Message>> = Vec::new();
        let mut header_items: Vec<Element<'_, Message>> = vec![ui::txt("Notifications", 12.5, p.heading, true), widget::space::horizontal().width(Length::Fill).into()];
        if !self.notifications.is_empty() {
            let clear = widget::button::custom(ui::txt("Clear all", 11.5, p.link, false))
                .padding([1, 4]).on_press(Message::ClearNotifications)
                .class(popup_action_btn_class(true));
            header_items.push(clear.into());
        }
        rows.push(row::with_children(header_items).width(Length::Fill).align_y(Vertical::Center).into());
        rows.push(
            row::with_children(vec![
                widget::toggler(self.do_not_disturb).on_toggle(Message::SetDoNotDisturb).text_size(11.5).width(Length::Fill).label("Do not disturb".to_string()).into()
            ]).align_y(Vertical::Center).into()
        );
        if !self.notifications.is_empty() {
            let items: Vec<Element<'_, Message>> = self.notifications.iter().rev().map(|n| self.notification_item(n, p)).collect();
            let list_h = self.notifications.iter().map(|n| 34.0 + if n.summary.is_empty() { 0.0 } else { 16.0 } + if n.body.is_empty() { 0.0 } else { 30.0 }).sum::<f32>()
                + self.notifications.len().saturating_sub(1) as f32 * 4.0;
            let list = ui::scrollable_list(column::with_children(items).spacing(4).width(Length::Fill))
                .height(Length::Fixed(list_h.clamp(36.0, 220.0)));
            rows.push(list.into());
        }
        container(column::with_children(rows).spacing(3).width(Length::Fill)).width(Length::Fill).padding([6, 4, 6, 4]).into()
    }

    fn notification_puck(pm: &PanelMetrics) -> Element<'static, Message> {
        // 40% of the old 10/12 px puck, as a solid white bitmap with a subtle 2 px glow.
        let side = if pm.small_icons { 8.0 } else { 8.8 };
        image(notification_puck_handle(pm.small_icons))
            .width(Length::Fixed(side)).height(Length::Fixed(side))
            .filter_method(image::FilterMethod::Linear).into()
    }

    fn view_flyout(&self) -> Element<'_, Message> {
        let p = PopupColors::for_mode(self.is_dark);
        let hdr = container(ui::txt(self.time_str(true), 22.0, p.text, false)).width(Length::Fill).align_x(Horizontal::Center);
        let cal = calendar(&self.calendar_model, Message::SelectDate, || Message::PrevMonth, || Message::NextMonth, self.first_day());
        let parts: Vec<Element<'_, Message>> = vec![
            hdr.into(),
            theme_hline(),
            self.notifications_section(p),
            theme_hline(),
            cal.into(),
        ];
        let card = container(column::with_children(parts).spacing(4).width(Length::Fill))
            .width(Length::Fill).height(Length::Shrink).padding([8, 2, 6, 2])
            .class(popup_card_class());
        widget::autosize::autosize(card, CLOCK_POPUP_AUTOSIZE_ID.clone())
            .limits(Limits::NONE.min_width(POPUP_W as f32).max_width(POPUP_W as f32).min_height(1.0).max_height(POPUP_MAX_H)).into()
    }
}

fn minute_aligned_sub() -> Subscription<Message> {
    Subscription::run_with("aero-clock-minute-tick", |_| {
        stream::channel(1, |mut out: mpsc::Sender<Message>| async move {
            loop {
                tokio::time::sleep(duration_until_next_minute(SystemTime::now())).await;
                if out.send(Message::Tick).await.is_err() { break; }
            }
        })
    })
}

impl cosmic::Application for AeroClock {
    type Executor = cosmic::SingleThreadExecutor;
    type Flags = ();
    type Message = Message;
    const APP_ID: &'static str = "com.aerospace.AeroClock";
    fn core(&self) -> &app::Core { &self.core }
    fn core_mut(&mut self) -> &mut app::Core { &mut self.core }
    fn init(core: app::Core, _: ()) -> (Self, app::Task<Message>) {
        let now = ZonedDateTime::now();
        let today = now.date();
        let is_dark = live_system_theme().cosmic().is_dark;
        (Self {
            core, now, popup: None, calendar_model: CalendarModel::new(today, today), time_config: CosmicTimeConfig::load(),
            locale: parse_locale_prefs(&detect_system_locale_raw()), panel_height: panel_height_px(),
            notifications: Vec::new(), notifications_tx: None, do_not_disturb: notifications::load_do_not_disturb(),
            is_dark, hovered: false, pressed: false,
        }, sync_live_theme_task())
    }
    fn system_theme_update(&mut self, _: &[&'static str], t: &cosmic::cosmic_theme::Theme) -> app::Task<Message> {
        self.is_dark = t.is_dark;
        Task::none()
    }
    fn system_theme_mode_update(&mut self, _: &[&'static str], mode: &cosmic::cosmic_theme::ThemeMode) -> app::Task<Message> {
        self.is_dark = mode.is_dark;
        Task::none()
    }
    fn on_close_requested(&self, id: window::Id) -> Option<Message> { Some(Message::PopupClosed(id)) }
    fn on_escape(&mut self) -> app::Task<Message> { ui::destroy_popup(self.popup.take()) }
    fn style(&self) -> Option<cosmic::iced::theme::Style> { Some(cosmic::applet::style()) }

    fn subscription(&self) -> Subscription<Message> {
        let tick = if self.time_config.show_seconds || self.popup.is_some() {
            cosmic::iced::time::every(Duration::from_secs(1)).map(|_| Message::Tick)
        } else { minute_aligned_sub() };
        Subscription::batch([
            tick,
            panel_size_subscription().map(Message::PanelHeightChanged),
            cosmic_config::config_subscription::<_, CosmicTimeConfig>(std::any::TypeId::of::<CosmicTimeConfig>(), std::borrow::Cow::Borrowed(COSMIC_TIME_CONFIG_ID), 1)
                .map(|u| Message::TimeConfigChanged(u.config)),
            NotificationsDndWatch::subscription(notifications::CONFIG_ID).map(Message::DndChanged),
            notifications::subscription().map(Message::NotificationEvent),
            cosmic::iced::event::listen_with(|ev, status, id| match ev {
                Event::Mouse(mouse::Event::CursorEntered | mouse::Event::CursorMoved { .. }) => Some(Message::Pointer(id, true, None)),
                Event::Mouse(mouse::Event::CursorLeft) | Event::Window(window::Event::Unfocused) => Some(Message::Pointer(id, false, Some(false))),
                Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => Some(Message::MainLeftPress(id, status == cosmic::iced::event::Status::Ignored)),
                Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => Some(Message::Pointer(id, true, Some(false))),
                _ => None,
            }),
        ])
    }

    fn update(&mut self, msg: Message) -> app::Task<Message> {
        match msg {
            Message::Pointer(id, hov, prs) if self.core.main_window_id() == Some(id) => {
                if !hov || prs.is_none() { self.hovered = hov; }
                if let Some(p) = prs { self.pressed = p; }
            }
            Message::Pointer(..) => {}
            Message::MainLeftPress(id, ignored) if self.core.main_window_id() == Some(id) => {
                self.hovered = true;
                self.pressed = true;
                if ignored { return self.update(Message::TogglePopup); }
            }
            Message::MainLeftPress(..) => {}
            Message::Tick => self.now = ZonedDateTime::now(),
            Message::PopupClosed(id) if self.popup == Some(id) => self.popup = None,
            Message::PopupClosed(_) => {}
            Message::TogglePopup => {
                if self.popup.is_some() { return ui::destroy_popup(self.popup.take()); }
                self.now = ZonedDateTime::now();
                self.calendar_model.set_selected_visible(self.now.date());
                mark_all_read(&mut self.notifications);
                return surface::surface_task(surface::action::app_popup(
                    |_| surface::action::LiveSettings { blur: Some(false), ..Default::default() },
                    |app: &mut Self| {
                        let (new_id, pm) = (window::Id::unique(), PanelMetrics::for_height(app.panel_height));
                        app.popup = Some(new_id);
                        let s = app.core.applet.get_popup_settings(app.core.main_window_id().unwrap(), new_id, None, None, None);
                        ui::configure_taskbar_popup(s, Limits::NONE.min_width(POPUP_W as f32).max_width(POPUP_W as f32).min_height(1.0).max_height(POPUP_MAX_H),
                            true, Rectangle { x: 0, y: 0, width: app.slot_w(&pm).round() as i32, height: pm.bar_h.round() as i32 },
                            TASKBAR_POPUP_GAP_PX, (Anchor::Top, Gravity::Top))
                    },
                    Some(Box::new(|app: &Self| Element::from(app.view_flyout()).map(cosmic::Action::App))),
                ));
            }
            Message::SelectDate(d) => self.calendar_model.set_selected_visible(d),
            Message::PrevMonth => self.calendar_model.show_prev_month(),
            Message::NextMonth => self.calendar_model.show_next_month(),
            Message::OpenDateTimeSettings => { ui::spawn_settings(Some("time")); return ui::destroy_popup(self.popup.take()); }
            Message::TimeConfigChanged(c) => { self.time_config = c; self.now = ZonedDateTime::now(); }
            Message::PanelHeightChanged(h) => self.panel_height = h,
            Message::NotificationEvent(ev) => match ev {
                notifications::Output::Ready(tx) => self.notifications_tx = Some(tx),
                notifications::Output::Notification(n) => upsert_received(&mut self.notifications, n, self.popup.is_some()),
                notifications::Output::Closed(id) => notifications::remove(&mut self.notifications, id),
            },
            Message::DismissNotification(id) => {
                notifications::remove(&mut self.notifications, id);
                if let Some(tx) = self.notifications_tx.clone() {
                    tokio::spawn(async move { let _ = tx.send(notifications::Input::Dismiss(id)).await; });
                }
            }
            Message::ActivateNotification(id) => {
                let Some(n) = self.notifications.iter().find(|n| n.id == id) else { return Task::none(); };
                let Some(action) = n.preferred_action().map(str::to_string) else {
                    notifications::remove(&mut self.notifications, id);
                    if let Some(tx) = self.notifications_tx.clone() {
                        tokio::spawn(async move { let _ = tx.send(notifications::Input::Dismiss(id)).await; });
                    }
                    return Task::none();
                };
                if let Some(tx) = self.notifications_tx.clone() {
                    tokio::spawn(async move { let _ = tx.send(notifications::Input::Activate { id, action }).await; });
                }
            }
            Message::ClearNotifications => {
                let ids: Vec<u32> = self.notifications.drain(..).map(|n| n.id).collect();
                if let Some(tx) = self.notifications_tx.clone() {
                    tokio::spawn(async move {
                        for id in ids { let _ = tx.send(notifications::Input::Dismiss(id)).await; }
                    });
                }
            }
            Message::SetDoNotDisturb(v) => { self.do_not_disturb = v; notifications::save_do_not_disturb(v); }
            Message::DndChanged(v) => self.do_not_disturb = v,
            Message::Surface(a) => return surface::surface_task(a),
        }
        Task::none()
    }

    fn view(&self) -> Element<'_, Message> {
        let pm = PanelMetrics::for_height(self.panel_height);
        let (slot_w, open, time_s) = (self.slot_w(&pm), self.popup.is_some(), self.time_str(self.time_config.show_seconds));
        let content: Element<'_, Message> = if pm.clock_single_line {
            Self::centered_line(time_s, pm.clock_font_size, pm.clock_line_h)
        } else {
            column::with_children(vec![
                Self::centered_line(time_s, pm.clock_font_size, pm.clock_line_h),
                Self::centered_line(format_date(self.now.date(), self.locale.date_order), pm.clock_font_size, pm.clock_line_h),
            ]).spacing(1).align_x(Horizontal::Center).width(Length::Fill).height(Length::Shrink).into()
        };
        let button_content: Element<'_, Message> = if !self.notifications.iter().any(|n| !n.read) {
            ui::centered(content)
        } else {
            let base = container(content).width(Length::Fill).height(Length::Fill).align_x(Horizontal::Center).align_y(Vertical::Center);
            let puck = container(Self::notification_puck(&pm)).width(Length::Fill).height(Length::Fill)
                .align_x(Horizontal::Right).align_y(Vertical::Top).padding(Padding::new(0.0).right(2.0).top(1.0));
            stack(vec![base.into(), puck.into()]).width(Length::Fill).height(Length::Fill).into()
        };
        let btn = widget::button::custom(button_content)
            .width(Length::Fixed((slot_w - 4.0).max(56.0))).height(Length::Fixed(pm.clock_pill_h)).padding([0, 4])
            .class(ui::btn_class(|_, _| ui::btn_style(None, Color::TRANSPARENT, 0.0, 0.0, Some(Color::WHITE))))
            .on_press(Message::TogglePopup);
        let btn_box = container(btn).width(Length::Fixed(slot_w)).height(Length::Fixed(pm.bar_h)).align_x(Horizontal::Center).align_y(Vertical::Center);
        // Keep the stack structure invariant across hover/press/open transitions so iced's Tree::diff
        // never resets the button's pressed state when the glow replaces the spacer before release.
        let bg: Element<'_, Message> = if self.hovered || self.pressed || open {
            image(ui::tray_hover_handle(slot_w.round().max(1.0) as u32, pm.bar_h.round().max(1.0) as u32, self.pressed || open))
                .width(Length::Fixed(slot_w)).height(Length::Fixed(pm.bar_h)).filter_method(image::FilterMethod::Nearest).into()
        } else {
            widget::space::horizontal().width(Length::Fixed(slot_w)).height(Length::Fixed(pm.bar_h)).into()
        };
        let slot: Element<'_, Message> = stack(vec![bg, btn_box.into()]).width(Length::Fixed(slot_w)).height(Length::Fixed(pm.bar_h)).into();
        let ctx = win7_context_menu(slot, vec![context_menu_item("Date & Time settings", Message::OpenDateTimeSettings)], self.core.main_window_id(), 190, Message::Surface);
        self.core.applet.autosize_window(ctx).into()
    }
    fn view_window(&self, _: window::Id) -> Element<'_, Message> { self.view_flyout() }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn locale_date_order_and_defaults_cover_major_locales() {
        for (raw, ord, h24, dow) in [("en_US.UTF-8", DateOrder::MdySlash, false, Weekday::Sunday), ("de_DE.UTF-8@euro", DateOrder::DmyDot, true, Weekday::Monday), ("en_GB.UTF-8", DateOrder::DmySlash, true, Weekday::Monday)] {
            let p = parse_locale_prefs(raw);
            assert_eq!((p.date_order, p.default_24h, p.default_first_day), (ord, h24, dow));
        }
        for iso in ["C", "POSIX", "", "ja_JP.UTF-8", "zh_CN.UTF-8", "sv_SE.UTF-8"] { assert_eq!(parse_locale_prefs(iso).date_order, DateOrder::YmdDash); }
    }
    #[test]
    fn date_and_time_formatting_respects_locale_and_cosmic_flags() {
        let d = Date::new(2026, 12, 23).unwrap();
        for (o, w) in [(DateOrder::MdySlash, "12/23/2026"), (DateOrder::DmyDot, "23.12.2026"), (DateOrder::DmySlash, "23/12/2026"), (DateOrder::YmdDash, "2026-12-23")] { assert_eq!(format_date(d, o), w); }
        for (h, m, s, mil, sec, w) in [(0, 5, 9, true, false, "00:05"), (0, 5, 9, true, true, "00:05:09"), (0, 5, 9, false, false, "12:05 AM"), (12, 0, 30, false, false, "12:00 PM"), (15, 4, 7, false, true, "3:04:07 PM")] {
            assert_eq!(format_time(h, m, s, mil, sec), w);
        }
    }
    #[test]
    fn cosmic_first_day_of_week_indices_match_upstream() {
        assert_eq!((weekday_from_cosmic_index(0), weekday_from_cosmic_index(5), weekday_from_cosmic_index(6), weekday_from_cosmic_index(99)), (Weekday::Monday, Weekday::Saturday, Weekday::Sunday, Weekday::Sunday));
    }
    #[test]
    fn minute_alignment_waits_for_exact_next_minute_boundary() {
        assert_eq!(duration_until_next_minute(UNIX_EPOCH + Duration::new(125, 250_000_000)), Duration::new(54, 750_000_000));
        assert_eq!(duration_until_next_minute(UNIX_EPOCH + Duration::new(180, 0)), Duration::from_secs(60));
    }
    #[test]
    fn notification_puck_bitmap_is_white_with_subtle_glow() {
        let buf = render_notification_puck_rgba(4.8, 2.0, 4.0);
        let side = ((4.8_f32 + 2.0 * 2.0) * 4.0).round() as usize;
        assert_eq!(buf.len(), side * side * 4);
        let center = ((side / 2) * side + side / 2) * 4;
        assert_eq!(&buf[center..center + 4], &[255, 255, 255, 255]);
        let glow_x = (side as f32 * 0.5 + 4.8 * 2.0 + 4.0) as usize;
        let glow_a = buf[((side / 2) * side + glow_x) * 4 + 3];
        assert!(glow_a > 5 && glow_a < 80, "glow alpha {glow_a}");
        assert_eq!(buf[((side - 1) * side + side - 1) * 4 + 3], 0);
    }
    #[test]
    fn opening_marks_existing_notifications_read_and_open_arrivals_read() {
        let sample = |id: u32| notifications::Notification {
            id, app_name: "App".into(), app_icon: String::new(), summary: "s".into(),
            body: String::new(), actions: Vec::new(), time: SystemTime::now(), read: false,
        };
        let mut list = vec![sample(1)];
        mark_all_read(&mut list);
        assert!(list[0].read);
        upsert_received(&mut list, sample(2), true);
        upsert_received(&mut list, sample(3), false);
        let seen: Vec<(u32, bool)> = list.iter().map(|n| (n.id, n.read)).collect();
        assert_eq!(seen, [(1, true), (2, true), (3, false)]);
    }
}

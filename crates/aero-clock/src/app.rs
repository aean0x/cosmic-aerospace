// SPDX-License-Identifier: GPL-3.0-only

use std::collections::HashMap;
use std::sync::{LazyLock, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use aero_common::config::load_follow_cosmic_accent;
use aero_common::context_menu::{
    context_menu_item, segoe_ui, win7_context_menu, win7_light_menu_theme,
};
use aero_common::dwm::{flyout_glass_background, system_accent_rgb};
use aero_common::panel::{
    PanelMetrics, TASKBAR_POPUP_GAP_PX, panel_height_px, panel_size_subscription,
};
use aero_common::radial_glow::render_tray_widget_hover_rgba;
use cosmic::cctk::sctk::reexports::protocols::xdg::shell::client::xdg_positioner::{
    Anchor, Gravity,
};
use cosmic::cosmic_config::{self, ConfigGet, CosmicConfigEntry};
use cosmic::iced::alignment::{Horizontal, Vertical};
use cosmic::iced::border::Radius;
use cosmic::iced::core::text::LineHeight;
use cosmic::iced::futures::{SinkExt, channel::mpsc};
use cosmic::iced::stream;
use cosmic::iced::widget::stack;
use cosmic::iced::{
    Background, Border, Color, Event, Length, Limits, Padding, Rectangle, Shadow, Subscription,
    Vector, mouse, window,
};
use cosmic::surface;
use cosmic::theme::{Button as ButtonClass, Container as ContainerClass};
use cosmic::widget::button::Style as ButtonStyle;
use cosmic::widget::calendar::{CalendarModel, calendar};
use cosmic::widget::{self, column, container, image, text};
use cosmic::{Element, Task, app};
use jiff::ZonedDateTime;
use jiff::civil::{Date, Weekday};

const COSMIC_TIME_CONFIG_ID: &str = "com.system76.CosmicAppletTime";
const POPUP_W: u32 = 388;
static CLOCK_POPUP_AUTOSIZE_ID: LazyLock<cosmic::widget::Id> =
    LazyLock::new(|| cosmic::widget::Id::new("aero-clock-popup-autosize"));

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DateOrder {
    MdySlash,
    DmyDot,
    DmySlash,
    YmdDash,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct LocalePrefs {
    date_order: DateOrder,
    default_24h: bool,
    default_first_day: Weekday,
}

fn detect_system_locale_raw() -> String {
    for var in ["LC_TIME", "LC_ALL", "LANG"] {
        if let Ok(val) = std::env::var(var) {
            let trimmed = val.trim();
            if !trimmed.is_empty() {
                return trimmed.to_string();
            }
        }
    }
    String::new()
}

fn parse_locale_prefs(raw: &str) -> LocalePrefs {
    let base = raw
        .trim()
        .split('.')
        .next()
        .unwrap_or("")
        .split('@')
        .next()
        .unwrap_or("");
    let norm = base.replace('-', "_");
    let mut parts = norm.split('_');
    let lang = parts.next().unwrap_or("").to_ascii_lowercase();
    let region = parts.next().unwrap_or("").to_ascii_uppercase();

    if lang.is_empty() || lang == "c" || lang == "posix" {
        return LocalePrefs {
            date_order: DateOrder::YmdDash,
            default_24h: true,
            default_first_day: Weekday::Monday,
        };
    }

    let date_order = match (lang.as_str(), region.as_str()) {
        (_, "US" | "PH" | "AS" | "GU" | "VI" | "UM") => DateOrder::MdySlash,
        (_, "CA" | "JP" | "CN" | "TW" | "HK" | "KR" | "SE" | "LT" | "HU" | "ZA")
        | ("ja" | "zh" | "ko" | "sv" | "lt" | "hu" | "eu", _) => DateOrder::YmdDash,
        (
            "de" | "ru" | "pl" | "cs" | "sk" | "fi" | "nb" | "nn" | "no" | "tr" | "uk" | "be"
            | "bg" | "hr" | "sr" | "sl" | "et" | "lv" | "ro" | "is" | "da",
            _,
        )
        | (_, "DE" | "AT" | "CH" | "RU" | "PL" | "CZ" | "SK" | "FI" | "NO" | "TR" | "UA") => {
            DateOrder::DmyDot
        }
        _ => DateOrder::DmySlash,
    };

    let default_24h = !matches!(
        (lang.as_str(), region.as_str()),
        (_, "US" | "CA" | "AU" | "NZ" | "PH" | "IN")
    );

    let default_first_day = match region.as_str() {
        "US" | "CA" | "JP" | "BR" | "IL" | "MX" | "PH" | "TW" | "KR" => Weekday::Sunday,
        _ => Weekday::Monday,
    };

    LocalePrefs {
        date_order,
        default_24h,
        default_first_day,
    }
}

fn format_time(hour: i8, minute: i8, second: i8, military_time: bool, show_seconds: bool) -> String {
    let h = hour.clamp(0, 23);
    let m = minute.clamp(0, 59);
    let s = second.clamp(0, 59);
    if military_time {
        if show_seconds {
            format!("{h:02}:{m:02}:{s:02}")
        } else {
            format!("{h:02}:{m:02}")
        }
    } else {
        let suffix = if h < 12 { "AM" } else { "PM" };
        let h12 = match h % 12 {
            0 => 12,
            n => n,
        };
        if show_seconds {
            format!("{h12}:{m:02}:{s:02} {suffix}")
        } else {
            format!("{h12}:{m:02} {suffix}")
        }
    }
}

fn format_date(date: Date, order: DateOrder) -> String {
    let y = date.year();
    let m = date.month();
    let d = date.day();
    match order {
        DateOrder::MdySlash => format!("{m:02}/{d:02}/{y:04}"),
        DateOrder::DmyDot => format!("{d:02}.{m:02}.{y:04}"),
        DateOrder::DmySlash => format!("{d:02}/{m:02}/{y:04}"),
        DateOrder::YmdDash => format!("{y:04}-{m:02}-{d:02}"),
    }
}

fn weekday_from_cosmic_index(idx: u8) -> Weekday {
    match idx {
        0 => Weekday::Monday,
        1 => Weekday::Tuesday,
        2 => Weekday::Wednesday,
        3 => Weekday::Thursday,
        4 => Weekday::Friday,
        5 => Weekday::Saturday,
        _ => Weekday::Sunday,
    }
}

fn duration_until_next_minute(now: SystemTime) -> Duration {
    let since_epoch = now.duration_since(UNIX_EPOCH).unwrap_or_default();
    let elapsed_in_minute = Duration::new(since_epoch.as_secs() % 60, since_epoch.subsec_nanos());
    Duration::from_secs(60)
        .saturating_sub(elapsed_in_minute)
        .max(Duration::from_millis(50))
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CosmicTimeConfig {
    pub military_time: Option<bool>,
    pub show_seconds: bool,
    pub first_day_of_week: Option<u8>,
}

impl CosmicTimeConfig {
    fn load() -> Self {
        cosmic_config::Config::new(COSMIC_TIME_CONFIG_ID, 1)
            .ok()
            .and_then(|cfg| Self::get_entry(&cfg).ok())
            .unwrap_or_default()
    }
}

impl CosmicConfigEntry for CosmicTimeConfig {
    const VERSION: u64 = 1;

    fn write_entry(&self, _config: &cosmic_config::Config) -> Result<(), cosmic_config::Error> {
        Ok(())
    }

    fn get_entry(
        config: &cosmic_config::Config,
    ) -> Result<Self, (Vec<cosmic_config::Error>, Self)> {
        Ok(Self {
            military_time: config.get::<bool>("military_time").ok(),
            show_seconds: config.get::<bool>("show_seconds").unwrap_or(false),
            first_day_of_week: config.get::<u8>("first_day_of_week").ok(),
        })
    }

    fn update_keys<T: AsRef<str>>(
        &mut self,
        config: &cosmic_config::Config,
        keys: &[T],
    ) -> (Vec<cosmic_config::Error>, Vec<&'static str>) {
        let mut changed = Vec::new();
        for key in keys {
            match key.as_ref() {
                "military_time" => {
                    self.military_time = config.get::<bool>("military_time").ok();
                    changed.push("military_time");
                }
                "show_seconds" => {
                    self.show_seconds = config.get::<bool>("show_seconds").unwrap_or(false);
                    changed.push("show_seconds");
                }
                "first_day_of_week" => {
                    self.first_day_of_week = config.get::<u8>("first_day_of_week").ok();
                    changed.push("first_day_of_week");
                }
                _ => {}
            }
        }
        (Vec::new(), changed)
    }
}

/// Cached Win7 tray-widget hover overlay (twin vertical glass borders + bottom-up glow).
fn tray_widget_hover_handle(width: u32, height: u32, pressed: bool) -> image::Handle {
    static CACHE: LazyLock<Mutex<HashMap<(u32, u32, bool), image::Handle>>> =
        LazyLock::new(|| Mutex::new(HashMap::new()));
    let key = (width, height, pressed);
    if let Ok(mut map) = CACHE.lock() {
        if let Some(handle) = map.get(&key) {
            return handle.clone();
        }
        if map.len() >= 32 {
            map.clear();
        }
        let handle = image::Handle::from_rgba(
            width,
            height,
            render_tray_widget_hover_rgba(width, height, pressed, 1.0),
        );
        map.insert(key, handle.clone());
        return handle;
    }
    image::Handle::from_rgba(
        width,
        height,
        render_tray_widget_hover_rgba(width, height, pressed, 1.0),
    )
}

#[derive(Debug, Clone)]
pub enum Message {
    Tick,
    TogglePopup,
    PopupClosed(window::Id),
    SelectDate(Date),
    PrevMonth,
    NextMonth,
    OpenDateTimeSettings,
    TimeConfigChanged(CosmicTimeConfig),
    PanelHeightChanged(u32),
    Surface(surface::Action<Message>),
    HoverEnter(window::Id),
    HoverExit(window::Id),
    Pressed(window::Id),
    Released(window::Id),
}

pub struct AeroClock {
    core: cosmic::app::Core,
    now: ZonedDateTime,
    popup: Option<window::Id>,
    calendar_model: CalendarModel,
    time_config: CosmicTimeConfig,
    locale: LocalePrefs,
    panel_height: u32,
    system_accent_rgb: [f32; 3],
    follow_cosmic_accent: bool,
    hovered: bool,
    pressed: bool,
}

impl AeroClock {
    fn military_time(&self) -> bool {
        self.time_config
            .military_time
            .unwrap_or(self.locale.default_24h)
    }

    fn first_day_of_week(&self) -> Weekday {
        self.time_config
            .first_day_of_week
            .map(weekday_from_cosmic_index)
            .unwrap_or(self.locale.default_first_day)
    }

    fn taskbar_time(&self) -> String {
        format_time(
            self.now.hour(),
            self.now.minute(),
            self.now.second(),
            self.military_time(),
            self.time_config.show_seconds,
        )
    }

    fn taskbar_date(&self) -> String {
        format_date(self.now.date(), self.locale.date_order)
    }

    fn flyout_time(&self) -> String {
        format_time(
            self.now.hour(),
            self.now.minute(),
            self.now.second(),
            self.military_time(),
            true,
        )
    }

    fn clock_slot_width(&self, pm: &PanelMetrics) -> f32 {
        let extra_seconds = if self.time_config.show_seconds {
            16.0
        } else {
            0.0
        };
        let extra_12h = if !self.military_time() && pm.clock_single_line {
            12.0
        } else {
            0.0
        };
        pm.clock_w + extra_seconds + extra_12h
    }

    fn close_popup(&mut self) -> app::Task<Message> {
        if let Some(id) = self.popup.take() {
            surface::surface_task(surface::action::destroy_popup(id))
        } else {
            Task::none()
        }
    }

    fn text_line(
        content: String,
        offset_y: f32,
        color: Color,
        font_size: f32,
        line_h: f32,
    ) -> Element<'static, Message> {
        let text = text::text(content)
            .size(font_size)
            .font(segoe_ui())
            .line_height(LineHeight::Absolute(line_h.into()))
            .wrapping(cosmic::iced::core::text::Wrapping::None)
            .class(cosmic::theme::Text::Color(color));
        container(text)
            .padding(Padding::new(0.0).top(offset_y))
            .width(Length::Fill)
            .align_x(Horizontal::Center)
            .into()
    }

    fn centered_line(content: String, font_size: f32, line_h: f32) -> Element<'static, Message> {
        stack(vec![
            Self::text_line(
                content.clone(),
                1.0,
                Color::from_rgba(0.0, 0.0, 0.0, 0.65),
                font_size,
                line_h,
            ),
            Self::text_line(content, 0.0, Color::WHITE, font_size, line_h),
        ])
        .width(Length::Fill)
        .into()
    }

    fn view_flyout(&self) -> Element<'_, Message> {
        let header_time = container(
            text::text(self.flyout_time())
                .size(22.0)
                .font(segoe_ui())
                .class(cosmic::theme::Text::Color(Color::from_rgb8(19, 40, 61))),
        )
        .width(Length::Fill)
        .align_x(Horizontal::Center);

        let divider = container(widget::space::horizontal().width(Length::Fill))
            .width(Length::Fill)
            .height(Length::Fixed(1.0))
            .class(ContainerClass::custom(|_| container::Style {
                background: Some(Background::Color(Color::from_rgb8(214, 229, 245))),
                ..Default::default()
            }));

        let cal = calendar(
            &self.calendar_model,
            Message::SelectDate,
            || Message::PrevMonth,
            || Message::NextMonth,
            self.first_day_of_week(),
        );

        let white_card = container(
            column::with_children(vec![header_time.into(), divider.into(), cal.into()])
                .spacing(4)
                .width(Length::Fill),
        )
        .width(Length::Fill)
        .height(Length::Shrink)
        .padding([8, 2, 6, 2])
        .class(ContainerClass::custom(|_| container::Style {
            background: Some(Background::Color(Color::WHITE)),
            border: Border {
                color: Color::from_rgb8(75, 100, 120),
                width: 1.0,
                radius: Radius::from(4.0),
            },
            ..Default::default()
        }));

        let flyout_accent = self.follow_cosmic_accent.then_some(self.system_accent_rgb);
        let inner_glass = container(white_card)
            .width(Length::Fill)
            .height(Length::Shrink)
            .padding(7)
            .class(ContainerClass::custom(move |_| container::Style {
                background: Some(flyout_glass_background(flyout_accent)),
                border: Border {
                    color: Color::from_rgba(1.0, 1.0, 1.0, 0.58),
                    width: 1.0,
                    radius: Radius::from(6.0),
                },
                ..Default::default()
            }));

        let outer_bevel = container(inner_glass)
            .width(Length::Fixed(POPUP_W as f32))
            .height(Length::Shrink)
            .padding(1)
            .class(ContainerClass::custom(|_| container::Style {
                border: Border {
                    color: Color::from_rgba(0.0, 0.0, 0.0, 0.62),
                    width: 1.0,
                    radius: Radius::from(7.0),
                },
                shadow: Shadow::default(),
                ..Default::default()
            }));

        widget::autosize::autosize(outer_bevel, CLOCK_POPUP_AUTOSIZE_ID.clone())
            .limits(
                Limits::NONE
                    .min_width(POPUP_W as f32)
                    .max_width(POPUP_W as f32)
                    .min_height(1.0)
                    .max_height(520.0),
            )
            .into()
    }
}

fn minute_aligned_subscription() -> Subscription<Message> {
    Subscription::run_with("aero-clock-minute-tick", |_| {
        stream::channel(1, |mut output: mpsc::Sender<Message>| async move {
            loop {
                let wait = duration_until_next_minute(SystemTime::now());
                tokio::time::sleep(wait).await;
                if output.send(Message::Tick).await.is_err() {
                    break;
                }
            }
        })
    })
}

impl cosmic::Application for AeroClock {
    type Executor = cosmic::SingleThreadExecutor;
    type Flags = ();
    type Message = Message;
    const APP_ID: &'static str = "com.aerospace.AeroClock";

    fn core(&self) -> &cosmic::app::Core {
        &self.core
    }

    fn core_mut(&mut self) -> &mut cosmic::app::Core {
        &mut self.core
    }

    fn init(core: cosmic::app::Core, _flags: ()) -> (Self, app::Task<Message>) {
        let now = ZonedDateTime::now();
        let today = now.date();
        let sys_theme = cosmic::theme::system_preference();
        (
            Self {
                core,
                now,
                popup: None,
                calendar_model: CalendarModel::new(today, today),
                time_config: CosmicTimeConfig::load(),
                locale: parse_locale_prefs(&detect_system_locale_raw()),
                panel_height: panel_height_px(),
                system_accent_rgb: system_accent_rgb(sys_theme.cosmic()),
                follow_cosmic_accent: load_follow_cosmic_accent(),
                hovered: false,
                pressed: false,
            },
            cosmic::command::set_theme(win7_light_menu_theme()),
        )
    }

    fn system_theme_update(
        &mut self,
        _keys: &[&'static str],
        new_theme: &cosmic::cosmic_theme::Theme,
    ) -> app::Task<Message> {
        self.system_accent_rgb = system_accent_rgb(new_theme);
        self.follow_cosmic_accent = load_follow_cosmic_accent();
        cosmic::command::set_theme(win7_light_menu_theme())
    }

    fn system_theme_mode_update(
        &mut self,
        _keys: &[&'static str],
        _new_theme: &cosmic::cosmic_theme::ThemeMode,
    ) -> app::Task<Message> {
        let sys = cosmic::theme::system_preference();
        self.system_accent_rgb = system_accent_rgb(sys.cosmic());
        self.follow_cosmic_accent = load_follow_cosmic_accent();
        cosmic::command::set_theme(win7_light_menu_theme())
    }

    fn on_close_requested(&self, id: window::Id) -> Option<Message> {
        Some(Message::PopupClosed(id))
    }

    fn on_escape(&mut self) -> app::Task<Message> {
        if self.popup.is_some() {
            self.close_popup()
        } else {
            Task::none()
        }
    }

    fn style(&self) -> Option<cosmic::iced::theme::Style> {
        Some(cosmic::applet::style())
    }

    fn subscription(&self) -> Subscription<Message> {
        let tick_sub = if self.time_config.show_seconds || self.popup.is_some() {
            cosmic::iced::time::every(Duration::from_secs(1)).map(|_| Message::Tick)
        } else {
            minute_aligned_subscription()
        };
        Subscription::batch([
            tick_sub,
            panel_size_subscription().map(Message::PanelHeightChanged),
            cosmic_config::config_subscription::<_, CosmicTimeConfig>(
                std::any::TypeId::of::<CosmicTimeConfig>(),
                std::borrow::Cow::Borrowed(COSMIC_TIME_CONFIG_ID),
                1,
            )
            .map(|u| Message::TimeConfigChanged(u.config)),
            // Window-level pointer tracking for the Win7 tray hover (the clock applet surface is
            // exactly the clock cell). Same approach as aero-show-desktop's Peek hover.
            cosmic::iced::event::listen_with(|event, _status, id| match event {
                Event::Mouse(mouse::Event::CursorEntered)
                | Event::Mouse(mouse::Event::CursorMoved { .. }) => Some(Message::HoverEnter(id)),
                Event::Mouse(mouse::Event::CursorLeft) => Some(Message::HoverExit(id)),
                Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                    Some(Message::Pressed(id))
                }
                Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => {
                    Some(Message::Released(id))
                }
                Event::Window(window::Event::Unfocused) => Some(Message::HoverExit(id)),
                _ => None,
            }),
        ])
    }

    fn update(&mut self, message: Message) -> app::Task<Message> {
        match message {
            Message::HoverEnter(id) => {
                if self.core.main_window_id() == Some(id) {
                    self.hovered = true;
                }
            }
            Message::HoverExit(id) => {
                if self.core.main_window_id() == Some(id) {
                    self.hovered = false;
                    self.pressed = false;
                }
            }
            Message::Pressed(id) => {
                if self.core.main_window_id() == Some(id) {
                    self.pressed = true;
                }
            }
            Message::Released(id) => {
                if self.core.main_window_id() == Some(id) {
                    self.pressed = false;
                }
            }
            Message::Tick => {
                self.now = ZonedDateTime::now();
            }
            Message::PopupClosed(id) => {
                if self.popup == Some(id) {
                    self.popup = None;
                }
            }
            Message::TogglePopup => {
                if self.popup.is_some() {
                    return self.close_popup();
                }
                self.now = ZonedDateTime::now();
                let today = self.now.date();
                self.calendar_model.set_selected_visible(today);
                return surface::surface_task(surface::action::app_popup(
                    |_| surface::action::LiveSettings {
                        blur: Some(false),
                        ..Default::default()
                    },
                    |app: &mut Self| {
                        let new_id = window::Id::unique();
                        app.popup = Some(new_id);
                        let mut settings = app.core.applet.get_popup_settings(
                            app.core.main_window_id().unwrap(),
                            new_id,
                            None,
                            None,
                            None,
                        );
                        settings.positioner.size_limits = Limits::NONE
                            .min_width(POPUP_W as f32)
                            .max_width(POPUP_W as f32)
                            .min_height(1.0)
                            .max_height(520.0);
                        settings.positioner.offset = (0, TASKBAR_POPUP_GAP_PX);
                        settings.positioner.anchor = Anchor::Top;
                        settings.positioner.gravity = Gravity::Top;
                        let pm = PanelMetrics::for_height(app.panel_height);
                        settings.positioner.anchor_rect = Rectangle {
                            x: 0,
                            y: 0,
                            width: app.clock_slot_width(&pm).round() as i32,
                            height: pm.bar_h.round() as i32,
                        };
                        settings
                    },
                    Some(Box::new(|app: &Self| {
                        Element::from(app.view_flyout()).map(cosmic::Action::App)
                    })),
                ));
            }
            Message::SelectDate(date) => {
                self.calendar_model.set_selected_visible(date);
            }
            Message::PrevMonth => {
                self.calendar_model.show_prev_month();
            }
            Message::NextMonth => {
                self.calendar_model.show_next_month();
            }
            Message::OpenDateTimeSettings => {
                let _ = aero_common::process::spawn_and_reap(
                    std::process::Command::new("cosmic-settings").arg("time"),
                );
                return self.close_popup();
            }
            Message::TimeConfigChanged(cfg) => {
                self.time_config = cfg;
                self.now = ZonedDateTime::now();
            }
            Message::PanelHeightChanged(h) => {
                self.panel_height = h;
            }
            Message::Surface(action) => {
                return surface::surface_task(action);
            }
        }
        Task::none()
    }

    fn view(&self) -> Element<'_, Message> {
        let pm = PanelMetrics::for_height(self.panel_height);
        let slot_w = self.clock_slot_width(&pm);
        let popup_open = self.popup.is_some();

        let content: Element<'_, Message> = if pm.clock_single_line {
            Self::centered_line(self.taskbar_time(), pm.clock_font_size, pm.clock_line_h)
        } else {
            column::with_children(vec![
                Self::centered_line(self.taskbar_time(), pm.clock_font_size, pm.clock_line_h),
                Self::centered_line(self.taskbar_date(), pm.clock_font_size, pm.clock_line_h),
            ])
            .spacing(1)
            .align_x(Horizontal::Center)
            .width(Length::Fill)
            .height(Length::Shrink)
            .into()
        };

        // Win7 tray widget hover: no pill background or box outline; the twin vertical glass
        // borders and bottom-up glow are drawn by the overlay image below.
        let transparent_clock_style = move || -> ButtonStyle {
            ButtonStyle {
                shadow_offset: Vector::new(0.0, 0.0),
                background: None,
                overlay: None,
                border_radius: Radius::from(0.0),
                border_width: 0.0,
                border_color: Color::TRANSPARENT,
                outline_width: 0.0,
                outline_color: Color::TRANSPARENT,
                icon_color: Some(Color::WHITE),
                text_color: Some(Color::WHITE),
            }
        };
        let clock_btn = widget::button::custom(
            container(content)
                .width(Length::Fill)
                .height(Length::Fill)
                .align_x(Horizontal::Center)
                .align_y(Vertical::Center),
        )
        .width(Length::Fixed((slot_w - 4.0).max(56.0)))
        .height(Length::Fixed(pm.clock_pill_h))
        .padding([0, 4])
        .class(ButtonClass::Custom {
            active: Box::new(move |_, _| transparent_clock_style()),
            disabled: Box::new(move |_| transparent_clock_style()),
            hovered: Box::new(move |_, _| transparent_clock_style()),
            pressed: Box::new(move |_, _| transparent_clock_style()),
        })
        .on_press(Message::TogglePopup);

        let lit = self.hovered || self.pressed || popup_open;
        let slot_content: Element<'_, Message> = if lit {
            let active = self.pressed || popup_open;
            let handle = tray_widget_hover_handle(
                slot_w.round().max(1.0) as u32,
                pm.bar_h.round().max(1.0) as u32,
                active,
            );
            let glow = image(handle)
                .width(Length::Fixed(slot_w))
                .height(Length::Fixed(pm.bar_h))
                .filter_method(image::FilterMethod::Nearest);
            let btn = container(clock_btn)
                .width(Length::Fixed(slot_w))
                .height(Length::Fixed(pm.bar_h))
                .align_x(Horizontal::Center)
                .align_y(Vertical::Center);
            stack(vec![glow.into(), btn.into()])
                .width(Length::Fixed(slot_w))
                .height(Length::Fixed(pm.bar_h))
                .into()
        } else {
            container(clock_btn)
                .width(Length::Fixed(slot_w))
                .height(Length::Fixed(pm.bar_h))
                .align_x(Horizontal::Center)
                .align_y(Vertical::Center)
                .into()
        };

        let clock_slot = container(slot_content)
            .width(Length::Fixed(slot_w))
            .height(Length::Fixed(pm.bar_h))
            .align_x(Horizontal::Center)
            .align_y(Vertical::Center);

        let ctx = win7_context_menu(
            clock_slot,
            vec![context_menu_item(
                "Date & Time settings",
                Message::OpenDateTimeSettings,
            )],
            self.core.main_window_id(),
            190,
            Message::Surface,
        );

        self.core.applet.autosize_window(ctx).into()
    }

    fn view_window(&self, _id: window::Id) -> Element<'_, Message> {
        self.view_flyout()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn locale_date_order_and_defaults_cover_major_locales() {
        let us = parse_locale_prefs("en_US.UTF-8");
        assert_eq!(us.date_order, DateOrder::MdySlash);
        assert!(!us.default_24h);
        assert_eq!(us.default_first_day, Weekday::Sunday);

        let de = parse_locale_prefs("de_DE.UTF-8@euro");
        assert_eq!(de.date_order, DateOrder::DmyDot);
        assert!(de.default_24h);
        assert_eq!(de.default_first_day, Weekday::Monday);

        let gb = parse_locale_prefs("en_GB.UTF-8");
        assert_eq!(gb.date_order, DateOrder::DmySlash);
        assert!(gb.default_24h);
        assert_eq!(gb.default_first_day, Weekday::Monday);

        for iso in ["C", "POSIX", "", "ja_JP.UTF-8", "zh_CN.UTF-8", "sv_SE.UTF-8"] {
            assert_eq!(parse_locale_prefs(iso).date_order, DateOrder::YmdDash);
        }
    }

    #[test]
    fn date_and_time_formatting_respects_locale_and_cosmic_flags() {
        let date = Date::new(2026, 12, 23).unwrap();
        assert_eq!(format_date(date, DateOrder::MdySlash), "12/23/2026");
        assert_eq!(format_date(date, DateOrder::DmyDot), "23.12.2026");
        assert_eq!(format_date(date, DateOrder::DmySlash), "23/12/2026");
        assert_eq!(format_date(date, DateOrder::YmdDash), "2026-12-23");

        assert_eq!(format_time(0, 5, 9, true, false), "00:05");
        assert_eq!(format_time(0, 5, 9, true, true), "00:05:09");
        assert_eq!(format_time(0, 5, 9, false, false), "12:05 AM");
        assert_eq!(format_time(12, 0, 30, false, false), "12:00 PM");
        assert_eq!(format_time(15, 4, 7, false, true), "3:04:07 PM");
    }

    #[test]
    fn cosmic_first_day_of_week_indices_match_upstream() {
        assert_eq!(weekday_from_cosmic_index(0), Weekday::Monday);
        assert_eq!(weekday_from_cosmic_index(5), Weekday::Saturday);
        assert_eq!(weekday_from_cosmic_index(6), Weekday::Sunday);
        assert_eq!(weekday_from_cosmic_index(99), Weekday::Sunday);
    }

    #[test]
    fn minute_alignment_waits_for_exact_next_minute_boundary() {
        let t = UNIX_EPOCH + Duration::new(125, 250_000_000); // :05.250
        assert_eq!(duration_until_next_minute(t), Duration::new(54, 750_000_000));

        let exact = UNIX_EPOCH + Duration::new(180, 0); // :00.000
        assert_eq!(duration_until_next_minute(exact), Duration::from_secs(60));
    }
}

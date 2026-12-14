use crate::schedule::{self, Schedule};
use crate::system;
use crate::theme;
use chrono::{DateTime, Duration as ChronoDuration, Local, Timelike};
use eframe::egui::epaint::RectShape;
use eframe::egui::style::WidgetVisuals;
use eframe::egui::text::{LayoutJob, TextFormat};
use eframe::egui::viewport::SystemTheme;
use eframe::egui::{
    self, Align2, Button, Color32, CornerRadius, DragValue, FontId, Frame, Layout, Margin, Mesh,
    Painter, Pos2, Rect, Response, RichText, Sense, Shape, Stroke, StrokeKind, TextStyle, Ui,
    UiBuilder, Vec2, ViewportCommand,
};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc};
use std::thread;
use std::time::Duration as StdDuration;

const W: f32 = theme::WINDOW_W;
const CX: f32 = W / 2.0;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    Timer,
    Clock,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum NoticeKind {
    Info,
    Error,
}

struct Notice {
    kind: NoticeKind,
    text: String,
}

impl Notice {
    fn info(text: impl Into<String>) -> Self {
        Self {
            kind: NoticeKind::Info,
            text: text.into(),
        }
    }

    fn error(text: impl Into<String>) -> Self {
        Self {
            kind: NoticeKind::Error,
            text: text.into(),
        }
    }

    fn color(&self) -> Color32 {
        match self.kind {
            NoticeKind::Info => theme::TEXT_SOFT,
            NoticeKind::Error => theme::CORAL,
        }
    }
}

/// Runs the countdown on a worker thread, so minimizing the window cannot delay it.
struct ActiveTimer {
    schedule: Schedule,
    cancel: Arc<AtomicBool>,
    outcome: mpsc::Receiver<Result<(), system::CommandError>>,
    finished: bool,
}

impl ActiveTimer {
    fn spawn(schedule: Schedule) -> Self {
        Self::spawn_with(schedule, system::shutdown_now)
    }

    fn spawn_with<F>(schedule: Schedule, fire: F) -> Self
    where
        F: FnOnce() -> Result<(), system::CommandError> + Send + 'static,
    {
        let cancel = Arc::new(AtomicBool::new(false));
        let (sender, outcome) = mpsc::channel();
        let worker_cancel = Arc::clone(&cancel);

        thread::spawn(move || loop {
            if worker_cancel.load(Ordering::Relaxed) {
                return;
            }
            let remaining_ms = schedule.target_ms - Local::now().timestamp_millis();
            if remaining_ms <= 0 {
                let _ = sender.send(fire());
                return;
            }
            thread::sleep(StdDuration::from_millis((remaining_ms as u64).min(50)));
        });

        Self {
            schedule,
            cancel,
            outcome,
            finished: false,
        }
    }

    fn stop(&self) {
        self.cancel.store(true, Ordering::Relaxed);
    }
}

pub struct OtboyApp {
    mode: Mode,
    hours: u32,
    minutes: u32,
    seconds: u32,
    clock_hour: u32,
    clock_minute: u32,
    active: Option<ActiveTimer>,
    notice: Option<Notice>,
    theme_sent: bool,
}

impl OtboyApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        theme::install(&cc.egui_ctx);
        let default_clock = Local::now() + ChronoDuration::hours(1);
        Self {
            mode: Mode::Timer,
            hours: 0,
            minutes: 30,
            seconds: 0,
            clock_hour: default_clock.hour(),
            clock_minute: default_clock.minute(),
            active: None,
            notice: None,
            theme_sent: false,
        }
    }

    fn poll_timer(&mut self) {
        let Some(active) = &self.active else {
            return;
        };
        if active.finished {
            return;
        }

        match active.outcome.try_recv() {
            Ok(Ok(())) => {
                if let Some(active) = &mut self.active {
                    active.finished = true;
                }
            }
            Ok(Err(error)) => {
                self.active = None;
                self.notice = Some(Notice::error(format!(
                    "Не удалось выключить компьютер: {error}."
                )));
            }
            Err(mpsc::TryRecvError::Empty) => {}
            Err(mpsc::TryRecvError::Disconnected) => {
                self.active = None;
                self.notice = Some(Notice::error("Поток таймера неожиданно завершился."));
            }
        }
    }

    fn start(&mut self) {
        let now = Local::now();
        let schedule = match self.mode {
            Mode::Timer => schedule::timer_schedule(now, self.hours, self.minutes, self.seconds),
            Mode::Clock => schedule::clock_schedule(now, self.clock_hour, self.clock_minute),
        };
        let Some(schedule) = schedule else {
            self.notice = Some(Notice::error("Укажите время больше нуля."));
            return;
        };
        self.active = Some(ActiveTimer::spawn(schedule));
        self.notice = None;
    }

    fn cancel(&mut self) {
        if let Some(active) = self.active.take() {
            active.stop();
            self.notice = Some(Notice::info("Выключение отменено."));
        }
    }

    fn paint_backdrop(&self, ui: &Ui, rect: Rect, now: DateTime<Local>) {
        let painter = ui.painter();

        let mut mesh = Mesh::default();
        mesh.colored_vertex(rect.left_top(), theme::BG_TOP);
        mesh.colored_vertex(rect.right_top(), theme::BG_TOP);
        mesh.colored_vertex(rect.left_bottom(), theme::BG_BOTTOM);
        mesh.colored_vertex(rect.right_bottom(), theme::BG_BOTTOM);
        mesh.add_triangle(0, 1, 2);
        mesh.add_triangle(1, 3, 2);
        painter.add(Shape::mesh(mesh));

        // One soft lamp glow: steady while setting up, fading as the timer runs out.
        let (center, radius, strength) = if let Some(active) = &self.active {
            let fraction = active.schedule.fraction_remaining(now.timestamp_millis());
            (
                Pos2::new(CX, 226.0),
                130.0 + 130.0 * fraction,
                0.25 + 0.75 * fraction,
            )
        } else {
            (Pos2::new(CX, 224.0), 220.0, 0.5)
        };
        let center_alpha = (34.0 * strength).round().clamp(0.0, 255.0) as u8;
        paint_radial_glow(
            painter,
            center,
            radius,
            Color32::from_rgba_unmultiplied(
                theme::ACCENT.r(),
                theme::ACCENT.g(),
                theme::ACCENT.b(),
                center_alpha,
            ),
            Color32::from_rgba_unmultiplied(theme::ACCENT.r(), theme::ACCENT.g(), theme::ACCENT.b(), 0),
        );
    }

    fn paint_header(&self, ui: &Ui, now: DateTime<Local>) {
        let painter = ui.painter();
        painter.text(
            Pos2::new(28.0, 21.0),
            Align2::LEFT_TOP,
            "Отбой",
            theme::font_semibold(26.0),
            theme::TEXT,
        );
        painter.text(
            Pos2::new(29.0, 56.0),
            Align2::LEFT_TOP,
            "Выключение компьютера по таймеру",
            theme::font_sans(12.5),
            theme::MUTED,
        );
        let clock_color = if self.active.is_some() {
            theme::ACCENT
        } else {
            theme::TEXT_SOFT
        };
        painter.text(
            Pos2::new(412.0, 25.0),
            Align2::RIGHT_TOP,
            schedule::format_clock(&now),
            theme::font_mono(15.0),
            clock_color,
        );
    }

    fn show_running(&mut self, ui: &mut Ui, now: DateTime<Local>) {
        let Some(active) = &self.active else {
            return;
        };
        let schedule = active.schedule;
        let finished = active.finished;
        let now_ms = now.timestamp_millis();
        let remaining_secs = schedule.remaining_secs(now_ms);
        let fraction = schedule.fraction_remaining(now_ms);
        let closing = finished || remaining_secs == 0;
        let painter = ui.painter().clone();

        painter.text(
            Pos2::new(CX, 162.0),
            Align2::CENTER_CENTER,
            "До выключения",
            theme::font_sans(13.0),
            theme::MUTED,
        );

        paint_countdown(
            &painter,
            Pos2::new(CX, 228.0),
            &schedule::format_hms(remaining_secs),
            58.0,
        );

        let bar = Rect::from_min_size(Pos2::new(CX - 110.0, 288.0), Vec2::new(220.0, 4.0));
        painter.rect_filled(
            bar,
            CornerRadius::same(2),
            Color32::from_rgb(0x34, 0x2B, 0x44),
        );
        if fraction > 0.0 {
            let filled = Rect::from_min_size(
                bar.min,
                Vec2::new((bar.width() * fraction).max(4.0), bar.height()),
            );
            painter.rect_filled(filled, CornerRadius::same(2), theme::ACCENT);
        }

        let target_line = if closing {
            "Выключение…".to_owned()
        } else {
            match schedule.target_local() {
                Some(target) => {
                    format!("Выключение {}", schedule::describe_target(target, now))
                }
                None => "Выключение запланировано".to_owned(),
            }
        };
        painter.text(
            Pos2::new(CX, 320.0),
            Align2::CENTER_CENTER,
            target_line,
            theme::font_sans(15.0),
            theme::ACCENT,
        );

        let cancel_rect = rect(28.0, 398.0, 384.0, 52.0);
        if closing {
            paint_button(
                ui,
                cancel_rect,
                "Выключение…",
                theme::font_semibold(15.5),
                16,
                primary_palette(false),
                false,
            );
        } else if paint_button(
            ui,
            cancel_rect,
            "Отменить выключение",
            theme::font_semibold(15.5),
            16,
            cancel_palette(),
            true,
        )
        .clicked()
        {
            self.cancel();
        }

        paint_footer(&painter);
    }

    fn show_setup(&mut self, ui: &mut Ui, now: DateTime<Local>) {
        // Mode switch
        let toggle = rect(28.0, 104.0, 384.0, 44.0);
        ui.painter()
            .rect_filled(toggle, CornerRadius::same(14), theme::SURFACE);
        let timer_tab = rect(32.0, 108.0, 186.0, 36.0);
        let clock_tab = rect(222.0, 108.0, 186.0, 36.0);

        if paint_button(
            ui,
            timer_tab,
            "Таймер",
            theme::font_semibold(13.5),
            11,
            tab_palette(self.mode == Mode::Timer),
            true,
        )
        .clicked()
            && self.mode != Mode::Timer
        {
            self.mode = Mode::Timer;
            self.notice = None;
        }
        if paint_button(
            ui,
            clock_tab,
            "Ко времени",
            theme::font_semibold(13.5),
            11,
            tab_palette(self.mode == Mode::Clock),
            true,
        )
        .clicked()
            && self.mode != Mode::Clock
        {
            self.mode = Mode::Clock;
            self.notice = None;
        }

        let mut changed = false;
        match self.mode {
            Mode::Timer => {
                let boxes = [
                    rect(44.0, 178.0, 104.0, 76.0),
                    rect(168.0, 178.0, 104.0, 76.0),
                    rect(292.0, 178.0, 104.0, 76.0),
                ];
                changed |= number_field(ui, boxes[0], &mut self.hours, schedule::MAX_HOURS, 38.0);
                changed |= number_field(ui, boxes[1], &mut self.minutes, 59, 38.0);
                changed |= number_field(ui, boxes[2], &mut self.seconds, 59, 38.0);

                let painter = ui.painter();
                for x in [158.0, 282.0] {
                    painter.text(
                        Pos2::new(x, 216.0),
                        Align2::CENTER_CENTER,
                        ":",
                        theme::font_mono(28.0),
                        theme::FAINT,
                    );
                }
                for (x, label) in [(96.0, "часы"), (220.0, "минуты"), (344.0, "секунды")] {
                    painter.text(
                        Pos2::new(x, 264.0),
                        Align2::CENTER_TOP,
                        label,
                        theme::font_sans(12.0),
                        theme::MUTED,
                    );
                }
            }
            Mode::Clock => {
                let boxes = [
                    rect(70.0, 178.0, 136.0, 76.0),
                    rect(234.0, 178.0, 136.0, 76.0),
                ];
                changed |= number_field(ui, boxes[0], &mut self.clock_hour, 23, 42.0);
                changed |= number_field(ui, boxes[1], &mut self.clock_minute, 59, 42.0);

                let painter = ui.painter();
                painter.text(
                    Pos2::new(CX, 216.0),
                    Align2::CENTER_CENTER,
                    ":",
                    theme::font_mono(30.0),
                    theme::FAINT,
                );
                for (x, label) in [(138.0, "часы"), (302.0, "минуты")] {
                    painter.text(
                        Pos2::new(x, 264.0),
                        Align2::CENTER_TOP,
                        label,
                        theme::font_sans(12.0),
                        theme::MUTED,
                    );
                }
            }
        }

        if self.mode == Mode::Timer {
            const PRESETS: [(&str, f32, u32, u32, u32); 4] = [
                ("15 мин", 78.0, 0, 15, 0),
                ("30 мин", 78.0, 0, 30, 0),
                ("1 ч", 62.0, 1, 0, 0),
                ("2 ч", 62.0, 2, 0, 0),
            ];
            let mut x = 68.0;
            for (label, width, h, m, s) in PRESETS {
                let selected = self.hours == h && self.minutes == m && self.seconds == s;
                let chip = rect(x, 298.0, width, 32.0);
                if paint_button(
                    ui,
                    chip,
                    label,
                    theme::font_sans(12.5),
                    16,
                    chip_palette(selected),
                    true,
                )
                .clicked()
                {
                    self.hours = h;
                    self.minutes = m;
                    self.seconds = s;
                    changed = true;
                }
                x += width + 8.0;
            }
        }

        if changed {
            self.notice = None;
        }

        let hint = if let Some(notice) = &self.notice {
            (notice.text.clone(), notice.color())
        } else if self.mode == Mode::Timer {
            (
                "Потяните число или нажмите, чтобы изменить".to_owned(),
                theme::MUTED,
            )
        } else {
            (
                "Если время уже прошло, выключение будет завтра".to_owned(),
                theme::MUTED,
            )
        };
        paint_wrapped_centered(
            ui.painter(),
            Pos2::new(CX, 354.0),
            &hint.0,
            theme::font_sans(12.0),
            hint.1,
            360.0,
        );

        let (label, enabled) = match self.mode {
            Mode::Timer => match schedule::timer_total_ms(self.hours, self.minutes, self.seconds) {
                Some(ms) => (
                    format!(
                        "Выключить через {}",
                        schedule::format_duration((ms / 1000) as u64)
                    ),
                    true,
                ),
                None => ("Укажите время".to_owned(), false),
            },
            Mode::Clock => {
                match schedule::clock_schedule(now, self.clock_hour, self.clock_minute)
                    .and_then(|s| s.target_local())
                {
                    Some(target) => (
                        format!("Выключить {}", schedule::describe_target(target, now)),
                        true,
                    ),
                    None => ("Укажите время".to_owned(), false),
                }
            }
        };

        let primary_rect = rect(28.0, 398.0, 384.0, 56.0);
        if paint_button(
            ui,
            primary_rect,
            &label,
            theme::font_semibold(16.0),
            16,
            primary_palette(enabled),
            enabled,
        )
        .clicked()
        {
            self.start();
        }

        paint_footer(ui.painter());
    }
}

impl eframe::App for OtboyApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if !self.theme_sent {
            ctx.send_viewport_cmd(ViewportCommand::SetTheme(SystemTheme::Dark));
            self.theme_sent = true;
        }

        self.poll_timer();
        let now = Local::now();
        egui::CentralPanel::default()
            .frame(
                Frame::default()
                    .fill(theme::BG_BOTTOM)
                    .inner_margin(Margin::ZERO),
            )
            .show(ctx, |ui| {
                let rect = ui.max_rect();
                self.paint_backdrop(ui, rect, now);
                self.paint_header(ui, now);
                if self.active.is_some() {
                    self.show_running(ui, now);
                } else {
                    self.show_setup(ui, now);
                }
            });

        let repaint_ms = if self.active.is_some() { 100 } else { 1000 };
        ctx.request_repaint_after(StdDuration::from_millis(repaint_ms));
    }
}

#[derive(Clone, Copy)]
struct ButtonPalette {
    fill: Color32,
    fill_hover: Color32,
    fill_active: Color32,
    stroke: Stroke,
    stroke_hover: Stroke,
    text: Color32,
    text_hover: Color32,
    text_active: Color32,
}

fn tab_palette(selected: bool) -> ButtonPalette {
    if selected {
        ButtonPalette {
            fill: theme::TAB_SELECTED,
            fill_hover: theme::TAB_SELECTED_HOVER,
            fill_active: theme::TAB_SELECTED_HOVER,
            stroke: Stroke::NONE,
            stroke_hover: Stroke::new(1.0_f32, theme::BORDER_HOVER),
            text: theme::TEXT,
            text_hover: theme::TEXT,
            text_active: theme::TEXT,
        }
    } else {
        ButtonPalette {
            fill: Color32::TRANSPARENT,
            fill_hover: theme::SURFACE_HOVER,
            fill_active: theme::TAB_SELECTED,
            stroke: Stroke::NONE,
            stroke_hover: Stroke::NONE,
            text: theme::MUTED,
            text_hover: theme::TEXT_SOFT,
            text_active: theme::TEXT,
        }
    }
}

fn chip_palette(selected: bool) -> ButtonPalette {
    if selected {
        ButtonPalette {
            fill: theme::ACCENT_TINT,
            fill_hover: Color32::from_rgb(0x3A, 0x30, 0x48),
            fill_active: Color32::from_rgb(0x44, 0x38, 0x56),
            stroke: Stroke::new(1.0_f32, theme::ACCENT),
            stroke_hover: Stroke::new(1.0_f32, theme::ACCENT),
            text: theme::ACCENT,
            text_hover: theme::ACCENT_HOVER,
            text_active: theme::ACCENT,
        }
    } else {
        ButtonPalette {
            fill: theme::SURFACE,
            fill_hover: theme::SURFACE_HOVER,
            fill_active: theme::SURFACE_ACTIVE,
            stroke: Stroke::new(1.0_f32, theme::BORDER),
            stroke_hover: Stroke::new(1.0_f32, theme::BORDER_HOVER),
            text: theme::TEXT_SOFT,
            text_hover: theme::TEXT,
            text_active: theme::TEXT,
        }
    }
}

fn primary_palette(enabled: bool) -> ButtonPalette {
    if enabled {
        ButtonPalette {
            fill: theme::ACCENT,
            fill_hover: theme::ACCENT_HOVER,
            fill_active: theme::ACCENT_PRESSED,
            stroke: Stroke::NONE,
            stroke_hover: Stroke::NONE,
            text: theme::ON_ACCENT,
            text_hover: theme::ON_ACCENT,
            text_active: theme::ON_ACCENT,
        }
    } else {
        ButtonPalette {
            fill: theme::SURFACE,
            fill_hover: theme::SURFACE,
            fill_active: theme::SURFACE,
            stroke: Stroke::new(1.0_f32, theme::BORDER),
            stroke_hover: Stroke::new(1.0_f32, theme::BORDER),
            text: theme::FAINT,
            text_hover: theme::FAINT,
            text_active: theme::FAINT,
        }
    }
}

fn cancel_palette() -> ButtonPalette {
    ButtonPalette {
        fill: theme::SURFACE,
        fill_hover: theme::SURFACE_HOVER,
        fill_active: theme::SURFACE_ACTIVE,
        stroke: Stroke::new(1.0_f32, theme::BORDER),
        stroke_hover: Stroke::new(1.0_f32, theme::BORDER_HOVER),
        text: theme::CORAL,
        text_hover: theme::CORAL_HOVER,
        text_active: theme::CORAL_HOVER,
    }
}

fn paint_button(
    ui: &mut Ui,
    rect: Rect,
    label: &str,
    font: FontId,
    radius: u8,
    palette: ButtonPalette,
    enabled: bool,
) -> Response {
    ui.scope_builder(
        UiBuilder::new()
            .max_rect(rect)
            .layout(Layout::centered_and_justified(egui::Direction::TopDown)),
        |ui| {
            ui.spacing_mut().button_padding = Vec2::new(8.0, 4.0);
            let widgets = &mut ui.style_mut().visuals.widgets;
            let visual = |fill: Color32, stroke: Stroke, text: Color32| WidgetVisuals {
                bg_fill: fill,
                weak_bg_fill: fill,
                bg_stroke: stroke,
                corner_radius: CornerRadius::same(radius),
                fg_stroke: Stroke::new(1.0_f32, text),
                expansion: 0.0,
            };
            if enabled {
                widgets.inactive = visual(palette.fill, palette.stroke, palette.text);
                widgets.hovered =
                    visual(palette.fill_hover, palette.stroke_hover, palette.text_hover);
                widgets.active =
                    visual(palette.fill_active, palette.stroke_hover, palette.text_active);
                widgets.open = widgets.active;
            } else {
                let disabled = visual(palette.fill, palette.stroke, palette.text);
                widgets.noninteractive = disabled;
                widgets.inactive = disabled;
                widgets.hovered = disabled;
                widgets.active = disabled;
                widgets.open = disabled;
            }

            let button = Button::new(RichText::new(label).font(font))
                .frame(true)
                .corner_radius(CornerRadius::same(radius))
                .min_size(rect.size())
                .sense(if enabled {
                    Sense::click()
                } else {
                    Sense::hover()
                });
            ui.add(button)
        },
    )
    .inner
}

fn number_field(ui: &mut Ui, rect: Rect, value: &mut u32, max: u32, font_size: f32) -> bool {
    let outer_painter = ui.painter().clone();
    let bg_idx = outer_painter.add(Shape::Noop);
    let mut changed = false;
    let mut focused = false;
    let mut hovered = false;

    ui.scope_builder(
        UiBuilder::new()
            .max_rect(rect.shrink(2.0))
            .layout(Layout::centered_and_justified(egui::Direction::TopDown)),
        |ui| {
            let style = ui.style_mut();
            style.spacing.button_padding = Vec2::ZERO;
            style.spacing.interact_size = rect.size();
            style.explanation_tooltips = false;
            style.drag_value_text_style = TextStyle::Monospace;
            style
                .text_styles
                .insert(TextStyle::Monospace, theme::font_mono(font_size));
            style.visuals.extreme_bg_color = Color32::TRANSPARENT;

            let widgets = &mut style.visuals.widgets;
            for widget in [
                &mut widgets.inactive,
                &mut widgets.hovered,
                &mut widgets.active,
            ] {
                widget.bg_fill = Color32::TRANSPARENT;
                widget.weak_bg_fill = Color32::TRANSPARENT;
                widget.bg_stroke = Stroke::NONE;
                widget.fg_stroke = Stroke::new(1.0_f32, theme::TEXT);
                widget.expansion = 0.0;
                widget.corner_radius = CornerRadius::same(0);
            }

            let response = ui.add(
                DragValue::new(value)
                    .range(0..=max)
                    .speed(0.2)
                    .custom_formatter(|n, _| format!("{:02}", n as u32)),
            );
            changed = response.changed();
            focused = response.has_focus() || response.dragged();
            hovered = response.hovered();
            response.on_hover_text("Потяните или нажмите, чтобы изменить");
        },
    );

    let hovered = hovered || ui.rect_contains_pointer(rect);
    let (fill, stroke) = if focused {
        (theme::SURFACE_ACTIVE, Stroke::new(1.0_f32, theme::ACCENT))
    } else if hovered {
        (
            theme::SURFACE_HOVER,
            Stroke::new(1.0_f32, theme::BORDER_HOVER),
        )
    } else {
        (theme::SURFACE, Stroke::new(1.0_f32, theme::BORDER))
    };
    outer_painter.set(
        bg_idx,
        Shape::Rect(RectShape::new(
            rect,
            CornerRadius::same(18),
            fill,
            stroke,
            StrokeKind::Inside,
        )),
    );

    changed
}

fn paint_radial_glow(
    painter: &Painter,
    center: Pos2,
    radius: f32,
    inner: Color32,
    outer: Color32,
) {
    const SEGMENTS: usize = 48;
    let mut mesh = Mesh::default();
    mesh.colored_vertex(center, inner);
    for i in 0..SEGMENTS {
        let angle = std::f32::consts::TAU * i as f32 / SEGMENTS as f32;
        mesh.colored_vertex(
            center + Vec2::new(angle.cos(), angle.sin()) * radius,
            outer,
        );
    }
    for i in 0..SEGMENTS {
        let a = 1 + i as u32;
        let b = 1 + ((i + 1) % SEGMENTS) as u32;
        mesh.add_triangle(0, a, b);
    }
    painter.add(Shape::mesh(mesh));
}

fn paint_countdown(painter: &Painter, center: Pos2, text: &str, size: f32) {
    let mut job = LayoutJob::default();
    for ch in text.chars() {
        let color = if ch == ':' {
            theme::ACCENT
        } else {
            theme::TEXT
        };
        job.append(
            &ch.to_string(),
            0.0,
            TextFormat {
                font_id: theme::font_mono(size),
                color,
                ..Default::default()
            },
        );
    }
    let galley = painter.layout_job(job);
    let pos = Pos2::new(
        center.x - galley.size().x / 2.0,
        center.y - galley.size().y / 2.0,
    );
    painter.galley(pos, galley, theme::TEXT);
}

fn paint_wrapped_centered(
    painter: &Painter,
    center: Pos2,
    text: &str,
    font: FontId,
    color: Color32,
    max_width: f32,
) {
    let galley = painter.layout(text.to_owned(), font, color, max_width);
    let pos = Pos2::new(
        center.x - galley.size().x / 2.0,
        center.y - galley.size().y / 2.0,
    );
    painter.galley(pos, galley, color);
}

fn paint_footer(painter: &Painter) {
    let lines = [
        (
            "Окно можно свернуть — таймер продолжит работу.",
            theme::MUTED,
        ),
        ("Если закрыть окно, таймер отменится.", theme::MUTED),
        ("Несохранённые данные могут быть потеряны.", theme::FAINT),
    ];
    for (i, (text, color)) in lines.into_iter().enumerate() {
        painter.text(
            Pos2::new(CX, 464.0 + i as f32 * 17.0),
            Align2::CENTER_TOP,
            text,
            theme::font_sans(11.5),
            color,
        );
    }
}

fn rect(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::from_min_size(Pos2::new(x, y), Vec2::new(w, h))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc::RecvTimeoutError;

    #[test]
    fn active_timer_fires_once_when_target_is_reached() {
        let fired = Arc::new(AtomicBool::new(false));
        let worker_fired = Arc::clone(&fired);
        let schedule = Schedule {
            target_ms: Local::now().timestamp_millis() + 60,
            total_ms: 60,
        };

        let timer = ActiveTimer::spawn_with(schedule, move || {
            worker_fired.store(true, Ordering::SeqCst);
            Ok(())
        });

        let outcome = timer
            .outcome
            .recv_timeout(StdDuration::from_secs(2))
            .expect("worker must report within the timeout");
        assert!(outcome.is_ok());
        assert!(fired.load(Ordering::SeqCst));
    }

    #[test]
    fn canceled_timer_exits_without_firing() {
        let fired = Arc::new(AtomicBool::new(false));
        let worker_fired = Arc::clone(&fired);
        let schedule = Schedule {
            target_ms: Local::now().timestamp_millis() + 200,
            total_ms: 200,
        };

        let timer = ActiveTimer::spawn_with(schedule, move || {
            worker_fired.store(true, Ordering::SeqCst);
            Ok(())
        });
        timer.stop();

        let outcome = timer.outcome.recv_timeout(StdDuration::from_millis(500));
        assert!(matches!(outcome, Err(RecvTimeoutError::Disconnected)));
        assert!(!fired.load(Ordering::SeqCst));
    }
}

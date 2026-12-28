//! The toolbar and tab strip, drawn with egui, with the page underneath.

use std::sync::Arc;

use egui::text::{CCursor, CCursorRange};
use egui::text_edit::TextEditState;
use egui::{Align, Button, Id, Key, Layout, PaintCallback, Panel, TextEdit};
use egui_glow::{CallbackFn, EguiGlow};
use euclid::{Point2D, Rect, Size2D};
use servo::{LoadStatus, RenderingContext, WebView};
use winit::dpi::PhysicalSize;
use winit::event::WindowEvent;
use winit::event_loop::ActiveEventLoop;

use crate::address;
use crate::browser::{Browser, Command, tab_title};

/// Longest tab title shown, in characters.
const MAX_TAB_TITLE: usize = 24;

pub struct Ui {
    egui: EguiGlow,
    address: String,
    focus_address: bool,
    /// Distance in physical pixels from the top of the window to the page.
    page_top: f64,
}

impl Ui {
    pub fn new(event_loop: &ActiveEventLoop, browser: &Browser) -> Self {
        let egui = EguiGlow::new(
            event_loop,
            browser.window_context.glow_gl_api(),
            None,
            None,
            false,
        );
        egui.egui_ctx.options_mut(|options| {
            // Ctrl+Plus and Ctrl+Minus should not resize the toolbar.
            options.zoom_with_keyboard = false;
        });
        // A blinking cursor would redraw the window constantly.
        egui.egui_ctx
            .all_styles_mut(|style| style.visuals.text_cursor.blink = false);
        Self {
            egui,
            address: String::new(),
            focus_address: false,
            page_top: 0.0,
        }
    }

    pub fn page_top(&self) -> f64 {
        self.page_top
    }

    pub fn address_focused(&self) -> bool {
        let focused = self.egui.egui_ctx.memory(|memory| memory.focused());
        self.focus_address || focused == Some(address_id())
    }

    pub fn focus_address(&mut self) {
        self.focus_address = true;
    }

    /// Moves the keyboard from the toolbar to the page.
    pub fn release_focus(&mut self) {
        self.focus_address = false;
        self.egui.egui_ctx.memory_mut(|memory| {
            if let Some(focused) = memory.focused() {
                memory.surrender_focus(focused);
            }
        });
    }

    /// Passes a window event to the toolbar.
    pub fn on_window_event(&mut self, browser: &Browser, event: &WindowEvent) {
        if self.egui.on_window_event(&browser.window, event).repaint {
            browser.window.request_redraw();
        }
    }

    /// Draws one frame and returns what the user clicked.
    pub fn draw(&mut self, browser: &Browser) -> Vec<Command> {
        let mut commands = Vec::new();
        if let Err(error) = browser.window_context.make_current() {
            eprintln!("Could not draw the window: {error:?}");
            return commands;
        }

        let editing = self.address_focused();
        let Self {
            egui,
            address,
            focus_address,
            page_top,
        } = self;
        if !editing {
            *address = browser
                .active_tab()
                .and_then(|tab| tab.url())
                .map(|url| url.to_string())
                .unwrap_or_default();
        }

        egui.run(&browser.window, |ui| {
            let frame = egui::Frame::default()
                .fill(ui.visuals().window_fill)
                .inner_margin(4.0);
            Panel::top("tabs")
                .frame(frame)
                .show_inside(ui, |ui| draw_tabs(ui, browser, &mut commands));
            Panel::top("toolbar").frame(frame).show_inside(ui, |ui| {
                draw_toolbar(ui, browser, address, focus_address, &mut commands)
            });
            *page_top = draw_page(ui, browser);
        });

        browser.window_context.prepare_for_rendering();
        egui.paint(&browser.window);
        browser.window_context.present();

        if egui.egui_ctx.has_requested_repaint() {
            browser.window.request_redraw();
        }
        commands
    }

    /// Frees graphics memory. Call once, before the window goes away.
    pub fn destroy(&mut self, browser: &Browser) {
        if browser.window_context.make_current().is_ok() {
            self.egui.destroy();
        }
    }
}

fn address_id() -> Id {
    Id::new("address")
}

fn draw_tabs(ui: &mut egui::Ui, browser: &Browser, commands: &mut Vec<Command>) {
    let active = browser.active_index();
    egui::ScrollArea::horizontal().show(ui, |ui| {
        ui.horizontal(|ui| {
            for (index, tab) in browser.tabs().iter().enumerate() {
                let title = tab_title(tab);
                let button = Button::selectable(index == active, shorten(&title));
                let response = ui.add(button).on_hover_text(title);
                if response.middle_clicked() {
                    commands.push(Command::CloseTab(index));
                } else if response.clicked() {
                    commands.push(Command::SelectTab(index));
                }
                let close = ui.add(Button::new("x").frame(false));
                if close.on_hover_text("Close tab").clicked() {
                    commands.push(Command::CloseTab(index));
                }
                ui.separator();
            }
            if ui.button("+").on_hover_text("New tab (Ctrl+T)").clicked() {
                commands.push(Command::NewTab);
            }
        });
    });
}

fn draw_toolbar(
    ui: &mut egui::Ui,
    browser: &Browser,
    address: &mut String,
    focus_address: &mut bool,
    commands: &mut Vec<Command>,
) {
    let tab = browser.active_tab();
    let can_go_back = tab.as_ref().is_some_and(WebView::can_go_back);
    let can_go_forward = tab.as_ref().is_some_and(WebView::can_go_forward);
    let loading = tab.as_ref().is_some_and(|tab| {
        matches!(
            tab.load_status(),
            LoadStatus::Started | LoadStatus::HeadParsed
        )
    });

    ui.horizontal(|ui| {
        let back = ui.add_enabled(can_go_back, Button::new("⏴"));
        if back.on_hover_text("Back (Alt+Left)").clicked() {
            commands.push(Command::Back);
        }
        let forward = ui.add_enabled(can_go_forward, Button::new("⏵"));
        if forward.on_hover_text("Forward (Alt+Right)").clicked() {
            commands.push(Command::Forward);
        }
        if ui.button("↻").on_hover_text("Reload (Ctrl+R)").clicked() {
            commands.push(Command::Reload);
        }

        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if loading {
                ui.label("Loading…");
            }
            let field = TextEdit::singleline(address)
                .id(address_id())
                .hint_text("Search or enter address");
            let response = ui.add_sized(ui.available_size(), field);

            if std::mem::take(focus_address) {
                response.request_focus();
            }
            if response.gained_focus() {
                select_all(ui.ctx(), address);
            }
            if response.lost_focus()
                && ui.input(|input| input.key_pressed(Key::Enter))
                && let Some(url) = address::parse(address)
            {
                commands.push(Command::Open(url));
            }
        });
    });
}

fn select_all(ctx: &egui::Context, text: &str) {
    if let Some(mut state) = TextEditState::load(ctx, address_id()) {
        let everything = CCursorRange::two(CCursor::new(0), CCursor::new(text.chars().count()));
        state.cursor.set_char_range(Some(everything));
        state.store(ctx, address_id());
    }
}

/// Draws the active page in the space left over, and returns its distance from the top of the
/// window in physical pixels.
fn draw_page(ui: &mut egui::Ui, browser: &Browser) -> f64 {
    let area = ui.available_rect_before_wrap();
    let scale = ui.ctx().pixels_per_point();
    let top = (area.min.y * scale) as f64;
    let Some(tab) = browser.active_tab() else {
        return top;
    };

    let size = PhysicalSize::new(
        ((area.width() * scale).round() as u32).max(1),
        ((area.height() * scale).round() as u32).max(1),
    );
    if tab.size() != Size2D::new(size.width as f32, size.height as f32) {
        tab.resize(size);
    }
    tab.paint();

    // The engine draws into its own buffer. This copies it into the window when egui paints.
    if let Some(copy_to_window) = browser.page_context.render_to_parent_callback() {
        let callback = CallbackFn::new(move |info, painter| {
            let target = info.viewport_in_pixels();
            let target = Rect::new(
                Point2D::new(target.left_px, target.from_bottom_px),
                Size2D::new(target.width_px, target.height_px),
            );
            copy_to_window(painter.gl(), target);
        });
        ui.painter().add(PaintCallback {
            rect: area,
            callback: Arc::new(callback),
        });
    }
    top
}

fn shorten(title: &str) -> String {
    if title.chars().count() <= MAX_TAB_TITLE {
        return title.to_string();
    }
    let start: String = title.chars().take(MAX_TAB_TITLE - 1).collect();
    format!("{start}…")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_titles_are_shortened() {
        assert_eq!(shorten("Short"), "Short");
        let long = shorten(&"é".repeat(100));
        assert_eq!(long.chars().count(), MAX_TAB_TITLE);
        assert!(long.ends_with('…'));
    }
}

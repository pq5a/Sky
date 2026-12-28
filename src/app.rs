//! The window's event loop: decides whether each event goes to the toolbar or to the page.

use std::rc::Rc;

use euclid::Scale;
use servo::{
    DevicePoint, EventLoopWaker, InputEvent, MouseButtonAction, MouseButtonEvent,
    MouseLeftViewportEvent, MouseMoveEvent, RenderingContext, ServoBuilder, WheelEvent,
    WindowRenderingContext,
};
use url::Url;
use winit::application::ApplicationHandler;
use winit::dpi::{LogicalSize, PhysicalPosition};
use winit::event::{ElementState, KeyEvent, MouseButton, WindowEvent};
use winit::event_loop::{ActiveEventLoop, EventLoop, EventLoopProxy};
use winit::keyboard::{Key, ModifiersState, NamedKey};
use winit::raw_window_handle::{HasDisplayHandle, HasWindowHandle};
use winit::window::{CursorIcon, Window, WindowId};

use crate::browser::{Browser, Command};
use crate::config::{APP_NAME, WINDOW_SIZE};
use crate::input;
use crate::ui::Ui;

/// Sent by the engine, from any thread, when it has work for the main thread.
#[derive(Debug)]
pub struct WakeUp;

#[derive(Clone)]
struct Waker(EventLoopProxy<WakeUp>);

impl EventLoopWaker for Waker {
    fn clone_box(&self) -> Box<dyn EventLoopWaker> {
        Box::new(self.clone())
    }

    fn wake(&self) {
        // This only fails when the event loop has ended, and then there is nothing to wake.
        let _ = self.0.send_event(WakeUp);
    }
}

pub struct App {
    waker: Waker,
    start_page: Url,
    running: Option<Running>,
}

struct Running {
    ui: Ui,
    browser: Rc<Browser>,
    modifiers: ModifiersState,
    mouse: PhysicalPosition<f64>,
    /// The mouse was pressed inside the page and not released yet.
    dragging_page: bool,
}

impl App {
    pub fn new(event_loop: &EventLoop<WakeUp>, start_page: Url) -> Self {
        Self {
            waker: Waker(event_loop.create_proxy()),
            start_page,
            running: None,
        }
    }
}

impl ApplicationHandler<WakeUp> for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.running.is_some() {
            return;
        }
        let attributes = Window::default_attributes()
            .with_title(APP_NAME)
            .with_inner_size(LogicalSize::new(WINDOW_SIZE.0, WINDOW_SIZE.1));
        let window = event_loop
            .create_window(attributes)
            .expect("Could not create a window");

        let display = event_loop.display_handle().expect("No display");
        let handle = window.window_handle().expect("No window handle");
        let context = WindowRenderingContext::new(display, handle, window.inner_size())
            .expect("Could not start OpenGL. Updating the graphics driver may help");
        let _ = context.make_current();

        let servo = ServoBuilder::default()
            .event_loop_waker(Box::new(self.waker.clone()))
            .build();
        servo.setup_logging();

        let browser = Rc::new(Browser::new(servo, window, Rc::new(context)));
        let ui = Ui::new(event_loop, &browser);
        browser.open_tab(self.start_page.clone());
        self.running = Some(Running {
            ui,
            browser,
            modifiers: ModifiersState::default(),
            mouse: PhysicalPosition::default(),
            dragging_page: false,
        });
    }

    fn user_event(&mut self, event_loop: &ActiveEventLoop, _: WakeUp) {
        if let Some(running) = &self.running {
            running.browser.update_engine();
            running.exit_if_no_tabs(event_loop);
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        if let Some(running) = &mut self.running {
            if event == WindowEvent::CloseRequested {
                event_loop.exit();
                return;
            }
            running.handle(event);
            running.browser.update_engine();
            running.exit_if_no_tabs(event_loop);
        }
    }

    fn exiting(&mut self, _: &ActiveEventLoop) {
        if let Some(mut running) = self.running.take() {
            running.ui.destroy(&running.browser);
            running.browser.close_all();
        }
    }
}

impl Running {
    fn exit_if_no_tabs(&self, event_loop: &ActiveEventLoop) {
        if self.browser.active_tab().is_none() {
            event_loop.exit();
        }
    }

    fn handle(&mut self, event: WindowEvent) {
        match event {
            WindowEvent::RedrawRequested => {
                for command in self.ui.draw(&self.browser) {
                    self.browser.run(command);
                }
            }
            WindowEvent::Resized(size) => {
                // A minimized window has no size, and nothing to draw.
                if size.width > 0 && size.height > 0 {
                    self.browser.window_context.resize(size);
                    self.browser.window.request_redraw();
                }
            }
            WindowEvent::ScaleFactorChanged { scale_factor, .. } => {
                self.ui.on_window_event(&self.browser, &event);
                for tab in self.browser.tabs() {
                    tab.set_hidpi_scale_factor(Scale::new(scale_factor as f32));
                }
            }
            WindowEvent::ModifiersChanged(modifiers) => {
                self.modifiers = modifiers.state();
                self.ui.on_window_event(&self.browser, &event);
            }
            WindowEvent::KeyboardInput { event: ref key, .. } => {
                if key.state == ElementState::Pressed && self.shortcut(key) {
                    return;
                }
                if self.ui.address_focused() {
                    self.ui.on_window_event(&self.browser, &event);
                } else {
                    let event = input::keyboard_event(key, self.modifiers);
                    self.send_to_page(InputEvent::Keyboard(event));
                }
            }
            WindowEvent::CursorMoved { position, .. } => {
                let was_over_page = self.mouse_over_page();
                self.mouse = position;
                // The toolbar needs every move to know when the mouse leaves its buttons.
                self.ui.on_window_event(&self.browser, &event);
                if self.mouse_over_page() || self.dragging_page {
                    let event = MouseMoveEvent::new(self.page_point().into());
                    self.send_to_page(InputEvent::MouseMove(event));
                } else if was_over_page {
                    self.mouse_left_page();
                }
            }
            WindowEvent::CursorLeft { .. } => {
                self.ui.on_window_event(&self.browser, &event);
                self.mouse_left_page();
            }
            WindowEvent::MouseInput { state, button, .. } => {
                self.mouse_button(&event, state, button);
            }
            WindowEvent::MouseWheel { delta, .. } => {
                if self.mouse_over_page() {
                    let event = WheelEvent::new(
                        input::wheel_delta(delta),
                        self.page_point().into(),
                        input::modifiers(self.modifiers),
                    );
                    self.send_to_page(InputEvent::Wheel(event));
                } else {
                    self.ui.on_window_event(&self.browser, &event);
                }
            }
            _ => self.ui.on_window_event(&self.browser, &event),
        }
    }

    fn mouse_button(&mut self, event: &WindowEvent, state: ElementState, button: MouseButton) {
        let pressed = state == ElementState::Pressed;
        match button {
            MouseButton::Back if pressed => return self.browser.run(Command::Back),
            MouseButton::Forward if pressed => return self.browser.run(Command::Forward),
            MouseButton::Back | MouseButton::Forward => return,
            _ => {}
        }

        // A release goes wherever the press went, even if the mouse has moved since.
        let to_page = if pressed {
            self.mouse_over_page()
        } else {
            self.dragging_page
        };
        self.dragging_page = pressed && to_page;
        if !to_page {
            self.ui.on_window_event(&self.browser, event);
            return;
        }

        if pressed {
            self.ui.release_focus();
            self.browser.window.request_redraw();
        }
        let action = if pressed {
            MouseButtonAction::Down
        } else {
            MouseButtonAction::Up
        };
        let event = MouseButtonEvent::new(
            action,
            input::mouse_button(button),
            self.page_point().into(),
        );
        self.send_to_page(InputEvent::MouseButton(event));
    }

    /// Runs the browser shortcut for this key, if there is one.
    fn shortcut(&mut self, key: &KeyEvent) -> bool {
        // AltGr is reported as Ctrl+Alt on Windows, and must stay free for typing.
        let ctrl = self.modifiers.control_key() && !self.modifiers.alt_key();
        let alt = self.modifiers.alt_key() && !self.modifiers.control_key();
        let command = match &key.logical_key {
            Key::Character(text) if ctrl => match text.to_lowercase().as_str() {
                "l" => {
                    self.ui.focus_address();
                    self.browser.window.request_redraw();
                    return true;
                }
                "t" => Command::NewTab,
                "w" => Command::CloseTab(self.browser.active_index()),
                "r" => Command::Reload,
                _ => return false,
            },
            Key::Named(NamedKey::F5) => Command::Reload,
            Key::Named(NamedKey::ArrowLeft) if alt => Command::Back,
            Key::Named(NamedKey::ArrowRight) if alt => Command::Forward,
            _ => return false,
        };
        self.browser.run(command);
        true
    }

    fn mouse_over_page(&self) -> bool {
        self.mouse.y >= self.ui.page_top()
    }

    fn page_point(&self) -> DevicePoint {
        DevicePoint::new(
            self.mouse.x as f32,
            (self.mouse.y - self.ui.page_top()) as f32,
        )
    }

    fn mouse_left_page(&self) {
        self.browser.window.set_cursor_visible(true);
        self.browser.window.set_cursor(CursorIcon::Default);
        self.send_to_page(InputEvent::MouseLeftViewport(
            MouseLeftViewportEvent::default(),
        ));
    }

    fn send_to_page(&self, event: InputEvent) {
        if let Some(tab) = self.browser.active_tab() {
            tab.notify_input_event(event);
        }
    }
}

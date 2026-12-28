//! The open tabs, and how Sky reacts to what pages do.

use std::cell::RefCell;
use std::rc::Rc;

use euclid::Scale;
use servo::{
    CreateNewWebViewRequest, Cursor, LoadStatus, OffscreenRenderingContext, Servo, WebView,
    WebViewBuilder, WebViewDelegate, WindowRenderingContext,
};
use url::Url;
use winit::window::Window;

use crate::config::{APP_NAME, HOME_PAGE};
use crate::input;

/// Something the user asked for through the toolbar or a keyboard shortcut.
#[derive(Clone, Debug, PartialEq)]
pub enum Command {
    Open(Url),
    Back,
    Forward,
    Reload,
    NewTab,
    CloseTab(usize),
    SelectTab(usize),
}

#[derive(Default)]
struct Tabs {
    list: Vec<WebView>,
    active: usize,
}

pub struct Browser {
    // Fields are dropped in order: tabs must go before the engine, and the engine before the
    // window it draws to.
    tabs: RefCell<Tabs>,
    servo: Servo,
    /// Where pages are drawn. The toolbar code then copies this into the window.
    pub page_context: Rc<OffscreenRenderingContext>,
    pub window_context: Rc<WindowRenderingContext>,
    pub window: Window,
}

impl Browser {
    pub fn new(servo: Servo, window: Window, window_context: Rc<WindowRenderingContext>) -> Self {
        Self {
            tabs: RefCell::default(),
            servo,
            page_context: Rc::new(window_context.offscreen_context(window.inner_size())),
            window_context,
            window,
        }
    }

    /// Lets the engine do its pending work. Called whenever it wakes the event loop.
    pub fn update_engine(&self) {
        self.servo.spin_event_loop();
    }

    pub fn tabs(&self) -> Vec<WebView> {
        self.tabs.borrow().list.clone()
    }

    pub fn active_index(&self) -> usize {
        self.tabs.borrow().active
    }

    pub fn active_tab(&self) -> Option<WebView> {
        let tabs = self.tabs.borrow();
        tabs.list.get(tabs.active).cloned()
    }

    pub fn open_tab(self: &Rc<Self>, url: Url) {
        let builder = WebViewBuilder::new(&self.servo, self.page_context.clone())
            .url(url)
            .delegate(self.clone());
        self.add_tab(builder);
    }

    fn add_tab(&self, builder: WebViewBuilder) {
        let scale = Scale::new(self.window.scale_factor() as f32);
        let webview = builder.hidpi_scale_factor(scale).build();
        let index = {
            let mut tabs = self.tabs.borrow_mut();
            tabs.list.push(webview);
            tabs.list.len() - 1
        };
        self.select_tab(index);
    }

    fn select_tab(&self, index: usize) {
        let tabs = self.tabs();
        let Some(selected) = tabs.get(index) else {
            return;
        };
        self.tabs.borrow_mut().active = index;
        for tab in tabs.iter().filter(|tab| *tab != selected) {
            tab.set_focused(false);
            tab.hide();
        }
        selected.show();
        selected.set_focused(true);
        self.refresh_window();
    }

    fn close_tab(&self, index: usize) {
        let (closed, active) = {
            let mut tabs = self.tabs.borrow_mut();
            if index >= tabs.list.len() {
                return;
            }
            let closed = tabs.list.remove(index);
            tabs.active = active_after_close(tabs.active, index, tabs.list.len());
            (closed, tabs.active)
        };
        drop(closed);
        self.select_tab(active);
    }

    /// Closes every page. Pages hold a reference to the browser, so this also lets it be freed.
    pub fn close_all(&self) {
        let closed = std::mem::take(&mut *self.tabs.borrow_mut());
        drop(closed);
    }

    pub fn run(self: &Rc<Self>, command: Command) {
        match command {
            Command::NewTab => self.open_tab(home_page()),
            Command::CloseTab(index) => self.close_tab(index),
            Command::SelectTab(index) => self.select_tab(index),
            Command::Open(url) => {
                if let Some(tab) = self.active_tab() {
                    tab.load(url);
                }
            }
            Command::Reload => {
                if let Some(tab) = self.active_tab() {
                    tab.reload();
                }
            }
            Command::Back => {
                if let Some(tab) = self.active_tab().filter(WebView::can_go_back) {
                    tab.go_back(1);
                }
            }
            Command::Forward => {
                if let Some(tab) = self.active_tab().filter(WebView::can_go_forward) {
                    tab.go_forward(1);
                }
            }
        }
        self.window.request_redraw();
    }

    /// Updates the window title and redraws the toolbar.
    fn refresh_window(&self) {
        let title = match self.active_tab() {
            Some(tab) => format!("{} - {APP_NAME}", tab_title(&tab)),
            None => APP_NAME.to_string(),
        };
        self.window.set_title(&title);
        self.window.request_redraw();
    }
}

pub fn home_page() -> Url {
    Url::parse(HOME_PAGE).expect("HOME_PAGE must be a valid URL")
}

pub fn tab_title(tab: &WebView) -> String {
    tab.page_title()
        .filter(|title| !title.trim().is_empty())
        .or_else(|| tab.url().map(|url| url.to_string()))
        .unwrap_or_else(|| "New tab".to_string())
}

/// Which tab is active after closing the one at `closed`, with `remaining` tabs left.
fn active_after_close(active: usize, closed: usize, remaining: usize) -> usize {
    let active = if closed < active { active - 1 } else { active };
    active.min(remaining.saturating_sub(1))
}

/// Servo calls these when something happens in a page. See `servo::WebViewDelegate` for
/// everything that can be handled here, such as permissions, dialogs and downloads.
impl WebViewDelegate for Browser {
    fn notify_new_frame_ready(&self, _: WebView) {
        self.window.request_redraw();
    }

    fn notify_url_changed(&self, _: WebView, _: Url) {
        self.refresh_window();
    }

    fn notify_page_title_changed(&self, _: WebView, _: Option<String>) {
        self.refresh_window();
    }

    fn notify_load_status_changed(&self, _: WebView, _: LoadStatus) {
        self.window.request_redraw();
    }

    fn notify_history_changed(&self, _: WebView, _: Vec<Url>, _: usize) {
        self.window.request_redraw();
    }

    fn notify_cursor_changed(&self, webview: WebView, cursor: Cursor) {
        if self.active_tab().as_ref() != Some(&webview) {
            return;
        }
        let icon = input::cursor_icon(cursor);
        self.window.set_cursor_visible(icon.is_some());
        if let Some(icon) = icon {
            self.window.set_cursor(icon);
        }
    }

    /// Links that ask for a new window open in a new tab.
    fn request_create_new(&self, parent: WebView, request: CreateNewWebViewRequest) {
        let builder = request
            .builder(self.page_context.clone())
            .delegate(parent.delegate());
        self.add_tab(builder);
    }

    /// A page closed itself with `window.close()`.
    fn notify_closed(&self, webview: WebView) {
        let index = self.tabs().iter().position(|tab| *tab == webview);
        if let Some(index) = index {
            self.close_tab(index);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::active_after_close;

    #[test]
    fn closing_a_tab_keeps_a_sensible_tab_active() {
        assert_eq!(active_after_close(2, 0, 2), 1, "tab before the active one");
        assert_eq!(active_after_close(0, 2, 2), 0, "tab after the active one");
        assert_eq!(
            active_after_close(1, 1, 2),
            1,
            "the active tab, with one after it"
        );
        assert_eq!(active_after_close(2, 2, 2), 1, "the active tab, at the end");
        assert_eq!(active_after_close(0, 0, 0), 0, "the only tab");
    }
}

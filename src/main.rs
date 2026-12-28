//! Sky: a small web browser built on Servo, the engine started at Mozilla.

// Don't open a console window next to the browser.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod address;
mod app;
mod browser;
mod config;
mod input;
mod ui;

use std::error::Error;

use winit::event_loop::EventLoop;

fn main() -> Result<(), Box<dyn Error>> {
    rustls::crypto::aws_lc_rs::default_provider()
        .install_default()
        .expect("Could not set up encryption");

    // `Sky.exe example.com` opens that page instead of the home page.
    let start_page = std::env::args()
        .nth(1)
        .and_then(|argument| address::parse(&argument))
        .unwrap_or_else(browser::home_page);

    let event_loop = EventLoop::with_user_event().build()?;
    let mut app = app::App::new(&event_loop, start_page);
    event_loop.run_app(&mut app)?;
    Ok(())
}

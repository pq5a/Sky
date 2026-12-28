//! Converts window (winit) input into the types the engine (Servo) expects.

use std::str::FromStr;

use servo::{
    Code, Cursor, Key, KeyState, KeyboardEvent, Location, Modifiers, MouseButton, NamedKey,
    WheelDelta, WheelMode,
};
use winit::event::{ElementState, KeyEvent, MouseButton as WinitMouseButton, MouseScrollDelta};
use winit::keyboard::{
    Key as WinitKey, KeyLocation, ModifiersState, NamedKey as WinitNamedKey, PhysicalKey,
};
use winit::window::CursorIcon;

/// Pixels scrolled per notch of the mouse wheel.
const WHEEL_LINE: f32 = 76.0;

pub fn keyboard_event(event: &KeyEvent, modifiers: ModifiersState) -> KeyboardEvent {
    let state = match event.state {
        ElementState::Pressed => KeyState::Down,
        ElementState::Released => KeyState::Up,
    };
    let location = match event.location {
        KeyLocation::Standard => Location::Standard,
        KeyLocation::Left => Location::Left,
        KeyLocation::Right => Location::Right,
        KeyLocation::Numpad => Location::Numpad,
    };
    KeyboardEvent::new_without_event(
        state,
        key(&event.logical_key, event.text.as_deref()),
        code(&event.physical_key),
        location,
        self::modifiers(modifiers),
        event.repeat,
        false,
    )
}

// winit and Servo both name keys after the W3C UI Events spec, so names carry over as text.
// The Windows/Command key is the exception: winit calls it `Super`, the spec calls it `Meta`.

/// `text` is what the key press typed, if anything.
fn key(key: &WinitKey, text: Option<&str>) -> Key {
    match (key, text) {
        (WinitKey::Character(text), _) => Key::Character(text.to_string()),
        (WinitKey::Named(WinitNamedKey::Space), _) => Key::Character(" ".into()),
        (WinitKey::Named(WinitNamedKey::Super), _) => Key::Named(NamedKey::Meta),
        (WinitKey::Named(named), _) => {
            Key::Named(NamedKey::from_str(&format!("{named:?}")).unwrap_or(NamedKey::Unidentified))
        }
        // Text without a real key, such as from the Windows emoji panel.
        (WinitKey::Unidentified(_), Some(text)) => Key::Character(text.to_string()),
        _ => Key::Named(NamedKey::Unidentified),
    }
}

fn code(key: &PhysicalKey) -> Code {
    let PhysicalKey::Code(code) = key else {
        return Code::Unidentified;
    };
    let name = format!("{code:?}").replace("Super", "Meta");
    Code::from_str(&name).unwrap_or(Code::Unidentified)
}

pub fn modifiers(state: ModifiersState) -> Modifiers {
    let mut modifiers = Modifiers::empty();
    modifiers.set(Modifiers::CONTROL, state.control_key());
    modifiers.set(Modifiers::SHIFT, state.shift_key());
    modifiers.set(Modifiers::ALT, state.alt_key());
    modifiers.set(Modifiers::META, state.super_key());
    modifiers
}

pub fn mouse_button(button: WinitMouseButton) -> MouseButton {
    match button {
        WinitMouseButton::Left => MouseButton::Primary,
        WinitMouseButton::Right => MouseButton::Secondary,
        WinitMouseButton::Middle => MouseButton::Auxiliary,
        WinitMouseButton::Back => MouseButton::Back,
        WinitMouseButton::Forward => MouseButton::Forward,
        WinitMouseButton::Other(id) => MouseButton::Other(id),
    }
}

pub fn wheel_delta(delta: MouseScrollDelta) -> WheelDelta {
    let (x, y) = match delta {
        MouseScrollDelta::LineDelta(x, y) => ((x * WHEEL_LINE) as f64, (y * WHEEL_LINE) as f64),
        MouseScrollDelta::PixelDelta(position) => (position.x, position.y),
    };
    WheelDelta {
        x,
        y,
        z: 0.0,
        mode: WheelMode::DeltaPixel,
    }
}

/// Returns `None` when the page wants the cursor hidden.
pub fn cursor_icon(cursor: Cursor) -> Option<CursorIcon> {
    if matches!(cursor, Cursor::None) {
        return None;
    }
    // Both sides follow the CSS names: `EwResize` is `ew-resize`.
    let mut name = String::new();
    for character in format!("{cursor:?}").chars() {
        if character.is_uppercase() && !name.is_empty() {
            name.push('-');
        }
        name.push(character.to_ascii_lowercase());
    }
    Some(CursorIcon::from_str(&name).unwrap_or_default())
}

#[cfg(test)]
mod tests {
    use winit::keyboard::{KeyCode, NativeKey};

    use super::*;

    #[test]
    fn keys_keep_their_names() {
        assert_eq!(
            key(&WinitKey::Named(WinitNamedKey::Enter), None),
            Key::Named(NamedKey::Enter)
        );
        assert_eq!(
            key(&WinitKey::Named(WinitNamedKey::ArrowLeft), None),
            Key::Named(NamedKey::ArrowLeft)
        );
        assert_eq!(
            key(&WinitKey::Named(WinitNamedKey::Space), None),
            Key::Character(" ".into())
        );
        assert_eq!(
            key(&WinitKey::Character("a".into()), None),
            Key::Character("a".into())
        );
    }

    #[test]
    fn text_without_a_key_is_typed() {
        let unknown = WinitKey::Unidentified(NativeKey::Unidentified);
        assert_eq!(key(&unknown, Some("🙂")), Key::Character("🙂".into()));
        assert_eq!(key(&unknown, None), Key::Named(NamedKey::Unidentified));
    }

    #[test]
    fn codes_keep_their_names() {
        assert_eq!(code(&PhysicalKey::Code(KeyCode::KeyA)), Code::KeyA);
        assert_eq!(code(&PhysicalKey::Code(KeyCode::Digit1)), Code::Digit1);
        assert_eq!(code(&PhysicalKey::Code(KeyCode::SuperLeft)), Code::MetaLeft);
    }

    #[test]
    fn cursors_use_css_names() {
        assert_eq!(cursor_icon(Cursor::Pointer), Some(CursorIcon::Pointer));
        assert_eq!(cursor_icon(Cursor::EwResize), Some(CursorIcon::EwResize));
        assert_eq!(
            cursor_icon(Cursor::NotAllowed),
            Some(CursorIcon::NotAllowed)
        );
        assert_eq!(cursor_icon(Cursor::None), None);
    }
}

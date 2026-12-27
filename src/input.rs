//! Platform-agnostic input state for `rainbowui`.

use crate::math::Vec2;

/// Mouse buttons tracked by `rainbowui`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MouseButton {
    Left,
    Right,
    Middle,
}

/// Logical keys handled by interactive text & navigation widgets.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Key {
    Backspace,
    Delete,
    Enter,
    Tab,
    Escape,
    Left,
    Right,
    Up,
    Down,
    Home,
    End,
    Space,
    A,
    C,
    V,
    X,
}

/// Modifier key flags.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Modifiers {
    pub shift: bool,
    pub ctrl: bool,
    pub alt: bool,
    pub logo: bool,
}

/// Per-frame input snapshot consumed by `Context::begin_frame`.
#[derive(Debug, Clone)]
pub struct InputState {
    /// Current pointer position in logical pixels.
    pub mouse_pos: Vec2,
    /// Pointer delta since the previous frame.
    pub mouse_delta: Vec2,
    /// Scroll wheel delta in logical pixels/lines (y > 0 scrolls up).
    pub scroll_delta: Vec2,
    /// Left / right / middle button currently held down.
    pub mouse_down: [bool; 3],
    /// Left / right / middle button pressed this frame.
    pub mouse_pressed: [bool; 3],
    /// Left / right / middle button released this frame.
    pub mouse_released: [bool; 3],
    /// Double-click detected this frame on left button.
    pub double_clicked: bool,
    /// Keys pressed this frame.
    pub keys_pressed: Vec<Key>,
    /// Active modifier keys.
    pub modifiers: Modifiers,
    /// UTF-8 text characters typed this frame.
    pub text_input: String,
    /// Last click time for double-click detection.
    last_click_time: f64,
    last_click_pos: Vec2,
    prev_mouse_pos: Vec2,
}

impl Default for InputState {
    fn default() -> Self {
        Self {
            mouse_pos: Vec2::new(-1000.0, -1000.0),
            mouse_delta: Vec2::ZERO,
            scroll_delta: Vec2::ZERO,
            mouse_down: [false; 3],
            mouse_pressed: [false; 3],
            mouse_released: [false; 3],
            double_clicked: false,
            keys_pressed: Vec::new(),
            modifiers: Modifiers::default(),
            text_input: String::new(),
            last_click_time: -10.0,
            last_click_pos: Vec2::ZERO,
            prev_mouse_pos: Vec2::new(-1000.0, -1000.0),
        }
    }
}

impl InputState {
    fn btn_idx(button: MouseButton) -> usize {
        match button {
            MouseButton::Left => 0,
            MouseButton::Right => 1,
            MouseButton::Middle => 2,
        }
    }

    pub fn on_mouse_move(&mut self, pos: Vec2) {
        self.mouse_pos = pos;
    }

    pub fn on_mouse_button(&mut self, button: MouseButton, pressed: bool, time: f64) {
        let i = Self::btn_idx(button);
        if pressed {
            if !self.mouse_down[i] {
                self.mouse_pressed[i] = true;
                if button == MouseButton::Left {
                    let dist = (self.mouse_pos - self.last_click_pos).length();
                    if (time - self.last_click_time) < 0.32 && dist < 8.0 {
                        self.double_clicked = true;
                    }
                    self.last_click_time = time;
                    self.last_click_pos = self.mouse_pos;
                }
            }
            self.mouse_down[i] = true;
        } else {
            if self.mouse_down[i] {
                self.mouse_released[i] = true;
            }
            self.mouse_down[i] = false;
        }
    }

    pub fn on_scroll(&mut self, delta: Vec2) {
        self.scroll_delta += delta;
    }

    pub fn on_key_pressed(&mut self, key: Key) {
        self.keys_pressed.push(key);
    }

    pub fn on_text(&mut self, text: &str) {
        self.text_input.push_str(text);
    }

    #[inline]
    pub fn is_down(&self, button: MouseButton) -> bool {
        self.mouse_down[Self::btn_idx(button)]
    }

    #[inline]
    pub fn is_pressed(&self, button: MouseButton) -> bool {
        self.mouse_pressed[Self::btn_idx(button)]
    }

    #[inline]
    pub fn is_released(&self, button: MouseButton) -> bool {
        self.mouse_released[Self::btn_idx(button)]
    }

    #[inline]
    pub fn key_pressed(&self, key: Key) -> bool {
        self.keys_pressed.contains(&key)
    }

    /// Computes frame delta right before UI consumes input.
    pub fn prepare_frame(&mut self) {
        self.mouse_delta = self.mouse_pos - self.prev_mouse_pos;
        self.prev_mouse_pos = self.mouse_pos;
    }

    /// Clears transient per-frame press/release/scroll/text events after the frame ends.
    pub fn end_frame(&mut self) {
        self.mouse_pressed = [false; 3];
        self.mouse_released = [false; 3];
        self.double_clicked = false;
        self.scroll_delta = Vec2::ZERO;
        self.keys_pressed.clear();
        self.text_input.clear();
    }
}

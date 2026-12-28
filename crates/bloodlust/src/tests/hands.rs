//! What a person does with the window, and what the core gets to hear of it.

use bloodlust_link::protocol::Msg;
use rune::{ElementInfo, Key, KeyEvent, Mods, Runtime};

use super::{FRAME, window};
use crate::app::State;
use crate::bridge::Bridge;
use crate::scenes;

pub(super) struct Hands(pub(super) Runtime<State>);

impl Hands {
    /// The window with this scene in it. Nothing has been sent yet.
    pub(super) fn on(scene: &str, size: (f32, f32)) -> Self {
        let mut window = window(size, scenes::named(scene));
        window.update(|state, _| state.bridge = Some(Bridge::off()));
        Self(window)
    }

    pub(super) fn pass(&mut self) {
        for _ in 0..30 {
            self.0.frame(FRAME);
        }
    }

    /// The middle of what has this key.
    pub(super) fn at(&self, key: &str) -> [f32; 2] {
        let all = self.0.elements();
        let own = all
            .iter()
            .find(|el| el.key.as_deref() == Some(key) && !el.exiting);
        let [x, y, width, height] = own.unwrap_or_else(|| panic!("no {key}")).visible;
        assert!(width > 0.0 && height > 0.0, "{key} is out of sight");
        [x + width * 0.5, y + height * 0.5]
    }

    pub(super) fn has(&self, key: &str) -> bool {
        let all = self.0.elements();
        all.iter()
            .any(|el| el.key.as_deref() == Some(key) && !el.exiting)
    }

    pub(super) fn press(&mut self, key: &str) {
        let [x, y] = self.at(key);
        self.0.pointer_move(x, y);
        self.0.pointer_down(x, y);
        self.0.frame(FRAME);
        self.0.pointer_up(x, y);
        self.pass();
    }

    pub(super) fn press_right(&mut self, key: &str) {
        let [x, y] = self.at(key);
        self.0.pointer_move(x, y);
        self.0.secondary_down(x, y);
        self.0.frame(FRAME);
        self.0.secondary_up(x, y);
        self.pass();
    }

    /// Takes hold beside the middle of `key` and goes through all of `way`, then lets go.
    pub(super) fn drag(&mut self, key: &str, way: &[[f32; 2]]) {
        let [x, y] = self.at(key);
        let mut last = [x, y];
        for (nth, [dx, dy]) in way.iter().enumerate() {
            last = [x + dx, y + dy];
            self.0.pointer_move(last[0], last[1]);
            if nth == 0 {
                self.0.pointer_down(last[0], last[1]);
            }
            self.0.frame(FRAME);
        }
        self.0.pointer_up(last[0], last[1]);
        self.pass();
    }

    /// Takes `from` and lets it go over the middle of `to`, or `dy` below it.
    pub(super) fn carry(&mut self, from: &str, to: &str, dy: f32) {
        let (start, end) = (self.at(from), self.at(to));
        let way = [end[0] - start[0], end[1] + dy - start[1]];
        self.drag(from, &[[0.0, 0.0], [way[0] * 0.5, way[1] * 0.5], way, way]);
    }

    fn items(&self) -> Vec<ElementInfo> {
        let mut all = self.0.elements();
        all.retain(|el| el.role.starts_with("menuitem") && !el.exiting);
        all
    }

    /// What can be pressed in the open menu.
    pub(super) fn lines(&self) -> Vec<String> {
        let all = self.items().into_iter();
        all.filter_map(|el| el.label).collect()
    }

    /// Presses the line of the open menu that says this.
    pub(super) fn choose(&mut self, line: &str) {
        let all = self.items();
        let own = all.iter().find(|el| el.label.as_deref() == Some(line));
        let [x, y, wide, high] = own.unwrap_or_else(|| panic!("no {line}")).visible;
        self.0.pointer_move(x + wide * 0.5, y + high * 0.5);
        self.0.pointer_down(x + wide * 0.5, y + high * 0.5);
        self.0.frame(FRAME);
        self.0.pointer_up(x + wide * 0.5, y + high * 0.5);
        self.pass();
    }

    pub(super) fn key(&mut self, key: Key, mods: Mods) {
        self.0.key(KeyEvent { key, mods });
        self.pass();
    }

    /// Writes this in the place of what is in the field, and stays in it.
    pub(super) fn write(&mut self, key: &str, text: &str) {
        self.press(key);
        let all = Mods {
            cmd: true,
            ..Mods::NONE
        };
        self.key(Key::Command('a'), all);
        self.key(Key::Backspace, Mods::NONE);
        for letter in text.chars() {
            self.key(Key::Text(letter.to_string()), Mods::NONE);
        }
    }

    pub(super) fn enter(&mut self) {
        self.key(Key::Enter, Mods::NONE);
    }

    /// What was sent since the last time that somebody asked.
    pub(super) fn sent(&mut self) -> Vec<Msg> {
        let sent = self.0.state.bridge.as_ref().map(Bridge::sent);
        self.0.update(|state, _| state.bridge = Some(Bridge::off()));
        sent.unwrap_or_default()
    }
}

//! Native Windows prompt dictation. Keep the speculative text out of history,
//! slash-command parsing and the submitted draft until the final result arrives.
use super::ChatComposer;
use crate::bottom_pane::textarea::TextArea;
use crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use std::time::{Duration, Instant};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_SPACE};
use windows_sys::Win32::UI::WindowsAndMessaging::GetForegroundWindow;
#[path = "capture.rs"]
mod capture;
use capture::{Take, Update};

#[cfg(test)]
thread_local! {static SIMULATE:std::cell::Cell<bool>=const {std::cell::Cell::new(false)};}
fn down() -> bool {
    #[cfg(test)]
    if SIMULATE.get() {
        return true;
    }
    // Windows Terminal doesn't consistently forward key-up events through ConPTY.
    // Only sample Space after a real prompt key event, never register a hook.
    unsafe { GetAsyncKeyState(i32::from(VK_SPACE)) < 0 }
}
fn foreground() -> usize {
    unsafe { GetForegroundWindow() as usize }
}

struct Session {
    start: Instant,
    window: usize,
    revision: u64,
    cursor: usize,
    audio: Option<Take>,
    level: Option<u8>,
    released: bool,
    preview: Option<(TextArea, std::ops::Range<usize>)>,
}

#[derive(Default)]
pub(super) struct Dictation {
    disabled: bool,
    session: Option<Session>,
    wait_up: bool,
}

fn spaced(text: &str, cursor: usize, words: &str) -> String {
    let (left, right) = text.split_at(cursor);
    let mut result = String::new();
    if left.ends_with(|c: char| !c.is_whitespace() && !"([{".contains(c)) {
        result.push(' ');
    }
    result.push_str(words.trim());
    if right.starts_with(char::is_alphanumeric) {
        result.push(' ');
    }
    result
}

impl ChatComposer {
    pub(crate) fn cancel_dictation(&mut self) {
        if self.dictation.session.take().is_some() {
            self.dictation.wait_up = down();
            if let Some(f) = &self.frame_requester {
                f.schedule_frame();
            }
        }
    }
    pub(crate) fn dictation_key(&mut self, k: KeyEvent) -> bool {
        let space = k.code == KeyCode::Char(' ') && k.modifiers.is_empty();
        if self.dictation.wait_up {
            if !down() || !space || k.kind == KeyEventKind::Release {
                self.dictation.wait_up = false;
            } else {
                return true;
            }
        }
        let Some(s) = self.dictation.session.as_mut() else {
            return false;
        };
        if k.kind == KeyEventKind::Release && !space {
            return false;
        }
        if space && k.kind != KeyEventKind::Release {
            return true;
        }
        if s.audio.is_none() {
            self.dictation.session = None;
            self.insert_str(" ");
            if let Some(f) = &self.frame_requester {
                f.schedule_frame();
            }
            return space;
        }
        if space && !s.released {
            s.released = true;
            if let Some(a) = &s.audio {
                a.finish();
            }
        }
        if k.code == KeyCode::Esc || k.modifiers.contains(KeyModifiers::CONTROL) {
            self.cancel_dictation();
            return k.code == KeyCode::Esc;
        }
        true
    }
    pub(super) fn arm_dictation(&mut self, k: KeyEvent) -> bool {
        if k.kind != KeyEventKind::Press
            || !k.modifiers.is_empty()
            || self.popup_active()
            || self.voice_strip.is_some()
            || self.frame_requester.is_none()
            || self.popups.restricted_input_mode.is_some()
            || !self.has_focus
            || self.is_vim_enabled() && !self.draft.textarea.uses_vim_insert_cursor()
            || !self.draft.textarea.can_preview_insertion()
            || self.draft.is_bash_mode
        {
            return false;
        }
        if k.code == KeyCode::F(6) {
            self.dictation.disabled = !self.dictation.disabled;
            let msg = if self.dictation.disabled {
                "Space dictation off"
            } else {
                "Dictation on · hold Space"
            };
            self.show_footer_flash(msg.into(), Duration::from_secs(2));
            return true;
        }
        if k.code != KeyCode::Char(' ')
            || self.dictation.disabled
            || self.is_in_paste_burst()
            || !down()
            || foreground() == 0
        {
            return false;
        }
        self.dictation.session = Some(Session {
            start: Instant::now(),
            window: foreground(),
            revision: self.text_revision(),
            cursor: self.draft.textarea.cursor(),
            audio: None,
            level: None,
            released: false,
            preview: None,
        });
        self.dictation_tick();
        true
    }
    pub(super) fn dictation_preview(&self) -> Option<&(TextArea, std::ops::Range<usize>)> {
        self.dictation.session.as_ref()?.preview.as_ref()
    }
    pub(crate) fn dictation_tick(&mut self) {
        let Some(mut s) = self.dictation.session.take() else {
            if self.dictation.wait_up {
                self.dictation.wait_up = down();
                if self.dictation.wait_up
                    && let Some(f) = &self.frame_requester
                {
                    f.schedule_frame_in(Duration::from_millis(50));
                }
            }
            return;
        };
        if foreground() != s.window
            || self.text_revision() != s.revision
            || self.draft.textarea.cursor() != s.cursor
            || self.popup_active()
            || !self.input_enabled()
            || self.voice_strip.is_some()
        {
            self.dictation.wait_up = down();
            return;
        }
        let elapsed = s.start.elapsed();
        let mut message = None;
        if s.audio.is_none() {
            if !down() {
                self.insert_str(" ");
                return;
            }
            if elapsed >= Duration::from_millis(300) {
                s.audio = Some(Take::begin(s.window));
            } else if elapsed >= Duration::from_millis(120) {
                message = Some("Keep holding…".to_owned());
            }
        }
        if let Some(a) = &s.audio {
            if !s.released && !down() {
                s.released = true;
                a.finish();
            }
            for update in a.events.try_iter() {
                match update {
                    Update::Level(n) => s.level = Some(n),
                    Update::Partial(words) => {
                        if !words.is_empty() {
                            let mut text = self.draft.textarea.text().to_owned();
                            let span = spaced(&text, s.cursor, &words);
                            text.insert_str(s.cursor, &span);
                            let end = s.cursor + span.len();
                            let mut area = TextArea::new();
                            area.set_text_clearing_elements(&text);
                            area.set_cursor(end);
                            s.preview = Some((area, s.cursor..end));
                        }
                    }
                    Update::Done(words) => {
                        let result = spaced(self.draft.textarea.text(), s.cursor, &words);
                        self.insert_str(&result);
                        return;
                    }
                    Update::Error(msg) => {
                        self.dictation.wait_up = down();
                        self.show_footer_flash(msg.into(), Duration::from_secs(3));
                        if let Some(f) = &self.frame_requester {
                            f.schedule_frame_in(Duration::from_secs(3));
                        }
                        return;
                    }
                }
            }
            let provider = match std::env::var("CODEX_DICTATE_MODE").as_deref() {
                Ok("api") => "OpenAI API",
                Ok("turbo") => "Turbo",
                _ => "local",
            };
            message = Some(if s.released {
                format!("Transcribing ({provider}) - Esc cancel")
            } else if let Some(n) = s.level {
                let secs = elapsed.as_secs();
                format!(
                    "{}{}  {:02}:{:02}  Listening ({provider})  ·  Esc cancel",
                    "▮".repeat(n as usize),
                    "·".repeat(8 - n as usize),
                    secs / 60,
                    secs % 60
                )
            } else {
                "Starting microphone…".to_owned()
            });
        }
        if let Some(msg) = message {
            self.show_footer_flash(msg.into(), Duration::from_millis(110));
        }
        self.dictation.session = Some(s);
        if let Some(f) = &self.frame_requester {
            f.schedule_frame_in(Duration::from_millis(32));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::spaced;
    #[test]
    fn inserts_between_words_and_preserves_punctuation() {
        assert_eq!(spaced("onefour", 3, "two three"), " two three ");
        assert_eq!(spaced("🎧 .", "🎧 ".len(), "mix"), "mix");
        assert_eq!(spaced("(", 1, "voice"), "voice");
    }
}
#[cfg(test)]
mod composer_tests {
    use super::*;
    use crate::app_event_sender::AppEventSender;
    fn composer() -> ChatComposer {
        let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
        let mut c = ChatComposer::new(true, AppEventSender::new(tx), false, "Ask".into(), false);
        c.insert_str("onefour");
        c.draft.textarea.set_cursor(3);
        c.dictation.session = Some(Session {
            start: Instant::now(),
            window: foreground(),
            revision: c.text_revision(),
            cursor: 3,
            audio: None,
            level: None,
            released: false,
            preview: None,
        });
        c
    }
    #[test]
    fn held_space_arms_then_releases_without_a_warmup_space() {
        let mut c = composer();
        c.dictation.session = None;
        c.set_frame_requester(crate::tui::FrameRequester::test_dummy());
        SIMULATE.set(true);
        let mut key = KeyEvent::from(KeyCode::Char(' '));
        c.handle_key_event(key);
        assert!(c.dictation.session.as_ref().unwrap().audio.is_none());
        c.dictation.session.as_mut().unwrap().start -= Duration::from_millis(310);
        c.dictation_tick();
        assert!(c.dictation.session.as_ref().unwrap().audio.is_some());
        key.kind = KeyEventKind::Release;
        assert!(c.dictation_key(key));
        assert!(c.dictation.session.as_ref().unwrap().released);
        assert_eq!(c.draft.textarea.text(), "onefour");
        SIMULATE.set(false);
    }

    #[test]
    fn prompt_toggle_changes_only_dictation() {
        let mut c = composer();
        c.dictation.session = None;
        c.set_frame_requester(crate::tui::FrameRequester::test_dummy());
        for disabled in [true, false] {
            let (_, redraw) = c.handle_key_event(KeyEvent::from(KeyCode::F(6)));
            assert!(redraw);
            assert_eq!(c.dictation.disabled, disabled);
            assert_eq!(c.draft.textarea.text(), "onefour");
        }
    }
    #[test]
    fn tap_and_repeat_insert_one_space() {
        let mut c = composer();
        let mut k = KeyEvent::from(KeyCode::Char(' '));
        k.kind = KeyEventKind::Repeat;
        for _ in 0..20 {
            assert!(c.dictation_key(k));
        }
        k.kind = KeyEventKind::Release;
        assert!(c.dictation_key(k));
        assert_eq!(c.draft.textarea.text(), "one four");
    }
    #[test]
    fn partial_is_ephemeral_and_final_is_editable() {
        let mut c = composer();
        let (take, tx) = Take::simulated();
        let s = c.dictation.session.as_mut().unwrap();
        s.audio = Some(take);
        s.released = true;
        tx.send(Update::Partial("too".into())).unwrap();
        c.dictation_tick();
        assert_eq!(c.draft.textarea.text(), "onefour");
        assert_eq!(c.dictation_preview().unwrap().0.text(), "one too four");
        assert!(c.dictation_key(KeyEvent::from(KeyCode::Enter)));
        tx.send(Update::Done("two three".into())).unwrap();
        c.dictation_tick();
        assert_eq!(c.draft.textarea.text(), "one two three four");
        assert_eq!(c.draft.textarea.cursor(), 14);
        assert!(c.dictation_preview().is_none());
    }
    #[test]
    fn escape_discards_and_detaches_worker() {
        let mut c = composer();
        let (take, tx) = Take::simulated();
        c.dictation.session.as_mut().unwrap().audio = Some(take);
        assert!(c.dictation_key(KeyEvent::from(KeyCode::Esc)));
        assert!(tx.send(Update::Done("stale".into())).is_err());
        assert_eq!(c.draft.textarea.text(), "onefour");
    }
    #[test]
    fn changed_focus_discards_late_result() {
        let mut c = composer();
        let (take, tx) = Take::simulated();
        let s = c.dictation.session.as_mut().unwrap();
        s.audio = Some(take);
        s.window = usize::MAX;
        tx.send(Update::Done("wrong window".into())).unwrap();
        c.dictation_tick();
        assert!(c.dictation.session.is_none());
        assert_eq!(c.draft.textarea.text(), "onefour");
    }
}

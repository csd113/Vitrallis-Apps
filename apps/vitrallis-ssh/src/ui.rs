use crate::{
    gfx::{
        self, DrawResult, Fonts, BG, HEIGHT, INK, LINE, MINT, MUTED, PANEL, SELECTED, WARN, WIDTH,
    },
    secret::{self, Keyring, Secret, SecretResult, VaultKey, MAX_SECRET},
    ssh::{Prompt, Session},
    store::{hex, random, Backend, Profile, State, MAX_PROFILES},
};
use sdl2::{
    event::{Event, WindowEvent},
    keyboard::{Keycode, Mod},
    mouse::MouseButton,
    pixels::Color,
    rect::{Point, Rect},
    render::Canvas,
    video::Window,
};
use std::{
    sync::{mpsc, Arc},
    thread,
    time::{Duration, Instant},
};
use zeroize::{Zeroize, Zeroizing};

mod draw;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum View {
    Home,
    Edit,
    Options,
    Passwords,
    Remove,
    Terminal,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Action {
    Exit,
    Add,
    Manage,
    Connect,
    Host(usize),
    Prev,
    Next,
    Back,
    Options,
    Field(usize),
    Save,
    Passwords,
    Remove,
    Delete,
    Keyring,
    Vault,
    Forget,
    Lock,
    Accept,
    Cancel,
    Manual,
    End,
    Keys,
    Send(&'static [u8]),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum VaultUse {
    Store,
    Connect,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum ModalKind {
    Trust,
    Auth,
    Set(Backend),
    Unlock(VaultUse, bool),
}

struct Text {
    value: Secret,
    at: usize,
    all: bool,
}

impl Text {
    fn new(text: &str) -> Self {
        let mut value = Zeroizing::new(String::with_capacity(MAX_SECRET));
        value.push_str(text);
        Self {
            value,
            at: text.len(),
            all: false,
        }
    }

    fn left(&self) -> usize {
        self.value[..self.at]
            .char_indices()
            .next_back()
            .map_or(0, |(n, _)| n)
    }

    fn right(&self) -> usize {
        self.at
            + self.value[self.at..]
                .chars()
                .next()
                .map_or(0, char::len_utf8)
    }

    fn clear(&mut self) {
        self.value.zeroize();
        self.at = 0;
        self.all = false;
    }

    fn erase(&mut self, from: usize, to: usize) {
        // SAFETY: callers use UTF-8 boundaries. Shift complete code points and
        // wipe the vacated tail before truncation (also for masked fields).
        unsafe {
            let data = self.value.as_mut_vec();
            let new_len = data.len() - (to - from);
            data.copy_within(to.., from);
            data[new_len..].zeroize();
            data.truncate(new_len);
        }
        self.at = from;
    }

    fn insert(&mut self, input: &str, cap: usize) {
        if self.all {
            self.clear();
        }
        for ch in input.chars().filter(|ch| !ch.is_control()) {
            if self.value.len() + ch.len_utf8() <= cap {
                self.value.insert(self.at, ch);
                self.at += ch.len_utf8();
            }
        }
    }

    fn key(&mut self, key: Keycode, ctrl: bool) {
        match key {
            Keycode::A if ctrl => self.all = true,
            Keycode::Backspace | Keycode::Delete if self.all => self.clear(),
            Keycode::Backspace => self.erase(self.left(), self.at),
            Keycode::Delete => self.erase(self.at, self.right()),
            Keycode::Left => {
                self.at = if self.all { 0 } else { self.left() };
                self.all = false;
            }
            Keycode::Right => {
                self.at = if self.all {
                    self.value.len()
                } else {
                    self.right()
                };
                self.all = false;
            }
            Keycode::Home => {
                self.at = 0;
                self.all = false;
            }
            Keycode::End => {
                self.at = self.value.len();
                self.all = false;
            }
            _ => {}
        }
    }
}

struct Edit {
    index: Option<usize>,
    fields: [Text; 4],
}

struct Modal {
    kind: ModalKind,
    fields: [Text; 2],
}

enum Work {
    Unlocked(SecretResult<VaultKey>, VaultUse),
    Saved(SecretResult<()>, Backend),
    Cleared(SecretResult<()>, bool),
    Lookup(SecretResult<Option<Secret>>),
}

#[derive(Clone, Copy)]
struct Hit {
    area: Rect,
    action: Action,
}

struct App {
    state: Option<Arc<State>>,
    profiles: Vec<Profile>,
    chosen: usize,
    first: usize,
    view: View,
    focus: Action,
    pressed: Option<Action>,
    edit: Option<Edit>,
    modal: Option<Modal>,
    session: Option<Session>,
    job: Option<mpsc::Receiver<Work>>,
    vault: Option<VaultKey>,
    notice: &'static str,
    keys: bool,
    quit: bool,
}

impl App {
    fn new() -> Self {
        let (state, profiles, notice) = match State::open().and_then(|s| Ok((s.profiles()?, s))) {
            Ok((profiles, state)) => (Some(Arc::new(state)), profiles, ""),
            Err(_) => (
                None,
                vec![],
                "App data is unavailable or SSH is already open.",
            ),
        };
        let focus = if state.is_none() {
            Action::Exit
        } else if profiles.is_empty() {
            Action::Add
        } else {
            Action::Connect
        };
        Self {
            state,
            profiles,
            chosen: 0,
            first: 0,
            view: View::Home,
            focus,
            pressed: None,
            edit: None,
            modal: None,
            session: None,
            job: None,
            vault: None,
            notice,
            keys: false,
            quit: false,
        }
    }

    const fn busy(&self) -> bool {
        self.job.is_some()
    }

    const fn open(&mut self, view: View, focus: Action) {
        self.view = view;
        self.focus = focus;
        self.notice = "";
        self.pressed = None;
    }

    fn home(&mut self) {
        self.modal = None;
        self.session = None;
        self.edit = None;
        self.keys = false;
        self.open(
            View::Home,
            if self.profiles.is_empty() {
                Action::Add
            } else {
                Action::Connect
            },
        );
    }

    fn choose(&mut self, pos: usize) {
        self.chosen = pos.min(self.profiles.len().saturating_sub(1));
        if self.chosen < self.first {
            self.first = self.chosen;
        } else if self.chosen >= self.first + 3 {
            self.first = self.chosen - 2;
        }
    }

    fn edit(&mut self, existing: bool) {
        let fields = if existing {
            let Some(p) = self.profiles.get(self.chosen) else {
                return;
            };
            p.fields()
        } else {
            if self.profiles.len() >= MAX_PROFILES {
                self.notice = "Host list is full (64 profiles).";
                return;
            }
            [
                String::new(),
                String::new(),
                String::new(),
                String::from("22"),
            ]
        };
        self.edit = Some(Edit {
            index: existing.then_some(self.chosen),
            fields: fields.map(|s| Text::new(&s)),
        });
        self.open(View::Edit, Action::Field(0));
    }

    fn persist(&mut self, next: Vec<Profile>) -> bool {
        if self
            .state
            .as_ref()
            .is_some_and(|s| s.save_profiles(&next).is_ok())
        {
            self.profiles = next;
            true
        } else {
            self.notice = "Could not save changes. Check app data storage.";
            false
        }
    }

    fn save_edit(&mut self) {
        let Some(edit) = &self.edit else { return };
        let previous = edit.index.and_then(|i| self.profiles.get(i));
        let (id, backend) = if let Some(p) = previous {
            (p.id.clone(), p.backend)
        } else {
            let Ok(bytes) = random::<16>() else {
                self.notice = "System randomness unavailable.";
                return;
            };
            (hex(&bytes), Backend::Prompt)
        };
        let fields = std::array::from_fn(|i| edit.fields[i].value.to_string());
        let p = match Profile::from_fields(id, &fields, backend) {
            Ok(p) => p,
            Err(e) => {
                self.notice = e;
                return;
            }
        };
        if previous.is_some_and(|prev| {
            backend != Backend::Prompt && prev.credential_key() != p.credential_key()
        }) {
            self.notice = "Forget the saved password before changing the endpoint.";
            return;
        }
        let mut next = self.profiles.clone();
        let index = edit.index.unwrap_or(next.len());
        if index == next.len() {
            next.push(p);
        } else {
            next[index] = p;
        }
        if self.persist(next) {
            self.choose(index);
            self.home();
        }
    }

    fn modal(&mut self, kind: ModalKind) {
        self.modal = Some(Modal {
            kind,
            fields: [Text::new(""), Text::new("")],
        });
        self.focus = if kind == ModalKind::Trust {
            Action::Cancel
        } else {
            Action::Field(0)
        };
        self.notice = "";
        self.pressed = None;
    }

    fn close_modal(&mut self) {
        self.modal = None;
        self.focus = if self.view == View::Terminal {
            Action::End
        } else {
            Action::Vault
        };
        self.pressed = None;
    }

    fn run_work<F: FnOnce() -> Work + Send + 'static>(&mut self, work: F) {
        let (tx, rx) = mpsc::channel();
        self.job = Some(rx);
        self.notice = "Working...";
        thread::spawn(move || {
            let _ = tx.send(work());
        });
    }

    fn set_password(&mut self, backend: Backend) {
        let Some(profile) = self.profiles.get(self.chosen) else {
            return;
        };
        if profile.backend != Backend::Prompt && profile.backend != backend {
            self.notice = "Forget the current password before switching storage.";
            return;
        }
        if backend == Backend::Vault && self.vault.is_none() {
            let Some(state) = &self.state else { return };
            match secret::has_vault(state) {
                Ok(exists) => self.modal(ModalKind::Unlock(VaultUse::Store, !exists)),
                Err(e) => self.notice = e,
            }
        } else {
            self.modal(ModalKind::Set(backend));
        }
    }

    fn clear(&mut self, delete: bool) {
        let Some(p) = self.profiles.get(self.chosen) else {
            return;
        };
        match p.backend {
            Backend::Keyring => {
                let p = p.clone();
                self.run_work(move || {
                    Work::Cleared(secret::keyring(Keyring::Clear, &p).map(|_| ()), delete)
                });
            }
            Backend::Vault => {
                let Some(state) = &self.state else { return };
                match secret::vault_clear(state, p) {
                    Ok(()) => self.cleared(delete),
                    Err(e) => self.notice = e,
                }
            }
            Backend::Prompt => self.cleared(delete),
        }
    }

    fn cleared(&mut self, delete: bool) {
        let mut next = self.profiles.clone();
        if delete {
            next.remove(self.chosen);
        } else {
            next[self.chosen].backend = Backend::Prompt;
        }
        if self.persist(next) {
            let pos = self.chosen.min(self.profiles.len().saturating_sub(1));
            self.first = self.first.min(self.profiles.len().saturating_sub(3));
            self.choose(pos);
            if delete {
                self.home();
            } else {
                self.notice = "Password forgotten. SSH will ask when needed.";
            }
        }
    }

    fn connect(&mut self) {
        let Some(state) = &self.state else { return };
        let Some(p) = self.profiles.get(self.chosen) else {
            return;
        };
        match Session::start(state, p) {
            Ok(session) => {
                self.session = Some(session);
                self.open(View::Terminal, Action::End);
            }
            Err(_) => self.notice = "Cannot start SSH. Check OpenSSH and app data.",
        }
    }

    fn close_terminal(&mut self) {
        self.job = None;
        self.home();
    }

    fn reply(&mut self, response: &[u8]) {
        if let Some(request) = self.session.as_mut().and_then(|s| s.request.take()) {
            if request.answer(response).is_err() {
                self.notice = "SSH prompt closed. Reconnect to retry.";
            }
        }
    }

    fn poll_session(&mut self) -> bool {
        let Some(session) = &mut self.session else {
            return false;
        };
        let Ok(changed) = session.poll() else {
            self.close_terminal();
            self.notice = "SSH connection interrupted. Try again.";
            return true;
        };
        if self.busy() {
            return changed;
        }
        let Some(session) = &mut self.session else {
            return changed;
        };
        if session.status.is_some() && self.modal.is_some() {
            self.close_modal();
            return true;
        }
        if self.modal.is_some() || session.request.is_none() {
            return changed;
        }
        let request = session.request.as_ref();
        match request.map(|r| &r.prompt) {
            Some(Prompt::Trust { .. }) => self.modal(ModalKind::Trust),
            Some(Prompt::Password) if !session.cached_attempted => {
                session.cached_attempted = true;
                match self.profiles[self.chosen].backend {
                    Backend::Prompt => self.modal(ModalKind::Auth),
                    Backend::Keyring => {
                        let p = self.profiles[self.chosen].clone();
                        self.run_work(move || Work::Lookup(secret::keyring(Keyring::Lookup, &p)));
                    }
                    Backend::Vault if self.vault.is_some() => self.vault_password(),
                    Backend::Vault => {
                        let exists = self
                            .state
                            .as_ref()
                            .is_some_and(|s| secret::has_vault(s) == Ok(true));
                        if exists {
                            self.modal(ModalKind::Unlock(VaultUse::Connect, false));
                        } else {
                            self.manual("Saved password unavailable. Enter it to continue.");
                        }
                    }
                }
            }
            Some(Prompt::Password | Prompt::Key) => self.modal(ModalKind::Auth),
            Some(Prompt::Other) => {
                self.close_terminal();
                self.notice = "Unsupported SSH prompt. Try a key or normal password.";
            }
            None => {}
        }
        true
    }

    fn manual(&mut self, notice: &'static str) {
        self.modal(ModalKind::Auth);
        self.notice = notice;
    }

    fn vault_password(&mut self) {
        let retrieved = self
            .state
            .as_ref()
            .zip(self.vault.as_ref())
            .and_then(|(s, key)| {
                secret::vault_read(s, key, &self.profiles[self.chosen])
                    .ok()
                    .flatten()
            });
        if let Some(value) = retrieved {
            self.reply(value.as_bytes());
        } else {
            self.manual("Saved password unavailable. Enter it to continue.");
        }
    }

    fn poll_job(&mut self) -> bool {
        let Some(job) = &self.job else { return false };
        let work = match job.try_recv() {
            Ok(work) => work,
            Err(mpsc::TryRecvError::Empty) => return false,
            Err(mpsc::TryRecvError::Disconnected) => {
                self.job = None;
                self.notice = "Operation interrupted. Try again.";
                return true;
            }
        };
        self.job = None;
        self.notice = "";
        match work {
            Work::Unlocked(Ok(key), use_for) => {
                self.vault = Some(key);
                self.close_modal();
                match use_for {
                    VaultUse::Store => self.modal(ModalKind::Set(Backend::Vault)),
                    VaultUse::Connect => self.vault_password(),
                }
            }
            Work::Unlocked(Err(e), _) | Work::Saved(Err(e), _) => {
                self.notice = e;
                self.focus = Action::Field(0);
            }
            Work::Cleared(Err(e), _) => self.notice = e,
            Work::Saved(Ok(()), backend) => {
                let mut next = self.profiles.clone();
                next[self.chosen].backend = backend;
                self.close_modal();
                if self.persist(next) {
                    self.notice = "Password remembered on this device.";
                }
            }
            Work::Cleared(Ok(()), delete) => self.cleared(delete),
            Work::Lookup(Ok(Some(value))) => self.reply(value.as_bytes()),
            Work::Lookup(_) => self.manual("Keyring unavailable. Enter your password to continue."),
        }
        true
    }

    fn submit(&mut self) {
        let Some(modal) = &mut self.modal else { return };
        if modal.kind == ModalKind::Trust {
            self.close_modal();
            self.reply(b"yes");
            return;
        }
        if !secret::valid_secret(&modal.fields[0].value) {
            self.notice = "Enter a value without control characters.";
            self.focus = Action::Field(0);
            return;
        }
        if matches!(modal.kind, ModalKind::Unlock(_, true))
            && modal.fields[0].value.as_str() != modal.fields[1].value.as_str()
        {
            self.notice = "The passphrases do not match.";
            self.focus = Action::Field(1);
            return;
        }
        let value = std::mem::replace(&mut modal.fields[0], Text::new("")).value;
        modal.fields[1].clear();
        match modal.kind {
            ModalKind::Trust => {}
            ModalKind::Auth => {
                self.close_modal();
                self.reply(value.as_bytes());
            }
            ModalKind::Set(backend) => {
                let p = self.profiles[self.chosen].clone();
                if backend == Backend::Keyring {
                    self.run_work(move || {
                        Work::Saved(
                            secret::keyring(Keyring::Store(&value), &p).map(|_| ()),
                            backend,
                        )
                    });
                } else if let Some((state, key)) = self.state.clone().zip(self.vault.clone()) {
                    self.run_work(move || {
                        Work::Saved(secret::vault_write(&state, &key, &p, &value), backend)
                    });
                }
            }
            ModalKind::Unlock(use_for, create) => {
                if let Some(state) = self.state.clone() {
                    self.run_work(move || {
                        Work::Unlocked(secret::unlock(&state, &value, create), use_for)
                    });
                }
            }
        }
    }

    fn back(&mut self) {
        if self.busy() {
            if self.view == View::Terminal {
                self.close_terminal();
            }
            return;
        }
        if self.modal.is_some() {
            if self.view == View::Terminal {
                self.close_terminal();
                self.notice = "Connection canceled.";
            } else {
                self.close_modal();
                self.notice = "";
            }
            return;
        }
        match self.view {
            View::Home => self.quit = true,
            View::Edit => self.home(),
            View::Options => self.open(View::Edit, Action::Options),
            View::Passwords | View::Remove => self.open(View::Options, Action::Back),
            View::Terminal if self.keys => self.keys = false,
            View::Terminal => self.close_terminal(),
        }
    }

    fn action(&mut self, action: Action) {
        if self.busy() && !matches!(action, Action::Cancel | Action::End) {
            return;
        }
        self.focus = action;
        match action {
            Action::Exit => self.quit = true,
            Action::Add => self.edit(false),
            Action::Manage => self.edit(true),
            Action::Connect => self.connect(),
            Action::Host(pos) => {
                self.choose(pos);
                self.focus = Action::Connect;
            }
            Action::Prev => {
                self.choose(self.chosen.saturating_sub(3));
                self.focus = Action::Connect;
            }
            Action::Next => {
                self.choose(self.chosen + 3);
                self.focus = Action::Connect;
            }
            Action::Back | Action::Cancel => self.back(),
            Action::Options => self.open(View::Options, Action::Field(3)),
            Action::Field(_) => {}
            Action::Save => self.save_edit(),
            Action::Passwords => self.open(View::Passwords, Action::Keyring),
            Action::Remove => self.open(View::Remove, Action::Back),
            Action::Delete => self.clear(true),
            Action::Keyring => self.set_password(Backend::Keyring),
            Action::Vault => self.set_password(Backend::Vault),
            Action::Forget => self.clear(false),
            Action::Lock => {
                self.vault = None;
                self.notice = "Local vault locked.";
            }
            Action::Accept => self.submit(),
            Action::Manual => self.manual("Enter the SSH password just for this connection."),
            Action::End => self.close_terminal(),
            Action::Keys => self.keys = !self.keys,
            Action::Send(bytes) => {
                if let Some(session) = &mut self.session {
                    session.queue(bytes);
                }
                self.keys = false;
            }
        }
    }

    fn focused_text(&mut self) -> Option<(&mut Text, usize)> {
        let Action::Field(n) = self.focus else {
            return None;
        };
        if self.busy() {
            return None;
        }
        if let Some(modal) = &mut self.modal {
            return modal.fields.get_mut(n).map(|text| (text, MAX_SECRET));
        }
        let caps = [64, 254, 64, 5];
        self.edit
            .as_mut()?
            .fields
            .get_mut(n)
            .map(|text| (text, caps[n]))
    }

    fn tabs(&mut self, hits: &[Hit], reverse: bool) {
        if hits.is_empty() {
            return;
        }
        let len = hits.len();
        let next = hits.iter().position(|hit| hit.action == self.focus).map_or(
            if reverse { len - 1 } else { 0 },
            |pos| {
                if reverse {
                    (pos + len - 1) % len
                } else {
                    (pos + 1) % len
                }
            },
        );
        self.focus = hits[next].action;
    }

    fn key(&mut self, key: Keycode, mods: Mod, hits: &[Hit], repeat: bool) {
        let shift = mods.intersects(Mod::LSHIFTMOD | Mod::RSHIFTMOD);
        let ctrl = mods.intersects(Mod::LCTRLMOD | Mod::RCTRLMOD);
        if self.view == View::Terminal && key == Keycode::F10 && !repeat {
            self.close_terminal();
            return;
        }
        if key == Keycode::Escape
            && (self.view != View::Terminal || self.modal.is_some() || self.keys)
        {
            if !repeat {
                self.back();
            }
            return;
        }
        if self.busy() {
            return;
        }
        if self.view == View::Terminal && self.modal.is_none() && !self.keys {
            if let Some(session) = &mut self.session {
                if session.status.is_some()
                    && matches!(key, Keycode::Escape | Keycode::Return | Keycode::KpEnter)
                {
                    self.close_terminal();
                } else if shift && matches!(key, Keycode::PageUp | Keycode::PageDown) {
                    session.scroll(if key == Keycode::PageUp { 10 } else { -10 });
                } else if session.ready && session.status.is_none() {
                    if let Some(byte) = ctrl.then(|| ctrl_byte(key)).flatten() {
                        session.queue(&[byte]);
                    } else if let Some(bytes) =
                        terminal_key(key, session.screen().application_cursor())
                    {
                        session.queue(bytes);
                    }
                }
            }
            return;
        }
        if key == Keycode::Tab {
            if !repeat {
                self.tabs(hits, shift);
            }
            return;
        }
        if let Some((text, _)) = self.focused_text() {
            if matches!(key, Keycode::Return | Keycode::KpEnter) {
                if !repeat {
                    if self.modal.is_some() {
                        self.action(Action::Accept);
                    } else {
                        self.tabs(hits, false);
                    }
                }
            } else {
                text.key(key, ctrl);
            }
        } else if matches!(key, Keycode::Return | Keycode::KpEnter | Keycode::Space) {
            if !repeat && hits.iter().any(|h| h.action == self.focus) {
                self.action(self.focus);
            }
        } else if self.view == View::Home {
            match key {
                Keycode::Up if !self.profiles.is_empty() => {
                    self.choose(self.chosen.saturating_sub(1));
                }
                Keycode::Down if !self.profiles.is_empty() => self.choose(self.chosen + 1),
                _ => return,
            }
            self.focus = Action::Connect;
        }
    }

    fn event(&mut self, event: Event, hits: &[Hit], input_active: bool) -> bool {
        let mut dirty = false;
        let action_at = |x, y| {
            hits.iter()
                .find(|h| h.area.contains_point(Point::new(x, y)))
                .map(|h| h.action)
        };
        match event {
            Event::Quit { .. }
            | Event::Window {
                win_event: WindowEvent::Close,
                ..
            } => self.quit = true,
            Event::Window {
                win_event: WindowEvent::Exposed | WindowEvent::Shown,
                ..
            } => dirty = true,
            Event::Window {
                win_event: WindowEvent::Leave | WindowEvent::FocusLost,
                ..
            } => self.pressed = None,
            Event::KeyDown {
                keycode: Some(key),
                keymod,
                repeat,
                ..
            } => {
                self.key(key, keymod, hits, repeat);
                dirty = true;
            }
            Event::TextInput { mut text, .. } if input_active => {
                self.text(&text);
                text.zeroize();
                dirty = true;
            }
            Event::MouseButtonDown {
                x,
                y,
                mouse_btn: MouseButton::Left,
                ..
            } => self.pressed = action_at(x, y),
            Event::MouseMotion { x, y, .. }
                if self.pressed.is_some() && self.pressed != action_at(x, y) =>
            {
                self.pressed = None;
            }
            Event::MouseButtonUp {
                x,
                y,
                mouse_btn: MouseButton::Left,
                ..
            } => {
                if let Some(p) = self.pressed.take().filter(|a| Some(*a) == action_at(x, y)) {
                    self.action(p);
                    dirty = true;
                }
            }
            Event::MouseWheel { y, .. } if self.view == View::Terminal && self.modal.is_none() => {
                if let Some(s) = &mut self.session {
                    s.scroll(y.saturating_mul(3));
                }
                dirty = true;
            }
            Event::MouseWheel { y, .. } if self.view == View::Home && !self.profiles.is_empty() => {
                self.choose(
                    self.chosen
                        .saturating_add_signed(-(y.clamp(-64, 64) as isize)),
                );
                self.focus = Action::Connect;
                dirty = true;
            }
            _ => {}
        }
        dirty
    }
    fn text(&mut self, text: &str) {
        if let Some((field, cap)) = self.focused_text() {
            field.insert(text, cap);
        } else if self.view == View::Terminal && self.modal.is_none() && !self.busy() && !self.keys
        {
            if let Some(s) = &mut self.session {
                if s.ready && s.status.is_none() {
                    s.queue(text.as_bytes());
                }
            }
        }
    }
}

fn ctrl_byte(key: Keycode) -> Option<u8> {
    let n = i32::from(key);
    match n {
        97..=122 => u8::try_from(n - 96).ok(),
        32 | 64 => Some(0),
        91..=95 => u8::try_from(n - 64).ok(),
        _ => None,
    }
}

const fn terminal_key(key: Keycode, application: bool) -> Option<&'static [u8]> {
    Some(match key {
        Keycode::Return | Keycode::KpEnter => b"\r",
        Keycode::Backspace => b"\x7f",
        Keycode::Tab => b"\t",
        Keycode::Escape => b"\x1b",
        Keycode::Up if application => b"\x1bOA",
        Keycode::Down if application => b"\x1bOB",
        Keycode::Right if application => b"\x1bOC",
        Keycode::Left if application => b"\x1bOD",
        Keycode::Up => b"\x1b[A",
        Keycode::Down => b"\x1b[B",
        Keycode::Right => b"\x1b[C",
        Keycode::Left => b"\x1b[D",
        Keycode::Home => b"\x1b[H",
        Keycode::End => b"\x1b[F",
        Keycode::PageUp => b"\x1b[5~",
        Keycode::PageDown => b"\x1b[6~",
        Keycode::Insert => b"\x1b[2~",
        Keycode::Delete => b"\x1b[3~",
        Keycode::F1 => b"\x1bOP",
        Keycode::F2 => b"\x1bOQ",
        Keycode::F3 => b"\x1bOR",
        Keycode::F4 => b"\x1bOS",
        Keycode::F5 => b"\x1b[15~",
        Keycode::F6 => b"\x1b[17~",
        Keycode::F7 => b"\x1b[18~",
        Keycode::F8 => b"\x1b[19~",
        Keycode::F9 => b"\x1b[20~",
        Keycode::F11 => b"\x1b[23~",
        Keycode::F12 => b"\x1b[24~",
        _ => return None,
    })
}

pub fn run() -> DrawResult {
    let sdl = sdl2::init()?;
    let video = sdl.video()?;
    let build = || {
        video
            .window("Vitrallis SSH", WIDTH, HEIGHT)
            .position_centered()
            .borderless()
            .build()
            .map_err(|e| e.to_string())
    };
    let software = || {
        // SDL may otherwise back its software surface with a GL texture,
        // loading Mesa and its worker threads even on a software display.
        let _ = sdl2::hint::set("SDL_FRAMEBUFFER_ACCELERATION", "0");
        build()?
            .into_canvas()
            .software()
            .build()
            .map_err(|e| e.to_string())
    };
    // Respect an explicit software choice without first loading the GL stack.
    let mut canvas = if sdl2::hint::get("SDL_RENDER_DRIVER").as_deref() == Some("software") {
        software()?
    } else {
        build()?
            .into_canvas()
            .accelerated()
            .present_vsync()
            .build()
            .or_else(|_| software())?
    };
    canvas
        .set_logical_size(WIDTH, HEIGHT)
        .map_err(|e| e.to_string())?;
    let creator = canvas.texture_creator();
    let mut fonts = Fonts::new(&creator)?;
    let mut events = sdl.event_pump()?;
    let mut app = App::new();
    let mut hits = Vec::new();
    let mut dirty = true;
    let text_input = video.text_input();
    let mut input_active = false;
    let mut last_frame = Instant::now();

    while !app.quit {
        dirty |= app.poll_job();
        dirty |= app.poll_session();
        let capped = app.view == View::Terminal && app.modal.is_none();
        if dirty && (!capped || last_frame.elapsed() >= Duration::from_millis(25)) {
            hits = draw::frame(&app, &mut canvas, &mut fonts);
            canvas.present();
            last_frame = Instant::now();
            dirty = false;
        }
        let want_input = app.focused_text().is_some()
            || app.view == View::Terminal
                && app.modal.is_none()
                && !app.busy()
                && !app.keys
                && app
                    .session
                    .as_ref()
                    .is_some_and(|s| s.ready && s.status.is_none());
        if want_input != input_active {
            if want_input {
                text_input.start();
            } else {
                text_input.stop();
            }
            input_active = want_input;
        }
        let event =
            if dirty || app.busy() || app.session.as_ref().is_some_and(|s| s.status.is_none()) {
                // Poll only while connected/working. Backbuffer redraw is driven by
                // changes, bounded to one frame per event-loop iteration.
                events.wait_event_timeout(25)
            } else {
                Some(events.wait_event())
            };
        let Some(event) = event else { continue };
        dirty |= app.event(event, &hits, input_active);
    }
    Ok(())
}

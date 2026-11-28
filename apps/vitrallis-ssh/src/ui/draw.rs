use super::{
    gfx::{fill, logo, outline, terminal},
    Action, App, Backend, Canvas, Color, Fonts, Hit, Modal, ModalKind, Prompt, Rect, Text,
    VaultUse, View, Window, BG, INK, LINE, MINT, MUTED, PANEL, SELECTED, WARN, WIDTH,
};

#[derive(Clone, Copy)]
enum Tone {
    Normal,
    Primary,
    Danger,
    Quiet,
}

struct Frame<'a, 'font> {
    app: &'a App,
    canvas: &'a mut Canvas<Window>,
    fonts: &'a mut Fonts<'font>,
    hits: Vec<Hit>,
}

impl Frame<'_, '_> {
    fn label(&mut self, x: i32, y: i32, content: &str, width: i32, color: Color) {
        self.fonts
            .body
            .text(self.canvas, x, y, content, width, color);
    }

    fn heading(&mut self, x: i32, y: i32, content: &str, width: i32) {
        self.fonts
            .title
            .text(self.canvas, x, y, content, width, INK);
    }

    fn button(&mut self, area: Rect, action: Action, label: &str, tone: Tone) {
        let (background, foreground, border) = match tone {
            Tone::Normal => (PANEL, INK, LINE),
            Tone::Primary => (MINT, BG, MINT),
            Tone::Danger => (PANEL, WARN, Color::RGB(116, 73, 72)),
            Tone::Quiet => (BG, MUTED, LINE),
        };
        fill(self.canvas, area, background);
        outline(self.canvas, area, border);
        if self.app.focus == action {
            outline(
                self.canvas,
                Rect::new(
                    area.x() + 2,
                    area.y() + 2,
                    area.width() - 4,
                    area.height() - 4,
                ),
                if matches!(tone, Tone::Primary) {
                    BG
                } else {
                    MINT
                },
            );
        }
        let w = i32::try_from(area.width()).unwrap_or(0);
        let h = i32::try_from(area.height()).unwrap_or(0);
        let text_width = self.fonts.body.measure(label);
        self.label(
            area.x() + (w - text_width).max(0) / 2,
            area.y() + (h - 18) / 2,
            label,
            w,
            foreground,
        );
        self.hits.push(Hit { area, action });
    }

    fn rule(&mut self, y: i32) {
        fill(self.canvas, Rect::new(16, y, 448, 1), LINE);
    }

    fn banner(&mut self, fallback: &str) {
        if self.app.notice.is_empty() {
            self.label(16, 199, fallback, 448, MUTED);
        } else {
            self.label(16, 199, self.app.notice, 448, WARN);
        }
    }

    fn footer(
        &mut self,
        left: (Action, &str),
        mid: Option<(Action, &str)>,
        right: Option<(Action, &str, Tone)>,
    ) {
        self.rule(220);
        self.button(Rect::new(16, 227, 105, 39), left.0, left.1, Tone::Quiet);
        if let Some((action, text)) = mid {
            self.button(Rect::new(129, 227, 160, 39), action, text, Tone::Normal);
        }
        if let Some((action, text, tone)) = right {
            self.button(Rect::new(301, 227, 163, 39), action, text, tone);
        }
    }

    fn intro(&mut self, category: &str, title: &str) {
        self.label(16, 7, category, 448, MINT);
        self.heading(16, 24, title, 448);
        self.rule(54);
    }

    fn field(&mut self, y: i32, name: &str, which: usize, text: &Text, mask: bool, hint: &str) {
        let area = Rect::new(121, y, 343, 39);
        let action = Action::Field(which);
        let selected = self.app.focus == action;
        self.label(16, y + 10, name, 103, if selected { INK } else { MUTED });
        fill(
            self.canvas,
            area,
            if selected && text.all {
                SELECTED
            } else {
                PANEL
            },
        );
        outline(self.canvas, area, if selected { MINT } else { LINE });
        if selected {
            fill(
                self.canvas,
                Rect::new(area.x(), area.y(), 3, area.height()),
                MINT,
            );
        }
        let mut left = 0;
        let mut caret = 0;
        let mut shown = String::new();
        if text.value.is_empty() && !selected {
            self.label(132, y + 10, hint, 318, MUTED);
        } else {
            for (at, ch) in text.value.char_indices() {
                let ch = if mask { '*' } else { ch };
                if at < text.at {
                    caret += self.fonts.body.advance(ch);
                }
                shown.push(ch);
            }
            let mut end = 0;
            if caret > 306 {
                for (i, ch) in shown.char_indices() {
                    if caret - left <= 306 {
                        end = i;
                        break;
                    }
                    left += self.fonts.body.advance(ch);
                }
            }
            self.label(132, y + 10, &shown[end..], 319, INK);
            if selected && !text.all {
                fill(
                    self.canvas,
                    Rect::new(132 + caret - left, y + 9, 1, 20),
                    MINT,
                );
            }
        }
        self.hits.push(Hit { area, action });
    }

    fn home(&mut self) {
        logo(self.canvas, 16, 10);
        self.heading(54, 12, "Vitrallis SSH", 280);
        self.button(Rect::new(388, 8, 76, 40), Action::Exit, "Exit", Tone::Quiet);
        self.rule(53);
        if self.app.state.is_none() {
            self.heading(16, 95, "Can't open saved hosts", 440);
            self.banner("");
            return;
        }
        if self.app.profiles.is_empty() {
            self.heading(16, 88, "No saved hosts yet", 440);
            self.label(
                16,
                122,
                "Add a host once, then connect from this screen.",
                448,
                MUTED,
            );
            self.banner("Passwords are optional.");
            self.rule(220);
            self.button(
                Rect::new(301, 227, 163, 39),
                Action::Add,
                "+ Add host",
                Tone::Primary,
            );
            return;
        }
        let paged = self.app.profiles.len() > 3;
        let width = if paged { 390 } else { 448 };
        for (row, (index, profile)) in self
            .app
            .profiles
            .iter()
            .enumerate()
            .skip(self.app.first)
            .take(3)
            .enumerate()
        {
            let action = Action::Host(index);
            let y = 59 + 46 * i32::try_from(row).unwrap_or(0);
            let area = Rect::new(16, y, width, 43);
            let chosen = index == self.app.chosen;
            fill(self.canvas, area, if chosen { SELECTED } else { PANEL });
            outline(
                self.canvas,
                area,
                if self.app.focus == action { MINT } else { LINE },
            );
            if chosen {
                fill(self.canvas, Rect::new(16, y, 4, 43), MINT);
            }
            self.label(
                27,
                y + 2,
                &profile.label,
                i32::try_from(width).unwrap_or(0) - 28,
                INK,
            );
            let remote = if profile.port == 22 {
                format!("{}@{}", profile.user, profile.host)
            } else if profile.host.contains(':') {
                format!("{}@[{}]:{}", profile.user, profile.host, profile.port)
            } else {
                format!("{}@{}:{}", profile.user, profile.host, profile.port)
            };
            self.label(
                27,
                y + 20,
                &remote,
                i32::try_from(width).unwrap_or(0) - 28,
                MUTED,
            );
            self.hits.push(Hit { area, action });
        }
        if paged {
            if self.app.first > 0 {
                self.button(Rect::new(414, 59, 50, 43), Action::Prev, "Up", Tone::Quiet);
            }
            if self.app.first + 3 < self.app.profiles.len() {
                self.button(
                    Rect::new(414, 151, 50, 43),
                    Action::Next,
                    "Down",
                    Tone::Quiet,
                );
            }
        }
        self.banner("Up / Down to choose  |  Enter to connect");
        self.footer(
            (Action::Add, "+ Add host"),
            Some((Action::Manage, "Manage")),
            Some((Action::Connect, "Connect", Tone::Primary)),
        );
    }

    fn edit(&mut self) {
        let Some(edit) = &self.app.edit else { return };
        self.intro(
            "SAVED HOSTS",
            if edit.index.is_some() {
                "Edit host"
            } else {
                "Add host"
            },
        );
        for (i, (name, hint)) in [
            ("Label", "Name for this device"),
            ("Host", "Hostname or IP"),
            ("Username", "Remote login"),
        ]
        .iter()
        .enumerate()
        {
            self.field(
                60 + i32::try_from(i).unwrap_or(0) * 45,
                name,
                i,
                &edit.fields[i],
                false,
                hint,
            );
        }
        self.banner("Tab to move between fields and actions.");
        self.footer(
            (Action::Back, "Cancel"),
            Some((Action::Options, "Options")),
            Some((Action::Save, "Save host", Tone::Primary)),
        );
    }

    fn options(&mut self) {
        let Some(edit) = &self.app.edit else { return };
        self.intro("SAVED HOSTS", "Host options");
        self.field(62, "Port", 3, &edit.fields[3], false, "22");
        if edit.index.is_some() {
            self.button(
                Rect::new(16, 112, 215, 43),
                Action::Passwords,
                "Password storage",
                Tone::Normal,
            );
            self.button(
                Rect::new(249, 112, 215, 43),
                Action::Remove,
                "Remove host",
                Tone::Danger,
            );
        } else {
            self.label(
                16,
                119,
                "Save the host to set up password storage.",
                448,
                MUTED,
            );
        }
        self.banner("The standard SSH port is 22.");
        self.footer(
            (Action::Back, "Back"),
            None,
            Some((Action::Save, "Save host", Tone::Primary)),
        );
    }

    fn passwords(&mut self) {
        let p = &self.app.profiles[self.app.chosen];
        self.intro("HOST OPTIONS", "Password storage");
        let current = match p.backend {
            Backend::Prompt => "Current setting: Ask when needed",
            Backend::Keyring => "Current setting: System keyring",
            Backend::Vault => "Current setting: Encrypted local vault",
        };
        self.label(16, 61, current, 448, INK);
        self.label(
            16,
            86,
            "Optional. If you use SSH keys, you can leave this off.",
            448,
            MUTED,
        );
        self.button(
            Rect::new(16, 118, 215, 45),
            Action::Keyring,
            "System keyring",
            Tone::Normal,
        );
        self.button(
            Rect::new(249, 118, 215, 45),
            Action::Vault,
            "Local vault",
            Tone::Normal,
        );
        self.banner("A local vault unlocks once per app session.");
        self.footer(
            (Action::Back, "Back"),
            self.app
                .vault
                .is_some()
                .then_some((Action::Lock, "Lock vault")),
            (p.backend != Backend::Prompt).then_some((
                Action::Forget,
                "Forget password",
                Tone::Danger,
            )),
        );
    }

    fn remove(&mut self) {
        self.intro("HOST OPTIONS", "Remove this host?");
        self.heading(16, 84, &self.app.profiles[self.app.chosen].label, 448);
        self.label(
            16,
            125,
            "Removes the profile and its remembered password.",
            448,
            MUTED,
        );
        self.label(16, 149, "Verified host keys are kept.", 448, MUTED);
        self.banner("");
        self.footer(
            (Action::Back, "Cancel"),
            None,
            Some((Action::Delete, "Remove host", Tone::Danger)),
        );
    }

    fn modal_title(&self, kind: ModalKind) -> &'static str {
        match kind {
            ModalKind::Trust => "Verify server identity",
            ModalKind::Auth
                if self
                    .app
                    .session
                    .as_ref()
                    .and_then(|s| s.request.as_ref())
                    .is_some_and(|r| r.prompt == Prompt::Key) =>
            {
                "Unlock SSH key"
            }
            ModalKind::Auth
                if self
                    .app
                    .session
                    .as_ref()
                    .is_some_and(|s| s.password_requests > 1) =>
            {
                "Try SSH password again"
            }
            ModalKind::Auth => "Enter SSH password",
            ModalKind::Set(_) => "Remember SSH password",
            ModalKind::Unlock(_, true) => "Create local vault",
            ModalKind::Unlock(_, false) => "Unlock local vault",
        }
    }

    fn modal(&mut self, modal: &Modal) {
        let profile = &self.app.profiles[self.app.chosen];
        let title = self.modal_title(modal.kind);
        self.intro(&profile.label, title);
        if modal.kind == ModalKind::Trust {
            if let Some(Prompt::Trust {
                algorithm,
                fingerprint,
            }) = self
                .app
                .session
                .as_ref()
                .and_then(|s| s.request.as_ref())
                .map(|r| &r.prompt)
            {
                self.label(
                    16,
                    64,
                    &format!("{}  |  Port {}  |  {algorithm}", profile.host, profile.port),
                    448,
                    MUTED,
                );
                self.fonts
                    .term
                    .text(self.canvas, 16, 95, fingerprint, 448, MINT);
            }
            self.label(
                16,
                129,
                "Compare this fingerprint with your server admin.",
                448,
                INK,
            );
            self.label(
                16,
                153,
                "Only trust it if the entire fingerprint matches.",
                448,
                MUTED,
            );
            self.banner("");
            self.footer(
                (Action::Cancel, "Cancel"),
                None,
                Some((Action::Accept, "Trust & connect", Tone::Primary)),
            );
            return;
        }
        let create = matches!(modal.kind, ModalKind::Unlock(_, true));
        let passphrase = matches!(modal.kind, ModalKind::Unlock(..)) || title == "Unlock SSH key";
        let purpose = match modal.kind {
            ModalKind::Unlock(_, true) => "Choose a strong passphrase of at least 12 characters.",
            ModalKind::Unlock(_, false) => "Keeps passwords available until you exit or lock.",
            ModalKind::Set(Backend::Vault) => "Stores the password in the encrypted local vault.",
            ModalKind::Set(_) => "Stores the password in your system keyring.",
            _ => "This value is used only for this connection.",
        };
        self.label(16, 68, purpose, 448, MUTED);
        self.field(
            96,
            if passphrase { "Passphrase" } else { "Password" },
            0,
            &modal.fields[0],
            true,
            "",
        );
        if create {
            self.field(143, "Repeat", 1, &modal.fields[1], true, "");
        }
        self.banner("");
        let middle = matches!(modal.kind, ModalKind::Unlock(VaultUse::Connect, false))
            .then_some((Action::Manual, "Use SSH password"));
        let done = match modal.kind {
            ModalKind::Set(_) => "Remember",
            ModalKind::Unlock(_, true) => "Create vault",
            ModalKind::Unlock(_, false) => "Unlock",
            _ => "Continue",
        };
        self.footer(
            (Action::Cancel, "Cancel"),
            middle,
            Some((Action::Accept, done, Tone::Primary)),
        );
    }

    fn terminal(&mut self) {
        let Some(session) = &self.app.session else {
            return;
        };
        let ended = session.status.is_some();
        terminal(
            self.canvas,
            &mut self.fonts.term,
            session.screen(),
            session.ready && !ended,
        );
        fill(self.canvas, Rect::new(0, 0, WIDTH, 38), PANEL);
        if let Some(profile) = self.app.profiles.get(self.app.chosen) {
            self.label(10, 9, &profile.label, 224, INK);
        }
        if self.app.busy() {
            self.label(236, 9, "Keyring...", 93, MUTED);
        }
        if !ended && !session.ready && !self.app.busy() {
            self.label(284, 9, "Connecting...", 110, MUTED);
        }
        if session.ready && !ended {
            self.button(
                Rect::new(328, 1, 64, 36),
                Action::Keys,
                if self.app.keys { "Hide" } else { "Keys" },
                Tone::Quiet,
            );
        }
        self.button(
            Rect::new(399, 1, 81, 36),
            Action::End,
            if ended { "Back" } else { "End F10" },
            Tone::Quiet,
        );
        if ended {
            let transcript = session.screen().contents();
            let reason = if session.status.is_some_and(|s| s.success()) {
                "Session closed."
            } else if !session.ready && transcript.contains("Host key verification failed.") {
                if transcript.contains("has changed") || transcript.contains("strict checking") {
                    "Host key changed. Connection blocked."
                } else {
                    "Host key could not be verified."
                }
            } else if !session.ready && transcript.contains("Permission denied") {
                "Authentication failed. Reconnect to try again."
            } else if !session.ready && transcript.contains("Connection refused") {
                "Connection refused. Check the host and port."
            } else {
                "SSH ended. Review the message above."
            };
            fill(self.canvas, Rect::new(0, 0, 395, 38), PANEL);
            self.label(
                10,
                9,
                reason,
                380,
                if reason == "Session closed." {
                    MUTED
                } else {
                    WARN
                },
            );
        }
        if self.app.keys && !ended {
            fill(self.canvas, Rect::new(0, 38, WIDTH, 50), PANEL);
            for (i, (text, bytes)) in [
                ("Esc", &b"\x1b"[..]),
                ("Ctrl+C", &b"\x03"[..]),
                ("Tab", &b"\t"[..]),
                ("Up", &b"\x1b[A"[..]),
                ("Down", &b"\x1b[B"[..]),
                ("Enter", &b"\r"[..]),
            ]
            .into_iter()
            .enumerate()
            {
                self.button(
                    Rect::new(8 + i32::try_from(i).unwrap_or(0) * 78, 42, 74, 42),
                    Action::Send(bytes),
                    text,
                    Tone::Quiet,
                );
            }
        }
    }
}

pub(super) fn frame(app: &App, canvas: &mut Canvas<Window>, fonts: &mut Fonts<'_>) -> Vec<Hit> {
    canvas.set_draw_color(BG);
    canvas.clear();
    let mut frame = Frame {
        app,
        canvas,
        fonts,
        hits: Vec::with_capacity(12),
    };
    if let Some(modal) = &app.modal {
        frame.modal(modal);
    } else {
        match app.view {
            View::Home => frame.home(),
            View::Edit => frame.edit(),
            View::Options => frame.options(),
            View::Passwords => frame.passwords(),
            View::Remove => frame.remove(),
            View::Terminal => frame.terminal(),
        }
    }
    frame.hits
}

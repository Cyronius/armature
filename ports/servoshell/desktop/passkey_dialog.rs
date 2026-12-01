/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use std::mem;
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::time::{Duration, Instant};

use egui::{Button, Color32, Context, Id, Key, Modal, ProgressBar, TextEdit, Ui};
use servo::{
    EmbedderControlId, WebAuthnError, WebAuthnOperation, WebAuthnPrompt, WebAuthnRequest,
    WebAuthnResponse,
};
use zeroize::{Zeroize, Zeroizing};
use zxcvbn::Score;

use crate::desktop::passkeys::{
    MIN_PASSPHRASE_SCORE, PasskeyStore, UnlockedPasskeys, VaultError, passphrase_strength,
};

pub(crate) struct PasskeyDialog {
    prompt: Option<WebAuthnPrompt>,
    form: PasskeyForm,
}

struct PasskeyForm {
    store: Option<PasskeyStore>,
    deadline: Option<Instant>,
    setup: bool,
    passphrase: Zeroizing<String>,
    strength: Option<Score>,
    confirmation: Zeroizing<String>,
    pending: Option<Receiver<Result<UnlockedPasskeys, VaultError>>>,
    unlocked: Option<UnlockedPasskeys>,
    account: Option<usize>,
    message: Option<&'static str>,
}

impl PasskeyDialog {
    pub(super) fn new(prompt: WebAuthnPrompt) -> Self {
        let opts = servo::opts::get();
        let store = opts
            .config_dir
            .as_deref()
            .filter(|_| !opts.temporary_storage)
            .map(PasskeyStore::new);
        Self {
            form: PasskeyForm::new(prompt.request(), store),
            prompt: Some(prompt),
        }
    }

    pub(super) fn id(&self) -> Option<EmbedderControlId> {
        self.prompt.as_ref().map(WebAuthnPrompt::id)
    }

    pub(super) fn update(&mut self, ctx: &Context) -> bool {
        let Some(prompt) = &self.prompt else {
            return false;
        };
        let id = Id::new(("passkeys", prompt.id().pipeline_id, prompt.id().index.0));
        if let Some(result) = self.form.update(ctx, id, prompt.request()) {
            self.prompt.take().unwrap().respond(result);
            return false;
        }
        true
    }
}

impl PasskeyForm {
    fn new(request: &WebAuthnRequest, store: Option<PasskeyStore>) -> Self {
        let initialized = store.as_ref().map(PasskeyStore::is_initialized);
        let setup = matches!(initialized, Some(Ok(false)));
        let unavailable = matches!(initialized, Some(Err(_)));
        let deadline = match request {
            WebAuthnRequest::Credential { timeout_ms, .. } => {
                Some(Instant::now() + Duration::from_millis(u64::from(*timeout_ms)))
            },
            WebAuthnRequest::Setup => None,
        };
        Self {
            store: store.filter(|_| !unavailable),
            deadline,
            setup,
            passphrase: Zeroizing::default(),
            strength: None,
            confirmation: Zeroizing::default(),
            pending: None,
            unlocked: None,
            account: None,
            message: unavailable.then_some("Armature could not open the passkey vault."),
        }
    }

    fn poll_vault(&mut self, ctx: &Context) {
        let Some(pending) = &self.pending else {
            return;
        };
        let result = match pending.try_recv() {
            Ok(result) => result,
            Err(TryRecvError::Empty) => {
                ctx.request_repaint_after(Duration::from_millis(100));
                return;
            },
            Err(TryRecvError::Disconnected) => Err(VaultError::Unavailable),
        };
        self.pending = None;
        ctx.request_repaint();
        let result = result.and_then(|mut unlocked| {
            if self.setup {
                unlocked.finish_setup()?;
                self.setup = false;
            }
            Ok(unlocked)
        });
        match result {
            Ok(unlocked) => self.unlocked = Some(unlocked),
            Err(VaultError::Locked) => self.message = Some("The passphrase was incorrect."),
            Err(VaultError::WeakPassphrase) => {
                self.message =
                    Some("That passphrase is too easy to guess. Try something less predictable.");
            },
            Err(VaultError::AlreadyInitialized) => {
                self.setup = false;
                self.message = Some("Passkeys were already set up for this profile.");
            },
            Err(VaultError::Unavailable) => {
                self.message = Some("Armature could not open the passkey vault.");
            },
        }
    }

    fn open_vault(&mut self, ctx: &Context) {
        if self.setup && *self.passphrase != *self.confirmation {
            self.message = Some("The passphrases must match.");
            return;
        }
        let Some(store) = self.store.clone() else {
            return;
        };
        let (sender, receiver) = mpsc::channel();
        let passphrase = mem::take(&mut self.passphrase);
        self.strength = None;
        self.confirmation.zeroize();
        self.message = None;
        let setup = self.setup;
        let repaint = ctx.clone();
        let spawned = std::thread::Builder::new()
            .name("PasskeyVault".to_owned())
            .spawn(move || {
                let result = if setup {
                    store.prepare_setup(&passphrase)
                } else {
                    store.unlock(&passphrase)
                };
                let _ = sender.send(result);
                repaint.request_repaint();
            });
        if spawned.is_ok() {
            self.pending = Some(receiver);
        } else {
            self.message = Some("Armature could not open the passkey vault.");
        }
    }

    fn show_strength(&self, ui: &mut Ui, width: f32) {
        let (label, color) = match self.strength {
            None => ("Passphrase strength", Color32::TRANSPARENT),
            Some(Score::Zero | Score::One) => ("Weak", Color32::from_rgb(214, 75, 75)),
            Some(Score::Two) => ("Fair", Color32::from_rgb(220, 114, 42)),
            Some(Score::Three) => ("Strong", Color32::from_rgb(211, 169, 36)),
            Some(_) => ("Very strong", Color32::from_rgb(54, 151, 90)),
        };
        let fill = self
            .strength
            .map_or(0.0, |score| f32::from(u8::from(score).max(1)) / 4.0);
        ui.add(
            ProgressBar::new(fill)
                .desired_width(width)
                .desired_height(6.0)
                .fill(color),
        );
        ui.label(label);
    }

    fn update(
        &mut self,
        ctx: &Context,
        id: Id,
        request: &WebAuthnRequest,
    ) -> Option<Result<WebAuthnResponse, WebAuthnError>> {
        if let Some(deadline) = self.deadline {
            let Some(remaining) = deadline.checked_duration_since(Instant::now()) else {
                return Some(Err(WebAuthnError::NotAllowed));
            };
            ctx.request_repaint_after(remaining);
        }
        let mut open_vault = false;
        let mut submit = false;
        let mut cancel = false;
        let mut finish_setup = false;
        Modal::new(id).show(ctx, |ui| {
            ui.set_max_width(360.0);
            ui.heading(if self.setup {
                "Set up passkeys"
            } else {
                "Passkeys"
            });
            if let WebAuthnRequest::Credential { origin, rp_id, .. } = request {
                ui.label(origin);
                ui.label(format!("Passkey for {rp_id}"));
            }
            if self.store.is_none() {
                if self.message.is_none() {
                    ui.label("Passkeys require a persistent browser profile.");
                }
            } else if self.pending.is_some() {
                ui.spinner();
            } else if let WebAuthnRequest::Setup = request
                && !self.setup
            {
                ui.label("Passkeys are set up for this profile.");
                finish_setup = ui.button("Done").clicked();
            } else if self.unlocked.is_none() {
                if self.setup {
                    ui.label("Fair or better is accepted. Strong or very strong is recommended.");
                } else {
                    ui.label("Enter your passkey vault passphrase.");
                }
                let passphrase = ui.add(
                    TextEdit::singleline(&mut *self.passphrase)
                        .password(true)
                        .hint_text("Passphrase"),
                );
                if self.setup {
                    if passphrase.changed() {
                        self.strength = (!self.passphrase.is_empty())
                            .then(|| passphrase_strength(&self.passphrase));
                    }
                    self.show_strength(ui, passphrase.rect.width());
                    ui.add(
                        TextEdit::singleline(&mut *self.confirmation)
                            .password(true)
                            .hint_text("Confirm passphrase"),
                    );
                }
                let can_open = !self.setup
                    || self
                        .strength
                        .is_some_and(|score| score >= MIN_PASSPHRASE_SCORE);
                open_vault = ui
                    .add_enabled(
                        can_open,
                        Button::new(if self.setup { "Set up" } else { "Unlock" }),
                    )
                    .clicked();
            } else if let (
                Some(unlocked),
                WebAuthnRequest::Credential {
                    rp_id, operation, ..
                },
            ) = (&self.unlocked, request)
            {
                match operation {
                    WebAuthnOperation::Create { user_name, .. } => {
                        ui.label(format!("Save a passkey for {user_name}?"));
                        submit = ui.button("Create passkey").clicked();
                    },
                    WebAuthnOperation::Get {
                        allow_credentials, ..
                    } => {
                        let accounts = unlocked.matching_accounts(rp_id, allow_credentials);
                        if accounts.is_empty() {
                            ui.label("This profile has no matching passkey.");
                        } else {
                            ui.label("Choose an account.");
                            for (index, name) in accounts {
                                ui.radio_value(&mut self.account, Some(index), name);
                            }
                            submit = ui
                                .add_enabled(self.account.is_some(), Button::new("Sign in"))
                                .clicked();
                        }
                    },
                }
            }
            if let Some(message) = self.message {
                ui.label(message);
            }
            cancel =
                ui.button("Cancel").clicked() || ui.input(|input| input.key_pressed(Key::Escape));
        });
        if cancel {
            return Some(Err(WebAuthnError::NotAllowed));
        }
        if finish_setup {
            return Some(Ok(WebAuthnResponse::SetupComplete));
        }
        if open_vault {
            self.open_vault(ctx);
        }
        self.poll_vault(ctx);
        if submit
            && let Some(unlocked) = &mut self.unlocked
            && let WebAuthnRequest::Credential {
                rp_id,
                operation,
                client_data_hash,
                ..
            } = request
        {
            let result = match operation {
                WebAuthnOperation::Create { .. } => unlocked.create(rp_id, operation),
                WebAuthnOperation::Get {
                    allow_credentials, ..
                } => self
                    .account
                    .ok_or(WebAuthnError::NotAllowed)
                    .and_then(|account| {
                        unlocked.sign(rp_id, allow_credentials, account, client_data_hash)
                    }),
            };
            return Some(result);
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use accesskit::{Action, ActionRequest, NodeId, Role, TreeUpdate};
    use egui::{Event, Pos2, RawInput, Rect, Vec2};

    use super::*;

    fn action(tree: &TreeUpdate, target_node: NodeId, action: Action) -> Event {
        Event::AccessKitActionRequest(ActionRequest {
            action,
            target_tree: tree.tree_id,
            target_node,
            data: None,
        })
    }

    fn button(tree: &TreeUpdate, label: &str) -> NodeId {
        tree.nodes
            .iter()
            .find(|(_, node)| node.role() == Role::Button && node.label() == Some(label))
            .unwrap_or_else(|| panic!("button {label} was not shown"))
            .0
    }

    #[test]
    fn passkey_dialog_offers_setup_for_registration_and_settings() {
        let registration = WebAuthnRequest::Credential {
            origin: "https://example.com".into(),
            rp_id: "example.com".into(),
            client_data_hash: [0; 32],
            timeout_ms: 30_000,
            operation: WebAuthnOperation::Create {
                user_handle: vec![1],
                user_name: "Test account".into(),
                algorithms: vec![-7],
                exclude_credentials: vec![],
                discoverable: true,
                require_discoverable: true,
                require_user_verification: true,
            },
        };
        for request in [registration, WebAuthnRequest::Setup] {
            let profile = tempfile::tempdir().unwrap();
            let store = PasskeyStore::new(profile.path());
            let mut form = PasskeyForm::new(&request, Some(store.clone()));
            let ctx = Context::default();
            ctx.enable_accesskit();
            let mut frame = |events| {
                let mut result = None;
                let output = ctx.run_ui(
                    RawInput {
                        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(800.0, 600.0))),
                        events,
                        ..Default::default()
                    },
                    |ui| result = form.update(ui.ctx(), Id::new("test-passkey-dialog"), &request),
                );
                (output.platform_output.accesskit_update.unwrap(), result)
            };

            let (tree, result) = frame(vec![]);
            assert!(result.is_none());
            assert!(
                tree.nodes
                    .iter()
                    .any(|(_, node)| node.value() == Some("Set up passkeys"))
            );
            assert!(!store.is_initialized().unwrap());
            let mut fields: Vec<_> = tree
                .nodes
                .iter()
                .filter(|(_, node)| node.role() == Role::PasswordInput)
                .collect();
            fields.sort_by(|(_, a), (_, b)| {
                a.bounds().unwrap().y0.total_cmp(&b.bounds().unwrap().y0)
            });
            assert_eq!(fields.len(), 2);
            frame(vec![action(&tree, fields[0].0, Action::Focus)]);
            let (weak_tree, _) = frame(vec![Event::Text("5738".into())]);
            assert!(
                weak_tree
                    .nodes
                    .iter()
                    .any(|(_, node)| node.value() == Some("Weak"))
            );
            assert!(
                weak_tree
                    .nodes
                    .iter()
                    .any(|(_, node)| { node.label() == Some("Set up") && node.is_disabled() })
            );
            let (fair_tree, _) = frame(vec![Event::Text("264".into())]);
            assert!(
                fair_tree
                    .nodes
                    .iter()
                    .any(|(_, node)| node.value() == Some("Fair"))
            );
            frame(vec![action(&tree, fields[1].0, Action::Focus)]);
            frame(vec![Event::Text("5738264".into())]);
            let (tree, _) = frame(vec![]);
            let (_, result) = frame(vec![action(&tree, button(&tree, "Set up"), Action::Click)]);
            assert!(result.is_none());
            let deadline = Instant::now() + Duration::from_secs(5);
            while !store.is_initialized().unwrap() {
                assert!(Instant::now() < deadline, "passkey setup did not finish");
                frame(vec![]);
                std::thread::sleep(Duration::from_millis(5));
            }
            let (tree, _) = frame(vec![]);
            let label = if matches!(request, WebAuthnRequest::Setup) {
                "Done"
            } else {
                "Create passkey"
            };
            let (_, result) = frame(vec![action(&tree, button(&tree, label), Action::Click)]);
            match request {
                WebAuthnRequest::Setup => {
                    assert!(matches!(result, Some(Ok(WebAuthnResponse::SetupComplete))))
                },
                WebAuthnRequest::Credential { .. } => {
                    assert!(matches!(result, Some(Ok(WebAuthnResponse::Created { .. }))))
                },
            }
        }
    }
}

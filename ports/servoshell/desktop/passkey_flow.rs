/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! The steps of a passkey prompt (set up or unlock the vault, then create a passkey or choose
//! an account), kept apart from whatever draws them. The web chrome draws them.

use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use servo::{WebAuthnError, WebAuthnOperation, WebAuthnRequest, WebAuthnResponse};
use zeroize::Zeroizing;
use zxcvbn::Score;

use crate::desktop::passkeys::{
    MIN_PASSPHRASE_SCORE, PasskeyStore, UnlockedPasskeys, VaultError, passphrase_strength,
};

pub(crate) struct PasskeyFlow {
    store: Option<PasskeyStore>,
    deadline: Option<Instant>,
    setup: bool,
    strength: Option<Score>,
    pending: Option<Receiver<Result<UnlockedPasskeys, VaultError>>>,
    unlocked: Option<UnlockedPasskeys>,
    message: Option<&'static str>,
}

impl PasskeyFlow {
    pub(super) fn new(request: &WebAuthnRequest, store: Option<PasskeyStore>) -> Self {
        let initialized = store.as_ref().map(PasskeyStore::is_initialized);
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
            setup: matches!(initialized, Some(Ok(false))),
            strength: None,
            pending: None,
            unlocked: None,
            message: unavailable.then_some("Armature could not open the passkey vault."),
        }
    }

    /// The flow for the profile Armature is running with, if it keeps data between runs.
    pub(crate) fn for_profile(request: &WebAuthnRequest) -> Self {
        let opts = servo::opts::get();
        let store = opts
            .config_dir
            .as_deref()
            .filter(|_| !opts.temporary_storage)
            .map(PasskeyStore::new);
        Self::new(request, store)
    }

    fn stage(&self, request: &WebAuthnRequest) -> &'static str {
        if self.store.is_none() {
            return "unavailable";
        }
        if self.pending.is_some() {
            return "working";
        }
        if matches!(request, WebAuthnRequest::Setup) && !self.setup {
            return "ready";
        }
        let Some(unlocked) = &self.unlocked else {
            return if self.setup { "setup" } else { "unlock" };
        };
        match request {
            WebAuthnRequest::Credential {
                operation: WebAuthnOperation::Create { .. },
                ..
            } => "create",
            WebAuthnRequest::Credential {
                rp_id,
                operation:
                    WebAuthnOperation::Get {
                        allow_credentials, ..
                    },
                ..
            } if !unlocked
                .matching_accounts(rp_id, allow_credentials)
                .is_empty() =>
            {
                "choose"
            },
            _ => "none",
        }
    }

    /// What the interface needs to draw the current step.
    pub(crate) fn describe(&self, request: &WebAuthnRequest) -> Value {
        let (origin, rp_id, user_name, accounts) = match request {
            WebAuthnRequest::Credential {
                origin,
                rp_id,
                operation,
                ..
            } => {
                let user_name = match operation {
                    WebAuthnOperation::Create { user_name, .. } => Some(user_name.as_str()),
                    WebAuthnOperation::Get { .. } => None,
                };
                let accounts: Vec<Value> = match (operation, &self.unlocked) {
                    (
                        WebAuthnOperation::Get {
                            allow_credentials, ..
                        },
                        Some(unlocked),
                    ) => unlocked
                        .matching_accounts(rp_id, allow_credentials)
                        .into_iter()
                        .map(|(index, name)| json!({ "index": index, "name": name }))
                        .collect(),
                    _ => Vec::new(),
                };
                (
                    Some(origin.as_str()),
                    Some(rp_id.as_str()),
                    user_name,
                    accounts,
                )
            },
            WebAuthnRequest::Setup => (None, None, None, Vec::new()),
        };
        json!({
            "kind": "passkey",
            "stage": self.stage(request),
            "origin": origin,
            "rpId": rp_id,
            "userName": user_name,
            "accounts": accounts,
            "strength": self.strength.map(u8::from),
            "minStrength": u8::from(MIN_PASSPHRASE_SCORE),
            "message": self.message,
        })
    }

    /// Act on an answer from the interface. A result ends the prompt; `None` keeps it open.
    pub(crate) fn answer(
        &mut self,
        request: &WebAuthnRequest,
        response: &Value,
    ) -> Option<Result<WebAuthnResponse, WebAuthnError>> {
        let text =
            |name: &str| Zeroizing::new(response[name].as_str().unwrap_or_default().to_owned());
        match response["action"].as_str() {
            Some("strength") => {
                let passphrase = text("passphrase");
                self.strength = (!passphrase.is_empty()).then(|| passphrase_strength(&passphrase));
                None
            },
            Some("unlock") => {
                self.open_vault(text("passphrase"), text("confirmation"));
                None
            },
            Some("done") if matches!(request, WebAuthnRequest::Setup) && !self.setup => {
                Some(Ok(WebAuthnResponse::SetupComplete))
            },
            Some("create" | "sign") => {
                let unlocked = self.unlocked.as_mut()?;
                let WebAuthnRequest::Credential {
                    rp_id,
                    operation,
                    client_data_hash,
                    ..
                } = request
                else {
                    return None;
                };
                Some(match operation {
                    WebAuthnOperation::Create { .. } => unlocked.create(rp_id, operation),
                    WebAuthnOperation::Get {
                        allow_credentials, ..
                    } => response["account"]
                        .as_u64()
                        .ok_or(WebAuthnError::NotAllowed)
                        .and_then(|account| {
                            unlocked.sign(
                                rp_id,
                                allow_credentials,
                                account as usize,
                                client_data_hash,
                            )
                        }),
                })
            },
            _ => Some(Err(WebAuthnError::NotAllowed)),
        }
    }

    fn open_vault(&mut self, passphrase: Zeroizing<String>, confirmation: Zeroizing<String>) {
        if self.pending.is_some() || self.unlocked.is_some() {
            return;
        }
        if self.setup && *passphrase != *confirmation {
            self.message = Some("The passphrases must match.");
            return;
        }
        let Some(store) = self.store.clone() else {
            return;
        };
        let (sender, receiver) = mpsc::channel();
        self.strength = None;
        self.message = None;
        let setup = self.setup;
        let spawned = std::thread::Builder::new()
            .name("PasskeyVault".to_owned())
            .spawn(move || {
                let result = if setup {
                    store.prepare_setup(&passphrase)
                } else {
                    store.unlock(&passphrase)
                };
                let _ = sender.send(result);
            });
        if spawned.is_ok() {
            self.pending = Some(receiver);
        } else {
            self.message = Some("Armature could not open the passkey vault.");
        }
    }

    /// Take in the vault thread's result and check the site's time limit. A result ends the
    /// prompt.
    pub(crate) fn poll(&mut self) -> Option<Result<WebAuthnResponse, WebAuthnError>> {
        if self
            .deadline
            .is_some_and(|deadline| Instant::now() >= deadline)
        {
            return Some(Err(WebAuthnError::NotAllowed));
        }
        let pending = self.pending.as_ref()?;
        let result = match pending.try_recv() {
            Ok(result) => result,
            Err(TryRecvError::Empty) => return None,
            Err(TryRecvError::Disconnected) => Err(VaultError::Unavailable),
        };
        self.pending = None;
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
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wait(flow: &mut PasskeyFlow) {
        let deadline = Instant::now() + Duration::from_secs(10);
        while flow.pending.is_some() {
            assert!(Instant::now() < deadline, "the vault did not open");
            assert!(flow.poll().is_none());
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    #[test]
    fn a_new_profile_sets_up_the_vault_then_creates_and_uses_a_passkey() {
        let profile = tempfile::tempdir().unwrap();
        let store = PasskeyStore::new(profile.path());
        let create = WebAuthnRequest::Credential {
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
        let mut flow = PasskeyFlow::new(&create, Some(store.clone()));
        assert_eq!(flow.describe(&create)["stage"], "setup");

        assert!(
            flow.answer(
                &create,
                &json!({"action": "strength", "passphrase": "5738"})
            )
            .is_none()
        );
        let description = flow.describe(&create);
        assert!(description["strength"].as_u64() < description["minStrength"].as_u64());

        let mismatch = json!({"action": "unlock", "passphrase": "5738264", "confirmation": "x"});
        assert!(flow.answer(&create, &mismatch).is_none());
        assert_eq!(
            flow.describe(&create)["message"],
            "The passphrases must match."
        );

        let unlock =
            json!({"action": "unlock", "passphrase": "5738264", "confirmation": "5738264"});
        assert!(flow.answer(&create, &unlock).is_none());
        wait(&mut flow);
        assert!(store.is_initialized().unwrap());
        assert_eq!(flow.describe(&create)["stage"], "create");
        let created = flow.answer(&create, &json!({"action": "create"}));
        assert!(matches!(
            created,
            Some(Ok(WebAuthnResponse::Created { .. }))
        ));

        let get = WebAuthnRequest::Credential {
            origin: "https://example.com".into(),
            rp_id: "example.com".into(),
            client_data_hash: [0; 32],
            timeout_ms: 30_000,
            operation: WebAuthnOperation::Get {
                allow_credentials: vec![],
                require_user_verification: true,
            },
        };
        let mut flow = PasskeyFlow::new(&get, Some(store));
        assert_eq!(flow.describe(&get)["stage"], "unlock");
        let wrong = json!({"action": "unlock", "passphrase": "nope"});
        assert!(flow.answer(&get, &wrong).is_none());
        wait(&mut flow);
        assert_eq!(
            flow.describe(&get)["message"],
            "The passphrase was incorrect."
        );
        assert!(
            flow.answer(&get, &json!({"action": "unlock", "passphrase": "5738264"}))
                .is_none()
        );
        wait(&mut flow);
        let description = flow.describe(&get);
        assert_eq!(description["stage"], "choose");
        assert_eq!(description["accounts"][0]["name"], "Test account");
        let account = description["accounts"][0]["index"].clone();
        let signed = flow.answer(&get, &json!({"action": "sign", "account": account}));
        assert!(matches!(
            signed,
            Some(Ok(WebAuthnResponse::Assertion { .. }))
        ));

        assert!(matches!(
            flow.answer(&get, &json!({"action": "cancel"})),
            Some(Err(WebAuthnError::NotAllowed))
        ));
    }
}

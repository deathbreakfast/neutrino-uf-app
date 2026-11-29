//! Permission-gated server functions for Neutrino vault operations.
//!
//! Thin Higgs wrappers over [`neutrino::vault`]. Domain contracts are tested
//! in the `neutrino` crate (`vault_crud_contract`, `vault_authz_contract`).
//! Gauge RBAC deny/allow for these permission names is covered by
//! `vault_server_rbac`.
//!
//! # Authorization layers
//!
//! 1. **Gauge coarse** — `#[uf_product_macros::server(permission = "...")]` requires the
//!    named permission on the request actor.
//! 2. **Valence privacy** — session [`higgs::Higgs::valence`] drives ORM access; Neutrino
//!    schemas enforce per-secret Gauge grants inside Valence (no mid-request System elevate).
//! 3. **Per-secret Gauge** — vault helpers authorize via the store's request actor
//!    (`actor_can_secret` / Valence privacy policies).
//! 4. **Audit** — success rows append under the session actor; denials use a System sink.

use leptos::prelude::*;
use serde::{Deserialize, Serialize};

#[cfg(feature = "ssr")]
use valence::Actor;

/// Row for vault list views (no ciphertext).
#[cfg(feature = "ssr")]
pub use neutrino::VaultSecretRow;

/// One-shot reveal payload (base64 for JSON-safe transport).
#[cfg(feature = "ssr")]
pub use neutrino::RevealedVaultSecret;

/// Row for vault list views (no ciphertext) — hydrate stub shape.
#[cfg(not(feature = "ssr"))]
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct VaultSecretRow {
    /// Secret id.
    pub id: String,
    /// Human-readable secret name.
    pub name: String,
    /// Scope path the secret is stored under (e.g. `/gluon/provider_account/...`).
    pub scope_path: String,
    /// Secret kind/category (free-form, product-defined).
    pub kind: String,
    /// Current version number (increments on rotate).
    pub current_version: i64,
    /// RFC 3339 creation timestamp.
    pub created_at: String,
}

/// One-shot reveal payload (base64 for JSON-safe transport) — hydrate stub shape.
#[cfg(not(feature = "ssr"))]
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RevealedVaultSecret {
    /// Base64-encoded plaintext; never persisted client-side.
    pub plaintext_b64: String,
}

pub(crate) mod grants;
pub use grants::{
    change_secret_actions, grant_secret_actions, list_secret_grants, revoke_secret_actions,
    GrantPrincipal, GrantPrincipalKind, SecretActionGrant, SecretGrantPrincipal,
};

/// Leading tags on server-fn error text, so the pages can explain a failure
/// without showing the raw message. [`crate::components::error_copy`] reads them.
pub mod error_tags {
    /// The secret (or Gauge permission) doesn't exist, or the caller can't see it.
    pub const NOT_FOUND: &str = "not_found::";
    /// Per-secret Gauge check refused the caller.
    pub const ACCESS_DENIED: &str = "access_denied::";
    /// A form value was rejected; the rest of the text is a sentence for people.
    pub const INVALID_INPUT: &str = "invalid_input::";
    /// The secret is in a state that doesn't allow the action.
    pub const INVALID_STATE: &str = "invalid_state::";
    /// Something failed inside the vault; details are in the server log only.
    pub const VAULT_INTERNAL: &str = "vault_internal::";
    /// Gauge didn't save a change; details are in the server log only.
    pub const GAUGE_FAILED: &str = "gauge_failed::";
    /// No signed-in user on the request.
    pub const SIGN_IN_REQUIRED: &str = "sign_in_required::";
}

/// What [`rotate_vault_secret`] saved, and whether Nucleus was told about it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RotateOutcome {
    /// The version the rotate stored (now the current one).
    pub version: i64,
    /// Set when the version saved but the `neutrino.secret.rotated` notice to
    /// Nucleus failed. [`renotify_rotated_secret`] sends it again.
    pub notify_error: Option<String>,
}

/// Permission names enforced by vault `#[server]` wrappers.
#[cfg(feature = "ssr")]
pub mod vault_permissions {
    /// `list_vault_secrets` / `neutrino_vault_ping`.
    pub const SECRETS_READ: &str = "SecretsRead";
    /// `reveal_vault_secret`.
    pub const SECRETS_REVEAL: &str = "SecretsReveal";
    /// `create_vault_secret` / `delete_vault_secret`.
    pub const SECRETS_WRITE: &str = "SecretsWrite";
    /// `rotate_vault_secret`.
    pub const SECRETS_ROTATE: &str = "SecretsRotate";

    /// All vault server-fn permission names.
    pub const ALL: &[&str] = &[SECRETS_READ, SECRETS_REVEAL, SECRETS_WRITE, SECRETS_ROTATE];
    /// Names a caller may ask for through [`super::request_neutrino_permission`].
    pub const REQUESTABLE: &[&str] = &[SECRETS_REVEAL, SECRETS_WRITE, SECRETS_ROTATE];
}

#[cfg(feature = "ssr")]
pub(crate) fn session_valence_from_ctx(
    ctx: &higgs::Higgs,
) -> Result<valence::Valence, ServerFnError> {
    ctx.valence().map_err(|e| {
        tracing::warn!(target: "neutrino_app", error = %e, "failed to build request Valence");
        ServerFnError::new(INTERNAL_VAULT_ERROR)
    })
}

// `Actor` only resolves when `valence` is enabled (via this crate's own `ssr`
// feature); this helper is only ever called from SSR-only server fn bodies.
#[cfg(feature = "ssr")]
fn actor_owner_label(actor: Actor) -> String {
    match actor {
        // SessionSnapshot / Higgs already use `user:…` ids (gauge e2e convention).
        Actor::User { user_id } => {
            if user_id.starts_with("user:") {
                user_id
            } else {
                format!("user:{user_id}")
            }
        }
        Actor::ServiceUser { service_name } => {
            if service_name.starts_with("service:") {
                service_name
            } else {
                format!("service:{service_name}")
            }
        }
        Actor::System { operation } => format!("system:{operation}"),
        Actor::Anonymous => "anonymous".to_string(),
    }
}

/// Client-safe message when domain failures must not leak internal detail.
#[cfg(feature = "ssr")]
const INTERNAL_VAULT_ERROR: &str =
    "vault_internal::An internal vault error occurred. Check server logs.";

#[cfg(feature = "ssr")]
#[allow(clippy::needless_pass_by_value)] // `map_err(map_neutrino_error)` needs owned Err
fn map_neutrino_error(err: neutrino::NeutrinoError) -> ServerFnError {
    use neutrino::NeutrinoError;
    let tag = match &err {
        NeutrinoError::NotFound { .. } => Some(error_tags::NOT_FOUND),
        NeutrinoError::AccessDenied { .. } => Some(error_tags::ACCESS_DENIED),
        NeutrinoError::Validation { .. } => Some(error_tags::INVALID_INPUT),
        NeutrinoError::InvalidState { .. } => Some(error_tags::INVALID_STATE),
        _ => None,
    };
    match tag {
        Some(tag) => ServerFnError::new(format!("{tag}{err}")),
        None => {
            tracing::warn!(
                target: "neutrino_app",
                error = %err,
                "vault server fn internal failure"
            );
            ServerFnError::new(INTERNAL_VAULT_ERROR)
        }
    }
}

#[cfg(all(test, feature = "ssr"))]
mod tests {
    use super::{actor_owner_label, error_tags, map_neutrino_error, INTERNAL_VAULT_ERROR};
    use neutrino::NeutrinoError;
    use valence::Actor;

    #[test]
    fn actor_owner_label_formats_session_actors() {
        assert_eq!(
            actor_owner_label(Actor::User {
                user_id: "alice".into()
            }),
            "user:alice"
        );
        assert_eq!(
            actor_owner_label(Actor::User {
                user_id: "user:bob".into()
            }),
            "user:bob"
        );
        assert_eq!(
            actor_owner_label(Actor::ServiceUser {
                service_name: "cron".into()
            }),
            "service:cron"
        );
        assert_eq!(actor_owner_label(Actor::Anonymous), "anonymous");
    }

    #[test]
    fn map_neutrino_error_passes_client_safe_variants() {
        let not_found = map_neutrino_error(NeutrinoError::NotFound { id: "sid-1".into() });
        assert!(not_found.to_string().contains(error_tags::NOT_FOUND));
        assert!(not_found.to_string().contains("secret not found"));

        let denied = map_neutrino_error(NeutrinoError::AccessDenied {
            operation: "reveal",
        });
        assert!(denied.to_string().contains("not authorized"));

        let validation = map_neutrino_error(NeutrinoError::Validation {
            field: "Name",
            message: "required".into(),
        });
        assert!(validation.to_string().contains(error_tags::INVALID_INPUT));
        assert!(validation.to_string().contains("required"));

        let invalid = map_neutrino_error(NeutrinoError::InvalidState {
            operation: "lease",
            message: "archived only".into(),
        });
        assert!(invalid.to_string().contains("archived only"));
    }

    #[test]
    fn map_neutrino_error_hides_internal_variants() {
        let internal = map_neutrino_error(NeutrinoError::Unsupported {
            operation: "delete",
        });
        assert!(internal.to_string().contains(INTERNAL_VAULT_ERROR));
        assert!(!internal.to_string().contains("delete"));
    }
}

#[cfg(feature = "ssr")]
fn store_for_request(
    session_v: valence::Valence,
) -> Result<neutrino::ValenceSealedStore, ServerFnError> {
    let actor = neutrino::RequestActor::from_valence(&session_v).ok_or_else(|| {
        ServerFnError::new(format!(
            "{}Vault access requires a signed-in user",
            error_tags::SIGN_IN_REQUIRED
        ))
    })?;
    Ok(neutrino::store_from_valence_for_request(session_v, actor))
}

/// Verifies that the sealed store can be reached (RBAC: [`crate::permissions::NeutrinoPermission::SecretsRead`]).
#[uf_product_macros::server(permission = "SecretsRead")]
pub async fn neutrino_vault_ping() -> Result<(), ServerFnError> {
    let ctx = higgs::Higgs::from_request().await?;
    neutrino::assert_neutrino_catalog_seeded(&session_valence_from_ctx(&ctx)?)
        .await
        .map_err(map_neutrino_error)?;
    let session_v = session_valence_from_ctx(&ctx)?;
    let store = store_for_request(session_v)?;
    neutrino::neutrino_vault_ping(&store)
        .await
        .map_err(map_neutrino_error)
}

/// Lists the secrets the caller can see, with whether they may read each value
/// and who changed it last.
///
/// `scope_prefix` keeps only secrets under that scope path (`/gluon/` keeps
/// `/gluon/provider_account/...`); `None` or blank lists everything.
#[uf_product_macros::server(permission = "SecretsRead")]
pub async fn list_vault_secrets(
    /// Only secrets whose scope path starts with this prefix.
    scope_prefix: Option<String>,
) -> Result<Vec<SecretListEntry>, ServerFnError> {
    let ctx = higgs::Higgs::from_request().await?;
    let session_v = session_valence_from_ctx(&ctx)?;
    let rows = neutrino::list_vault_secrets(&session_v, scope_prefix.as_deref())
        .await
        .map_err(map_neutrino_error)?;
    let abilities = neutrino::list_secret_abilities(&session_v)
        .await
        .map_err(map_neutrino_error)?;
    let mut names = PeopleNames::new(&session_v);
    let mut out = Vec::with_capacity(rows.len());
    for secret in rows {
        // The current version says who stored the value in use now, and when.
        let current = match neutrino::list_secret_versions(&session_v, &secret.id).await {
            Ok(versions) => versions.into_iter().find(|v| v.current),
            Err(e) => {
                tracing::debug!(target: "neutrino_app", error = %e, "secret versions unavailable for the list");
                None
            }
        };
        let (changed_at, changed_by) = match current {
            Some(v) => (
                v.stored_at.to_rfc3339(),
                Some(names.name(&v.stored_by).await),
            ),
            None => (secret.created_at.clone(), None),
        };
        let can_read = abilities.get(&secret.id).is_some_and(|a| a.reveal);
        out.push(SecretListEntry {
            secret,
            can_read,
            changed_at,
            changed_by,
        });
    }
    Ok(out)
}

/// Creates a new secret (version 1).
#[uf_product_macros::server(permission = "SecretsWrite", step_up)]
pub async fn create_vault_secret(
    /// Human-readable secret name.
    name: String,
    /// Scope path the secret is stored under (e.g. `/gluon/provider_account/...`).
    scope_path: String,
    /// Secret kind/category (free-form, product-defined).
    kind: String,
    /// Plaintext secret value to seal and store.
    plaintext: String,
) -> Result<VaultSecretRow, ServerFnError> {
    let ctx = higgs::Higgs::from_request().await?;
    let session_v = session_valence_from_ctx(&ctx)?;
    let owner = actor_owner_label(ctx.actor());
    let store = store_for_request(session_v)?;
    neutrino::create_vault_secret(&store, name, scope_path, kind, plaintext, owner)
        .await
        .map_err(map_neutrino_error)
}

/// Returns the current version plaintext (base64). Never persisted client-side.
#[uf_product_macros::server(permission = "SecretsReveal", step_up = "fresh")]
pub async fn reveal_vault_secret(
    /// Unique identifier of the secret to reveal.
    id: String,
    /// Fresh TOTP code required for reveal (including Super User break-glass).
    totp_code: String,
) -> Result<RevealedVaultSecret, ServerFnError> {
    #[cfg(feature = "ssr")]
    {
        #[cfg(feature = "e2e-lab")]
        {
            crate::e2e_lab::verify_fresh_totp(&totp_code).await?;
        }
        #[cfg(not(feature = "e2e-lab"))]
        {
            lepton_auth::verify_fresh_totp(&totp_code)
                .await
                .map_err(|e| e.to_server_fn_error())?;
        }
    }
    #[cfg(not(feature = "ssr"))]
    {
        let _ = totp_code;
    }
    let ctx = higgs::Higgs::from_request().await?;
    let session_v = session_valence_from_ctx(&ctx)?;
    let store = store_for_request(session_v)?;
    neutrino::reveal_vault_secret(&store, id)
        .await
        .map_err(map_neutrino_error)
}

/// Deletes a secret and all versions (hard delete with prior audit event in Neutrino).
#[uf_product_macros::server(permission = "SecretsWrite", step_up)]
pub async fn delete_vault_secret(
    /// Unique identifier of the secret to delete.
    id: String,
) -> Result<(), ServerFnError> {
    let ctx = higgs::Higgs::from_request().await?;
    let session_v = session_valence_from_ctx(&ctx)?;
    let store = store_for_request(session_v)?;
    neutrino::delete_vault_secret(&store, id)
        .await
        .map_err(map_neutrino_error)
}

/// Rotates ciphertext to a new version (publishes Photon event when DB-scoped).
///
/// A DB-scoped rotate also tells Nucleus through `neutrino.secret.rotated`. When
/// that notice fails the new version is still saved, so this returns `Ok` with
/// [`RotateOutcome::notify_error`] set; [`renotify_rotated_secret`] retries it.
#[uf_product_macros::server(permission = "SecretsRotate", step_up)]
pub async fn rotate_vault_secret(
    /// Unique identifier of the secret to rotate.
    id: String,
    /// New plaintext value to seal as the next version.
    new_plaintext: String,
) -> Result<RotateOutcome, ServerFnError> {
    let ctx = higgs::Higgs::from_request().await?;
    let session_v = session_valence_from_ctx(&ctx)?;
    let actor = actor_owner_label(ctx.actor());
    let store = store_for_request(session_v)?;
    let row = neutrino::rotate_vault_secret(&store, id, new_plaintext, actor.as_str())
        .await
        .map_err(map_neutrino_error)?;
    let correlation = format!("vault_rotate:{}:{}", row.id, row.current_version);
    let notify_error = publish_rotated(
        &row.id,
        row.current_version,
        &row.scope_path,
        correlation,
        "vault rotate",
    )
    .await;
    Ok(RotateOutcome {
        version: row.current_version,
        notify_error,
    })
}

/// Sends the `neutrino.secret.rotated` notice for the secret's current version
/// again, after [`rotate_vault_secret`] saved a version but couldn't tell Nucleus.
///
/// Same permission and step-up as rotate, plus the per-secret Edit grant.
/// Non-DB scopes have nothing to send, so they succeed without publishing.
#[uf_product_macros::server(permission = "SecretsRotate", step_up)]
pub async fn renotify_rotated_secret(
    /// Unique identifier of the rotated secret.
    secret_id: String,
) -> Result<(), ServerFnError> {
    let ctx = higgs::Higgs::from_request().await?;
    let session_v = session_valence_from_ctx(&ctx)?;
    let allowed = neutrino::actor_can_secret(
        &session_v,
        &secret_id,
        gauge::resource_permissions::ResourceAction::Edit,
    )
    .await
    .map_err(map_neutrino_error)?;
    if !allowed {
        return Err(map_neutrino_error(neutrino::NeutrinoError::AccessDenied {
            operation: "renotify",
        }));
    }
    // One row by id, read under the session Valence (the same privacy rules as the list).
    let secret = {
        use valence::Model;
        neutrino::generated::NeutrinoSecret::get(
            &secret_id,
            &session_v,
            valence::use_!(r"When someone **sends a rotated secret's notice to Nucleus again**, we read that secret's **current version and scope path**, never its value, so the notice names the right version."),
        )
        .await
        .map_err(|e| {
            tracing::warn!(target: "neutrino_app", error = %e, "renotify secret lookup failed");
            ServerFnError::new(INTERNAL_VAULT_ERROR)
        })?
        .ok_or_else(|| {
            map_neutrino_error(neutrino::NeutrinoError::NotFound {
                id: secret_id.clone(),
            })
        })?
    };
    let version = *secret.current_version();
    // A fresh correlation: the rotate's own one may already be spent on the failed try.
    let correlation = format!(
        "vault_renotify:{secret_id}:{version}:{}",
        chrono::Utc::now().timestamp_millis()
    );
    match publish_rotated(
        &secret_id,
        version,
        secret.scope_path(),
        correlation,
        "vault renotify",
    )
    .await
    {
        None => Ok(()),
        Some(message) => Err(ServerFnError::new(message)),
    }
}

/// Publish `neutrino.secret.rotated` for a DB-scoped row; the client-safe error on failure.
///
/// Live L4: DB-scoped rotates publish for Gluon apply. Non-DB scopes (provider
/// tokens, etc.) stay quiet. No mid-request System elevate.
#[cfg(feature = "ssr")]
async fn publish_rotated(
    secret_id: &str,
    version: i64,
    scope_path: &str,
    correlation: String,
    operation: &'static str,
) -> Option<String> {
    match neutrino::publish_if_db_scoped_secret_rotated(
        secret_id,
        version,
        None,
        scope_path,
        correlation,
    )
    .await
    {
        Ok(true) => {
            tracing::info!(
                target: "neutrino_app",
                secret_id = %secret_id,
                version,
                operation,
                "published neutrino.secret.rotated"
            );
            None
        }
        Ok(false) => {
            tracing::debug!(
                target: "neutrino_app",
                secret_id = %secret_id,
                operation,
                "non-DB scope; Photon publish skipped"
            );
            None
        }
        Err(e) => {
            tracing::error!(
                target: "neutrino_app",
                secret_id = %secret_id,
                error = %e,
                operation,
                "version saved but Photon publish failed"
            );
            Some(format!(
                "{}Nucleus wasn't told about version {}",
                error_tags::VAULT_INTERNAL,
                version
            ))
        }
    }
}

/// Asks for one of Neutrino's app-wide permissions through Gauge's request flow.
///
/// Whoever reviews Gauge requests for that permission gets it to approve or deny.
/// Only Neutrino's own permission names are accepted.
#[uf_product_macros::server(permission = "SecretsRead")]
pub async fn request_neutrino_permission(
    /// A `Secrets*` permission name, such as `SecretsWrite`.
    permission: String,
) -> Result<(), ServerFnError> {
    use gauge::types::{PermissionRequestCreateInput, PermissionRequestTargetKind};

    if !vault_permissions::REQUESTABLE.contains(&permission.as_str()) {
        return Err(ServerFnError::new(format!(
            "{}Unknown permission {permission}",
            error_tags::INVALID_INPUT
        )));
    }
    let Some(target_id) = gauge::server::resolve_permission_id_by_name(permission.clone()).await?
    else {
        return Err(ServerFnError::new(format!(
            "{}Permission {permission}",
            error_tags::NOT_FOUND
        )));
    };
    let ctx = higgs::Higgs::from_request().await?;
    let session_v = session_valence_from_ctx(&ctx)?;
    gauge::service::create_permission_request(
        PermissionRequestCreateInput {
            target_kind: PermissionRequestTargetKind::Permission,
            target_id,
            reason: format!("Requested from Neutrino to use {permission}."),
            on_behalf_of: None,
        },
        &session_v,
    )
    .await
    .map_err(|e| {
        let message = e.to_string();
        // Gauge's own refusals ("already pending", "already have") read fine to people.
        if message.contains("already") {
            return ServerFnError::new(format!("{}{message}", error_tags::INVALID_STATE));
        }
        tracing::warn!(target: "neutrino_app", error = %message, "permission request failed");
        ServerFnError::new(format!("{}request access", error_tags::GAUGE_FAILED))
    })?;
    Ok(())
}

/// What the caller may do app-wide in Neutrino; the pages show only the buttons that work.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct VaultAbilities {
    /// Holds `SecretsWrite`: may store new secrets.
    pub can_write: bool,
}

/// The caller's app-wide Neutrino abilities, from the same Gauge check the
/// server functions run.
#[uf_product_macros::server(permission = "SecretsRead")]
pub async fn get_vault_abilities() -> Result<VaultAbilities, ServerFnError> {
    let ctx = higgs::Higgs::from_request().await?;
    let session_v = session_valence_from_ctx(&ctx)?;
    let can_write = gauge::service::actor_can(&session_v, vault_permissions::SECRETS_WRITE)
        .await
        .map_err(|e| {
            tracing::warn!(target: "neutrino_app", error = %e, "vault abilities check failed");
            ServerFnError::new(INTERNAL_VAULT_ERROR)
        })?;
    Ok(VaultAbilities { can_write })
}

/// One row of the secrets list: the secret, whether the caller may read its value,
/// and its last change.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SecretListEntry {
    /// The secret's metadata (never its value).
    pub secret: VaultSecretRow,
    /// The caller holds Read the value on it.
    pub can_read: bool,
    /// RFC 3339 time of the last stored value (creation time when unknown).
    pub changed_at: String,
    /// Display name of whoever stored the current value, when known.
    pub changed_by: Option<String>,
}

/// What the caller may do to one secret, one flag per Gauge action.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "one flag per Gauge action, the shape the secret page reads"
)]
pub struct SecretAbilities {
    /// See it, its details and its versions.
    pub view: bool,
    /// Read its value.
    pub reveal: bool,
    /// Rotate or rename it.
    pub edit: bool,
    /// Delete it.
    pub delete: bool,
    /// Manage who has access (owners).
    pub maintain: bool,
    /// Read its activity (See activity).
    pub audit: bool,
}

impl SecretAbilities {
    /// May read the Activity tab: owners and See activity holders.
    #[must_use]
    pub const fn sees_activity(self) -> bool {
        self.maintain || self.audit
    }

    /// Holds View and nothing that acts on the secret.
    #[must_use]
    pub const fn view_only(self) -> bool {
        self.view && !(self.reveal || self.edit || self.delete || self.maintain)
    }
}

#[cfg(feature = "ssr")]
impl From<neutrino::SecretAbilities> for SecretAbilities {
    fn from(a: neutrino::SecretAbilities) -> Self {
        Self {
            view: a.view,
            reveal: a.reveal,
            edit: a.edit,
            delete: a.delete,
            maintain: a.maintain,
            audit: a.audit,
        }
    }
}

/// Who did something, and when (RFC 3339).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WhoWhen {
    /// Display name.
    pub who: String,
    /// RFC 3339 time.
    pub at: String,
}

/// The Details card's Last read, which only owners and See activity holders get.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum LastRead {
    /// The caller may not read the activity, so the row is left out.
    Hidden,
    /// Nobody has read the value.
    Never,
    /// The latest successful read.
    At(WhoWhen),
}

/// One stored version, without its value.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SecretVersion {
    /// Version number.
    pub version: u32,
    /// Display name of whoever stored it.
    pub stored_by: String,
    /// RFC 3339 time it was stored.
    pub stored_at: String,
    /// The version a read returns now.
    pub current: bool,
    /// RFC 3339 time the next version replaced it; `None` for the current one.
    pub replaced_at: Option<String>,
}

/// Everything the secret's page shows above its tabs, plus the Versions tab.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SecretPageData {
    /// The secret's metadata.
    pub secret: VaultSecretRow,
    /// What the caller may do to it.
    pub abilities: SecretAbilities,
    /// Display names of its owners: the Manage access holders when Gauge shows
    /// them to the caller, otherwise whoever created it.
    pub owners: Vec<String>,
    /// Who stored version 1, and when.
    pub created: Option<WhoWhen>,
    /// Who stored the current version, and when.
    pub changed: Option<WhoWhen>,
    /// The latest read, for owners and See activity holders.
    pub last_read: LastRead,
    /// Every version, newest first.
    pub versions: Vec<SecretVersion>,
}

/// One row of a secret's Activity tab: Neutrino's audit events and Gauge's
/// access changes, merged by time.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ActivityEntry {
    /// Stable key for the table row.
    pub key: String,
    /// RFC 3339 time.
    pub at: String,
    /// Display name of who did it.
    pub who: String,
    /// What happened, as a sentence ("Read version 2").
    pub what: String,
    /// The action was refused.
    pub refused: bool,
    /// A read, or a refused read (the Reads only filter).
    pub read: bool,
}

/// Scope paths and kinds already in the vault, for the create and rename forms.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct VaultChoices {
    /// Every scope path in use, sorted.
    pub scopes: Vec<String>,
    /// Known kinds plus every kind in use, sorted.
    pub kinds: Vec<String>,
}

/// Kinds the forms offer even before any secret uses them.
pub const KNOWN_KINDS: [&str; 4] = [
    "db_password",
    "provider_api_token",
    "registry_credentials",
    "smtp_password",
];

/// Most activity rows read from each source for one page view.
#[cfg(feature = "ssr")]
const ACTIVITY_ROW_CAP: usize = 1000;

/// Display names for actor labels, looked up once per label for one request.
#[cfg(feature = "ssr")]
struct PeopleNames<'a> {
    v: &'a valence::Valence,
    known: std::collections::HashMap<String, String>,
}

#[cfg(feature = "ssr")]
impl<'a> PeopleNames<'a> {
    fn new(v: &'a valence::Valence) -> Self {
        Self {
            v,
            known: std::collections::HashMap::new(),
        }
    }

    /// The name for a user id (`alice` or `user:alice`), a `service:<id>` label,
    /// or a System label. Never returns a bare user id.
    async fn name(&mut self, actor: &str) -> String {
        if let Some(name) = self.known.get(actor) {
            return name.clone();
        }
        let name = self.look_up(actor.trim()).await;
        self.known.insert(actor.to_string(), name.clone());
        name
    }

    async fn look_up(&self, actor: &str) -> String {
        if let Some(service) = actor.strip_prefix("service:") {
            return grants::service_user_display_name(service, self.v)
                .await
                .unwrap_or_else(|| service.to_string());
        }
        if actor == "system" || actor.starts_with("system:") {
            return "Neutrino".to_string();
        }
        let id = actor.strip_prefix("user:").unwrap_or(actor);
        profile_display_name(id, self.v)
            .await
            .unwrap_or_else(|| UNNAMED_PERSON.to_string())
    }
}

/// Shown for a person whose profile the caller can't read.
#[cfg(feature = "ssr")]
const UNNAMED_PERSON: &str = "Someone without a profile name";

#[cfg(feature = "ssr")]
async fn profile_display_name(user_id: &str, v: &valence::Valence) -> Option<String> {
    use lepton_identity::generated::UserProfile;
    use valence::{RecordId, RecordPredicate};

    let found = UserProfile::query(v, valence::use_!(r"When a secret's page or the secrets list shows **who stored, changed or read a secret**, we read that person's **profile display name** so the page shows a name instead of a user id. People who may see the secret see the name; nothing else uses it."))
        .where_user(RecordPredicate::Equals(RecordId::new("user", user_id)))
        .first()
        .await;
    match found {
        Ok(profile) => profile
            .map(|p| p.display_name().trim().to_string())
            .filter(|name| !name.is_empty()),
        Err(e) => {
            tracing::debug!(target: "neutrino_app", error = %e, "profile name unavailable");
            None
        }
    }
}

/// Display names of the secret's Manage access holders, as far as the caller may
/// read them. Empty when Gauge won't show the list.
#[cfg(feature = "ssr")]
async fn secret_owner_names(
    secret_id: &str,
    v: &valence::Valence,
    names: &mut PeopleNames<'_>,
) -> Vec<String> {
    use gauge::resource_permissions::{permission_record_id, ResourceAction};
    use gauge::types::PrincipalKind;

    let permission_id = permission_record_id(
        neutrino::NEUTRINO_SECRET,
        secret_id,
        ResourceAction::Maintain,
    );
    let detail = match gauge::service::get_permission_detail(&permission_id, v).await {
        Ok(Some(detail)) => detail,
        Ok(None) => return Vec::new(),
        Err(e) => {
            tracing::debug!(target: "neutrino_app", error = %e, "secret owners unavailable");
            return Vec::new();
        }
    };
    let mut out = Vec::new();
    for principal in detail.allow_list {
        let name = match principal.kind {
            PrincipalKind::User => names.name(&principal.id).await,
            PrincipalKind::ServiceUser => names.name(&format!("service:{}", principal.id)).await,
            _ => continue,
        };
        if !out.contains(&name) {
            out.push(name);
        }
    }
    out
}

/// Fill each replaced version's `replaced_at` from the version after it.
/// `versions` is newest first.
#[cfg_attr(not(feature = "ssr"), allow(dead_code))]
fn mark_replaced(versions: &mut [SecretVersion]) {
    let mut newer_at: Option<String> = None;
    for v in versions.iter_mut() {
        v.replaced_at = if v.current { None } else { newer_at.clone() };
        newer_at = Some(v.stored_at.clone());
    }
}

/// Gauge labels people "Mara Lindqvist (u-1a2b)"; the Who column shows the name only.
#[cfg_attr(not(feature = "ssr"), allow(dead_code))]
fn without_id_suffix(label: &str) -> &str {
    label
        .strip_suffix(')')
        .and_then(|rest| rest.rsplit_once(" ("))
        .filter(|(name, id)| !name.trim().is_empty() && id.len() <= 6 && !id.contains(' '))
        .map_or(label, |(name, _)| name)
}

/// What a Neutrino activity row says, in words.
#[cfg(feature = "ssr")]
fn activity_words(row: &neutrino::SecretActivityRow) -> String {
    use neutrino::{Outcome, RefusalReason, SecretActivityAction as Action};

    if let Outcome::Refused { reason } = row.outcome {
        return match reason {
            RefusalReason::NoAccess => "Tried to read it without access",
            RefusalReason::CodeReused => "Tried to read it: the code had already been used",
            RefusalReason::CodeWrong => "Tried to read it: the code was wrong",
            RefusalReason::Other => "Tried to read it",
        }
        .to_string();
    }
    let version = row.version;
    match row.action {
        Action::Read => version.map_or_else(|| "Read it".into(), |v| format!("Read version {v}")),
        Action::ReadRefused => "Tried to read it".into(),
        Action::Created => version.map_or_else(
            || "Created it".into(),
            |v| format!("Created it at version {v}"),
        ),
        Action::Rotated => version.map_or_else(
            || "Rotated it".into(),
            |v| format!("Rotated it to version {v}"),
        ),
        Action::Renamed => row.renamed.as_ref().map_or_else(
            || "Renamed it".into(),
            |r| format!("Renamed it from {} to {}", r.from, r.to),
        ),
        Action::Deleted => "Deleted it".into(),
    }
}

/// The secret's details, versions and what the caller may do, for its page.
///
/// Owners come from the Manage access list when Gauge shows it to the caller.
/// Last read is filled only for owners and See activity holders.
#[uf_product_macros::server(permission = "SecretsRead")]
pub async fn get_secret_page(
    /// The secret's id.
    secret_id: String,
) -> Result<SecretPageData, ServerFnError> {
    use neutrino::{ActivityFilter, Outcome, SecretActivityAction};

    let ctx = higgs::Higgs::from_request().await?;
    let v = session_valence_from_ctx(&ctx)?;
    let secret = neutrino::list_vault_secrets(&v, None)
        .await
        .map_err(map_neutrino_error)?
        .into_iter()
        .find(|r| r.id == secret_id)
        .ok_or_else(|| {
            map_neutrino_error(neutrino::NeutrinoError::NotFound {
                id: secret_id.clone(),
            })
        })?;
    let abilities: SecretAbilities = neutrino::secret_abilities(&v, &secret_id)
        .await
        .map_err(map_neutrino_error)?
        .into();
    let mut names = PeopleNames::new(&v);

    let mut versions = Vec::new();
    for row in neutrino::list_secret_versions(&v, &secret_id)
        .await
        .map_err(map_neutrino_error)?
    {
        versions.push(SecretVersion {
            version: row.version,
            stored_by: names.name(&row.stored_by).await,
            stored_at: row.stored_at.to_rfc3339(),
            current: row.current,
            replaced_at: None,
        });
    }
    mark_replaced(&mut versions);
    let who_when = |v: &SecretVersion| WhoWhen {
        who: v.stored_by.clone(),
        at: v.stored_at.clone(),
    };
    let created = versions.last().map(who_when);
    let changed = versions.iter().find(|v| v.current).map(who_when);

    let last_read = if abilities.sees_activity() {
        let page = neutrino::list_secret_activity(
            &v,
            &secret_id,
            ActivityFilter { reads_only: true },
            None,
            neutrino::vault::MAX_ACTIVITY_PAGE,
        )
        .await
        .map_err(map_neutrino_error)?;
        match page
            .items
            .into_iter()
            .find(|r| r.action == SecretActivityAction::Read && r.outcome == Outcome::Done)
        {
            Some(r) => LastRead::At(WhoWhen {
                who: names.name(&r.actor).await,
                at: r.at.to_rfc3339(),
            }),
            None => LastRead::Never,
        }
    } else {
        LastRead::Hidden
    };

    let mut owners = secret_owner_names(&secret_id, &v, &mut names).await;
    // Gauge shows the Manage access list only to people who may manage it. For
    // everyone else, name whoever stored version 1: Neutrino makes the creator
    // the owner, and the version history is readable with View.
    if owners.is_empty() {
        owners.extend(
            created
                .as_ref()
                .map(|c| c.who.clone())
                .filter(|who| who != UNNAMED_PERSON),
        );
    }
    Ok(SecretPageData {
        secret,
        abilities,
        owners,
        created,
        changed,
        last_read,
        versions,
    })
}

/// A secret's activity, newest first: Neutrino's reads, refused reads, rotates,
/// renames and deletes, merged with Gauge's access changes on the secret.
///
/// Only owners and See activity holders may call it. Reads up to 1,000 rows from
/// each source; the page filters and pages them.
#[uf_product_macros::server(permission = "SecretsRead")]
pub async fn list_secret_activity_entries(
    /// The secret's id.
    secret_id: String,
) -> Result<Vec<ActivityEntry>, ServerFnError> {
    use neutrino::{ActivityFilter, SecretActivityAction};

    let ctx = higgs::Higgs::from_request().await?;
    let v = session_valence_from_ctx(&ctx)?;
    let mut names = PeopleNames::new(&v);
    let mut merged: Vec<(chrono::DateTime<chrono::Utc>, ActivityEntry)> = Vec::new();

    let mut cursor = None;
    let mut read_rows = 0usize;
    loop {
        let page = neutrino::list_secret_activity(
            &v,
            &secret_id,
            ActivityFilter::default(),
            cursor,
            neutrino::vault::MAX_ACTIVITY_PAGE,
        )
        .await
        .map_err(map_neutrino_error)?;
        for row in page.items {
            read_rows += 1;
            let entry = ActivityEntry {
                key: format!("n{read_rows}"),
                at: row.at.to_rfc3339(),
                who: names.name(&row.actor).await,
                what: activity_words(&row),
                refused: matches!(row.outcome, neutrino::Outcome::Refused { .. }),
                read: matches!(
                    row.action,
                    SecretActivityAction::Read | SecretActivityAction::ReadRefused
                ),
            };
            merged.push((row.at, entry));
        }
        cursor = page.next_cursor;
        if cursor.is_none() || read_rows >= ACTIVITY_ROW_CAP {
            break;
        }
    }

    // Gauge keeps the access changes. Neutrino already checked Maintain or Audit,
    // so a Gauge failure leaves those rows out instead of failing the tab.
    let mut cursor: Option<String> = None;
    let mut gauge_rows = 0usize;
    loop {
        let page = match gauge::service::list_resource_activity(
            &v,
            neutrino::NEUTRINO_SECRET,
            &secret_id,
            cursor.as_deref(),
        )
        .await
        {
            Ok(page) => page,
            Err(e) => {
                tracing::warn!(target: "neutrino_app", error = %e, "secret access changes unavailable");
                break;
            }
        };
        for row in page.items {
            gauge_rows += 1;
            let entry = ActivityEntry {
                key: format!("g{gauge_rows}"),
                at: row.at.to_rfc3339(),
                who: without_id_suffix(&row.actor_label).to_string(),
                what: row.summary,
                refused: false,
                read: false,
            };
            merged.push((row.at, entry));
        }
        cursor = page.next_cursor;
        if cursor.is_none() || gauge_rows >= ACTIVITY_ROW_CAP {
            break;
        }
    }

    merged.sort_by_key(|a| std::cmp::Reverse(a.0));
    Ok(merged.into_iter().map(|(_, entry)| entry).collect())
}

/// Changes a secret's name and kind. Its scope path never changes.
#[uf_product_macros::server(permission = "SecretsRotate", step_up)]
pub async fn rename_vault_secret(
    /// The secret's id.
    secret_id: String,
    /// New name.
    name: String,
    /// New kind.
    kind: String,
) -> Result<(), ServerFnError> {
    let ctx = higgs::Higgs::from_request().await?;
    let v = session_valence_from_ctx(&ctx)?;
    neutrino::rename_secret(&v, &secret_id, &name, &kind)
        .await
        .map_err(map_neutrino_error)
}

/// Scope paths and kinds already in the vault, for the create and rename forms.
#[uf_product_macros::server(permission = "SecretsRead")]
pub async fn list_vault_choices() -> Result<VaultChoices, ServerFnError> {
    let ctx = higgs::Higgs::from_request().await?;
    let v = session_valence_from_ctx(&ctx)?;
    let rows = neutrino::list_vault_secrets(&v, None)
        .await
        .map_err(map_neutrino_error)?;
    let mut scopes: Vec<String> = rows.iter().map(|r| r.scope_path.clone()).collect();
    let mut kinds: Vec<String> = KNOWN_KINDS.iter().map(ToString::to_string).collect();
    kinds.extend(rows.into_iter().map(|r| r.kind));
    scopes.sort();
    scopes.dedup();
    kinds.sort();
    kinds.dedup();
    Ok(VaultChoices { scopes, kinds })
}

/// Asks the secret's owners for Read the value on it, through Gauge's request flow.
#[uf_product_macros::server(permission = "SecretsRead")]
pub async fn request_secret_reveal(
    /// The secret's id.
    secret_id: String,
) -> Result<(), ServerFnError> {
    use gauge::resource_permissions::{permission_record_id, ResourceAction};
    use gauge::types::{PermissionRequestCreateInput, PermissionRequestTargetKind};

    let ctx = higgs::Higgs::from_request().await?;
    let v = session_valence_from_ctx(&ctx)?;
    gauge::service::create_permission_request(
        PermissionRequestCreateInput {
            target_kind: PermissionRequestTargetKind::Permission,
            target_id: permission_record_id(
                neutrino::NEUTRINO_SECRET,
                &secret_id,
                ResourceAction::Reveal,
            ),
            reason: "Requested from the secret's page in Neutrino.".to_string(),
            on_behalf_of: None,
        },
        &v,
    )
    .await
    .map_err(|e| {
        let message = e.to_string();
        // Gauge raises "already pending" / "already have" as plain anyhow messages
        // with no error type to match, so the text is the only signal. If Gauge
        // rewords them they fall through to the generic failure below.
        if message.contains("already") {
            return ServerFnError::new(format!("{}{message}", error_tags::INVALID_STATE));
        }
        tracing::warn!(target: "neutrino_app", error = %message, "secret read request failed");
        ServerFnError::new(format!("{}request access", error_tags::GAUGE_FAILED))
    })?;
    Ok(())
}

#[cfg(test)]
mod page_tests {
    use super::{mark_replaced, without_id_suffix, SecretAbilities, SecretVersion};

    #[test]
    fn gauge_labels_lose_their_id_suffix_happy() {
        assert_eq!(
            without_id_suffix("Mara Lindqvist (u-1a2b)"),
            "Mara Lindqvist"
        );
        assert_eq!(
            without_id_suffix("Kenji Watanabe (admin)"),
            "Kenji Watanabe"
        );
    }

    #[test]
    fn labels_without_a_short_id_stay_whole_sad() {
        assert_eq!(without_id_suffix("Gauge"), "Gauge");
        assert_eq!(
            without_id_suffix("Orders sync (nightly job)"),
            "Orders sync (nightly job)"
        );
        assert_eq!(without_id_suffix("(abc)"), "(abc)");
    }

    fn version(n: u32, at: &str, current: bool) -> SecretVersion {
        SecretVersion {
            version: n,
            stored_by: "Kenji Watanabe".into(),
            stored_at: at.into(),
            current,
            replaced_at: None,
        }
    }

    #[test]
    fn replaced_dates_come_from_the_next_version_happy() {
        let mut versions = vec![
            version(3, "2026-10-01T16:12:00Z", true),
            version(2, "2026-09-18T10:30:00Z", false),
            version(1, "2026-09-02T09:14:00Z", false),
        ];
        mark_replaced(&mut versions);
        assert_eq!(versions[0].replaced_at, None);
        assert_eq!(
            versions[1].replaced_at.as_deref(),
            Some("2026-10-01T16:12:00Z")
        );
        assert_eq!(
            versions[2].replaced_at.as_deref(),
            Some("2026-09-18T10:30:00Z")
        );
    }

    #[test]
    fn a_lone_version_is_never_replaced_sad() {
        let mut versions = vec![version(1, "2026-09-02T09:14:00Z", true)];
        mark_replaced(&mut versions);
        assert_eq!(versions[0].replaced_at, None);
    }

    #[test]
    fn activity_and_view_only_follow_the_actions() {
        let owner = SecretAbilities {
            view: true,
            maintain: true,
            ..SecretAbilities::default()
        };
        let auditor = SecretAbilities {
            view: true,
            audit: true,
            ..SecretAbilities::default()
        };
        let viewer = SecretAbilities {
            view: true,
            ..SecretAbilities::default()
        };
        assert!(owner.sees_activity() && !owner.view_only());
        assert!(auditor.sees_activity() && auditor.view_only());
        assert!(!viewer.sees_activity() && viewer.view_only());
    }
}

#[cfg(all(test, feature = "ssr"))]
mod activity_tests {
    use super::activity_words;
    use neutrino::{Outcome, RefusalReason, RenameDetail, SecretActivityAction, SecretActivityRow};

    fn row(
        action: SecretActivityAction,
        version: Option<u32>,
        outcome: Outcome,
    ) -> SecretActivityRow {
        SecretActivityRow {
            at: chrono::Utc::now(),
            actor: "user:mara".into(),
            action,
            version,
            outcome,
            renamed: None,
        }
    }

    #[test]
    fn done_rows_read_as_the_mock_words_happy() {
        use SecretActivityAction as A;
        assert_eq!(
            activity_words(&row(A::Read, Some(2), Outcome::Done)),
            "Read version 2"
        );
        assert_eq!(
            activity_words(&row(A::Rotated, Some(2), Outcome::Done)),
            "Rotated it to version 2"
        );
        assert_eq!(
            activity_words(&row(A::Created, Some(1), Outcome::Done)),
            "Created it at version 1"
        );
        assert_eq!(
            activity_words(&row(A::Deleted, None, Outcome::Done)),
            "Deleted it"
        );
        let mut renamed = row(A::Renamed, None, Outcome::Done);
        renamed.renamed = Some(RenameDetail {
            from: "orders-db".into(),
            to: "orders-db-primary".into(),
        });
        assert_eq!(
            activity_words(&renamed),
            "Renamed it from orders-db to orders-db-primary"
        );
    }

    #[test]
    fn refused_reads_say_why_sad() {
        let refused = |reason| {
            activity_words(&row(
                SecretActivityAction::ReadRefused,
                Some(2),
                Outcome::Refused { reason },
            ))
        };
        assert_eq!(
            refused(RefusalReason::NoAccess),
            "Tried to read it without access"
        );
        assert_eq!(
            refused(RefusalReason::CodeReused),
            "Tried to read it: the code had already been used"
        );
        assert_eq!(
            refused(RefusalReason::CodeWrong),
            "Tried to read it: the code was wrong"
        );
        assert_eq!(refused(RefusalReason::Other), "Tried to read it");
    }
}

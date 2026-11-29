//! Harness-only seed endpoint for Playwright.

use axum::http::StatusCode;
use axum::Json;
use chrono::Utc;
use serde::Deserialize;

use crate::e2e_valence::{e2e_fixtures, HARNESS_TOTP_SECRET};
use crate::gate_demos::{write_e2e_auth_kind, E2eAuthKind};

#[derive(Debug, Deserialize)]
pub struct SeedRequest {
    /// `anonymous` | `admin` | `operator`/`requestor` | `outsider` | `unverified`
    #[serde(default = "default_auth")]
    pub auth: String,
    /// When true (default for authenticated seeds), open a valid TOTP sudo window.
    /// Prefer [`Self::step_up_window`] when you need `expired`.
    #[serde(default)]
    pub grant_step_up_window: Option<bool>,
    /// `valid` | `expired` | `none` | `other_user` — overrides [`Self::grant_step_up_window`] when set.
    /// `other_user` writes a time-valid window bound to a different user than the session (TM-3).
    #[serde(default)]
    pub step_up_window: Option<String>,
    /// Lab-only: `auto` (default) | `empty` — controls fresh-TOTP supply for reveal.
    #[serde(default)]
    pub fresh_totp: Option<String>,
    /// When true, put admin back on Super User so break-glass reveal can succeed.
    #[serde(default)]
    pub promote_super_user: Option<bool>,
    /// Clear the seeded user's saved Help tour visits so the tour shows again.
    #[serde(default)]
    pub help_tour: bool,
}

fn default_auth() -> String {
    E2eAuthKind::Anonymous.as_str().to_string()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum StepUpWindowKind {
    None,
    Valid,
    Expired,
    /// Time-valid window whose `STEP_UP_USER_ID_KEY` does not match the session user.
    OtherUser,
}

fn resolve_window_kind(body: &SeedRequest, kind: E2eAuthKind) -> StepUpWindowKind {
    if let Some(raw) = body.step_up_window.as_deref() {
        return match raw.trim() {
            "valid" | "ok" | "true" => StepUpWindowKind::Valid,
            "expired" => StepUpWindowKind::Expired,
            "other_user" => StepUpWindowKind::OtherUser,
            "none" | "false" | "" => StepUpWindowKind::None,
            _ => StepUpWindowKind::None,
        };
    }
    match body.grant_step_up_window {
        Some(true) => StepUpWindowKind::Valid,
        Some(false) => StepUpWindowKind::None,
        None => {
            if matches!(
                kind,
                E2eAuthKind::Admin | E2eAuthKind::Requestor | E2eAuthKind::Outsider
            ) {
                StepUpWindowKind::Valid
            } else {
                StepUpWindowKind::None
            }
        }
    }
}

fn bound_user_for_window(kind: StepUpWindowKind, session_user_id: &str) -> String {
    match kind {
        StepUpWindowKind::OtherUser => {
            if session_user_id == "admin" {
                "requestor".to_string()
            } else {
                "admin".to_string()
            }
        }
        _ => session_user_id.to_string(),
    }
}

async fn clear_step_up_window(session: &tower_sessions::Session) {
    let _ = session
        .remove::<i64>(uf_product::permissions::STEP_UP_VERIFIED_AT_KEY)
        .await;
    let _ = session
        .remove::<i64>(uf_product::permissions::STEP_UP_EXPIRES_AT_KEY)
        .await;
    let _ = session
        .remove::<String>(uf_product::permissions::STEP_UP_USER_ID_KEY)
        .await;
    let _ = session
        .remove::<Vec<u8>>(uf_product::permissions::STEP_UP_AUTH_HASH_KEY)
        .await;
    let _ = session
        .remove::<String>(uf_product::permissions::STEP_UP_SCOPE_KEY)
        .await;
}

async fn write_step_up_window(
    session: &tower_sessions::Session,
    session_user_id: &str,
    kind: StepUpWindowKind,
) -> Result<(), StatusCode> {
    let now = Utc::now();
    let (verified_at, expires_at) = match kind {
        StepUpWindowKind::None => return Ok(()),
        StepUpWindowKind::Valid | StepUpWindowKind::OtherUser => (
            now,
            now + chrono::Duration::seconds(uf_product::permissions::STEP_UP_TTL_SECS),
        ),
        StepUpWindowKind::Expired => {
            let expired =
                now - chrono::Duration::seconds(uf_product::permissions::STEP_UP_TTL_SECS + 30);
            (expired, expired)
        }
    };
    let bound_user = bound_user_for_window(kind, session_user_id);
    session
        .insert(
            uf_product::permissions::STEP_UP_VERIFIED_AT_KEY,
            verified_at.timestamp(),
        )
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    session
        .insert(
            uf_product::permissions::STEP_UP_EXPIRES_AT_KEY,
            expires_at.timestamp(),
        )
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    session
        .insert(uf_product::permissions::STEP_UP_USER_ID_KEY, bound_user)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    session
        .insert(
            uf_product::permissions::STEP_UP_AUTH_HASH_KEY,
            b"e2e-auth-hash".to_vec(),
        )
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    session
        .insert(
            uf_product::permissions::STEP_UP_SCOPE_KEY,
            uf_product::permissions::STEP_UP_SCOPE_SENSITIVE.to_string(),
        )
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    Ok(())
}

/// Hard-delete the user's Help tour visit rows. Finishing a tour persists
/// server-side, so each spec that expects a first-visit tour starts clean.
async fn wipe_help_tour_visits(user_id: &str) {
    use uf_product::generated::HelpTourStepVisit;

    const TABLE: &str = "help_tour_step_visit";
    let system = crate::e2e_valence::e2e_system_valence();
    let owner = system.with_actor(valence::Actor::User {
        user_id: user_id.to_string(),
    });
    let recipient = valence::RecordId::new("user", user_id);
    let rows = match HelpTourStepVisit::query(&owner, valence::use_!(r"**Test:** Fixture **Help Tour Step Visit** list for `seed` so the suite can reset tour progress between specs. CI and developers running the suite only."))
        .where_user(valence::RecordPredicate::Equals(recipient))
        .limit(500)
        .await
    {
        Ok(rows) => rows,
        Err(err) => {
            log::warn!("e2e seed: help tour visit query failed: {err}");
            return;
        }
    };
    let Ok(backend) = system.backend_for_table(TABLE) else {
        log::warn!("e2e seed: no backend for {TABLE}");
        return;
    };
    for row in &rows {
        let Some(thing) = row.id() else { continue };
        let full = thing.to_string();
        let bare = full
            .split(':')
            .next_back()
            .unwrap_or(&full)
            .trim_matches(|c| c == '\u{27e8}' || c == '\u{27e9}')
            .to_string();
        match valence::delete_record(backend.as_ref(), TABLE, &bare, valence::use_!(r"**Test:** Fixture Help tour visit hard-delete for `seed` so the suite can reset tour progress between specs. CI and developers running the suite only.")).await {
            Ok(()) | Err(valence::Error::NotFound(_)) => valence::read_cache::invalidate(TABLE, &bare),
            Err(err) => log::warn!("e2e seed: help tour visit delete {bare} failed: {err}"),
        }
    }
}

/// A secret with history for the secret page specs: owned by admin, rotated to
/// version 2, read once by admin and refused once to outsider. Outsider holds only
/// See it on it and requestor only See it and See activity. A second admin secret
/// sits under `/gluon/` for the scope filter spec.
#[derive(Clone, Debug)]
struct HistoryFixture {
    history_secret_id: String,
    history_secret_name: String,
    gluon_secret_name: String,
}

static HISTORY_FIXTURE: tokio::sync::OnceCell<HistoryFixture> = tokio::sync::OnceCell::const_new();

/// The harness users' profile names, so pages show names instead of ids.
const PEOPLE: [(&str, &str); 3] = [
    ("admin", "Kenji Watanabe"),
    ("requestor", "Mara Lindqvist"),
    ("outsider", "Ada Okafor"),
];

async fn ensure_profile(
    system: &valence::Valence,
    user_id: &str,
    display_name: &str,
) -> anyhow::Result<()> {
    use lepton_identity::generated::UserProfile;
    use valence::Model;

    let user = valence::RecordId::new("user", user_id);
    let existing = UserProfile::query(system, valence::use_!(r"**Test:** Lab host **finds a harness user's profile** so the secret page specs show a name. Only the lab harness uses this."))
        .where_user(valence::RecordPredicate::Equals(user.clone()))
        .first()
        .await?;
    if existing.is_none() {
        let now = Utc::now();
        let profile = UserProfile::new(
            user,
            display_name.to_string(),
            display_name.to_string(),
            now,
            now,
            None,
        )
        .map_err(|e| anyhow::anyhow!("{e}"))?;
        UserProfile::create(profile, system, valence::use_!(r"**Test:** Lab host **creates a profile** with a display name for a harness user so the secret page specs show a name. Only the lab harness uses this."))
            .await?;
    }
    Ok(())
}

fn store_as(
    system: &valence::Valence,
    user_id: &str,
    use_user_valence: bool,
) -> anyhow::Result<neutrino::ValenceSealedStore> {
    let user_v = system.with_actor(valence::Actor::User {
        user_id: user_id.to_string(),
    });
    let actor = neutrino::RequestActor::from_valence(&user_v)
        .ok_or_else(|| anyhow::anyhow!("{user_id} is not a valid request actor"))?;
    let v = if use_user_valence {
        user_v
    } else {
        system.clone()
    };
    Ok(neutrino::store_from_valence_for_request(v, actor))
}

async fn build_history_fixture() -> anyhow::Result<HistoryFixture> {
    use gauge::resource_permissions::{permission_record_id, ResourceAction};

    let system = crate::e2e_valence::e2e_system_valence();
    for (id, name) in PEOPLE {
        ensure_profile(&system, id, name).await?;
    }

    let admin_store = store_as(&system, "admin", false)?;
    let name = "e2e-history-seed".to_string();
    let row = neutrino::create_vault_secret(
        &admin_store,
        name.clone(),
        "/e2e/history".into(),
        "db_password".into(),
        "history-v1".into(),
        "user:admin".into(),
    )
    .await?;
    neutrino::rotate_vault_secret(
        &admin_store,
        row.id.clone(),
        "history-v2".into(),
        "user:admin",
    )
    .await?;
    neutrino::reveal_vault_secret(&store_as(&system, "admin", true)?, row.id.clone()).await?;

    let admin_ctx = system.with_actor(valence::Actor::User {
        user_id: "admin".to_string(),
    });
    for (user, action) in [
        ("outsider", ResourceAction::View),
        ("requestor", ResourceAction::View),
        ("requestor", ResourceAction::Audit),
    ] {
        let permission = permission_record_id(neutrino::NEUTRINO_SECRET, &row.id, action);
        gauge::service::grant_permission_to_user(&permission, user, &admin_ctx).await?;
    }
    // Outsider can see it but not read it: this attempt is the refused read.
    let refused =
        neutrino::reveal_vault_secret(&store_as(&system, "outsider", true)?, row.id.clone()).await;
    if refused.is_ok() {
        anyhow::bail!("outsider read the history secret");
    }

    let gluon_name = "e2e-gluon-seed".to_string();
    neutrino::create_vault_secret(
        &admin_store,
        gluon_name.clone(),
        "/gluon/provider_account/pa-e2e".into(),
        "provider_api_token".into(),
        "gluon-v1".into(),
        "user:admin".into(),
    )
    .await?;

    Ok(HistoryFixture {
        history_secret_id: row.id,
        history_secret_name: name,
        gluon_secret_name: gluon_name,
    })
}

/// Mirror the harness user into axum-login, which Lepton's server fns (the person
/// picker's search) read.
async fn sync_auth_login(
    auth: &mut axum_login::AuthSession<lepton_host_adapter::Backend>,
    kind: E2eAuthKind,
) -> Result<(), StatusCode> {
    use axum_login::AuthnBackend;

    let Some(uid) = kind.bare_user_id() else {
        auth.logout()
            .await
            .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
        return Ok(());
    };
    let user = auth
        .backend
        .get_user(&uid.to_string())
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    // A harness user with no Lepton row stays signed in for the harness only.
    let Some(user) = user else {
        log::warn!("e2e seed: no Lepton user row for {uid}; skipping axum-login");
        return Ok(());
    };
    auth.login(&user)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    Ok(())
}

pub async fn seed_data(
    session: tower_sessions::Session,
    mut auth: axum_login::AuthSession<lepton_host_adapter::Backend>,
    Json(body): Json<SeedRequest>,
) -> Result<Json<serde_json::Value>, StatusCode> {
    let kind = E2eAuthKind::parse(&body.auth);
    sync_auth_login(&mut auth, kind).await?;
    write_e2e_auth_kind(&session, kind)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    clear_step_up_window(&session).await;

    if body.help_tour {
        if let Some(uid) = kind.bare_user_id() {
            wipe_help_tour_visits(uid).await;
        }
    }

    let window_kind = resolve_window_kind(&body, kind);
    let mut step_up_window = "none";
    if window_kind != StepUpWindowKind::None {
        if let Some(uid) = kind.session_user_id() {
            write_step_up_window(&session, uid, window_kind).await?;
            step_up_window = match window_kind {
                StepUpWindowKind::Valid => "valid",
                StepUpWindowKind::Expired => "expired",
                StepUpWindowKind::OtherUser => "other_user",
                StepUpWindowKind::None => "none",
            };
        }
    }

    let fresh_totp = match body.fresh_totp.as_deref().map(str::trim) {
        Some("empty") => "empty",
        _ => "auto",
    };
    neutrino_app::e2e_lab::set_fresh_totp_mode(Some(fresh_totp));

    if body.promote_super_user == Some(true) {
        let system = crate::e2e_valence::e2e_system_valence();
        crate::e2e_valence::promote_admin_to_super_user(&system).await;
    }

    let fixtures = e2e_fixtures();
    let history = HISTORY_FIXTURE
        .get_or_try_init(build_history_fixture)
        .await
        .map_err(|e| {
            log::error!("e2e seed: history fixture failed: {e:#}");
            StatusCode::INTERNAL_SERVER_ERROR
        })?;

    Ok(Json(serde_json::json!({
        "ok": true,
        "auth": kind.as_str(),
        "step_up_window": step_up_window,
        "fresh_totp": fresh_totp,
        "promote_super_user": body.promote_super_user.unwrap_or(false),
        "totp_secret": HARNESS_TOTP_SECRET,
        "fixtures": {
            "outsider_secret_id": fixtures.outsider_secret_id,
            "outsider_secret_name": fixtures.outsider_secret_name,
            "admin_secret_id": fixtures.admin_secret_id,
            "admin_secret_name": fixtures.admin_secret_name,
            "history_secret_id": history.history_secret_id,
            "history_secret_name": history.history_secret_name,
            "gluon_secret_name": history.gluon_secret_name,
        }
    })))
}

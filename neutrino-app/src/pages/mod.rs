//! Top-level route pages for the Neutrino app: the vault list, each secret's
//! page and Access, plus the dialogs and access card they share.

/// Who can do what with one secret: Access card, Give access, Remove access.
pub mod access;
mod acl_manage;
/// Read value, Rotate and Delete dialogs, and the notify-failed bar.
pub mod secret_actions;
mod secret_detail;
mod secrets_list;
/// Step-up retry helpers for Tier A vault mutations.
pub mod step_up;
pub use acl_manage::AclManagePage;
pub use secret_detail::SecretDetailPage;
pub use secrets_list::SecretsListPage;

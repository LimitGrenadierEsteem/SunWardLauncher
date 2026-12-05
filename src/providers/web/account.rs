//! Account lifecycle contract only. No auth protocol, credentials or tokens yet.
use super::api::WebError;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProfileSummary {
    pub display_name: String,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AccountState {
    Unavailable,
    SignedOut,
    SignedIn(ProfileSummary),
}

/// A future adapter owns sign-in orchestration and platform credential storage.
/// UI sees a minimal profile, never a password, token or account identifier.
pub trait AccountProvider: Send + Sync {
    fn snapshot(&self) -> AccountState;
    fn begin_sign_in(&self) -> Result<(), WebError>;
    fn refresh(&self) -> Result<(), WebError>;
    fn sign_out(&self) -> Result<(), WebError>;
}
pub struct OfflineAccount;
impl AccountProvider for OfflineAccount {
    fn snapshot(&self) -> AccountState { AccountState::Unavailable }
    fn begin_sign_in(&self) -> Result<(), WebError> { Err(WebError::Disabled) }
    fn refresh(&self) -> Result<(), WebError> { Err(WebError::Disabled) }
    fn sign_out(&self) -> Result<(), WebError> { Err(WebError::Disabled) }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn offline_has_no_fake_identity_or_auth() {
        let p = OfflineAccount;
        assert_eq!(p.snapshot(), AccountState::Unavailable);
        assert_eq!(p.begin_sign_in(), Err(WebError::Disabled));
        assert_eq!(p.refresh(), Err(WebError::Disabled));
        assert_eq!(p.sign_out(), Err(WebError::Disabled));
    }
}

//! One visibility decision per successfully started Play run.
//! Native tray registration and manual restoration belong to the caller.

#[derive(Default)]
pub struct PlayVisibility {
    handled: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    None,
    HideToTray,
    Restore,
}

impl PlayVisibility {
    /// `playing` becomes true only after the game process starts successfully.
    /// Consumes the hide decision even if tray registration fails, so repeated
    /// frames cannot retry or rehide a launcher that the user manually reopened.
    pub fn update(&mut self, playing: bool, enabled: bool) -> Action {
        if playing {
            if enabled && !self.handled {
                self.handled = true;
                return Action::HideToTray;
            }
        } else if std::mem::take(&mut self.handled) {
            return Action::Restore;
        }
        Action::None
    }
}

#[cfg(test)]
mod tests {
    use super::{Action, PlayVisibility};

    #[test]
    fn idle_failed_launch_and_preparation_stay_visible() {
        let mut state = PlayVisibility::default();
        // Idle, a failed process spawn, and shader/pipeline preparation all
        // report playing=false; none may hide or request a spurious restore.
        for enabled in [true, true, false, true] {
            assert_eq!(state.update(false, enabled), Action::None);
        }
    }

    #[test]
    fn successful_play_hides_once_even_if_registration_fails() {
        let mut state = PlayVisibility::default();
        assert_eq!(state.update(true, true), Action::HideToTray);
        // Whether native registration succeeded or failed, it is not retried
        // every frame and cannot generate repeated errors or notifications.
        for _ in 0..4 {
            assert_eq!(state.update(true, true), Action::None);
        }
    }

    #[test]
    fn manual_restore_does_not_rehide_during_the_same_game() {
        let mut state = PlayVisibility::default();
        assert_eq!(state.update(true, true), Action::HideToTray);
        // The tray callback shows the window without resetting this state.
        assert_eq!(state.update(true, true), Action::None);
        // Changing the preference after reopening must not rearm this run.
        assert_eq!(state.update(true, false), Action::None);
        assert_eq!(state.update(true, true), Action::None);
    }

    #[test]
    fn normal_exit_and_crash_restore_once() {
        for reason in ["normal exit", "crash"] {
            let mut state = PlayVisibility::default();
            assert_eq!(state.update(true, true), Action::HideToTray);
            // Both outcomes clear Play; crash-report handling stays separate.
            assert_eq!(state.update(false, true), Action::Restore, "{reason}");
            assert_eq!(state.update(false, true), Action::None, "{reason}");
        }
    }

    #[test]
    fn next_game_can_hide_again_and_end_restores_even_if_disabled() {
        let mut state = PlayVisibility::default();
        assert_eq!(state.update(true, true), Action::HideToTray);
        assert_eq!(state.update(false, false), Action::Restore);
        assert_eq!(state.update(false, false), Action::None);
        assert_eq!(state.update(true, true), Action::HideToTray);
        assert_eq!(state.update(false, true), Action::Restore);
    }

    #[test]
    fn disabled_preference_can_be_enabled_during_play() {
        let mut state = PlayVisibility::default();
        assert_eq!(state.update(true, false), Action::None);
        assert_eq!(state.update(true, false), Action::None);
        assert_eq!(state.update(true, true), Action::HideToTray);
        assert_eq!(state.update(true, true), Action::None);
        assert_eq!(state.update(false, true), Action::Restore);
    }
}

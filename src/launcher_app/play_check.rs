//! Optional, one-shot file verification for the user-initiated Play path.
//! A verification result is allowed to resume only its own pending request.
use super::*;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum PlayCheck {
    #[default]
    Idle,
    Choose {
        skip_preparation: bool,
    },
    Checking {
        skip_preparation: bool,
    },
    Problems {
        skip_preparation: bool,
        count: usize,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ArchivePolicy {
    // Automated diagnostics / standalone preparation still check archives.
    Required,
    // The full read-only report already included archive_preflight.
    Verified,
    // Explicit, per-launch user override. Never persists to the next Play.
    Skipped,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum PendingPlay { Authorized(ArchivePolicy), ConfirmWizard }

impl ArchivePolicy {
    pub(super) fn check_archives(self) -> bool {
        self == Self::Required
    }
    pub(super) fn permits_incomplete_data(self) -> bool {
        self == Self::Skipped
    }
}

impl PlayCheck {
    pub(crate) fn open(self) -> bool {
        self != Self::Idle
    }
    pub(crate) fn checking(self) -> bool {
        matches!(self, Self::Checking { .. })
    }
    pub(crate) fn skip_preparation(self) -> bool {
        match self {
            Self::Idle => false,
            Self::Choose { skip_preparation }
            | Self::Checking { skip_preparation }
            | Self::Problems {
                skip_preparation, ..
            } => skip_preparation,
        }
    }
    pub(crate) fn set_skip_preparation(&mut self, value: bool) {
        match self {
            Self::Choose { skip_preparation }
            | Self::Problems {
                skip_preparation, ..
            } => *skip_preparation = value,
            _ => {}
        }
    }
    fn begin(&mut self) -> bool {
        if let Self::Choose { skip_preparation } = *self {
            *self = Self::Checking { skip_preparation };
            true
        } else {
            false
        }
    }
    pub(super) fn completed(&mut self, current_folder: bool, problems: usize) -> Option<bool> {
        let Self::Checking { skip_preparation } = *self else {
            return None;
        };
        *self = Self::Idle;
        if !current_folder {
            return None;
        }
        if problems > 0 {
            *self = Self::Problems {
                skip_preparation,
                count: problems,
            };
            None
        } else {
            Some(skip_preparation)
        }
    }
    fn skip(&mut self) -> Option<bool> {
        match *self {
            Self::Choose { skip_preparation }
            | Self::Problems {
                skip_preparation, ..
            } => {
                *self = Self::Idle;
                Some(skip_preparation)
            }
            _ => None,
        }
    }
}

impl Launcher {
    /// Play keeps the current page and selection. Choosing verification never
    /// opens the engine picker or automatically visits the Files page.
    pub(crate) fn start_selected_game(&mut self, skip_preparation: bool) {
        if ui_profile::enabled()
            || self.play_check.open()
            || self.engine_selection_locked()
            || self.folder_busy
            || self.confirm_precompile
            || self.engine_picker.open
            || self.diagnostics.crash_prompt
        {
            return;
        }
        self.refresh_game_checks();
        if !self.game_ok || !self.engine_ready() {
            self.status = if !self.game_ok {
                format!("Pick a game folder containing {GAME_EXE} first.")
            } else {
                self.selected_engine_unavailable_message()
            };
            self.launch_failed = true;
            self.log(self.status.clone(), LogKind::Warning);
            return;
        }
        self.launch_failed = false;
        self.play_check = PlayCheck::Choose { skip_preparation };
    }

    fn play_check_screenshot_preview(&self) -> bool {
        self.shot.is_some()
            && std::env::args().any(|arg| {
                arg == "--play-check-preview" || arg.starts_with("--play-check-preview=")
            })
    }

    pub(crate) fn verify_then_play(&mut self) {
        if self.play_check_screenshot_preview() {
            return;
        }
        if self.engine_selection_locked() || self.folder_busy || !self.play_check.begin() {
            return;
        }
        self.run_verify();
        if !self.verify_busy {
            self.play_check = PlayCheck::Idle;
            self.status = i18n::catalog::tr("The file check could not start.").into();
            self.launch_failed = true;
        }
    }

    pub(crate) fn play_without_verification(&mut self) {
        if self.play_check_screenshot_preview() {
            return;
        }
        if self.engine_selection_locked() || self.folder_busy {
            return;
        }
        if let Some(skip) = self.play_check.skip() {
            self.log(
                "Game file verification skipped for this launch.",
                LogKind::Warning,
            );
            self.authorized_play(skip, ArchivePolicy::Skipped);
        }
    }

    pub(crate) fn cancel_play_check(&mut self) {
        let checking = self.play_check.checking();
        self.play_check = PlayCheck::Idle;
        if checking {
            // The read-only worker may finish; it cannot start the game.
            self.status = i18n::catalog::tr("Launch cancelled.").into();
            self.log(
                "Automatic launch cancelled; file verification may finish in the background.",
                LogKind::Info,
            );
        }
    }

    pub(crate) fn launch_modal_open(&self) -> bool {
        self.play_check.open()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_explicit_skip_permits_incomplete_data_and_no_repeat_archive_scan() {
        assert!(ArchivePolicy::Required.check_archives());
        assert!(!ArchivePolicy::Verified.check_archives());
        assert!(!ArchivePolicy::Skipped.check_archives());
        assert!(!ArchivePolicy::Required.permits_incomplete_data());
        assert!(!ArchivePolicy::Verified.permits_incomplete_data());
        assert!(ArchivePolicy::Skipped.permits_incomplete_data());
    }
    #[test]
    fn verify_then_launch_is_one_shot_and_preserves_preparation_choice() {
        let mut gate = PlayCheck::Choose {
            skip_preparation: true,
        };
        assert!(gate.begin());
        assert!(!gate.begin());
        assert_eq!(gate.skip(), None);
        assert_eq!(gate.completed(true, 0), Some(true));
        assert_eq!(gate, PlayCheck::Idle);
        assert_eq!(gate.completed(true, 0), None);
    }
    #[test]
    fn cancelled_or_stale_verification_never_launches() {
        let mut gate = PlayCheck::Choose {
            skip_preparation: false,
        };
        assert!(gate.begin());
        gate = PlayCheck::Idle;
        assert_eq!(gate.completed(true, 0), None);
        gate = PlayCheck::Checking {
            skip_preparation: false,
        };
        assert_eq!(gate.completed(false, 0), None);
        assert_eq!(gate, PlayCheck::Idle);
    }
    #[test]
    fn problems_require_a_second_explicit_choice_and_skip_is_not_sticky() {
        let mut gate = PlayCheck::Choose {
            skip_preparation: false,
        };
        assert!(gate.begin());
        assert_eq!(gate.completed(true, 2), None);
        assert_eq!(
            gate,
            PlayCheck::Problems {
                skip_preparation: false,
                count: 2
            }
        );
        gate.set_skip_preparation(true);
        assert_eq!(gate.skip(), Some(true));
        assert_eq!(gate, PlayCheck::Idle);
        assert_eq!(gate.skip(), None);
        assert_eq!(gate.completed(true, 0), None);
    }
}

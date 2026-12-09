//! Keybind resolve / capture helpers for Settings + gameplay input.

use egui::Key;

use crate::game::types::Settings;

/// Gameplay actions that can be rebound in Settings.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BindAction {
    HitPrimary,
    HitSecondary,
    Pause,
    Skip,
}

impl BindAction {
    pub const ALL: &'static [Self] =
        &[Self::HitPrimary, Self::HitSecondary, Self::Pause, Self::Skip];

    pub fn label(self) -> &'static str {
        match self {
            Self::HitPrimary => "Hit key 1",
            Self::HitSecondary => "Hit key 2",
            Self::Pause => "Pause / resume",
            Self::Skip => "Skip intro",
        }
    }

    pub fn stored(self, settings: &Settings) -> &str {
        match self {
            Self::HitPrimary => &settings.key_z,
            Self::HitSecondary => &settings.key_x,
            Self::Pause => &settings.key_pause,
            Self::Skip => &settings.key_skip,
        }
    }

    pub fn stored_mut(self, settings: &mut Settings) -> &mut String {
        match self {
            Self::HitPrimary => &mut settings.key_z,
            Self::HitSecondary => &mut settings.key_x,
            Self::Pause => &mut settings.key_pause,
            Self::Skip => &mut settings.key_skip,
        }
    }

    pub fn default_key(self) -> Key {
        match self {
            Self::HitPrimary => Key::Z,
            Self::HitSecondary => Key::X,
            Self::Pause => Key::Escape,
            Self::Skip => Key::Space,
        }
    }
}

/// Parse a saved key name; fall back to the action default when missing/invalid.
pub fn resolve_key(settings: &Settings, action: BindAction) -> Key {
    Key::from_name(action.stored(settings)).unwrap_or_else(|| action.default_key())
}

/// Stable save token (egui `Key::name`).
pub fn key_to_storage(key: Key) -> String {
    key.name().to_string()
}

/// Compact label for UI rows.
pub fn key_display(key: Key) -> String {
    key.symbol_or_name().to_string()
}

/// Which bind (if any) already owns this key.
pub fn find_conflict(settings: &Settings, action: BindAction, key: Key) -> Option<BindAction> {
    BindAction::ALL
        .iter()
        .copied()
        .find(|&other| other != action && resolve_key(settings, other) == key)
}

/// Assign `key` to `action`. If another bind owned it, swap that bind onto the old key.
/// Returns the other action when a swap happened.
pub fn assign_key(settings: &mut Settings, action: BindAction, key: Key) -> Option<BindAction> {
    let previous = resolve_key(settings, action);
    if previous == key {
        *action.stored_mut(settings) = key_to_storage(key);
        return None;
    }

    let conflict = find_conflict(settings, action, key);
    *action.stored_mut(settings) = key_to_storage(key);
    if let Some(other) = conflict {
        *other.stored_mut(settings) = key_to_storage(previous);
    }
    conflict
}

pub fn reset_keybinds(settings: &mut Settings) {
    settings.key_z = key_to_storage(BindAction::HitPrimary.default_key());
    settings.key_x = key_to_storage(BindAction::HitSecondary.default_key());
    settings.key_pause = key_to_storage(BindAction::Pause.default_key());
    settings.key_skip = key_to_storage(BindAction::Skip.default_key());
}

/// Normalize invalid / empty saved strings to defaults (called on load).
pub fn sanitize_settings(settings: &mut Settings) {
    for action in BindAction::ALL {
        if Key::from_name(action.stored(settings)).is_none() {
            *action.stored_mut(settings) = key_to_storage(action.default_key());
        }
    }
    // Keep hit keys distinct if a corrupt save collapsed them.
    if resolve_key(settings, BindAction::HitPrimary)
        == resolve_key(settings, BindAction::HitSecondary)
    {
        reset_keybinds(settings);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolve_accepts_legacy_lowercase() {
        let mut s = Settings::default();
        s.key_z = "z".into();
        s.key_x = "x".into();
        assert_eq!(resolve_key(&s, BindAction::HitPrimary), Key::Z);
        assert_eq!(resolve_key(&s, BindAction::HitSecondary), Key::X);
        assert_eq!(resolve_key(&s, BindAction::Pause), Key::Escape);
    }

    #[test]
    fn assign_swaps_on_conflict() {
        let mut s = Settings::default();
        let swapped = assign_key(&mut s, BindAction::HitPrimary, Key::X);
        assert_eq!(swapped, Some(BindAction::HitSecondary));
        assert_eq!(resolve_key(&s, BindAction::HitPrimary), Key::X);
        assert_eq!(resolve_key(&s, BindAction::HitSecondary), Key::Z);
    }

    #[test]
    fn assign_pause_conflict_swaps_with_hit() {
        let mut s = Settings::default();
        let swapped = assign_key(&mut s, BindAction::Pause, Key::Z);
        assert_eq!(swapped, Some(BindAction::HitPrimary));
        assert_eq!(resolve_key(&s, BindAction::Pause), Key::Z);
        assert_eq!(resolve_key(&s, BindAction::HitPrimary), Key::Escape);
    }

    #[test]
    fn sanitize_repairs_unknown_key() {
        let mut s = Settings::default();
        s.key_z = "not-a-key".into();
        sanitize_settings(&mut s);
        assert_eq!(resolve_key(&s, BindAction::HitPrimary), Key::Z);
    }

    #[test]
    fn reset_restores_defaults() {
        let mut s = Settings::default();
        assign_key(&mut s, BindAction::HitPrimary, Key::A);
        assign_key(&mut s, BindAction::HitSecondary, Key::S);
        assign_key(&mut s, BindAction::Pause, Key::P);
        assign_key(&mut s, BindAction::Skip, Key::Enter);
        reset_keybinds(&mut s);
        assert_eq!(resolve_key(&s, BindAction::HitPrimary), Key::Z);
        assert_eq!(resolve_key(&s, BindAction::HitSecondary), Key::X);
        assert_eq!(resolve_key(&s, BindAction::Pause), Key::Escape);
        assert_eq!(resolve_key(&s, BindAction::Skip), Key::Space);
    }
}

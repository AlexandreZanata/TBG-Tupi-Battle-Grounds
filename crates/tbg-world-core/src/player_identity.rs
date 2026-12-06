//! Validate public player identity fields consistently across Origins clients and services.

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PlayerIdentity {
    pub display_name: String,
    pub player_id: String,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PlayerIdentityError {
    DisplayName,
    PlayerId,
}

impl PlayerIdentity {
    pub fn new(display_name: &str, player_id: &str) -> Result<Self, PlayerIdentityError> {
        if display_name.chars().any(forbidden_in_name) {
            return Err(PlayerIdentityError::DisplayName);
        }
        let display_name = display_name
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        if !(2..=32).contains(&display_name.chars().count()) {
            return Err(PlayerIdentityError::DisplayName);
        }
        let player_id = player_id.trim().to_ascii_lowercase();
        if !(3..=24).contains(&player_id.len())
            || !player_id.as_bytes()[0].is_ascii_alphanumeric()
            || !player_id
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-'))
        {
            return Err(PlayerIdentityError::PlayerId);
        }
        Ok(Self {
            display_name,
            player_id,
        })
    }
}

fn forbidden_in_name(character: char) -> bool {
    character.is_control()
        || matches!(
            character,
            '\u{200b}'..='\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2060}'..='\u{206f}' | '\u{feff}'
        )
}

/// Suggest an editable ID. Availability is decided when the server saves it.
pub fn suggest_player_id(display_name: &str) -> String {
    let mut suggestion = String::new();
    for character in display_name.chars().flat_map(char::to_lowercase) {
        let character = match character {
            'à' | 'á' | 'â' | 'ã' | 'ä' | 'å' => 'a',
            'è' | 'é' | 'ê' | 'ë' => 'e',
            'ì' | 'í' | 'î' | 'ï' => 'i',
            'ò' | 'ó' | 'ô' | 'õ' | 'ö' => 'o',
            'ù' | 'ú' | 'û' | 'ü' => 'u',
            'ç' => 'c',
            'ñ' => 'n',
            '\u{300}'..='\u{36f}' => continue,
            other => other,
        };
        if character.is_ascii_alphanumeric() {
            suggestion.push(character);
        } else if !suggestion.is_empty() && !suggestion.ends_with('-') {
            suggestion.push('-');
        }
        if suggestion.len() == 24 {
            break;
        }
    }
    let suggestion = suggestion.trim_end_matches('-');
    match suggestion.len() {
        0 => "explorador".into(),
        1 | 2 => format!("explorador-{suggestion}"),
        _ => suggestion.into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn public_name_and_id_are_separate_and_canonical() {
        let profile = PlayerIdentity::new("  João   da Mata  ", "JF_42").unwrap();
        assert_eq!(profile.display_name, "João da Mata");
        assert_eq!(profile.player_id, "jf_42");
        assert_eq!(suggest_player_id(&profile.display_name), "joao-da-mata");
        assert_eq!(
            PlayerIdentity::new("João\u{202e}Mata", "joao"),
            Err(PlayerIdentityError::DisplayName)
        );
        assert_eq!(
            PlayerIdentity::new("João", "jõao"),
            Err(PlayerIdentityError::PlayerId)
        );
    }
}

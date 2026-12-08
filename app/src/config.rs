//! Connection settings from the environment. The app writes neither value, and the token
//! is only ever handed to the client, which sends it as a Bearer header.

/// The local end of the SSH tunnel to agent2mind (wayfinder ticket 05).
pub const DEFAULT_URL: &str = "http://127.0.0.1:7417";

/// Reads `A2M_URL` and `A2M_TOKEN`.
pub fn from_env() -> a2m_client::Config {
    from_values(
        std::env::var("A2M_URL").ok(),
        std::env::var("A2M_TOKEN").ok(),
    )
}

fn from_values(url: Option<String>, token: Option<String>) -> a2m_client::Config {
    let set = |value: Option<String>| {
        value
            .map(|value| value.trim().to_owned())
            .filter(|value| !value.is_empty())
    };
    a2m_client::Config {
        base_url: set(url).unwrap_or_else(|| DEFAULT_URL.to_owned()),
        token: set(token),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unset_or_blank_values_use_the_tunnel_and_no_token() {
        for value in [None, Some(String::new()), Some("  ".to_owned())] {
            let config = from_values(value.clone(), value);
            assert_eq!(config.base_url, DEFAULT_URL);
            assert_eq!(config.token, None);
        }
    }

    #[test]
    fn set_values_are_trimmed() {
        let config = from_values(
            Some(" http://localhost:9000 ".to_owned()),
            Some("secret\r\n".to_owned()),
        );
        assert_eq!(config.base_url, "http://localhost:9000");
        assert_eq!(config.token.as_deref(), Some("secret"));
    }

    #[test]
    fn rejected_settings_do_not_put_the_token_in_the_error() {
        for (url, token) in [
            ("not a url", "s3cret"),
            ("http://localhost", "s3cret\nheader"),
        ] {
            let config = from_values(Some(url.to_owned()), Some(token.to_owned()));
            let Err(error) = a2m_client::Client::new(config) else {
                panic!("expected the settings to be rejected");
            };
            assert!(!format!("{error} {error:?}").contains("s3cret"));
        }
    }
}

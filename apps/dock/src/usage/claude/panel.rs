//! Fuente opcional de Casa. La dirección y la cuenta se configuran solo en esta PC.
use super::{
    Client, DateTime, Path, ProviderUsage, SystemTime, Utc, Value, Window, desktop, percent, ready,
};
use reqwest::{Url, redirect::Policy};
use serde::Deserialize;
use std::{
    env,
    io::Read,
    time::{Duration, UNIX_EPOCH},
};

#[derive(Deserialize)]
struct Config {
    url: String,
    identity: desktop::LocalAccount,
}

pub(super) fn fetch(home: &Path) -> Option<ProviderUsage> {
    let path = std::path::PathBuf::from(env::var_os("APPDATA")?).join("Muelle/cuota-claude.json");
    let config: Config = desktop::read_json(&path)?;
    if !desktop::matches_code(home, &config.identity) {
        return None;
    }
    let url = Url::parse(&config.url).ok()?;
    if url.scheme() != "https"
        || !url.username().is_empty()
        || url.password().is_some()
        || url.path() != "/api/ia-limites"
        || url.query().is_some()
        || url.fragment().is_some()
    {
        return None;
    }
    // Cliente independiente: ninguna cabecera de la consulta a Anthropic.
    let client = Client::builder()
        .timeout(Duration::from_secs(4))
        .redirect(Policy::none())
        .build()
        .ok()?;
    let response = client.get(url).send().ok()?;
    if !response.status().is_success() {
        return None;
    }
    let data: Value = serde_json::from_reader(response.take(64 * 1024)).ok()?;
    let (sample, windows) = parse(data.get("claude")?, SystemTime::now())?;
    let mut usage = ready(windows);
    usage.local_account = Some(config.identity);
    usage.fetched_at = Some(sample);
    Some(usage)
}

fn parse(data: &Value, now: SystemTime) -> Option<(SystemTime, Vec<Window>)> {
    let sample = UNIX_EPOCH.checked_add(Duration::from_secs(data.get("ts")?.as_u64()?))?;
    if now.duration_since(sample).ok()? > desktop::MAX_AGE {
        return None;
    }
    let entries = data.get("ventanas")?.as_array()?;
    let read = |name: &str, minutes| {
        let entry = entries.iter().find(|v| v["nombre"] == name)?;
        let reset = DateTime::from_timestamp(entry.get("reinicia")?.as_i64()?, 0)?;
        if reset <= DateTime::<Utc>::from(now) {
            return None;
        }
        Some(Window {
            label: None,
            minutes,
            used_percent: percent(entry.get("usado")?)?,
            resets_at: Some(reset),
        })
    };
    // Nunca presentar la semana en el lugar de la sesión.
    let mut windows = vec![read("Sesión de 5 h", 300)?];
    windows.extend(read("Semana", 10_080));
    Some((sample, windows))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn session_first_even_at_zero() -> anyhow::Result<()> {
        let data = json!({"ts":100, "ventanas":[
            {"nombre":"Semana","usado":2,"reinicia":20000},
            {"nombre":"Sesión de 5 h","usado":0,"reinicia":4000}
        ]});
        let now = UNIX_EPOCH + Duration::from_secs(120);
        let (at, windows) = parse(&data, now).ok_or_else(|| anyhow::anyhow!("sin cuota"))?;
        assert_eq!(at, UNIX_EPOCH + Duration::from_secs(100));
        assert_eq!(windows.len(), 2);
        assert_eq!((windows[0].minutes, windows[0].used_percent), (300, 0));
        assert_eq!((windows[1].minutes, windows[1].used_percent), (10080, 2));
        assert!(parse(&data, now + desktop::MAX_AGE).is_none());
        assert!(parse(&data, UNIX_EPOCH).is_none());
        Ok(())
    }

    #[test]
    fn reject_reset_invalid_and_week_only() {
        let now = UNIX_EPOCH + Duration::from_secs(120);
        for (name, value, end) in [
            ("Sesión de 5 h", 13, 120),
            ("Sesión de 5 h", 101, 600),
            ("Semana", 2, 600),
        ] {
            let data = json!({"ts":100, "ventanas":[{"nombre":name,"usado":value,"reinicia":end}]});
            assert!(parse(&data, now).is_none());
        }
    }
}

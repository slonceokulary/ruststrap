use anyhow::{Context, Result, bail};
use serde::Deserialize;

use crate::{common::http, common::paths};

#[derive(Deserialize)]
struct UniverseId {
    #[serde(rename = "universeId")]
    universe_id: Option<i64>,
}

#[derive(Deserialize)]
struct ApiArray<T> {
    data: Vec<T>,
}

#[derive(Deserialize)]
struct Game {
    #[serde(default)]
    name: String,
}

#[derive(Deserialize)]
struct Thumb {
    #[serde(rename = "imageUrl")]
    image_url: Option<String>,
}

pub fn safe_file_name(name: &str) -> String {
    let cleaned: String = name
        .chars()
        .filter(|c| !r#"<>:"/\|?*"#.contains(*c) && !c.is_control())
        .collect();
    let trimmed = cleaned.trim().trim_end_matches('.').to_string();
    if trimmed.is_empty() {
        "Roblox game".into()
    } else {
        trimmed
    }
}

pub fn create(place_id: i64) -> Result<String> {
    if place_id <= 0 {
        bail!("Enter a valid place ID");
    }
    let universe: UniverseId = http::get_json(&format!(
        "https://apis.roblox.com/universes/v1/places/{place_id}/universe"
    ))?;
    let universe_id = universe.universe_id.context("That place doesn't exist")?;
    let game = http::get_json::<ApiArray<Game>>(&format!(
        "https://games.roblox.com/v1/games?universeIds={universe_id}"
    ))?
    .data
    .into_iter()
    .next()
    .context("Couldn't load the game's details")?;

    let icons_dir = paths::base().join("GameIcons");
    std::fs::create_dir_all(&icons_dir)?;
    let icon_path = icons_dir.join(format!("{place_id}.ico"));
    let thumb = http::get_json::<ApiArray<Thumb>>(&format!(
        "https://thumbnails.roblox.com/v1/games/icons?universeIds={universe_id}&returnPolicy=PlaceHolder&size=256x256&format=Png&isCircular=false"
    ))?
    .data
    .into_iter()
    .next()
    .and_then(|t| t.image_url);
    if let Some(url) = thumb {
        let mut bytes = Vec::new();
        let response = http::DOWNLOAD_AGENT.get(&url).call()?;
        std::io::Read::read_to_end(
            &mut response
                .into_body()
                .into_with_config()
                .limit(8 << 20)
                .reader(),
            &mut bytes,
        )?;
        let img = image::load_from_memory(&bytes)?.resize_exact(
            256,
            256,
            image::imageops::FilterType::Lanczos3,
        );
        img.save_with_format(&icon_path, image::ImageFormat::Ico)?;
    }

    let name = safe_file_name(&game.name);
    let link = paths::desktop().join(format!("{name}.url"));
    let mut body =
        format!("[InternetShortcut]\r\nURL=roblox://experiences/start?placeId={place_id}\r\n");
    if icon_path.exists() {
        body.push_str(&format!(
            "IconFile={}\r\nIconIndex=0\r\n",
            icon_path.display()
        ));
    }
    std::fs::write(&link, body)?;
    Ok(game.name)
}

#[cfg(test)]
mod tests {
    use super::safe_file_name;

    #[test]
    fn file_names() {
        assert_eq!(safe_file_name("Doors: Hotel+"), "Doors Hotel+");
        assert_eq!(safe_file_name("a/b\\c?"), "abc");
        assert_eq!(safe_file_name("..."), "Roblox game");
    }
}

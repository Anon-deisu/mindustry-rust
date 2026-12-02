// Source: core/src/mindustry/ui/Links.java
use super::{Bundle, element::rgba};
use crate::arc::graphics::Color;

#[derive(Clone, Debug)]
pub struct LinkEntry {
    pub name: &'static str,
    pub title: String,
    pub description: String,
    pub link: &'static str,
    pub color: Color,
    pub icon: &'static str,
}

impl LinkEntry {
    fn new(
        name: &'static str,
        link: &'static str,
        icon: &'static str,
        color: u32,
        bundle: &Bundle,
    ) -> Self {
        let title = bundle
            .get(&format!("link.{name}.title"))
            .map(str::to_owned)
            .unwrap_or_else(|| {
                name.split('-')
                    .map(|word| {
                        let mut characters = word.chars();
                        let first = characters.next().unwrap();
                        first.to_uppercase().chain(characters).collect::<String>()
                    })
                    .collect::<Vec<_>>()
                    .join(" ")
            });
        Self {
            name,
            title,
            description: bundle
                .get(&format!("link.{name}.description"))
                .unwrap_or("")
                .to_owned(),
            link,
            color: rgba(color),
            icon,
        }
    }
}

pub fn links(bundle: &Bundle) -> Vec<LinkEntry> {
    [
        ("discord", "https://discord.gg/mindustry", "discord", 0x7289daff),
        ("changelog", "https://github.com/Anuken/Mindustry/releases", "list", 0xffd37fff),
        ("trello", "https://trello.com/b/aE2tcUwF", "trello", 0x026aa7ff),
        ("wiki", "https://mindustrygame.github.io/wiki/", "book", 0x0f142fff),
        ("suggestions", "https://github.com/Anuken/Mindustry-Suggestions/issues/new/choose/", "add", 0xebebebff),
        ("reddit", "https://www.reddit.com/r/Mindustry/", "redditAlien", 0xee593bff),
        ("itch.io", "https://anuke.itch.io/mindustry", "itchio", 0xfa5c5cff),
        ("google-play", "https://play.google.com/store/apps/details?id=io.anuke.mindustry", "googleplay", 0x689f38ff),
        ("f-droid", "https://f-droid.org/packages/io.anuke.mindustry/", "android", 0x026aa7ff),
        ("github", "https://github.com/Anuken/Mindustry/", "github", 0x24292eff),
        ("dev-builds", "https://github.com/Anuken/MindustryBuilds", "githubSquare", 0xfafbfcff),
        ("bug", "https://github.com/Anuken/Mindustry/issues/new?assignees=&labels=bug&projects=&template=bug_report.yml", "wrench", 0xcbd97fff),
    ].into_iter().map(|(name, link, icon, color)| LinkEntry::new(name, link, icon, color, bundle)).collect()
}

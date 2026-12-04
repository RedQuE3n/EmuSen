//! The player's cheat database, the C# `CheatDatabase`: an index over a tree of `.cht` files, each in a folder named
//! for its system as libretro lays them out, scanned once and searched by game (`man cheat`). Nothing EmuSen ships.

use std::collections::HashMap;
use std::path::Path;

/// One `.cht` file in the tree: its folder's name, its name without `.cht`, and its path.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub system: String,
    pub game: String,
    pub path: String,
}

/// Every file under a folder, as `Directory.EnumerateFiles(folder, pattern, AllDirectories)` yields them: Galaxia's walk.
pub(crate) use emusen_galaxia::files::visit_files;

/// Whether a name ends as `*.cht` asks, by case on Linux, as .NET's enumeration matches there.
fn is_cht(name: &str) -> bool {
    if cfg!(any(windows, target_os = "macos")) { name.to_uppercase().ends_with(".CHT") } else { name.ends_with(".cht") }
}

/// The index, scanned once.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Database {
    pub directory: String,
    pub entries: Vec<Entry>,
}

impl Database {
    /// `CheatDatabase.All` on first use: nothing where the folder is absent or the tree cannot be listed whole.
    pub fn scan(directory: &str) -> Database {
        let mut db = Database { directory: directory.to_string(), entries: Vec::new() };
        if !emusen_galaxia::files::directory_exists(directory) {
            return db;
        }
        let mut files = Vec::new();
        if visit_files(directory, |at, name| if is_cht(name) { files.push(at.to_string_lossy().into_owned()) }).is_err() {
            return db;
        }
        db.entries = files
            .into_iter()
            .map(|p| Entry {
                system: Path::new(&p).parent().map(|d| d.to_string_lossy().into_owned()).map(|d| Path::new(&d).file_name().unwrap_or_default().to_string_lossy().to_string()).unwrap_or_default(),
                game: Path::new(&p).file_stem().unwrap_or_default().to_string_lossy().to_string(),
                path: p,
            })
            .collect();
        db.entries.sort_by_cached_key(|e| (e.system.to_uppercase(), e.game.to_uppercase()));
        db
    }

    /// `CheatDatabase.Systems`: each system once, spelt as its first file's folder is, with its count.
    pub fn systems(&self) -> Vec<(String, usize)> {
        let mut groups: Vec<(String, usize)> = Vec::new();
        let mut by_key: HashMap<String, usize> = HashMap::new();
        for e in &self.entries {
            let key = e.system.to_ascii_lowercase();
            if let Some(&idx) = by_key.get(&key) {
                groups[idx].1 += 1;
            } else {
                by_key.insert(key, groups.len());
                groups.push((e.system.clone(), 1));
            }
        }
        groups.sort_by_cached_key(|(s, _)| s.to_uppercase());
        groups
    }

    /// `CheatDatabase.Games`: a system's files, those whose game holds the filter where one is given, by their places.
    pub fn games(&self, system: &str, filter: Option<&str>) -> Vec<usize> {
        let needle_upper = filter.map(str::trim).filter(|f| !f.is_empty()).map(str::to_uppercase);
        (0..self.entries.len())
            .filter(|&i| {
                self.entries[i].system.eq_ignore_ascii_case(system)
                    && needle_upper.as_deref().is_none_or(|n| self.entries[i].game.to_uppercase().contains(n))
            })
            .collect()
    }

    /// `CheatDatabase.Find`: games named as the text, then starting with it, then holding it, a ROM's extension dropped
    /// from both, by their places.
    pub fn find(&self, text: &str, limit: i32) -> Vec<usize> {
        let needle_upper = normalize_slice(text).to_uppercase();
        if needle_upper.is_empty() || limit <= 0 {
            return Vec::new();
        }
        let mut scored: Vec<(usize, u8, String)> = Vec::new();
        for (i, entry) in self.entries.iter().enumerate() {
            let norm = normalize_slice(&entry.game);
            let norm_upper = norm.to_uppercase();
            let rank = if norm_upper == needle_upper {
                3u8
            } else if norm_upper.starts_with(&needle_upper) {
                2u8
            } else if norm_upper.contains(&needle_upper) {
                1u8
            } else {
                0u8
            };
            if rank > 0 {
                let game_upper = if norm.len() == entry.game.len() { norm_upper } else { entry.game.to_uppercase() };
                scored.push((i, rank, game_upper));
            }
        }
        scored.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.2.cmp(&b.2)));
        scored.into_iter().take(limit as usize).map(|(i, _, _)| i).collect()
    }
}

/// `Normalize`: trimmed, and the first of `.cht`, `.sfc`, `.smc` and `.zip` it ends with, without regard to case, dropped.
fn normalize_slice(text: &str) -> &str {
    let t = text.trim();
    for ext in [".cht", ".sfc", ".smc", ".zip"] {
        if t.len() >= ext.len()
            && t.is_char_boundary(t.len() - ext.len())
            && t[t.len() - ext.len()..].eq_ignore_ascii_case(ext)
        {
            return &t[..t.len() - ext.len()];
        }
    }
    t
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tree_is_indexed_by_folder_and_game_and_searched_by_rank() {
        let root = std::env::temp_dir().join(format!("emusen-cheats-db-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        for (dir, file) in [("Nintendo - SNES", "Super Mario World (USA).cht"), ("Nintendo - SNES", "Mario Paint.cht"), ("Sega - Mega Drive", "Sonic.cht"), ("Sega - Mega Drive", "notes.txt")] {
            std::fs::create_dir_all(root.join(dir)).unwrap();
            std::fs::write(root.join(dir).join(file), b"cheats = 0\n").unwrap();
        }
        let db = Database::scan(&root.to_string_lossy());
        assert_eq!(db.entries.len(), 3);
        assert_eq!(db.systems(), [("Nintendo - SNES".to_string(), 2), ("Sega - Mega Drive".to_string(), 1)]);
        assert_eq!(db.games("nintendo - snes", Some(" paint ")).len(), 1);
        let found: Vec<&str> = db.find("mario paint.sfc", 20).iter().map(|&i| db.entries[i].game.as_str()).collect();
        assert_eq!(found, ["Mario Paint"]);
        let found: Vec<&str> = db.find("mario", 20).iter().map(|&i| db.entries[i].game.as_str()).collect();
        assert_eq!(found, ["Mario Paint", "Super Mario World (USA)"]);
        std::fs::remove_dir_all(&root).unwrap();
        assert!(Database::scan(&root.to_string_lossy()).entries.is_empty());
    }

    #[test]
    fn normalize_unicode_multi_extension_and_tie_break_parity() {
        assert_eq!(normalize_slice("  Mario.CHT  "), "Mario");
        assert_eq!(normalize_slice("Mario.SfC"), "Mario");
        assert_eq!(normalize_slice("Mario.smc"), "Mario");
        assert_eq!(normalize_slice("Mario.ZIP"), "Mario");
        assert_eq!(normalize_slice("Mario.sfc.zip"), "Mario.sfc");
        assert_eq!(normalize_slice("Pokémon Édition.SFC"), "Pokémon Édition");
        assert_eq!(normalize_slice("日本.cht"), "日本");
        assert_eq!(normalize_slice("日"), "日");
        assert_eq!(normalize_slice("  .zip  "), "");

        let db = Database {
            directory: "/virtual".to_string(),
            entries: vec![
                Entry { system: "Nintendo - SNES".to_string(), game: "Zeta Pokémon".to_string(), path: "/z.cht".to_string() },
                Entry { system: "nintendo - snes".to_string(), game: "Pokémon Édition (Beta)".to_string(), path: "/b.cht".to_string() },
                Entry { system: "Nintendo - SNES".to_string(), game: "Pokémon Édition.sfc".to_string(), path: "/e2.cht".to_string() },
                Entry { system: "Nintendo - SNES".to_string(), game: "Pokémon Édition".to_string(), path: "/e1.cht".to_string() },
                Entry { system: "Nintendo - SNES".to_string(), game: "Pokémon Édition (Alpha)".to_string(), path: "/a.cht".to_string() },
                Entry { system: "Sega - MD".to_string(), game: "Super Pokémon Édition".to_string(), path: "/c.cht".to_string() },
            ],
        };
        assert_eq!(db.systems(), vec![("Nintendo - SNES".to_string(), 5), ("Sega - MD".to_string(), 1)]);
        assert_eq!(db.games("NINTENDO - SNES", Some("  édition  ")), vec![1, 2, 3, 4]);
        let found: Vec<&str> = db.find("  pokémon édition.ZIP ", 10).iter().map(|&i| db.entries[i].game.as_str()).collect();
        assert_eq!(
            found,
            [
                "Pokémon Édition",
                "Pokémon Édition.sfc",
                "Pokémon Édition (Alpha)",
                "Pokémon Édition (Beta)",
                "Super Pokémon Édition",
            ]
        );
        assert!(db.find("  .cht ", 10).is_empty());
        assert!(db.find("pokémon", 0).is_empty());
    }
}

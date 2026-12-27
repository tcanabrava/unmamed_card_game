//! The student as the player made them: which looks have pictures
//! (`assets/battle/looks`, made by `tools/make_looks.py`), and the pictures
//! painted in the chosen colours for the battle, the map and the menu.
use crate::prelude::*;
use ht_core::game::Look;
use serde::Deserialize;
use std::path::{Path, PathBuf};

/// Needs the `assets/` folder.
pub(crate) struct StudentPlugin(pub PathBuf);
impl Plugin for StudentPlugin {
    fn build(&self, app: &mut App) {
        let wardrobe = Wardrobe::load(&self.0)
            .unwrap_or_else(|error| panic!("Invalid student looks: {error}"));
        app.insert_resource(wardrobe)
            .init_resource::<StudentArt>()
            .add_systems(Update, choose_look.in_set(UiStage::Input))
            .add_systems(Update, (paint_student, show_student).chain());
    }
}

/// One colour choice, as dark, usual and light shade.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Dye {
    pub id: String,
    ramp: [String; 3],
}

impl Dye {
    fn shades(&self) -> Result<[[f32; 3]; 3], String> {
        let mut out = [[0.; 3]; 3];
        for (shade, hex) in out.iter_mut().zip(&self.ramp) {
            let color = Srgba::hex(hex).map_err(|e| format!("{} {hex}: {e}", self.id))?;
            *shade = [color.red, color.green, color.blue].map(|c| c * 255.);
        }
        Ok(out)
    }
    pub fn swatch(&self) -> Color {
        Srgba::hex(&self.ramp[1]).map_or(Color::BLACK, Color::from)
    }
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Catalog {
    bodies: Vec<String>,
    sexes: Vec<String>,
    garments: Vec<String>,
    hairs: Vec<String>,
    skin: Vec<Dye>,
    hair_colors: Vec<Dye>,
    garment_colors: Vec<Dye>,
}

#[derive(Clone, Debug, Deserialize)]
struct Painting {
    picture: String,
    tones: String,
    /// Bounds and the middle between the feet; only for the tired pose.
    #[serde(default)]
    frame: Option<[f32; 5]>,
}

/// `look.json`: the pictures of one garment with one hair on one body.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Drawn {
    frames: [[f32; 5]; 9],
    poses: Painting,
    #[serde(default)]
    tired: Option<Painting>,
    pawn: Painting,
}

/// Everything a student can look like. A body, garment or hair without pictures
/// is left out, so new ones appear once their folder is there.
#[derive(Resource, Clone, Debug)]
pub(crate) struct Wardrobe {
    catalog: Catalog,
    drawn: Vec<Entry>,
}

#[derive(Clone, Debug)]
struct Entry {
    body: String,
    garment: String,
    hair: String,
    drawn: Drawn,
}

/// One change on the student page.
#[derive(Component, Clone, Debug, PartialEq)]
pub(crate) enum LookChoice {
    Body(String),
    Sex(String),
    Skin(String),
    Hair(String),
    HairColor(String),
    Garment(String),
    GarmentColor(String),
    Surprise,
}

impl Wardrobe {
    pub fn load(assets: &Path) -> Result<Self, String> {
        let folder = assets.join("battle/looks");
        let read = |path: &Path| {
            std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))
        };
        let path = folder.join("looks.json");
        let catalog: Catalog = serde_json::from_slice(&read(&path)?)
            .map_err(|e| format!("{}: {e}", path.display()))?;
        for dyes in [&catalog.skin, &catalog.hair_colors, &catalog.garment_colors] {
            if dyes.is_empty() {
                return Err("looks.json: every part needs a colour".into());
            }
            for dye in dyes {
                dye.shades()?;
            }
        }
        let mut drawn = Vec::new();
        for (index, body) in catalog.bodies.iter().enumerate() {
            // The first body was there before there was a choice.
            let prefix = if index == 0 { String::new() } else { format!("{body}-") };
            for garment in &catalog.garments {
                for hair in &catalog.hairs {
                    let path = folder.join(format!("{prefix}{garment}-{hair}/look.json"));
                    if path.is_file() {
                        let look = serde_json::from_slice(&read(&path)?)
                            .map_err(|e| format!("{}: {e}", path.display()))?;
                        drawn.push(Entry {
                            body: body.clone(),
                            garment: garment.clone(),
                            hair: hair.clone(),
                            drawn: look,
                        });
                    }
                }
            }
        }
        if drawn.is_empty() {
            return Err("no look has pictures".into());
        }
        Ok(Self { catalog, drawn })
    }

    pub fn bodies(&self) -> Vec<&str> {
        let has = |id: &&String| self.drawn.iter().any(|e| e.body == **id);
        self.catalog.bodies.iter().filter(has).map(String::as_str).collect()
    }
    pub fn sexes(&self) -> Vec<&str> {
        self.catalog.sexes.iter().map(String::as_str).collect()
    }
    /// What has been drawn for this body.
    pub fn garments(&self, body: &str) -> Vec<&str> {
        let has = |id: &&String| self.drawn.iter().any(|e| e.body == body && e.garment == **id);
        self.catalog.garments.iter().filter(has).map(String::as_str).collect()
    }
    pub fn hairs(&self, body: &str) -> Vec<&str> {
        let has = |id: &&String| self.drawn.iter().any(|e| e.body == body && e.hair == **id);
        self.catalog.hairs.iter().filter(has).map(String::as_str).collect()
    }
    pub fn skins(&self) -> &[Dye] {
        &self.catalog.skin
    }
    pub fn hair_colors(&self) -> &[Dye] {
        &self.catalog.hair_colors
    }
    pub fn garment_colors(&self) -> &[Dye] {
        &self.catalog.garment_colors
    }

    /// The closest pictures there are: the body first, then the clothes.
    fn closest(&self, look: &Look) -> &Entry {
        let score = |e: &Entry| {
            4 * u8::from(e.body == look.body)
                + 2 * u8::from(e.garment == look.garment)
                + u8::from(e.hair == look.hair)
        };
        // The first of equals: `max_by_key` alone would take the last.
        self.drawn.iter().rev().max_by_key(|e| score(e)).expect("checked on load")
    }
    fn drawing(&self, look: &Look) -> &Drawn {
        &self.closest(look).drawn
    }

    pub fn change(&self, look: &mut Look, choice: &LookChoice, seed: u64) {
        match choice {
            LookChoice::Sex(id) => look.sex = id.clone(),
            LookChoice::Skin(id) => look.skin = id.clone(),
            LookChoice::HairColor(id) => look.hair_color = id.clone(),
            LookChoice::GarmentColor(id) => look.garment_color = id.clone(),
            // Not everything may have been drawn together. The new one stays.
            LookChoice::Body(id) => {
                look.body = id.clone();
                let closest = self.closest(look);
                (look.garment, look.hair) = (closest.garment.clone(), closest.hair.clone());
            }
            LookChoice::Hair(id) => {
                look.hair = id.clone();
                let fits = |e: &&Entry| e.body == look.body && e.hair == *id;
                if !self.drawn.iter().filter(fits).any(|e| e.garment == look.garment)
                    && let Some(entry) = self.drawn.iter().find(fits)
                {
                    look.garment = entry.garment.clone();
                }
            }
            LookChoice::Garment(id) => {
                look.garment = id.clone();
                look.hair = self.closest(look).hair.clone();
            }
            // Everything one can see. The sex is not for a die to say.
            LookChoice::Surprise => {
                let mut rng = ht_core::rng::Rng::new(seed);
                let mut dye = |dyes: &[Dye]| dyes[rng.below(dyes.len())].id.clone();
                look.skin = dye(&self.catalog.skin);
                look.hair_color = dye(&self.catalog.hair_colors);
                look.garment_color = dye(&self.catalog.garment_colors);
                let entry = &self.drawn[rng.below(self.drawn.len())];
                look.body = entry.body.clone();
                look.garment = entry.garment.clone();
                look.hair = entry.hair.clone();
            }
        }
    }

    /// Skin, hair and cloth for every tone, as `tools/make_looks.py` paints them.
    fn paints(&self, look: &Look) -> [[[u8; 3]; 256]; 3] {
        let parts = [
            (&self.catalog.skin, &look.skin),
            (&self.catalog.hair_colors, &look.hair_color),
            (&self.catalog.garment_colors, &look.garment_color),
        ];
        parts.map(|(dyes, id)| {
            let dye = dyes.iter().find(|d| d.id == *id).unwrap_or(&dyes[0]);
            let [dark, usual, light] = dye.shades().expect("checked on load");
            let stops = [(0., [14., 10., 24.]), (80., dark), (160., usual), (255., light)];
            std::array::from_fn(|tone| {
                let tone = tone as f32;
                let i = stops[1..3].iter().filter(|(at, _)| tone > *at).count();
                let ((from, a), (to, b)) = (stops[i], stops[i + 1]);
                let t = (tone - from) / (to - from);
                std::array::from_fn(|c| (a[c] + (b[c] - a[c]) * t).round() as u8)
            })
        })
    }
}

/// Gives every pixel that belongs to a part its new colour.
fn paint(picture: &mut [u8], tones: &[u8], paints: &[[[u8; 3]; 256]; 3]) {
    for (pixel, tone) in picture.chunks_exact_mut(4).zip(tones.chunks_exact(4)) {
        if let Some(part) = (0..3).find(|&part| tone[part] > 0) {
            pixel[..3].copy_from_slice(&paints[part][usize::from(tone[part])]);
        }
    }
}

/// The battle pictures in the chosen colours.
pub(crate) struct Outfit {
    pub frames: [[f32; 5]; 9],
    pub poses: Handle<Image>,
    pub tired: Option<(Handle<Image>, [f32; 5])>,
}

/// Empty until the first pictures are loaded and painted.
#[derive(Resource, Default)]
pub(crate) struct StudentArt {
    pub outfit: Option<Outfit>,
    /// The cut-out for the map.
    pub piece: Option<Handle<Image>>,
    worn: Option<Look>,
}

/// Pictures and tones of the look being painted.
#[derive(Default)]
struct Sources {
    names: Vec<String>,
    images: Vec<Handle<Image>>,
}

fn paint_student(
    wardrobe: Res<Wardrobe>,
    state: Option<Res<UiState>>,
    chooser: Option<Res<RunChooser>>,
    server: Res<AssetServer>,
    mut images: ResMut<Assets<Image>>,
    mut art: ResMut<StudentArt>,
    mut sources: Local<Sources>,
    mut stored: Local<Option<Look>>,
    mut redraw: MessageWriter<bevy::window::RequestRedraw>,
) {
    let trying = chooser
        .as_ref()
        .filter(|c| c.open && matches!(c.page, MenuPage::Student | MenuPage::NewGame));
    let look = match (trying, &state) {
        (Some(chooser), _) => &chooser.look,
        (None, Some(state)) => &state.game.look,
        (None, None) => stored.get_or_insert_with(stored_look),
    };
    if art.worn.as_ref() == Some(look) {
        return;
    }
    let drawn = wardrobe.drawing(look);
    let paintings: Vec<_> = [&drawn.poses, &drawn.pawn].into_iter().chain(&drawn.tired).collect();
    let names: Vec<_> = paintings
        .iter()
        .flat_map(|p| [p.picture.clone(), p.tones.clone()])
        .collect();
    if sources.names != names {
        sources.images = names.iter().map(|name| server.load(name.clone())).collect();
        sources.names = names;
    }
    if sources.images.iter().any(|h| server.load_state(h).is_failed()) {
        // The server has already said which file. Keep the last look.
        art.worn = Some(look.clone());
        return;
    }
    if !sources.images.iter().all(|h| images.contains(h)) {
        redraw.write(bevy::window::RequestRedraw);
        return;
    }
    let paints = wardrobe.paints(look);
    let mut painted = Vec::new();
    for pair in sources.images.chunks_exact(2) {
        let (Some(picture), Some(tones)) = (images.get(&pair[0]), images.get(&pair[1])) else {
            return;
        };
        let mut picture = picture.clone();
        if let (Some(pixels), Some(tones)) = (&mut picture.data, &tones.data) {
            paint(pixels, tones, &paints);
        }
        // The piece on the map is small; the battle draws the others in full.
        if painted.len() == 1 {
            crate::mipmaps::add_mipmaps(&mut picture);
        }
        painted.push(images.add(picture));
    }
    art.outfit = Some(Outfit {
        frames: drawn.frames,
        poses: painted[0].clone(),
        tired: drawn
            .tired
            .as_ref()
            .and_then(|tired| Some((painted.get(2)?.clone(), tired.frame?))),
    });
    art.piece = Some(painted[1].clone());
    art.worn = Some(look.clone());
    redraw.write(bevy::window::RequestRedraw);
}

/// A picture of the student's map piece.
#[derive(Component)]
pub(crate) struct StudentPiece;
/// The student ready to argue, this many pixels tall.
#[derive(Component)]
pub(crate) struct StudentPortrait(pub f32);

#[allow(clippy::type_complexity)]
fn show_student(
    art: Res<StudentArt>,
    fresh: Query<(), Or<(Added<StudentPiece>, Added<StudentPortrait>)>>,
    mut pieces: Query<&mut ImageNode, (With<StudentPiece>, Without<StudentPortrait>)>,
    mut portraits: Query<(&StudentPortrait, &mut ImageNode, &mut Node)>,
) {
    if !art.is_changed() && fresh.is_empty() {
        return;
    }
    if let Some(piece) = &art.piece {
        for mut image in &mut pieces {
            image.image = piece.clone();
        }
    }
    let Some(outfit) = &art.outfit else { return };
    let [left, top, right, bottom, _] = outfit.frames[0];
    for (portrait, mut image, mut node) in &mut portraits {
        image.image = outfit.poses.clone();
        image.rect = Some(Rect::new(left, top, right, bottom));
        image.color = Color::WHITE;
        node.height = px(portrait.0);
        node.width = px(portrait.0 * (right - left) / (bottom - top));
    }
}

fn choose_look(
    mut presses: MessageReader<PointerPress>,
    choices: Query<&LookChoice>,
    wardrobe: Res<Wardrobe>,
    chooser: Option<ResMut<RunChooser>>,
) {
    let Some(mut chooser) = chooser else { return };
    for press in presses.read().filter(|p| p.button == PointerButton::Primary) {
        if chooser.open
            && let Ok(choice) = choices.get(press.entity)
        {
            wardrobe.change(&mut chooser.look, choice, ht_core::assets::time_seed());
            store_look(&chooser.look);
        }
    }
}

fn look_file() -> PathBuf {
    SaveSession::default_path().with_file_name("student-look.json")
}

/// The look made last, offered again for the next run.
pub(crate) fn stored_look() -> Look {
    std::fs::read(look_file())
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default()
}

fn store_look(look: &Look) {
    let path = look_file();
    let written = path
        .parent()
        .map_or(Ok(()), std::fs::create_dir_all)
        .and_then(|()| std::fs::write(path, serde_json::to_vec_pretty(look)?));
    if let Err(error) = written {
        warn!("Cannot remember the student's look: {error}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ASSETS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets");

    /// Width and height from a PNG header.
    fn size(name: &str) -> [u32; 2] {
        let bytes = std::fs::read(format!("{ASSETS}/{name}")).unwrap_or_else(|e| panic!("{name}: {e}"));
        [16, 20].map(|at| u32::from_be_bytes(bytes[at..at + 4].try_into().unwrap()))
    }

    #[test]
    fn every_look_has_matching_pictures_and_the_default_exists() {
        let wardrobe = Wardrobe::load(Path::new(ASSETS)).unwrap();
        let look = Look::default();
        assert!(wardrobe.drawn.iter().any(|e| {
            e.body == look.body && e.garment == look.garment && e.hair == look.hair
        }));
        assert!(wardrobe.sexes().contains(&look.sex.as_str()));
        assert!(wardrobe.skins().iter().any(|d| d.id == look.skin));
        assert!(wardrobe.hair_colors().iter().any(|d| d.id == look.hair_color));
        assert!(wardrobe.garment_colors().iter().any(|d| d.id == look.garment_color));
        for Entry { body, garment, hair, drawn } in &wardrobe.drawn {
            let [width, height] = size(&drawn.poses.picture);
            for painting in [&drawn.poses, &drawn.pawn].into_iter().chain(&drawn.tired) {
                assert_eq!(size(&painting.picture), size(&painting.tones), "{body}-{garment}-{hair}");
            }
            for [left, top, right, bottom, pivot] in drawn.frames {
                assert!(left < pivot && pivot < right && right <= width as f32, "{body}-{garment}-{hair}");
                assert!(top < bottom && bottom <= height as f32, "{body}-{garment}-{hair}");
            }
            assert!(drawn.tired.as_ref().is_none_or(|t| t.frame.is_some()));
        }
    }

    #[test]
    fn a_new_choice_stays_and_the_others_give_way() {
        let mut wardrobe = Wardrobe::load(Path::new(ASSETS)).unwrap();
        let drawn = wardrobe.drawn[0].drawn.clone();
        wardrobe.drawn = [
            ("masculine", "hoodie", "messy"),
            ("masculine", "hoodie", "curls"),
            ("masculine", "suit", "neat"),
            ("feminine", "hoodie", "messy"),
            ("feminine", "suit", "messy"),
        ]
        .map(|(body, garment, hair)| Entry {
            body: body.into(),
            garment: garment.into(),
            hair: hair.into(),
            drawn: drawn.clone(),
        })
        .into();
        assert_eq!(wardrobe.bodies(), ["masculine", "feminine"]);
        assert_eq!(wardrobe.garments("masculine"), ["hoodie", "suit"]);
        assert_eq!(wardrobe.hairs("masculine"), ["messy", "neat", "curls"]);
        assert_eq!(wardrobe.hairs("feminine"), ["messy"]);
        let mut look = Look::default();
        let mut choose = |choice| {
            wardrobe.change(&mut look, &choice, 7);
            [&look.body, &look.garment, &look.hair].map(|id| id.to_string())
        };
        use LookChoice::{Body, Garment, Hair, Sex};
        assert_eq!(choose(Hair("curls".into())), ["masculine", "hoodie", "curls"]);
        assert_eq!(choose(Garment("suit".into())), ["masculine", "suit", "neat"]);
        assert_eq!(choose(Body("feminine".into())), ["feminine", "suit", "messy"]);
        // Neither the drawing nor the sex decides the other.
        assert_eq!(choose(Sex("male".into())), ["feminine", "suit", "messy"]);
        assert_eq!(choose(Body("masculine".into())), ["masculine", "suit", "neat"]);
        assert_eq!(choose(Hair("messy".into())), ["masculine", "hoodie", "messy"]);
        for seed in 0..40 {
            wardrobe.change(&mut look, &LookChoice::Surprise, seed);
            assert_eq!(look.sex, "male");
            assert!(wardrobe.drawn.iter().any(|e| {
                e.body == look.body && e.garment == look.garment && e.hair == look.hair
            }));
        }
    }

    #[test]
    fn only_the_marked_parts_change_colour() {
        let wardrobe = Wardrobe::load(Path::new(ASSETS)).unwrap();
        let look = Look { skin: "unknown".into(), ..default() };
        let paints = wardrobe.paints(&look);
        let mut picture = vec![9; 16];
        paint(&mut picture, &[0, 0, 0, 255, 160, 0, 0, 255, 0, 160, 0, 255, 0, 0, 160, 255], &paints);
        assert_eq!(picture[..4], [9, 9, 9, 9]);
        // An unknown colour falls back to the first; alpha is never touched.
        assert_eq!(picture[4..8], [0x5a, 0x34, 0x26, 9]);
        assert_eq!(picture[8..12], [0x84, 0x42, 0x1c, 9]);
        assert_eq!(picture[12..], [0xfc, 0xb8, 0x0c, 9]);
    }
}

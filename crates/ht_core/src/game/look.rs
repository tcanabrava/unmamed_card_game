//! How the student looks: ids the front end has pictures and colours for
//! (`assets/battle/looks`). A front end shows the first student for an id it
//! does not know. Only the garment has rules (`garments.json`): body, sex, skin
//! and hair never change how the student is treated.
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Look {
    /// How the student is drawn. Says nothing about `sex`, nor the reverse.
    pub body: String,
    /// What the player says the student is, or "unsaid".
    pub sex: String,
    pub skin: String,
    pub hair: String,
    pub hair_color: String,
    pub garment: String,
    pub garment_color: String,
}

impl Default for Look {
    fn default() -> Self {
        Self {
            body: "masculine".into(),
            sex: "unsaid".into(),
            skin: "6".into(),
            hair: "messy".into(),
            hair_color: "brown".into(),
            garment: "hoodie".into(),
            garment_color: "yellow".into(),
        }
    }
}

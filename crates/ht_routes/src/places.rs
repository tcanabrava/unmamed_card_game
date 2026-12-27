#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Shelter {
    Street,
    Floor,
    Bridge,
    Couch,
    Hostel,
    Hotel,
}

impl Shelter {
    pub fn name(self) -> &'static str {
        match self {
            Self::Street => "Street",
            Self::Floor => "Floor",
            Self::Bridge => "Bridge",
            Self::Couch => "Couch",
            Self::Hostel => "Hostel",
            Self::Hotel => "Hotel",
        }
    }

    pub fn recovery(self) -> i32 {
        match self {
            Self::Street => 3,
            Self::Floor => 4,
            Self::Bridge => 5,
            Self::Couch => 7,
            Self::Hostel => 9,
            Self::Hotel => 12,
        }
    }

    pub fn price(self) -> i32 {
        match self {
            Self::Hostel => 180,
            Self::Hotel => 600,
            _ => 0,
        }
    }

    pub fn housing_offer(self) -> String {
        let Some(opponent) = self.opponent() else {
            return "You can rest here for free.".to_owned();
        };
        let cost = match self.price() {
            0 => "free".to_owned(),
            price => format!("€{price}"),
        };
        format!(
            "{} has the final say. Win and you can stay for {cost}. Lose and you’ll sleep on the street next time.",
            opponent.name
        )
    }

    pub fn opponent(self) -> Option<Opponent> {
        match self {
            Self::Couch => Some(Opponent {
                name: "The wary flatmate",
                deck: "sabotaging_colleague",
                resolve: 6,
            }),
            Self::Hostel => Some(Opponent {
                name: "The hostel manager",
                deck: "housing_office",
                resolve: 9,
            }),
            Self::Hotel => Some(Opponent {
                name: "The hotel manager",
                deck: "landlord",
                resolve: 12,
            }),
            _ => None,
        }
    }
}

#[derive(Clone, Copy)]
pub struct Opponent {
    pub name: &'static str,
    pub deck: &'static str,
    pub resolve: i32,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Encounter {
    Professor,
    MiniJob,
    Police,
    Politics,
    Boss,
}

impl Encounter {
    pub fn opponent(self) -> Opponent {
        match self {
            Self::Professor => Opponent {
                name: "Prof. Dr. Dr. Schmit",
                deck: "bad_professor",
                resolve: 10,
            },
            Self::MiniJob => Opponent {
                name: "The shift manager",
                deck: "shift_manager",
                resolve: 7,
            },
            Self::Police => Opponent {
                name: "Police patrol",
                deck: "police",
                resolve: 11,
            },
            Self::Politics => Opponent {
                name: "The housing councillor",
                deck: "politician",
                resolve: 10,
            },
            Self::Boss => Opponent {
                name: "The thesis supervisor",
                deck: "thesis_supervisor",
                resolve: 18,
            },
        }
    }

    pub fn academic(self) -> bool {
        matches!(self, Self::Professor | Self::Boss)
    }
}

#[derive(Clone, Copy)]
pub enum Kind {
    Housing(Shelter),
    Study,
    Fight(Encounter),
}

#[derive(Clone, Copy)]
pub struct Stop {
    pub map_node: &'static str,
    pub name: &'static str,
    pub kind: Kind,
}

use Encounter::{Boss, MiniJob, Police, Politics, Professor};
use Kind::{Fight, Housing, Study};
use Shelter::{Bridge, Couch, Floor, Hostel, Hotel};

const FLOOR: Stop = Stop {
    map_node: "gare",
    name: "Gare waiting-room floor",
    kind: Housing(Floor),
};
const BRIDGE: Stop = Stop {
    map_node: "hamilius",
    name: "Pont Adolphe bridge",
    kind: Housing(Bridge),
};
const SECOND_BRIDGE: Stop = Stop {
    map_node: "grund",
    name: "Pont du Grund bridge",
    kind: Housing(Bridge),
};
const COUCH: Stop = Stop {
    map_node: "bonnevoie_couch",
    name: "Bonnevoie couch",
    kind: Housing(Couch),
};
const SECOND_COUCH: Stop = Stop {
    map_node: "gare_empty",
    name: "Hollerich couch",
    kind: Housing(Couch),
};
const HOSTEL: Stop = Stop {
    map_node: "pfaffenthal",
    name: "Pfaffenthal hostel",
    kind: Housing(Hostel),
};
const HOTEL: Stop = Stop {
    map_node: "place_paris",
    name: "Gare hotel",
    kind: Housing(Hotel),
};
const NEUDORF_HOTEL: Stop = Stop {
    map_node: "philharmonie",
    name: "Neudorf hotel",
    kind: Housing(Hotel),
};
const LIBRARY: Stop = Stop {
    map_node: "kirchberg",
    name: "National Library",
    kind: Study,
};
const CITY_LIBRARY: Stop = Stop {
    map_node: "place_armes",
    name: "City library",
    kind: Study,
};
const READING_ROOM: Stop = Stop {
    map_node: "neumunster",
    name: "Library reading room",
    kind: Study,
};
const CAMPUS: Stop = Stop {
    map_node: "kirchberg_campus",
    name: "University study hall",
    kind: Study,
};
const SEMINAR: Stop = Stop {
    map_node: "limpertsberg",
    name: "University seminar room",
    kind: Study,
};
const OFFICE_HOURS: Stop = Stop {
    map_node: "ban_gasperich",
    name: "Professor's office",
    kind: Fight(Professor),
};
const CAFE: Stop = Stop {
    map_node: "grand_rue",
    name: "Café mini-job",
    kind: Fight(MiniJob),
};
const CANTEEN: Stop = Stop {
    map_node: "auchan",
    name: "Canteen mini-job",
    kind: Fight(MiniJob),
};
const PATROL: Stop = Stop {
    map_node: "rue_strasbourg",
    name: "Gare police patrol",
    kind: Fight(Police),
};
const SQUARE: Stop = Stop {
    map_node: "glacis",
    name: "Square police patrol",
    kind: Fight(Police),
};
const COUNCIL: Stop = Stop {
    map_node: "rotondes",
    name: "Housing council meeting",
    kind: Fight(Politics),
};
const DEFENCE: Stop = Stop {
    map_node: "belval",
    name: "Thesis defence (boss)",
    kind: Fight(Boss),
};

pub struct Route {
    pub name: &'static str,
    pub stops: [Stop; 15],
}

pub static ROUTES: [Route; 4] = [
    Route {
        name: "Bonnevoie and the Grund",
        stops: [
            COUCH,
            CAFE,
            BRIDGE,
            CITY_LIBRARY,
            FLOOR,
            SQUARE,
            READING_ROOM,
            COUNCIL,
            HOSTEL,
            CAMPUS,
            OFFICE_HOURS,
            SEMINAR,
            SECOND_BRIDGE,
            HOTEL,
            DEFENCE,
        ],
    },
    Route {
        name: "The University Circuit",
        stops: [
            FLOOR,
            LIBRARY,
            SEMINAR,
            OFFICE_HOURS,
            BRIDGE,
            PATROL,
            CAMPUS,
            SECOND_COUCH,
            CANTEEN,
            READING_ROOM,
            COUNCIL,
            SECOND_BRIDGE,
            COUCH,
            HOSTEL,
            DEFENCE,
        ],
    },
    Route {
        name: "Two Shifts in the City",
        stops: [
            FLOOR,
            CITY_LIBRARY,
            CAFE,
            HOSTEL,
            COUNCIL,
            BRIDGE,
            CANTEEN,
            CAMPUS,
            SQUARE,
            NEUDORF_HOTEL,
            READING_ROOM,
            OFFICE_HOURS,
            SEMINAR,
            COUCH,
            DEFENCE,
        ],
    },
    Route {
        name: "From the Valley to Campus",
        stops: [
            BRIDGE,
            CITY_LIBRARY,
            PATROL,
            COUCH,
            COUNCIL,
            LIBRARY,
            OFFICE_HOURS,
            SECOND_BRIDGE,
            HOSTEL,
            FLOOR,
            SEMINAR,
            CANTEEN,
            CAMPUS,
            NEUDORF_HOTEL,
            DEFENCE,
        ],
    },
];

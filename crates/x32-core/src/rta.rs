use serde::{Deserialize, Serialize};
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Source {
    pub id: i32,
    pub label: String,
}
pub fn sources() -> Vec<Source> {
    let mut sources: Vec<_> = (1..=32)
        .map(|channel| Source {
            id: channel + 1,
            label: format!("Canal {channel:02}"),
        })
        .collect();
    sources.extend((1..=16).map(|bus| Source {
        id: bus + 49,
        label: format!("Bus {bus:02}"),
    }));
    sources.push(Source {
        id: 72,
        label: "Main L/R".into(),
    });
    sources
}
pub fn valid_source(id: i32) -> bool {
    (2..=33).contains(&id) || (50..=65).contains(&id) || id == 72
}

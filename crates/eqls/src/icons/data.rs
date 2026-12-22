use serde::Serialize;

#[derive(Serialize)]
pub struct SheetAccepted {
    pub sheet: u32,
    pub icons: usize,
}

// represents ariawatch-level group of independent downloads;
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BatchGroup {
    pub id: i64,                    // sqlite ID
    pub name: String,               // name from imported batch file
    pub created_at: String,         // timestamp at which the group was created
    pub removed_at: Option<String>, // see when the group is removed form the active queue
    pub child_gids: Vec<String>,
}

impl BatchGroup {
    pub fn is_removed(&self) -> bool {
        self.removed_at.is_some()
    }
}

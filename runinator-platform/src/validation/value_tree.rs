/// borrowed JSON shape used by iterative validation without allocating a second tree.
pub trait ValueTree: Sized {
    fn array_items(&self) -> impl Iterator<Item = &Self>;
    fn object_entries(&self) -> impl Iterator<Item = (&str, &Self)>;
}

impl ValueTree for serde_json::Value {
    fn array_items(&self) -> impl Iterator<Item = &Self> {
        self.as_array().into_iter().flatten()
    }
    fn object_entries(&self) -> impl Iterator<Item = (&str, &Self)> {
        self.as_object()
            .into_iter()
            .flat_map(|object| object.iter())
            .map(|(key, value)| (key.as_str(), value))
    }
}

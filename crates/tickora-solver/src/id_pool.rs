#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
pub struct IdPool {
    pub(crate) free_array: Vec<i32>,
    pub(crate) next_index: i32,
}

impl IdPool {
    pub fn new() -> IdPool {
        IdPool {
            free_array: Vec::with_capacity(32),
            next_index: 0,
        }
    }

    pub fn destroy(&mut self) {
        *self = IdPool {
            free_array: Vec::new(),
            next_index: 0,
        };
    }

    pub fn alloc_id(&mut self) -> i32 {
        if let Some(id) = self.free_array.pop() {
            return id;
        }

        let id = self.next_index;
        self.next_index += 1;
        id
    }

    pub fn free_id(&mut self, id: i32) {
        debug_assert!(self.next_index > 0);
        debug_assert!(0 <= id && id < self.next_index);
        self.free_array.push(id);
    }

    pub fn id_count(&self) -> i32 {
        self.next_index - self.free_array.len() as i32
    }

    pub fn id_capacity(&self) -> i32 {
        self.next_index
    }

    pub fn id_bytes(&self) -> i32 {
        (self.free_array.capacity() * core::mem::size_of::<i32>()) as i32
    }

    pub fn validate_free_id(&self, id: i32) {
        if self.free_array.contains(&id) {
            return;
        }

        debug_assert!(false, "id {id} is not free");
    }
}

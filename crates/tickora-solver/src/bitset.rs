use crate::core::pop_count64;

#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
pub struct BitSet {
    pub(crate) blocks: Vec<u64>,
    pub(crate) block_count: u32,
}

impl BitSet {
    pub fn new(bit_capacity: u32) -> BitSet {
        let block_capacity = bit_capacity.div_ceil(u64::BITS);
        BitSet {
            blocks: vec![0; block_capacity as usize],
            block_count: 0,
        }
    }

    pub fn destroy(&mut self) {
        self.blocks = Vec::new();
        self.block_count = 0;
    }

    fn block_capacity(&self) -> u32 {
        self.blocks.len() as u32
    }

    pub fn set_bit_count_and_clear(&mut self, bit_count: u32) {
        let block_count = bit_count.div_ceil(u64::BITS);
        if self.block_capacity() < block_count {
            self.destroy();
            let new_bit_capacity = bit_count + (bit_count >> 1);
            *self = BitSet::new(new_bit_capacity);
        }

        self.block_count = block_count;
        for block in &mut self.blocks[..block_count as usize] {
            *block = 0;
        }
    }

    pub fn grow(&mut self, block_count: u32) {
        debug_assert!(block_count > self.block_count);
        if block_count > self.block_capacity() {
            let new_capacity = block_count + block_count / 2;
            self.blocks.resize(new_capacity as usize, 0);
        }

        self.block_count = block_count;
    }

    pub fn in_place_union(&mut self, other: &BitSet) {
        debug_assert!(self.block_count == other.block_count);
        let block_count = self.block_count as usize;
        for i in 0..block_count {
            self.blocks[i] |= other.blocks[i];
        }
    }

    pub fn count_set_bits(&self) -> i32 {
        let mut pop_count = 0;
        for i in 0..self.block_count as usize {
            pop_count += pop_count64(self.blocks[i]);
        }
        pop_count
    }

    pub fn set_bit(&mut self, bit_index: u32) {
        let block_index = bit_index / 64;
        debug_assert!(block_index < self.block_count);
        self.blocks[block_index as usize] |= 1u64 << (bit_index % 64);
    }

    pub fn set_bit_grow(&mut self, bit_index: u32) {
        let block_index = bit_index / 64;
        if block_index >= self.block_count {
            self.grow(block_index + 1);
        }
        self.blocks[block_index as usize] |= 1u64 << (bit_index % 64);
    }

    pub fn clear_bit(&mut self, bit_index: u32) {
        let block_index = bit_index / 64;
        if block_index >= self.block_count {
            return;
        }
        self.blocks[block_index as usize] &= !(1u64 << (bit_index % 64));
    }

    pub fn get_bit(&self, bit_index: u32) -> bool {
        let block_index = bit_index / 64;
        if block_index >= self.block_count {
            return false;
        }
        (self.blocks[block_index as usize] & (1u64 << (bit_index % 64))) != 0
    }

    pub fn bytes(&self) -> i32 {
        self.block_capacity() as i32 * core::mem::size_of::<u64>() as i32
    }

    pub fn block_count(&self) -> u32 {
        self.block_count
    }

    pub fn block(&self, block_index: u32) -> u64 {
        debug_assert!(block_index < self.block_count);
        self.blocks[block_index as usize]
    }
}

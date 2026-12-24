use super::types::HullData;

pub fn hash_hull_data(hull: &HullData) -> u64 {
    hull.hash
}

pub fn compare_hull_data(hull1: &HullData, hull2: &HullData) -> bool {
    if core::ptr::eq(hull1, hull2) {
        return true;
    }
    if hull1.byte_count != hull2.byte_count {
        return false;
    }
    hull1.to_bytes() == hull2.to_bytes()
}

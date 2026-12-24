const MAX_BLOCK_COUNT: i32 = 32;

pub(crate) fn for_each_block(item_count: i32, min_range: i32, mut callback: impl FnMut(i32, i32)) {
    debug_assert!(min_range > 0);

    let block_size = min_range.max((item_count + MAX_BLOCK_COUNT - 1) / MAX_BLOCK_COUNT);
    let mut start = 0;
    while start < item_count {
        let end = (start + block_size).min(item_count);
        callback(start, end);
        start = end;
    }
}

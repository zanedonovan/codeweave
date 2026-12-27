#[inline(never)]
pub fn select<T: Copy>(value: T, flag: bool) -> i32 {
    let _ = std::hint::black_box(value);
    if flag {
        1
    } else {
        2
    }
}

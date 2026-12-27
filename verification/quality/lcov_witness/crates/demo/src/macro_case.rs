macro_rules! branch {
    ($flag:expr) => {
        if $flag {
            41
        } else {
            42
        }
    };
}

#[inline(never)]
pub fn expand(flag: bool) -> i32 {
    branch!(flag)
}

mod generic;
mod macro_case;

#[inline(never)]
fn true_only(flag: bool) -> i32 {
    if flag {
        11
    } else {
        12
    }
}

#[inline(never)]
fn false_only(flag: bool) -> i32 {
    if flag {
        21
    } else {
        22
    }
}

#[inline(never)]
pub fn never_called(flag: bool) -> i32 {
    if flag {
        31
    } else {
        32
    }
}

fn main() {
    let a = std::hint::black_box(true);
    let b = std::hint::black_box(false);
    assert_eq!(true_only(a), 11);
    assert_eq!(false_only(b), 22);
    assert_eq!(generic::select(5u8, a), 1);
    assert_eq!(generic::select(5u16, b), 2);
    assert_eq!(macro_case::expand(a), 41);
}

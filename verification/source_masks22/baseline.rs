// .63 had the C lexical mask only; transport compiles the original full
// immutable kernel module, without substituting a reimplementation of it.
mod cfnptr;
mod mask_io;
fn main()->std::io::Result<()>{
    mask_io::serve(|lang,s|(lang=="c").then(||String::from_utf8(cfnptr::strip_c(s.as_bytes())).unwrap()))
}

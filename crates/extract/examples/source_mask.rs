//! Stdin-only verification transport to the actual production mask API.
#[path = "support/mask_io.rs"]
mod mask_io;
fn main() -> std::io::Result<()> {
    mask_io::serve(|lang, source| {
        cg_kernel::source_mask::project(lang, source, cg_kernel::source_mask::Coordinates::Utf16)
            .map(std::borrow::Cow::into_owned)
    })
}

//! No build scripts or dependencies. Compiler-only witness, never networked.
pub struct Store;
pub struct Ledger;
impl Store {
    pub fn put(&self) -> u8 { 1 }
}
impl Ledger {
    pub fn put(&self) -> u8 { 2 }
}
pub trait Source { fn read(&self) -> u8; }
impl Source for Store {
    fn read(&self) -> u8 { self.put() }
}
pub fn from_store(s: &Store) -> u8 { s.put() }
pub fn from_ledger(s: &Ledger) -> u8 { s.put() }
#[cfg(test)]
mod tests {
    #[test] fn distinct() {
        assert_eq!(super::from_store(&super::Store), 1);
        assert_eq!(super::from_ledger(&super::Ledger), 2);
    }
}
impl Store {
    pub fn r#type(&self) -> u8 { self.put() }
    pub fn café(&self) -> u8 { self.r#type() }
}
pub fn unicode_call(s: &Store) -> u8 { s.café() }

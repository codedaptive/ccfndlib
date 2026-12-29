use ccfndlib::FileInput;

#[derive(Debug, PartialEq, Eq)]
#[expect(
    clippy::large_enum_variant,
    reason = "One owned request per invocation, moved directly into Store::file"
)]
pub(crate) enum Command {
    File(FileInput),
    Get(String),
    Tally,
}

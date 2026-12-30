use crate::Error;

#[test]
fn error_kind_contract() {
    for (error, expected) in [
        (Error::Invalid, "invalid"),
        (Error::NotFound, "not_found"),
        (Error::Conflict, "conflict"),
        (Error::IllegalTransition, "conflict"),
        (Error::Storage, "storage"),
    ] {
        assert_eq!(error.kind(), expected);
    }
}

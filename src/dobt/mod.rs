//! Small support crate for transaction-level database interfaces.
//!
//! The application owns its database and transaction traits. This crate provides
//! typed method descriptors and proc macros for runtime-selected enum adapters.

use serde::Serialize;

/// Describes one supported method's name, params type, and output type.
pub trait DbMethod {
    /// Stable method name for logs, metrics, tracing, or generated clients.
    const NAME: &'static str;

    /// Single method input type.
    type Params: Serialize;

    /// Single method output type.
    type Output: Serialize;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug, Serialize)]
    struct TouchParams {
        value: String,
    }

    struct Touch;

    impl DbMethod for Touch {
        const NAME: &'static str = "test.touch";

        type Params = TouchParams;
        type Output = ();
    }

    #[test]
    fn method_descriptor_can_use_unit_output() {
        fn assert_method<M: DbMethod>() -> &'static str {
            M::NAME
        }

        assert_eq!(assert_method::<Touch>(), "test.touch");
    }
}

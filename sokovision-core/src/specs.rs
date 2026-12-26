//! Specifications for standard-library operations not covered by
//! `creusot-std`. Contracts are erased by stub proc-macros in ordinary builds.

#[allow(unused_imports)]
use creusot_std::logic::Seq;
#[allow(unused_imports)]
use creusot_std::prelude::{View, ensures, extern_spec};

extern_spec! {
    impl String {
        #[ensures(result@ == Seq::empty())]
        fn new() -> String;

        #[ensures(result@ == Seq::empty())]
        fn with_capacity(capacity: usize) -> String;

        #[ensures((^self)@ == self@.snoc(c))]
        fn push(&mut self, c: char);

        #[ensures((^self)@ == self@.concat(s@))]
        fn push_str(&mut self, s: &str);
    }
}

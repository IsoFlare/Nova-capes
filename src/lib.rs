use mod_api::{Hooks, Registrar};

#[derive(Default)]
struct NovaCapes;

#[mod_api::sunrise_mod]
impl Hooks for NovaCapes {
    fn register(&self, _registrar: &mut dyn Registrar) {
        // Stage 1: empty body. Stage 2 adds payloads, layers, GUI here.
    }
}

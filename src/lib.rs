use mod_api::{Hooks, Registrar, RegistrationContext};

#[derive(Default)]
struct NovaCapes;

#[mod_api::sunrise_mod]
impl Hooks for NovaCapes {
    fn register(&self, _registrar: &mut dyn Registrar, _cx: &RegistrationContext) {
        // Stage 1: empty body.
    }
}
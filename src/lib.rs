use mod_api::{self, Hooks};
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};

const MOD_ID: &str = "nova_capes";

const CAPES: &[(&str, &str, u32)] = &[
    ("nova_capes:classic_red", "Classic Red", 0xFFAA2020),
    ("nova_capes:classic_blue", "Classic Blue", 0xFF2040AA),
    ("nova_capes:legendary_gold", "Legendary Gold", 0xFFDAA520),
    ("nova_capes:futuristic_cyan", "Neon Cyan", 0xFF00DDFF),
    ("nova_capes:nature_forest", "Forest", 0xFF206030),
    ("nova_capes:minimal_black", "Minimal Black", 0xFF121212),
];

const TAB_LIBRARY: &str = "library";
const TAB_ABOUT: &str = "about";

struct State {
    tab: &'static str,
    equipped: Option<String>,
    config_path: Option<PathBuf>,
    pending_open: bool,
}

fn state() -> &'static Mutex<State> {
    static S: OnceLock<Mutex<State>> = OnceLock::new();
    S.get_or_init(|| {
        Mutex::new(State {
            tab: TAB_LIBRARY,
            equipped: None,
            config_path: None,
            pending_open: false,
        })
    })
}

fn load_save() -> (&'static str, Option<String>) {
    let path = match state().lock().unwrap().config_path.clone() {
        Some(p) => p,
        None => return (TAB_LIBRARY, None),
    };
    let Ok(text) = std::fs::read_to_string(&path) else {
        return (TAB_LIBRARY, None);
    };
    let mut tab = TAB_LIBRARY;
    let mut equipped = None;
    for line in text.lines() {
        if let Some(v) = line.strip_prefix("tab=") {
            if v == TAB_ABOUT {
                tab = TAB_ABOUT;
            }
        }
        if let Some(v) = line.strip_prefix("equipped=") {
            if !v.is_empty() {
                equipped = Some(v.to_string());
            }
        }
    }
    (tab, equipped)
}

fn write_save() {
    let (path_opt, tab, equipped) = {
        let st = state().lock().unwrap();
        (
            st.config_path.clone(),
            st.tab,
            st.equipped.clone().unwrap_or_default(),
        )
    };
    let Some(path) = path_opt else { return };
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let content = format!("tab={}\nequipped={}\n", tab, equipped);
    let _ = std::fs::write(&path, content);
}

#[derive(Default)]
struct NovaCapes;

#[mod_api::sunrise_mod]
impl mod_api::Hooks for NovaCapes {
    fn register(
        &self,
        _registrar: &mut dyn mod_api::Registrar,
        ctx: &mod_api::RegistrationContext,
    ) {
        if let Some(dir) = ctx.instance_dir().and_then(|d| d.to_path_buf()) {
            let path = dir.join("config").join("nova_capes").join("state.txt");
            state().lock().unwrap().config_path = Some(path);
        }
        let (tab, eq) = load_save();
        let mut st = state().lock().unwrap();
        st.tab = tab;
        st.equipped = eq;
    }

    fn client_player_logging_in(
        &self,
        _host: &mut dyn mod_api::ClientHost,
        _event: &mut mod_api::ClientPlayerLoggingInEvent,
    ) {
        state().lock().unwrap().pending_open = true;
    }

    fn client_tick_post(
        &self,
        host: &mut dyn mod_api::ClientHost,
        _event: &mut mod_api::ClientTickPostEvent,
    ) {
        let should_open = {
            let mut st = state().lock().unwrap();
            if st.pending_open {
                st.pending_open = false;
                true
            } else {
                false
            }
        };
        if should_open && host.mod_screen() != Some(MOD_ID) {
            let _ = host.mod_screen_open(MOD_ID);
        }
    }

    fn screen_render_post(
        &self,
        host: &dyn mod_api::ClientHost,
        event: &mut mod_api::ScreenRenderPostEvent<'_>,
    ) {
        if event.screen.mod_screen != Some(MOD_ID) {
            return;
        }
        draw_wardrobe(host, event.draw, event.screen);
    }

    fn screen_mouse_button_pressed_pre(
        &self,
        host: &mut dyn mod_api::ClientHost,
        event: &mut mod_api::ScreenMouseButtonPressedPreEvent<'_>,
    ) -> mod_api::Flow {
        if event.screen.mod_screen != Some(MOD_ID) {
            return mod_api::Flow::Continue;
        }
        if event.button == 0 && handle_click(host, event.screen) {
            return mod_api::Flow::Cancel;
        }
        mod_api::Flow::Continue
    }

    fn screen_key_pressed_pre(
        &self,
        host: &mut dyn mod_api::ClientHost,
        event: &mut mod_api::ScreenKeyPressedPreEvent<'_>,
    ) -> mod_api::Flow {
        if event.screen.mod_screen == Some(MOD_ID) && event.key == "key.keyboard.escape" {
            host.mod_screen_close(MOD_ID);
            return mod_api::Flow::Cancel;
        }
        mod_api::Flow::Continue
    }
}

fn draw_wardrobe(
    _host: &dyn mod_api::ClientHost,
    draw: &mut dyn mod_api::DrawContext,
    screen: &mod_api::ScreenView<'_>,
) {
    let [w, h] = draw.size();
    draw.fill([0.0, 0.0, w, h], 0xFF121212);

    draw.text("NOVA CAPES", [20.0, 20.0], 0xFF39FF14, true);
    draw.text(
        "Your Style. Your Cape. Your World.",
        [20.0, 42.0],
        0xFF888888,
        false,
    );

    let current_tab = state().lock().unwrap().tab;
    let tabs: [(&str, &str, f32); 2] =
        [(TAB_LIBRARY, "Library", 20.0), (TAB_ABOUT, "About", 130.0)];
    for (tab, label, tx) in tabs {
        let active = current_tab == tab;
        draw.fill(
            [tx, 70.0, 100.0, 26.0],
            if active { 0xFF39FF14 } else { 0xFF333333 },
        );
        draw.text(
            label,
            [tx + 8.0, 76.0],
            if active { 0xFF000000 } else { 0xFFFFFFFF },
            false,
        );
    }

    match current_tab {
        TAB_LIBRARY => draw_library(draw, screen),
        TAB_ABOUT => draw_about(draw),
        _ => {}
    }

    draw.text(
        "Click a cape to equip. Esc to close.",
        [20.0, h - 24.0],
        0xFF888888,
        false,
    );
}

fn draw_library(draw: &mut dyn mod_api::DrawContext, screen: &mod_api::ScreenView<'_>) {
    let equipped = state().lock().unwrap().equipped.clone();
    let mx = screen.mouse[0];
    let my = screen.mouse[1];

    let mut y: f32 = 116.0;
    for &(id, name, color) in CAPES.iter() {
        let hovered = mx >= 20.0 && mx <= 300.0 && my >= y && my <= y + 44.0;
        draw.fill(
            [20.0, y, 280.0, 44.0],
            if hovered { 0xFF252525 } else { 0xFF1B1B1B },
        );
        draw.fill([20.0, y, 44.0, 44.0], color);
        draw.text(name, [70.0, y + 8.0], 0xFFFFFFFF, true);
        draw.text(id, [70.0, y + 24.0], 0xFF888888, false);
        if equipped.as_deref() == Some(id) {
            draw.text("EQUIPPED", [220.0, y + 14.0], 0xFF39FF14, true);
        }
        y += 50.0;
    }
}

fn draw_about(draw: &mut dyn mod_api::DrawContext) {
    draw.text("Nova Capes 0.1.0", [20.0, 116.0], 0xFFFFFFFF, true);
    draw.text("Developer: IsoFlare", [20.0, 140.0], 0xFFAAAAAA, false);
    draw.text(
        "Cape wardrobe for Starling Launcher.",
        [20.0, 162.0],
        0xFFAAAAAA,
        false,
    );
    draw.text(
        "Player rendering: coming in next update.",
        [20.0, 200.0],
        0xFFAA8800,
        false,
    );
}

fn handle_click(_host: &mut dyn mod_api::ClientHost, screen: &mod_api::ScreenView<'_>) -> bool {
    let mx = screen.mouse[0];
    let my = screen.mouse[1];

    let tabs: [(&str, f32); 2] = [(TAB_LIBRARY, 20.0), (TAB_ABOUT, 130.0)];
    for (tab, tx) in tabs {
        if mx >= tx && mx <= tx + 100.0 && my >= 70.0 && my <= 96.0 {
            state().lock().unwrap().tab = tab;
            write_save();
            return true;
        }
    }

    if state().lock().unwrap().tab == TAB_LIBRARY {
        let mut y: f32 = 116.0;
        for &(id, _name, _color) in CAPES.iter() {
            if mx >= 20.0 && mx <= 300.0 && my >= y && my <= y + 44.0 {
                state().lock().unwrap().equipped = Some(id.to_string());
                write_save();
                return true;
            }
            y += 50.0;
        }
    }
    false
}
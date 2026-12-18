use mod_api::{self, Hooks};
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};

const MOD_ID: &str = "nova_capes";

static CAPES: &[(&str, &str, &str, u32, u32)] = &[
    ("Classic Red", "Classic", "nova_capes:classic_red", 0xFFAA2020, 0xFFE06060),
    ("Adventure Map", "Adventure", "nova_capes:adventure_map", 0xFFD2B478, 0xFF8F6038),
    ("Nova Green", "Community", "nova_capes:community_green", 0xFF145028, 0xFF50DC78),
    ("Legendary Gold", "Legendary", "nova_capes:legendary_gold", 0xFFF0DC8C, 0xFFB48228),
    ("Pixel Arcade", "Gaming", "nova_capes:pixel_arcade", 0xFF28283C, 0xFFC850C8),
    ("Forest Canopy", "Nature", "nova_capes:nature_forest", 0xFF143C1E, 0xFF50A05A),
    ("Neon Cyan", "Futuristic", "nova_capes:futuristic_cyan", 0xFF0A141E, 0xFF00DCFF),
    ("Minimal Black", "Minimalist", "nova_capes:minimal_black", 0xFF121212, 0xFF3A3A3A),
];

const NAV: &[(&str, f32)] = &[
    ("Home", 78.0),
    ("Library", 112.0),
    ("My Capes", 146.0),
    ("Import", 180.0),
    ("Multiplayer", 214.0),
    ("Settings", 248.0),
    ("About", 282.0),
];

struct St {
    tab: usize,
    equipped: Option<String>,
    enabled: bool,
    animation: bool,
    multiplayer: bool,
    pending_open: bool,
    dir: Option<PathBuf>,
    size: [f32; 2],
}

fn st() -> &'static Mutex<St> {
    static S: OnceLock<Mutex<St>> = OnceLock::new();
    S.get_or_init(|| {
        Mutex::new(St {
            tab: 0,
            equipped: None,
            enabled: true,
            animation: true,
            multiplayer: true,
            pending_open: false,
            dir: None,
            size: [854.0, 480.0],
        })
    })
}

fn save() {
    let s = st().lock().unwrap();
    let Some(d) = &s.dir else { return };
    let _ = std::fs::create_dir_all(d);
    let txt = format!(
        "tab={}\nequipped={}\n",
        s.tab,
        s.equipped.clone().unwrap_or_default()
    );
    let _ = std::fs::write(d.join("state.txt"), txt);
}

fn load() {
    let Some(d) = st().lock().unwrap().dir.clone() else { return };
    let Ok(txt) = std::fs::read_to_string(d.join("state.txt")) else { return };
    let mut s = st().lock().unwrap();
    for line in txt.lines() {
        if let Some(v) = line.strip_prefix("tab=") {
            s.tab = v.parse().unwrap_or(0);
        }
        if let Some(v) = line.strip_prefix("equipped=") {
            if !v.is_empty() {
                s.equipped = Some(v.to_string());
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, mod_api::Wire)]
struct CapeMsg {
    cape_id: String,
}

static TO_SERVER: OnceLock<Mutex<Option<mod_api::ToServer<CapeMsg>>>> = OnceLock::new();
static PLAYERS: OnceLock<Mutex<Vec<mod_api::PlayerRef>>> = OnceLock::new();

#[derive(Default)]
struct NovaCapes;

#[mod_api::sunrise_mod]
impl mod_api::Hooks for NovaCapes {
    fn register(&self, reg: &mut dyn mod_api::Registrar, ctx: &mod_api::RegistrationContext) {
        if let Some(d) = ctx.instance_dir().and_then(|p| p.to_path_buf()) {
            st().lock().unwrap().dir = Some(d.join("config").join("nova_capes"));
        }
        load();

        let mut h = reg.payload_handlers();
        let mut p = h.registrar("1").optional();

        let to_client = p.play_to_client_typed::<CapeMsg>(
            mod_api::PayloadId("nova_capes:broadcast".into()),
            |_msg, _cx| Ok(()),
        );
        let relay = to_client.clone();

        let to_server = p.play_to_server_typed::<CapeMsg>(
            mod_api::PayloadId("nova_capes:announce".into()),
            move |msg, cx| {
                if let Ok(host) = cx.server_host() {
                    let list: Vec<mod_api::PlayerRef> = PLAYERS
                        .get_or_init(|| Mutex::new(Vec::new()))
                        .lock()
                        .unwrap()
                        .clone();
                    for pl in list {
                        let _ = relay.send(host, pl, &msg);
                    }
                }
                Ok(())
            },
        );

        *TO_SERVER.get_or_init(|| Mutex::new(None)).lock().unwrap() = Some(to_server);
    }

    fn player_logged_in(
        &self,
        host: &mut dyn mod_api::ServerHost,
        e: &mut mod_api::PlayerLoggedInEvent<'_>,
    ) {
        if let Some(player) = host.player(e.player) {
            PLAYERS
                .get_or_init(|| Mutex::new(Vec::new()))
                .lock()
                .unwrap()
                .push(player);
        }
    }

    fn client_player_logging_in(
        &self,
        _h: &mut dyn mod_api::ClientHost,
        _e: &mut mod_api::ClientPlayerLoggingInEvent,
    ) {
        st().lock().unwrap().pending_open = true;
    }

    fn client_tick_post(
        &self,
        host: &mut dyn mod_api::ClientHost,
        _e: &mut mod_api::ClientTickPostEvent,
    ) {
        let open = {
            let mut s = st().lock().unwrap();
            let v = s.pending_open;
            s.pending_open = false;
            v
        };
        if open && host.mod_screen() != Some(MOD_ID) {
            let _ = host.mod_screen_open(MOD_ID);
        }
    }

    fn screen_closing(
        &self,
        _h: &dyn mod_api::ClientHost,
        e: &mut mod_api::ScreenClosingEvent<'_>,
    ) {
        if e.screen.mod_screen == Some(MOD_ID) {
            save();
        }
    }

    fn screen_render_post(
        &self,
        _h: &dyn mod_api::ClientHost,
        e: &mut mod_api::ScreenRenderPostEvent<'_>,
    ) {
        if e.screen.mod_screen != Some(MOD_ID) {
            return;
        }
        draw(e.draw, e.screen);
    }

    fn screen_mouse_button_pressed_pre(
        &self,
        _h: &mut dyn mod_api::ClientHost,
        e: &mut mod_api::ScreenMouseButtonPressedPreEvent<'_>,
    ) -> mod_api::Flow {
        if e.screen.mod_screen == Some(MOD_ID) && e.button == 0 && click(e.screen) {
            return mod_api::Flow::Cancel;
        }
        mod_api::Flow::Continue
    }

    fn screen_key_pressed_pre(
        &self,
        host: &mut dyn mod_api::ClientHost,
        e: &mut mod_api::ScreenKeyPressedPreEvent<'_>,
    ) -> mod_api::Flow {
        if e.screen.mod_screen == Some(MOD_ID) && e.key == "key.keyboard.escape" {
            host.mod_screen_close(MOD_ID);
            return mod_api::Flow::Cancel;
        }
        if e.screen.mod_screen != Some(MOD_ID) && e.key == "key.keyboard.n" {
            if host.mod_screen_open(MOD_ID) {
                return mod_api::Flow::Cancel;
            }
        }
        mod_api::Flow::Continue
    }
}

fn draw(draw: &mut dyn mod_api::DrawContext, screen: &mod_api::ScreenView<'_>) {
    let [w, h] = draw.size();
    st().lock().unwrap().size = [w, h];

    draw.fill([0.0, 0.0, w, h], 0xFF121212);
    draw.fill([0.0, 0.0, w, 60.0], 0xFF181C18);
    draw.fill([0.0, 0.0, w, 2.0], 0xFF39FF14);
    draw.text("NOVA CAPES", [14.0, 16.0], 0xFF39FF14, true);
    draw.text("IsoFlare", [14.0, 38.0], 0xFF888888, false);

    let sb = 150.0_f32.min(w * 0.3);
    draw.fill([0.0, 60.0, sb, h - 60.0], 0xFF0E0E0E);
    draw.fill([sb - 1.0, 60.0, 1.0, h - 60.0], 0xFF2A2A2A);

    let (tab, equipped, enabled) = {
        let s = st().lock().unwrap();
        (s.tab, s.equipped.clone(), s.enabled)
    };

    for (i, &(name, y)) in NAV.iter().enumerate() {
        let active = tab == i;
        if active {
            draw.fill([0.0, y, sb, 28.0], 0xFF1C281C);
            draw.fill([0.0, y, 3.0, 28.0], 0xFF39FF14);
        }
        draw.text(
            name,
            [14.0, y + 6.0],
            if active { 0xFF39FF14 } else { 0xFFAAAAAA },
            false,
        );
    }

    let x = sb + 18.0;
    let cw = (w - x - 18.0).max(100.0);

    match tab {
        0 => {
            draw.text("HOME", [x, 76.0], 0xFF39FF14, true);
            draw.text(
                "Your Style. Your Cape. Your World.",
                [x, 98.0],
                0xFF888888,
                false,
            );
            let id = equipped.as_deref().unwrap_or("");
            let name = CAPES
                .iter()
                .find(|c| c.2 == id)
                .map(|c| c.0)
                .unwrap_or("No cape equipped");
            let (pri, sec) = CAPES
                .iter()
                .find(|c| c.2 == id)
                .map(|c| (c.3, c.4))
                .unwrap_or((0xFF333333, 0xFF555555));

            draw.fill([x, 126.0, 260.0, 240.0], 0xFF1A1A1A);
            if !id.is_empty() {
                draw.fill([x + 86.0, 164.0, 28.0, 76.0], pri);
                draw.fill([x + 86.0, 200.0, 28.0, 14.0], sec);
            }
            draw.fill([x + 56.0, 140.0, 34.0, 34.0], 0xFFC69076);
            draw.fill([x + 56.0, 140.0, 34.0, 10.0], 0xFF3A2A1E);
            draw.fill([x + 60.0, 176.0, 26.0, 44.0], 0xFF29B6F6);
            draw.fill([x + 44.0, 176.0, 16.0, 42.0], 0xFF1E88E5);
            draw.fill([x + 86.0, 176.0, 16.0, 42.0], 0xFF1E88E5);
            draw.fill([x + 60.0, 220.0, 12.0, 40.0], 0xFF283593);
            draw.fill([x + 74.0, 220.0, 12.0, 40.0], 0xFF283593);
            draw.text(name, [x, 376.0], 0xFFFFFFFF, true);
            draw.text(
                if enabled {
                    "Cape rendering: ON"
                } else {
                    "Cape rendering: OFF"
                },
                [x + 280.0, 140.0],
                0xFF39FF14,
                false,
            );
            draw.text(
                "Press N inside Inventory / Pause to open anytime",
                [x, 400.0],
                0xFF888888,
                false,
            );
        }
        1 => {
            draw.text("CAPE LIBRARY", [x, 76.0], 0xFF39FF14, true);
            let mut y = 110.0;
            for &(name, cat, id, pri, sec) in CAPES {
                let hov = screen.mouse[0] >= x
                    && screen.mouse[0] <= x + 300.0
                    && screen.mouse[1] >= y
                    && screen.mouse[1] <= y + 42.0;
                draw.fill(
                    [x, y, 300.0, 42.0],
                    if hov { 0xFF252825 } else { 0xFF1B1B1B },
                );
                draw.fill([x + 6.0, y + 6.0, 44.0, 30.0], pri);
                draw.fill([x + 6.0, y + 18.0, 44.0, 8.0], sec);
                draw.text(name, [x + 58.0, y + 6.0], 0xFFFFFFFF, true);
                draw.text(cat, [x + 58.0, y + 24.0], 0xFF888888, false);
                if equipped.as_deref() == Some(id) {
                    draw.text("EQUIPPED", [x + 230.0, y + 14.0], 0xFF39FF14, true);
                }
                y += 48.0;
            }
        }
        2 => {
            draw.text("MY CAPES", [x, 76.0], 0xFF39FF14, true);
            draw.text(
                "Place 64x32 PNG files in config/nova_capes/capes/",
                [x, 104.0],
                0xFFAAAAAA,
                false,
            );
        }
        3 => {
            draw.text("IMPORT", [x, 76.0], 0xFF39FF14, true);
            draw.text(
                "Folder: config/nova_capes/capes/",
                [x, 104.0],
                0xFF39FF14,
                false,
            );
        }
        4 => {
            draw.text("MULTIPLAYER", [x, 76.0], 0xFF39FF14, true);
            draw.text(
                "Custom payload relay for Nova Capes clients.",
                [x, 104.0],
                0xFFAAAAAA,
                false,
            );
        }
        5 => {
            draw.text("SETTINGS", [x, 76.0], 0xFF39FF14, true);
            draw.fill([x, 110.0, cw.min(360.0), 30.0], 0xFF1A1A1A);
            draw.text(
                "Cape rendering (click to toggle)",
                [x + 10.0, 116.0],
                0xFFFFFFFF,
                false,
            );
            draw.text(
                if enabled { "ON" } else { "OFF" },
                [x + 300.0, 116.0],
                0xFF39FF14,
                true,
            );
        }
        _ => {
            draw.text("ABOUT", [x, 76.0], 0xFF39FF14, true);
            draw.text("Nova Capes v0.2.0 - IsoFlare", [x, 110.0], 0xFFFFFFFF, true);
            draw.text(
                "Your Style. Your Cape. Your World.",
                [x, 136.0],
                0xFFAAAAAA,
                false,
            );
        }
    }
}

fn click(screen: &mod_api::ScreenView<'_>) -> bool {
    let mx = screen.mouse[0];
    let my = screen.mouse[1];
    let w = st().lock().unwrap().size[0];
    let sb = 150.0_f32.min(w * 0.3);

    if mx <= sb {
        for (i, &(_, y)) in NAV.iter().enumerate() {
            if my >= y && my <= y + 28.0 {
                st().lock().unwrap().tab = i;
                save();
                return true;
            }
        }
        return false;
    }

    let x = sb + 18.0;
    let tab = st().lock().unwrap().tab;

    if tab == 1 {
        let mut y = 110.0;
        for &(_, _, id, _, _) in CAPES {
            if mx >= x && mx <= x + 300.0 && my >= y && my <= y + 42.0 {
                st().lock().unwrap().equipped = Some(id.to_string());
                save();
                return true;
            }
            y += 48.0;
        }
    } else if tab == 5 {
        if mx >= x && mx <= x + 360.0 && my >= 110.0 && my <= 140.0 {
            let mut s = st().lock().unwrap();
            s.enabled = !s.enabled;
            save();
            return true;
        }
    }
    false
}
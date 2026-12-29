//! Probelauf: spielt Eingaben im laufenden Spiel ab und macht Bilder davon, mit
//! Fenster, Uhr und allen Systemen wie beim Spielen.
//!
//! `FLIPBURN_SPIEL="Escape;bild:menue;ArrowDown;Enter;warte:2;ende"`, Schritte
//! durch Strichpunkt getrennt:
//! - `Escape`, `Enter`, `ArrowDown`, `KeyA`, `Period` …: Name des `KeyCode`;
//!   `KeyA:1.5` hält so viele Sekunden, `Super+KeyS` mit Cmd.
//! - `text:…` tippt Zeichen (`\n` Zeilenwechsel, `\s` Strichpunkt).
//! - `klick:x,y` in logischen Pixeln, `warte:Sekunden`, `bild:Name`.
//! - `ziehen:x0,y0,x1,y1` mit gedrückter Maustaste, `rad:Rasten`.
//! - `zu` schließt das Fenster, `ende` beendet ohne Weiteres.
//!
//! Bilder landen in `FLIPBURN_SPIEL_BILDER`.

use crate::{
    map::{MapCamera, MapScene},
    screenshot::{FORMAT, store},
    ship_view::ShipCamera,
};
use bevy::{
    camera::{ImageRenderTarget, RenderTarget},
    input::{
        ButtonState, InputSystems,
        keyboard::{Key, KeyboardInput},
        mouse::{MouseButtonInput, MouseScrollUnit, MouseWheel},
        touch::TouchPhase,
    },
    prelude::*,
    render::{
        gpu_readback::{Readback, ReadbackComplete},
        render_resource::TextureUsages,
    },
    window::{PrimaryWindow, WindowCloseRequested},
    winit::{UpdateMode, WinitSettings},
};
use std::{collections::VecDeque, path::PathBuf};

/// Pause nach jedem Schritt und Dauer eines Tastendrucks in s.
const PAUSE: f64 = 0.12;
const TAP: f64 = 0.06;

#[derive(Resource)]
struct Script {
    steps: VecDeque<String>,
    folder: PathBuf,
    /// Bis dahin geschieht nichts.
    until: f64,
    /// Was danach losgelassen wird.
    keys: Vec<(KeyCode, Key)>,
    button: bool,
    target: Option<(Handle<Image>, UVec2)>,
}

/// Name, `KeyCode` und Zeichen auf deutscher Tastatur.
fn key(name: &str) -> Option<(KeyCode, Key)> {
    use KeyCode as K;
    let named = [
        ("Escape", K::Escape, Key::Escape),
        ("Enter", K::Enter, Key::Enter),
        ("Space", K::Space, Key::Space),
        ("Tab", K::Tab, Key::Tab),
        ("Delete", K::Delete, Key::Delete),
        ("Backspace", K::Backspace, Key::Backspace),
        ("ArrowUp", K::ArrowUp, Key::ArrowUp),
        ("ArrowDown", K::ArrowDown, Key::ArrowDown),
        ("ArrowLeft", K::ArrowLeft, Key::ArrowLeft),
        ("ArrowRight", K::ArrowRight, Key::ArrowRight),
        ("Super", K::SuperLeft, Key::Super),
        ("Shift", K::ShiftLeft, Key::Shift),
        ("Period", K::Period, Key::Character(".".into())),
        ("Comma", K::Comma, Key::Character(",".into())),
        ("F3", K::F3, Key::F3),
        ("F1", K::F1, Key::F1),
        ("Digit3", K::Digit3, Key::Character("3".into())),
        ("Digit0", K::Digit0, Key::Character("0".into())),
        ("Digit1", K::Digit1, Key::Character("1".into())),
        ("Digit2", K::Digit2, Key::Character("2".into())),
        ("Digit4", K::Digit4, Key::Character("4".into())),
        ("Digit6", K::Digit6, Key::Character("6".into())),
        ("KeyN", K::KeyN, Key::Character("n".into())),
        ("KeyP", K::KeyP, Key::Character("p".into())),
        ("KeyZ", K::KeyZ, Key::Character("z".into())),
        ("Digit5", K::Digit5, Key::Character("5".into())),
        ("KeyA", K::KeyA, Key::Character("a".into())),
        ("KeyB", K::KeyB, Key::Character("b".into())),
        ("KeyE", K::KeyE, Key::Character("e".into())),
        ("KeyH", K::KeyH, Key::Character("h".into())),
        ("KeyM", K::KeyM, Key::Character("m".into())),
        ("KeyR", K::KeyR, Key::Character("r".into())),
        ("KeyS", K::KeyS, Key::Character("s".into())),
        ("KeyT", K::KeyT, Key::Character("t".into())),
        ("KeyV", K::KeyV, Key::Character("v".into())),
        ("KeyX", K::KeyX, Key::Character("x".into())),
    ];
    named.into_iter().find(|k| k.0 == name).map(|(_, code, key)| (code, key))
}

fn event(
    (key_code, logical_key): (KeyCode, Key),
    state: ButtonState,
    window: Entity,
) -> KeyboardInput {
    let text = match &logical_key {
        Key::Character(c) => Some(c.clone()),
        _ => None,
    };
    KeyboardInput { key_code, logical_key, state, text, repeat: false, window }
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn play(
    mut commands: Commands,
    time: Res<Time<Real>>,
    mut script: ResMut<Script>,
    window: Single<(Entity, &mut Window), With<PrimaryWindow>>,
    cameras: Query<Entity, Or<(With<ShipCamera>, With<MapCamera>, With<MapScene>)>>,
    mut images: ResMut<Assets<Image>>,
    mut keyboard: MessageWriter<KeyboardInput>,
    (mut mouse, mut wheel): (MessageWriter<MouseButtonInput>, MessageWriter<MouseWheel>),
    mut close: MessageWriter<WindowCloseRequested>,
    mut exit: MessageWriter<AppExit>,
) {
    let now = time.elapsed_secs_f64();
    if now < script.until {
        return;
    }
    let (entity, mut window) = window.into_inner();
    let click = |state| MouseButtonInput { button: MouseButton::Left, state, window: entity };
    for key in std::mem::take(&mut script.keys).into_iter().rev() {
        keyboard.write(event(key, ButtonState::Released, entity));
    }
    if std::mem::take(&mut script.button) {
        mouse.write(click(ButtonState::Released));
    }
    script.until = now + PAUSE;
    let Some(step) = script.steps.pop_front() else { return };
    info!("Probelauf: {step}");
    let (what, value) = step.split_once(':').unwrap_or((&step, ""));
    let seconds = value.parse::<f64>().ok();
    match what {
        "warte" => script.until = now + seconds.unwrap_or(1.0),
        // Bei schlafendem Bildschirm bleibt das Fenster schwarz: Die Kameras
        // zeichnen für die Aufnahme kurz in ein eigenes Bild.
        "bild" => {
            // Zeilen als Vielfaches von 256 Byte, wie in `screenshot`.
            let size = window.physical_size() & UVec2::new(!63, !0);
            let mut image = Image::new_target_texture(size.x, size.y, FORMAT, None);
            image.texture_descriptor.usage |= TextureUsages::COPY_SRC;
            let target = images.add(image);
            let render =
                ImageRenderTarget { handle: target.clone(), scale_factor: window.scale_factor() };
            for camera in &cameras {
                commands.entity(camera).insert(RenderTarget::Image(render.clone()));
            }
            script.target = Some((target, size));
            // Für das neue Ziel entstehen erst die Pipelines.
            script.until = now + 1.0;
            script.steps.push_front(format!("foto:{value}"));
        }
        "foto" => {
            let path = script.folder.join(format!("{value}.png")).display().to_string();
            if let Some((target, size)) = script.target.clone() {
                let save = move |read: On<ReadbackComplete>, mut commands: Commands| {
                    if let Err(e) = store(&read.data, size, &path) {
                        error!("Bild nicht gespeichert: {e}");
                    }
                    commands.entity(read.entity).try_despawn();
                };
                commands.spawn(Readback::texture(target)).observe(save);
            }
            script.steps.push_front("fenster".into());
        }
        "fenster" => {
            for camera in &cameras {
                commands.entity(camera).insert(RenderTarget::default());
            }
            script.target = None;
        }
        "text" => {
            for c in value.replace("\\n", "\n").replace("\\s", ";").chars() {
                let key = match c {
                    '\n' => Key::Enter,
                    c => Key::Character(c.to_string().into()),
                };
                for state in [ButtonState::Pressed, ButtonState::Released] {
                    keyboard.write(event((KeyCode::F20, key.clone()), state, entity));
                }
            }
        }
        "klick" => {
            let at = value
                .split_once(',')
                .and_then(|(x, y)| Some(Vec2::new(x.trim().parse().ok()?, y.trim().parse().ok()?)));
            // Erst hinfahren, im nächsten Schritt drücken: Bevy braucht ein Bild,
            // um zu sehen, was unter dem Zeiger liegt.
            window.set_cursor_position(at);
            script.steps.push_front("druck".into());
        }
        "rad" => {
            wheel.write(MouseWheel {
                unit: MouseScrollUnit::Line,
                x: 0.0,
                y: value.parse().unwrap_or(1.0),
                window: entity,
                phase: TouchPhase::Moved,
            });
        }
        // Von einem Punkt zum anderen ziehen: hinfahren, drücken, in Schritten
        // bewegen, loslassen.
        "ziehen" => {
            let v: Vec<f32> = value.split(',').filter_map(|x| x.trim().parse().ok()).collect();
            if let [x0, y0, x1, y1] = v[..] {
                window.set_cursor_position(Some(Vec2::new(x0, y0)));
                let mut steps: Vec<String> = (1..=8)
                    .map(|i| {
                        let k = i as f32 / 8.0;
                        format!("hin:{},{}", x0 + (x1 - x0) * k, y0 + (y1 - y0) * k)
                    })
                    .collect();
                steps.insert(0, "halten".into());
                steps.push("los".into());
                for step in steps.into_iter().rev() {
                    script.steps.push_front(step);
                }
            }
        }
        "halten" => {
            mouse.write(click(ButtonState::Pressed));
        }
        "los" => {
            mouse.write(click(ButtonState::Released));
        }
        "hin" => {
            let at = value
                .split_once(',')
                .and_then(|(x, y)| Some(Vec2::new(x.parse().ok()?, y.parse().ok()?)));
            window.set_cursor_position(at);
        }
        "druck" => {
            mouse.write(click(ButtonState::Pressed));
            (script.button, script.until) = (true, now + TAP);
        }
        "zu" => {
            close.write(WindowCloseRequested { window: entity });
        }
        "ende" => {
            exit.write(AppExit::Success);
        }
        keys => {
            script.until = now + seconds.unwrap_or(TAP);
            for name in keys.split('+') {
                let Some(key) = key(name) else {
                    error!("Probelauf: {name} kenne ich nicht");
                    continue;
                };
                keyboard.write(event(key.clone(), ButtonState::Pressed, entity));
                script.keys.push(key);
            }
        }
    }
}

pub struct PlayPlugin;

impl Plugin for PlayPlugin {
    fn build(&self, app: &mut App) {
        let Ok(steps) = std::env::var("FLIPBURN_SPIEL") else { return };
        let folder = std::env::var_os("FLIPBURN_SPIEL_BILDER").map_or(".".into(), PathBuf::from);
        app.insert_resource(Script {
            steps: steps.split(';').map(|s| s.trim().to_string()).collect(),
            folder,
            until: 0.0,
            keys: Vec::new(),
            button: false,
            target: None,
        })
        // Läuft auch, wenn das Fenster nicht vorne ist.
        .insert_resource(WinitSettings {
            focused_mode: UpdateMode::Continuous,
            unfocused_mode: UpdateMode::Continuous,
        })
        .add_systems(PreUpdate, play.before(InputSystems));
    }
}

//! Scripted run: plays input into the running game and takes pictures of it, with the clock and
//! all systems as in real play, but without a window unless `FLIPBURN_SHOW` is set. [`PlayPlugin`] adds one system, `play`, in `PreUpdate` before
//! Bevy's input systems, so injected events look like real ones. It does nothing unless
//! `FLIPBURN_PLAY` is set, and owns the `Script` resource.
//!
//! `FLIPBURN_PLAY="Escape;picture:menu;ArrowDown;Enter;wait:2;quit"`: steps separated by
//! semicolons, surrounding blanks are trimmed. After each step the run pauses 0.12 s. Commands:
//!
//! - A key name: `Escape`, `Enter`, `Space`, `Tab`, `Delete`, `Backspace`, `ArrowUp`, `ArrowDown`,
//!   `ArrowLeft`, `ArrowRight`, `Super` (Cmd), `Shift`, `Control`, `Period`, `Comma`, `F1`, `F3`, `Digit0` to
//!   `Digit9`, `KeyA`, `KeyB`, `KeyD`, `KeyE`, `KeyH`, `KeyI`, `KeyJ`, `KeyK`, `KeyL`, `KeyM`,
//!   `KeyN`, `KeyO`, `KeyP`, `KeyQ`, `KeyR`, `KeyS`, `KeyT`, `KeyU`, `KeyV`, `KeyW`, `KeyX`,
//!   `KeyZ`. The key is pressed for 0.06 s; `KeyA:1.5` holds it for that many
//!   seconds; `Super+KeyS` presses several together. Unknown names are reported and skipped.
//! - `text:…` types characters (`\n` is Enter, `\s` a semicolon).
//! - `click:x,y` moves the cursor to logical pixel coordinates and left-clicks.
//! - `drag:x0,y0,x1,y1` drags with the left button held.
//! - `wheel:n` turns the mouse wheel by `n` lines (default 1).
//! - `wait:s` waits `s` seconds (default 1).
//! - `picture:name` saves `name.png` into `FLIPBURN_PLAY_PICTURES` (default: the current folder).
//! - `close` requests closing the window; `quit` quits immediately.
//!
//! The steps `shoot`, `window`, `press`, `hold`, `move` and `release` are queued internally by the
//! commands above (take the readback, restore the window target, press, hold, move, release).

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

/// Pause after every step in s.
const PAUSE: f64 = 0.12;
/// Duration of a key press or click in s.
const TAP: f64 = 0.06;

/// State of the scripted run.
#[derive(Resource)]
struct Script {
    /// Steps still to do, front first.
    steps: VecDeque<String>,
    /// Where pictures go.
    folder: PathBuf,
    /// Real time in s until which nothing happens.
    until: f64,
    /// Keys to release at the next step.
    keys: Vec<(KeyCode, Key)>,
    /// Whether the left button is to be released at the next step.
    button: bool,
    /// Offscreen image and its size while a picture is being taken.
    target: Option<(Handle<Image>, UVec2)>,
}

/// Key code and logical key (character as on a German layout) for a key name; `None` if unknown.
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
        ("Control", K::ControlLeft, Key::Control),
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
        ("KeyC", K::KeyC, Key::Character("c".into())),
        ("KeyF", K::KeyF, Key::Character("f".into())),
        ("KeyG", K::KeyG, Key::Character("g".into())),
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
        ("Digit7", K::Digit7, Key::Character("7".into())),
        ("Digit8", K::Digit8, Key::Character("8".into())),
        ("Digit9", K::Digit9, Key::Character("9".into())),
        ("KeyD", K::KeyD, Key::Character("d".into())),
        ("KeyI", K::KeyI, Key::Character("i".into())),
        ("KeyJ", K::KeyJ, Key::Character("j".into())),
        ("KeyK", K::KeyK, Key::Character("k".into())),
        ("KeyL", K::KeyL, Key::Character("l".into())),
        ("KeyO", K::KeyO, Key::Character("o".into())),
        ("KeyQ", K::KeyQ, Key::Character("q".into())),
        ("KeyU", K::KeyU, Key::Character("u".into())),
        ("KeyW", K::KeyW, Key::Character("w".into())),
    ];
    named.into_iter().find(|k| k.0 == name).map(|(_, code, key)| (code, key))
}

/// A keyboard message as winit would send it.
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

/// Executes at most one step per call, after releasing what the previous step pressed. See the
/// module docs for the commands.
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
    info!("Scripted run: {step}");
    let (what, value) = step.split_once(':').unwrap_or((&step, ""));
    let seconds = value.parse::<f64>().ok();
    match what {
        "wait" => script.until = now + seconds.unwrap_or(1.0),
        // With the screen asleep the window stays black: the cameras briefly draw into an image of
        // their own for the picture.
        "picture" => {
            // Rows are multiples of 256 bytes, as in `screenshot`.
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
            // The pipelines for the new target are only built now.
            script.until = now + 1.0;
            script.steps.push_front(format!("shoot:{value}"));
        }
        "shoot" => {
            let path = script.folder.join(format!("{value}.png")).display().to_string();
            if let Some((target, size)) = script.target.clone() {
                let save = move |read: On<ReadbackComplete>, mut commands: Commands| {
                    if let Err(e) = store(&read.data, size, &path) {
                        error!("Picture not saved: {e}");
                    }
                    commands.entity(read.entity).try_despawn();
                };
                commands.spawn(Readback::texture(target)).observe(save);
            }
            script.steps.push_front("window".into());
        }
        "window" => {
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
        "click" => {
            let at = value
                .split_once(',')
                .and_then(|(x, y)| Some(Vec2::new(x.trim().parse().ok()?, y.trim().parse().ok()?)));
            // Move first, press in the next step: Bevy needs a frame to see what lies under the
            // pointer.
            window.set_cursor_position(at);
            script.steps.push_front("press".into());
        }
        "wheel" => {
            wheel.write(MouseWheel {
                unit: MouseScrollUnit::Line,
                x: 0.0,
                y: value.parse().unwrap_or(1.0),
                window: entity,
                phase: TouchPhase::Moved,
            });
        }
        // Drag from one point to another: move there, press, move in eight steps, release.
        "drag" => {
            let v: Vec<f32> = value.split(',').filter_map(|x| x.trim().parse().ok()).collect();
            if let [x0, y0, x1, y1] = v[..] {
                window.set_cursor_position(Some(Vec2::new(x0, y0)));
                let mut steps: Vec<String> = (1..=8)
                    .map(|i| {
                        let k = i as f32 / 8.0;
                        format!("move:{},{}", x0 + (x1 - x0) * k, y0 + (y1 - y0) * k)
                    })
                    .collect();
                steps.insert(0, "hold".into());
                steps.push("release".into());
                for step in steps.into_iter().rev() {
                    script.steps.push_front(step);
                }
            }
        }
        "hold" => {
            mouse.write(click(ButtonState::Pressed));
        }
        "release" => {
            mouse.write(click(ButtonState::Released));
        }
        "move" => {
            let at = value
                .split_once(',')
                .and_then(|(x, y)| Some(Vec2::new(x.parse().ok()?, y.parse().ok()?)));
            window.set_cursor_position(at);
        }
        "press" => {
            mouse.write(click(ButtonState::Pressed));
            (script.button, script.until) = (true, now + TAP);
        }
        "close" => {
            close.write(WindowCloseRequested { window: entity });
        }
        "quit" => {
            exit.write(AppExit::Success);
        }
        keys => {
            script.until = now + seconds.unwrap_or(TAP);
            for name in keys.split('+') {
                let Some(key) = key(name) else {
                    error!("Scripted run: unknown key {name}");
                    continue;
                };
                keyboard.write(event(key.clone(), ButtonState::Pressed, entity));
                script.keys.push(key);
            }
        }
    }
}

/// Installs the scripted run if `FLIPBURN_PLAY` is set.
pub struct PlayPlugin;

impl Plugin for PlayPlugin {
    fn build(&self, app: &mut App) {
        let Ok(steps) = std::env::var("FLIPBURN_PLAY") else { return };
        let folder = std::env::var_os("FLIPBURN_PLAY_PICTURES").map_or(".".into(), PathBuf::from);
        app.insert_resource(Script {
            steps: steps.split(';').map(|s| s.trim().to_string()).collect(),
            folder,
            until: 0.0,
            keys: Vec::new(),
            button: false,
            target: None,
        })
        // Keep running even when the window is not in front.
        .insert_resource(WinitSettings {
            focused_mode: UpdateMode::Continuous,
            unfocused_mode: UpdateMode::Continuous,
        })
        .add_systems(PreUpdate, play.before(InputSystems));
    }
}

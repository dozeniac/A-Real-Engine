//! What happens after the graphics card was taken away from a window: a driver
//! that starts again, a browser that cleans up, or a phone that needs the memory.
//! Nothing on the card is left then. The game itself still has everything, so a
//! new renderer shows it again.

use std::time::Duration;

#[cfg(target_arch = "wasm32")]
use wasm_bindgen::JsValue;
use web_time::Instant;

/// How long it waits before it asks for the card again.
const PAUSE: Duration = Duration::from_millis(500);
/// So often it asks. A driver takes some seconds to start again.
const MOST_TRIES: u32 = 40;
/// A card that goes away more often than this within [`SHORTLY`] would go away
/// again and again, most likely because of what it has to draw.
const MOST_LOSSES: usize = 2;
const SHORTLY: Duration = Duration::from_secs(60);

/// What to do now while the card is away.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    Wait,
    /// Ask for the card.
    Try,
    /// It does not come back. Says so once.
    GiveUp,
}

/// Decides when to ask for a lost graphics card again, and when to stop.
#[derive(Debug, Default)]
pub struct Comeback {
    losses: Vec<Instant>,
    away: bool,
    gave_up: bool,
    tries: u32,
    last_try: Option<Instant>,
}

impl Comeback {
    /// The card is gone.
    pub fn lost(&mut self, now: Instant) {
        self.losses
            .retain(|loss| now.saturating_duration_since(*loss) < SHORTLY);
        self.losses.push(now);
        self.away = true;
        self.tries = 0;
        self.last_try = None;
    }

    /// There is a picture again.
    pub fn is_back(&mut self) {
        self.away = false;
    }

    pub fn is_away(&self) -> bool {
        self.away
    }

    pub fn step(&mut self, now: Instant) -> Step {
        if !self.away || self.gave_up {
            return Step::Wait;
        }
        // Tries and not seconds: a page in the background stands still.
        if self.losses.len() > MOST_LOSSES || self.tries >= MOST_TRIES {
            self.gave_up = true;
            return Step::GiveUp;
        }
        let since = self.last_try.map(|at| now.saturating_duration_since(at));
        if since.is_some_and(|since| since < PAUSE) {
            return Step::Wait;
        }
        self.last_try = Some(now);
        self.tries += 1;
        Step::Try
    }
}

/// What a browser does with WebGL: it takes the context away and gives the same
/// one back, but only to pages that say that they can go on.
#[cfg(target_arch = "wasm32")]
pub(crate) struct WebGl {
    context: JsValue,
    /// It went away since somebody asked, even if it is there again.
    went: std::rc::Rc<std::cell::Cell<bool>>,
}

#[cfg(target_arch = "wasm32")]
impl WebGl {
    /// `None` for a canvas that is drawn with WebGPU.
    pub fn of(canvas: &web_sys::HtmlCanvasElement) -> Option<Self> {
        use wasm_bindgen::prelude::*;
        let context = canvas.get_context("webgl2").ok().flatten()?;
        let went = std::rc::Rc::new(std::cell::Cell::new(false));
        let note = went.clone();
        let goes = Closure::<dyn Fn(web_sys::Event)>::new(move |event: web_sys::Event| {
            event.prevent_default();
            note.set(true);
            // The next picture notices it too, but a hidden page draws none. It may
            // also have noticed first, and given up.
            if crate::window::page_says("data-lost").as_deref() != Some("yes") {
                crate::window::tell_page("data-lost", "back");
            }
        });
        canvas
            .add_event_listener_with_callback("webglcontextlost", goes.as_ref().unchecked_ref())
            .ok()?;
        goes.forget();
        let webgl = Self {
            context: context.into(),
            went,
        };
        for (name, about) in Self::MAKES {
            webgl.never_empty_handed(name, about);
        }
        webgl.find_blocks();
        Some(webgl)
    }

    /// What makes something, and what it needs to make a first one.
    const MAKES: [(&'static str, [u32; 2]); 10] = [
        ("createBuffer", [0, 0]),
        ("createTexture", [0, 0]),
        ("createFramebuffer", [0, 0]),
        ("createRenderbuffer", [0, 0]),
        ("createSampler", [0, 0]),
        ("createVertexArray", [0, 0]),
        ("createQuery", [0, 0]),
        ("createProgram", [0, 0]),
        // A vertex shader.
        ("createShader", [0x8B31, 0]),
        // When all commands are done.
        ("fenceSync", [0x9117, 0]),
    ];

    /// The context can go away in the middle of a picture. It gives nothing from then
    /// on, and wgpu ends the program because of that. So it gives the same useless
    /// thing again and again, until the picture is over and the loss is noticed.
    fn never_empty_handed(&self, name: &str, [first, second]: [u32; 2]) {
        let spare = self
            .function(name)
            .and_then(|make| {
                make.call2(&self.context, &first.into(), &second.into())
                    .ok()
            })
            .unwrap_or_default();
        self.answer(name, move |context, make, a, b| {
            let made = make.call2(context, a, b).unwrap_or_default();
            match made.is_object() {
                true => made,
                false => spare.clone(),
            }
        });
    }

    /// Without a context no program has any blocks, but wgpu counts on them.
    fn find_blocks(&self) {
        const NONE: f64 = u32::MAX as f64;
        self.answer("getUniformBlockIndex", |context, ask, program, name| {
            let found = ask.call2(context, program, name).unwrap_or_default();
            match found.as_f64() {
                Some(index) if index != NONE || !is_lost(context) => found,
                _ => 0.into(),
            }
        });
    }

    /// Whether it went away since the last time that this was asked.
    pub fn went(&self) -> bool {
        self.went.take()
    }

    pub fn is_lost(&self) -> bool {
        is_lost(&self.context)
    }

    fn function(&self, name: &str) -> Option<js_sys::Function> {
        use wasm_bindgen::JsCast;
        let found = js_sys::Reflect::get(&self.context, &name.into()).ok()?;
        found.dyn_into().ok()
    }

    /// From now on, the context answers in another way. The answer gets the context,
    /// what it did itself, and what it was asked.
    fn answer(
        &self,
        name: &str,
        answer: impl Fn(&JsValue, &js_sys::Function, &JsValue, &JsValue) -> JsValue + 'static,
    ) {
        use wasm_bindgen::prelude::*;
        let Some(own) = self.function(name) else {
            return;
        };
        let context = self.context.clone();
        let instead = Closure::<dyn Fn(JsValue, JsValue) -> JsValue>::new(move |a, b| {
            answer(&context, &own, &a, &b)
        });
        let _ = js_sys::Reflect::set(&self.context, &name.into(), &instead.into_js_value());
    }
}

#[cfg(target_arch = "wasm32")]
fn is_lost(context: &JsValue) -> bool {
    use wasm_bindgen::JsCast;
    let ask = js_sys::Reflect::get(context, &"isContextLost".into()).ok();
    ask.and_then(|ask| ask.dyn_into::<js_sys::Function>().ok())
        .and_then(|ask| ask.call0(context).ok())
        .is_some_and(|lost| lost.is_truthy())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_asks_for_a_while_and_then_gives_up_once() {
        let start = Instant::now();
        let mut comeback = Comeback::default();
        assert_eq!(comeback.step(start), Step::Wait);
        comeback.lost(start);
        assert_eq!(comeback.step(start), Step::Try);
        assert_eq!(comeback.step(start + PAUSE / 2), Step::Wait);
        for number in 1..MOST_TRIES {
            assert_eq!(comeback.step(start + PAUSE * number), Step::Try);
        }
        let end = start + PAUSE * MOST_TRIES;
        assert_eq!(comeback.step(end), Step::GiveUp);
        assert_eq!(comeback.step(end + PAUSE), Step::Wait);
    }

    #[test]
    fn a_card_that_goes_away_again_and_again_is_let_go() {
        let start = Instant::now();
        let lose_every = |pause: Duration| {
            let mut comeback = Comeback::default();
            (0..6)
                .map(|number| {
                    let now = start + pause * number;
                    comeback.lost(now);
                    let step = comeback.step(now);
                    comeback.is_back();
                    step
                })
                .position(|step| step == Step::GiveUp)
        };
        assert_eq!(lose_every(Duration::from_secs(10)), Some(MOST_LOSSES));
        assert_eq!(lose_every(SHORTLY), None);
    }
}

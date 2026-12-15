//! One gesture per contact. GPUI delivers momentum as additional moves after Ended.
use gpui::{Context, Entity, Pixels, Point, ScrollEvent, TouchPhase, Window, point, px};
use state::Playback;
use std::time::{Duration, Instant};

#[derive(Clone, Copy)]
pub(crate) enum Surface {
    Mini,
    Pane,
    Full,
}

#[derive(Default)]
pub(crate) struct PlayerSwipe {
    drag: Option<Point<Pixels>>,
    settle: Option<(Instant, Point<Pixels>)>,
}

impl PlayerSwipe {
    pub fn follow<T: 'static>(
        &mut self,
        event: &ScrollEvent,
        surface: Surface,
        player: &Entity<Playback>,
        window: &mut Window,
        cx: &mut Context<T>,
    ) {
        use TouchPhase::*;
        cx.stop_propagation();
        if event.touch_phase == Started {
            self.drag = Some(Point::default());
            self.settle = None;
        }
        let Some(delta) = self.drag.as_mut() else {
            return;
        };
        *delta += event.delta.pixel_delta(px(1.));
        if matches!(event.touch_phase, Ended | Cancelled) {
            let mut offset = self.drag.take().unwrap();
            if event.touch_phase == Ended {
                if offset.x.abs() >= px(56.) {
                    player.update(cx, |p, cx| {
                        if offset.x < px(0.) {
                            p.next(cx)
                        } else {
                            p.previous(cx)
                        }
                    });
                    // The incoming cover slides in from the opposite edge.
                    offset.x = -offset.x;
                } else if (matches!(surface, Surface::Mini) && offset.y <= px(-48.))
                    || (matches!(surface, Surface::Full) && offset.y >= px(48.))
                {
                    window.dispatch_action(Box::new(input::ToggleFullscreen), cx);
                    offset = Point::default();
                }
            }
            self.settle = Some((Instant::now(), offset));
        }
        cx.notify();
    }

    pub fn offset(&mut self, window: &mut Window, cx: &gpui::App) -> Point<Pixels> {
        if cx.reduce_motion() {
            return Point::default();
        }
        let (delta, scale) = if let Some(delta) = self.drag {
            (delta, 1.)
        } else if let Some((start, delta)) = self.settle {
            let t =
                start.elapsed().as_secs_f32() / ui::paced(Duration::from_millis(220)).as_secs_f32();
            if t >= 1. {
                self.settle = None;
                return Point::default();
            }
            window.request_animation_frame();
            (delta, 1. - ui::ease_out_cubic(t))
        } else {
            return Point::default();
        };
        point(
            delta.x.clamp(px(-96.), px(96.)) * scale,
            delta.y.clamp(px(-44.), px(44.)) * scale,
        )
    }
}

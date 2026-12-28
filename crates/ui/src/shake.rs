use std::time::Instant;

use iced::advanced::layout::{self, Layout};
use iced::advanced::overlay;
use iced::advanced::renderer;
use iced::advanced::widget::{self, Tree};
use iced::advanced::{Clipboard, Shell, Widget};
use iced::{event, mouse, Element, Event, Length, Rectangle, Size, Vector};

#[derive(Debug, Default)]
pub struct ShakeImpulse {
    started_at: Option<Instant>,
    last_trigger: Option<Instant>,
}

impl ShakeImpulse {
    const DURATION_SEC: f32 = 0.24_f32;
    const ALERT_COOLDOWN_SEC: f32 = 1.5_f32;

    pub fn trigger_forced(&mut self) {
        let now = Instant::now();
        self.started_at = Some(now);
        self.last_trigger = Some(now);
    }

    pub fn trigger_with_cooldown(&mut self) {
        let now = Instant::now();
        if let Some(prev) = self.last_trigger {
            if now.duration_since(prev).as_secs_f32() < Self::ALERT_COOLDOWN_SEC {
                return;
            }
        }
        self.started_at = Some(now);
        self.last_trigger = Some(now);
    }

    pub fn offset(&mut self) -> Vector {
        let Some(t0) = self.started_at else {
            return Vector::ZERO;
        };
        let t = t0.elapsed().as_secs_f32();
        if t >= Self::DURATION_SEC {
            self.started_at = None;
            return Vector::ZERO;
        }
        // Короткий затухающий механический удар, привязанный к целым пикселям
        let env = (-13.5_f32 * t).exp();
        let dx = ((t * 78.0_f32).sin() * 5.5_f32 * env).round();
        let dy = ((t * 54.0_f32 + 0.9_f32).cos() * 3.0_f32 * env).round();
        Vector::new(dx, dy)
    }
}

pub struct Shake<'a, Message, Theme, Renderer> {
    content: Element<'a, Message, Theme, Renderer>,
    offset: Vector,
}

pub fn shake<'a, Message, Theme, Renderer>(
    offset: Vector,
    content: impl Into<Element<'a, Message, Theme, Renderer>>,
) -> Shake<'a, Message, Theme, Renderer> {
    Shake {
        content: content.into(),
        offset,
    }
}

impl<'a, Message, Theme, Renderer> Widget<Message, Theme, Renderer>
    for Shake<'a, Message, Theme, Renderer>
where
    Renderer: iced::advanced::Renderer,
{
    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.content)]
    }

    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(std::slice::from_ref(&self.content));
    }

    fn size(&self) -> Size<Length> {
        self.content.as_widget().size()
    }

    fn layout(
        &self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        self.content
            .as_widget()
            .layout(&mut tree.children[0], renderer, limits)
    }

    fn operate(
        &self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn widget::Operation,
    ) {
        self.content
            .as_widget()
            .operate(&mut tree.children[0], layout, renderer, operation);
    }

    fn on_event(
        &mut self,
        tree: &mut Tree,
        event: Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        viewport: &Rectangle,
    ) -> event::Status {
        self.content.as_widget_mut().on_event(
            &mut tree.children[0],
            event,
            layout,
            cursor,
            renderer,
            clipboard,
            shell,
            viewport,
        )
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &Renderer,
    ) -> mouse::Interaction {
        self.content
            .as_widget()
            .mouse_interaction(&tree.children[0], layout, cursor, viewport, renderer)
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut Renderer,
        theme: &Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        if self.offset.x.abs() < 0.05_f32 && self.offset.y.abs() < 0.05_f32 {
            self.content.as_widget().draw(
                &tree.children[0],
                renderer,
                theme,
                style,
                layout,
                cursor,
                viewport,
            );
        } else {
            renderer.with_translation(self.offset, |renderer| {
                self.content.as_widget().draw(
                    &tree.children[0],
                    renderer,
                    theme,
                    style,
                    layout,
                    cursor,
                    viewport,
                );
            });
        }
    }

    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        translation: Vector,
    ) -> Option<overlay::Element<'b, Message, Theme, Renderer>> {
        self.content.as_widget_mut().overlay(
            &mut tree.children[0],
            layout,
            renderer,
            translation + self.offset,
        )
    }
}

impl<'a, Message, Theme, Renderer> From<Shake<'a, Message, Theme, Renderer>>
    for Element<'a, Message, Theme, Renderer>
where
    Message: 'a,
    Theme: 'a,
    Renderer: iced::advanced::Renderer + 'a,
{
    fn from(widget: Shake<'a, Message, Theme, Renderer>) -> Self {
        Self::new(widget)
    }
}
//! Virtualized log list: row-height cache and visible-window planning.
//!
//! Only the bubbles that intersect the viewport (plus a small overscan) are
//! built into the widget tree; spacer heights stand in for the rows scrolled
//! out of view, so the full history stays reachable by scrolling while a
//! 7×24 stream never grows the widget tree past what fits on screen.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use iced::advanced::layout::{self, Layout};
use iced::advanced::widget::{Operation, Tree};
use iced::advanced::{mouse, overlay, renderer, Clipboard, Shell, Widget};
use iced::{Alignment, Element, Event, Length, Padding, Rectangle, Size, Vector};

/// Gap reserved below every log row by the row wrapper's bottom padding.
/// Included in the measured row-block heights so spacer sums match the
/// laid-out column exactly.
pub const LOG_ROW_GAP: f32 = 4.0;
/// Extra rows rendered above and below the viewport to hide fast wheel steps.
pub const LOG_OVERSCAN: f32 = 240.0;
/// Width rounding used to invalidate cached heights after a resize.
const WIDTH_BUCKET: f32 = 8.0;
/// Block height assumed before any row of the current context was measured;
/// refined by the running average as rows get laid out.
const DEFAULT_ROW_HEIGHT: f32 = 60.0;

/// Measured row-block heights (bubble height plus its gap) keyed by row seq.
#[derive(Default)]
pub struct LogHeights {
    entries: HashMap<u64, f32>,
    ctx: Option<Context>,
    sum: f32,
    count: u32,
}

#[derive(Clone, Copy, PartialEq)]
struct Context {
    format: i32,
    scale: f32,
    width: i32,
}

impl LogHeights {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn clear(&mut self) {
        self.entries.clear();
        self.ctx = None;
        self.sum = 0.0;
        self.count = 0;
    }

    /// Start a frame for the given render context. A format / text-scale /
    /// width change invalidates every cached height; rows outside the current
    /// seq range are dropped so old streams cannot pile up entries.
    pub fn prepare(
        &mut self,
        format: i32,
        scale: f32,
        viewport_width: f32,
        first_seq: Option<u64>,
        last_seq: Option<u64>,
    ) {
        let ctx = Context {
            format,
            scale,
            width: ((viewport_width.max(0.0)) / WIDTH_BUCKET).round() as i32,
        };
        if self.ctx != Some(ctx) {
            self.entries.clear();
            self.sum = 0.0;
            self.count = 0;
            self.ctx = Some(ctx);
            return;
        }
        match (first_seq, last_seq) {
            (Some(first), Some(last)) => {
                self.entries.retain(|seq, _| *seq >= first && *seq <= last);
            }
            _ => self.entries.clear(),
        }
        let sum: f32 = self.entries.values().sum();
        self.sum = sum;
        self.count = self.entries.len() as u32;
    }

    /// Record the laid-out height of `seq` (the wrapper already includes the
    /// row gap in its bottom padding).
    pub fn record(&mut self, seq: u64, height: f32) {
        let block = height;
        if let Some(previous) = self.entries.insert(seq, block) {
            self.sum = (self.sum - previous).max(0.0);
        } else {
            self.count = self.count.saturating_add(1);
        }
        self.sum += block;
    }

    /// Block height to reserve for `seq`: measured when known, otherwise the
    /// running average of rows already on screen.
    pub fn height(&self, seq: u64) -> f32 {
        self.entries
            .get(&seq)
            .copied()
            .unwrap_or_else(|| self.estimate())
    }

    fn estimate(&self) -> f32 {
        if self.count > 0 {
            self.sum / self.count as f32
        } else {
            let scale = self.ctx.map_or(1.0, |ctx| ctx.scale);
            DEFAULT_ROW_HEIGHT * scale
        }
    }
}

/// Contiguous slice of rows to build this frame plus the spacer heights that
/// keep the scroll geometry exact.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WindowPlan {
    /// First visible row index (oldest side of the window).
    pub start: usize,
    /// One past the last visible row index (newest side).
    pub end: usize,
    pub top_space: f32,
    pub bottom_space: f32,
}

/// Pick the rows intersecting the viewport plus overscan. `offset` uses
/// anchor-bottom semantics (0 = newest row at the bottom, growing upward) and
/// `heights` are row block heights. `pad` is the vertical container padding on
/// each side of the rows.
pub fn plan_window(
    heights: &[f32],
    offset: f32,
    viewport_h: f32,
    overscan: f32,
    pad: f32,
) -> WindowPlan {
    let n = heights.len();
    if n == 0 {
        return WindowPlan {
            start: 0,
            end: 0,
            top_space: 0.0,
            bottom_space: 0.0,
        };
    }
    let total: f32 = heights.iter().sum();
    let content_h = total + 2.0 * pad;
    let offset = offset.clamp(0.0, (content_h - viewport_h).max(0.0));
    // Visible band in row-block coordinates measured from the newest row's
    // bottom edge (already in block heights, which include the trailing gap).
    let lo = (offset - pad - overscan).max(0.0);
    let hi = (offset - pad + viewport_h + overscan).max(0.0);

    let mut pos = 0.0f32;
    let mut start = n;
    let mut end = 0usize;
    for i in (0..n).rev() {
        let h = heights[i];
        let row_bottom = pos;
        let row_top = pos + h;
        if row_top < lo {
            pos = row_top;
            continue;
        }
        if row_bottom > hi {
            break;
        }
        if end == 0 {
            end = i + 1;
        }
        start = i;
        pos = row_top;
    }
    if end == 0 {
        // Degenerate viewport (zero height): keep the newest row.
        start = n - 1;
        end = n;
    }
    let top_space: f32 = heights[..start].iter().sum();
    let bottom_space: f32 = heights[end..].iter().sum();
    WindowPlan {
        start,
        end,
        top_space,
        bottom_space,
    }
}

/// Wraps a log row and reports its laid-out height into [`LogHeights`].
pub fn measured<'a, Message, Theme, Renderer>(
    content: impl Into<Element<'a, Message, Theme, Renderer>>,
    heights: Rc<RefCell<LogHeights>>,
    seq: u64,
) -> Measured<'a, Message, Theme, Renderer>
where
    Renderer: iced::advanced::Renderer,
{
    Measured {
        content: content.into(),
        heights,
        seq,
    }
}

/// Former widget states kept for rows that scrolled past the overscan so
/// scrolling back over them does not re-shape their text.
const RECYCLED_ROW_STATES: usize = 96;

struct ColumnState {
    keys: Vec<u64>,
    spare: HashMap<u64, Tree>,
}

/// Vertical stack of keyed children that actually recycles per-row widget
/// state. `iced::widget::keyed::Column` only realigns state when the child
/// count changes at the ends; an equal-length window shift pairs every
/// position with a different key and throws away each row's shaped-text
/// cache. The log list shifts its window by one row per stream tick and per
/// wheel step, so this column matches old trees by key instead and parks the
/// trees of rows that left the window for reuse when they come back.
pub struct VirtualColumn<'a, Message, Theme, Renderer> {
    keys: Vec<u64>,
    children: Vec<Element<'a, Message, Theme, Renderer>>,
}

impl<'a, Message, Theme, Renderer> VirtualColumn<'a, Message, Theme, Renderer> {
    pub fn new() -> Self {
        Self {
            keys: Vec::new(),
            children: Vec::new(),
        }
    }

    pub fn push(
        mut self,
        key: u64,
        child: impl Into<Element<'a, Message, Theme, Renderer>>,
    ) -> Self {
        self.keys.push(key);
        self.children.push(child.into());
        self
    }
}

impl<Message, Theme, Renderer> Widget<Message, Theme, Renderer>
    for VirtualColumn<'_, Message, Theme, Renderer>
where
    Renderer: iced::advanced::Renderer,
{
    fn tag(&self) -> iced::advanced::widget::tree::Tag {
        iced::advanced::widget::tree::Tag::of::<ColumnState>()
    }

    fn state(&self) -> iced::advanced::widget::tree::State {
        iced::advanced::widget::tree::State::new(ColumnState {
            keys: self.keys.clone(),
            spare: HashMap::new(),
        })
    }

    fn children(&self) -> Vec<Tree> {
        self.children.iter().map(Tree::new).collect()
    }

    fn diff(&self, tree: &mut Tree) {
        let Tree {
            state, children, ..
        } = tree;
        let state = state.downcast_mut::<ColumnState>();
        let mut old: Vec<Option<Tree>> = std::mem::take(children).into_iter().map(Some).collect();
        let mut lookup: HashMap<u64, usize> = state
            .keys
            .iter()
            .copied()
            .enumerate()
            .map(|(index, key)| (key, index))
            .collect();
        let mut next = Vec::with_capacity(self.children.len());
        for (key, child) in self.keys.iter().copied().zip(&self.children) {
            let reused = lookup
                .remove(&key)
                .and_then(|index| old[index].take())
                .or_else(|| state.spare.remove(&key));
            let node = match reused {
                Some(mut node) => {
                    node.diff(child.as_widget());
                    node
                }
                None => Tree::new(child.as_widget()),
            };
            next.push(node);
        }
        for (key, slot) in state.keys.iter().copied().zip(old.iter_mut()) {
            if let Some(node) = slot.take() {
                if state.spare.len() < RECYCLED_ROW_STATES {
                    state.spare.insert(key, node);
                }
            }
        }
        *children = next;
        if state.keys != self.keys {
            state.keys.clone_from(&self.keys);
        }
    }

    fn size(&self) -> Size<Length> {
        Size {
            width: Length::Fill,
            height: Length::Shrink,
        }
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        let limits = limits.width(Length::Fill).height(Length::Shrink);
        layout::flex::resolve(
            layout::flex::Axis::Vertical,
            renderer,
            &limits,
            Length::Fill,
            Length::Shrink,
            Padding::ZERO,
            0.0,
            Alignment::Start,
            &mut self.children,
            &mut tree.children,
        )
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        viewport: &Rectangle,
    ) {
        for ((child, tree), layout) in self
            .children
            .iter_mut()
            .zip(&mut tree.children)
            .zip(layout.children())
        {
            child.as_widget_mut().update(
                tree, event, layout, cursor, renderer, clipboard, shell, viewport,
            );
        }
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &Renderer,
    ) -> mouse::Interaction {
        self.children
            .iter()
            .zip(&tree.children)
            .zip(layout.children())
            .map(|((child, tree), layout)| {
                child
                    .as_widget()
                    .mouse_interaction(tree, layout, cursor, viewport, renderer)
            })
            .max()
            .unwrap_or_default()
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
        for ((child, state), layout) in self
            .children
            .iter()
            .zip(&tree.children)
            .zip(layout.children())
        {
            child
                .as_widget()
                .draw(state, renderer, theme, style, layout, cursor, viewport);
        }
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        operation.container(None, layout.bounds());
        operation.traverse(&mut |operation| {
            self.children
                .iter_mut()
                .zip(&mut tree.children)
                .zip(layout.children())
                .for_each(|((child, state), layout)| {
                    child
                        .as_widget_mut()
                        .operate(state, layout, renderer, operation);
                });
        });
    }

    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'b>,
        renderer: &Renderer,
        viewport: &Rectangle,
        translation: Vector,
    ) -> Option<overlay::Element<'b, Message, Theme, Renderer>> {
        overlay::from_children(
            &mut self.children,
            tree,
            layout,
            renderer,
            viewport,
            translation,
        )
    }
}

impl<'a, Message, Theme, Renderer> From<VirtualColumn<'a, Message, Theme, Renderer>>
    for Element<'a, Message, Theme, Renderer>
where
    Message: 'a,
    Theme: 'a,
    Renderer: iced::advanced::Renderer + 'a,
{
    fn from(widget: VirtualColumn<'a, Message, Theme, Renderer>) -> Self {
        Self::new(widget)
    }
}

pub struct Measured<'a, Message, Theme, Renderer> {
    content: Element<'a, Message, Theme, Renderer>,
    heights: Rc<RefCell<LogHeights>>,
    seq: u64,
}

impl<Message, Theme, Renderer> Widget<Message, Theme, Renderer>
    for Measured<'_, Message, Theme, Renderer>
where
    Renderer: iced::advanced::Renderer,
{
    fn tag(&self) -> iced::advanced::widget::tree::Tag {
        self.content.as_widget().tag()
    }

    fn state(&self) -> iced::advanced::widget::tree::State {
        self.content.as_widget().state()
    }

    fn children(&self) -> Vec<Tree> {
        self.content.as_widget().children()
    }

    fn diff(&self, tree: &mut Tree) {
        self.content.as_widget().diff(tree);
    }

    fn size(&self) -> Size<Length> {
        self.content.as_widget().size()
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        let node = self.content.as_widget_mut().layout(tree, renderer, limits);
        let height = node.size().height;
        if let Ok(mut heights) = self.heights.try_borrow_mut() {
            heights.record(self.seq, height);
        }
        node
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        viewport: &Rectangle,
    ) {
        self.content.as_widget_mut().update(
            tree, event, layout, cursor, renderer, clipboard, shell, viewport,
        );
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
            .mouse_interaction(tree, layout, cursor, viewport, renderer)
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
        self.content
            .as_widget()
            .draw(tree, renderer, theme, style, layout, cursor, viewport);
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        self.content
            .as_widget_mut()
            .operate(tree, layout, renderer, operation);
    }

    fn overlay<'a>(
        &'a mut self,
        tree: &'a mut Tree,
        layout: Layout<'a>,
        renderer: &Renderer,
        viewport: &Rectangle,
        translation: Vector,
    ) -> Option<overlay::Element<'a, Message, Theme, Renderer>> {
        self.content
            .as_widget_mut()
            .overlay(tree, layout, renderer, viewport, translation)
    }
}

impl<'a, Message, Theme, Renderer> From<Measured<'a, Message, Theme, Renderer>>
    for Element<'a, Message, Theme, Renderer>
where
    Message: 'a,
    Theme: 'a,
    Renderer: iced::advanced::Renderer + 'a,
{
    fn from(widget: Measured<'a, Message, Theme, Renderer>) -> Self {
        Self::new(widget)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn block(i: usize) -> f32 {
        50.0 + i as f32
    }

    #[test]
    fn short_history_keeps_every_row_and_no_spacers() {
        let heights: Vec<f32> = (0..4).map(block).collect();
        let plan = plan_window(&heights, 0.0, 600.0, 0.0, 4.0);
        assert_eq!(plan.start, 0);
        assert_eq!(plan.end, 4);
        assert_eq!(plan.top_space, 0.0);
        assert_eq!(plan.bottom_space, 0.0);
    }

    #[test]
    fn following_bottom_renders_only_newest_rows_plus_overscan() {
        let heights: Vec<f32> = (0..200).map(block).collect();
        let plan = plan_window(&heights, 0.0, 300.0, 100.0, 4.0);
        assert!(plan.end == 200, "newest row must be included");
        assert!(plan.start > 0, "old rows stay out of the widget tree");
        assert!(
            heights[plan.start..plan.end].iter().sum::<f32>() <= 300.0 + 200.0 + 150.0,
            "window must stay near the viewport size"
        );
        let shown: f32 = heights[plan.start..plan.end].iter().sum();
        let expected_top: f32 = heights[..plan.start].iter().sum();
        let expected_bottom: f32 = heights[plan.end..].iter().sum();
        assert_eq!(plan.top_space, expected_top);
        assert_eq!(plan.bottom_space, expected_bottom);
        assert_eq!(
            plan.top_space + shown + plan.bottom_space,
            heights.iter().sum::<f32>()
        );
    }

    #[test]
    fn scrolling_to_top_shows_the_oldest_rows() {
        let heights: Vec<f32> = (0..200).map(block).collect();
        let total: f32 = heights.iter().sum();
        let max_offset = total + 8.0 - 300.0;
        let plan = plan_window(&heights, max_offset, 300.0, 0.0, 4.0);
        assert_eq!(plan.start, 0);
        assert!(plan.end < 200);
        assert_eq!(plan.top_space, 0.0);
        assert_eq!(
            plan.top_space + heights[plan.start..plan.end].iter().sum::<f32>() + plan.bottom_space,
            total
        );
    }

    #[test]
    fn mid_history_window_is_contiguous_and_exact() {
        let heights: Vec<f32> = (0..200).map(block).collect();
        let total: f32 = heights.iter().sum();
        let offset = total / 2.0;
        let plan = plan_window(&heights, offset, 300.0, 0.0, 4.0);
        assert!(plan.start > 0 && plan.end < 200);
        let shown: f32 = heights[plan.start..plan.end].iter().sum();
        assert!(shown >= 300.0, "viewport is fully covered");
        assert!(
            plan.end - plan.start < 20,
            "only a viewport-sized slice is rendered"
        );
        assert_eq!(plan.top_space, heights[..plan.start].iter().sum::<f32>());
        assert_eq!(plan.bottom_space, heights[plan.end..].iter().sum::<f32>());
        assert_eq!(plan.top_space + shown + plan.bottom_space, total);
    }

    #[test]
    fn offset_is_clamped_to_content() {
        let heights = vec![50.0; 10];
        let plan = plan_window(&heights, 999_999.0, 200.0, 0.0, 4.0);
        let first_row_plan = plan_window(&heights, 408.0, 200.0, 0.0, 4.0);
        assert_eq!(plan, first_row_plan);
        assert_eq!(plan.start, 0);
    }

    #[test]
    fn heights_cache_uses_average_estimate_and_invalidates() {
        let mut cache = LogHeights::new();
        cache.prepare(0, 1.0, 600.0, Some(0), Some(10));
        let initial = cache.height(1);
        assert!(initial > 0.0);
        cache.record(1, 40.0 + LOG_ROW_GAP);
        assert!((cache.height(1) - (40.0 + LOG_ROW_GAP)).abs() < 0.001);
        // Unknown rows follow the measured average.
        assert!((cache.height(2) - (40.0 + LOG_ROW_GAP)).abs() < 0.001);
        // Format change forgets old measurements.
        cache.prepare(1, 1.0, 600.0, Some(0), Some(10));
        assert!((cache.height(1) - DEFAULT_ROW_HEIGHT).abs() < 0.001);
    }
}

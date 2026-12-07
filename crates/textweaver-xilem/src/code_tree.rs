//! The Morse code tree in the textweaver app (beta 7, plan task 3.6): the
//! tree's dialog and its drawing.
//!
//! - **The dialog** ([`card`]) is the app's list of six rows, as every app
//!   list is shown (a [`ChoiceList`] tagged [`LIST`]), then a legend in
//!   words, then the drawing, then Close. The focus starts in the rows,
//!   which are the same as in the terminal reader and are enough without
//!   the drawing.
//! - **The drawing** ([`CodeTree`]) draws the tree of the view the app
//!   gives ([`App::cw_tree_view`]): the start at the left, each node one
//!   column to the right of its parent, a dit child above a dah child, a
//!   parent midway between its children. Dit lines are dotted and thin,
//!   dah lines solid and half again as wide, both in the text color: no
//!   meaning is carried by a hue.
//! - **To a screen reader** the drawing is a tree named "Morse code tree,
//!   drawing". Each node is a tree item with the node's line as its name,
//!   its depth as its level, "Dit branch from N." as its description, its
//!   place among its parent's children, and, when it has a child, the
//!   expanded state (always expanded: nothing collapses). The place is the
//!   selected item and the active descendant.
//! - **Keys in the drawing:** Up or the left bracket is dit, Down or the
//!   right bracket is dah, Left or Backspace is back, Home is the start,
//!   Enter or Space says the place, any other character finds it, Escape
//!   closes. A click on a node, or a screen reader's Click or Focus on its
//!   item, goes to it.

use masonry::accesskit::{Action, Node, NodeId, Role};
use masonry::core::keyboard::{Key, KeyState, NamedKey};
use masonry::core::{
    AccessCtx, AccessEvent, BrushIndex, ChildrenIds, EventCtx, LayoutCtx, MeasureCtx, NewWidget,
    PaintCtx, PointerButtonEvent, PointerEvent, PointerScrollEvent, PropertiesMut, PropertiesRef,
    RegisterCtx, StyleProperty, TextEvent, Update, UpdateCtx, Widget, WidgetId, WidgetMut,
    WidgetTag, render_text,
};
use masonry::dpi::{LogicalPosition, PhysicalPosition};
use masonry::imaging::Painter;
use masonry::kurbo::{Affine, Axis, Circle, Line, Point, Rect, Size, Stroke, Vec2};
use masonry::layout::{LenReq, Length};
use masonry::parley::Layout;
use masonry::parley::style::FontFamily;
use masonry::properties::LineBreaking;
use masonry::properties::types::CrossAxisAlignment;
use masonry::widgets::Flex;
use textweaver_app::{App, Code, CwTreeMove, Symbol};

use crate::dialog::{self, ChoiceList, Modal};
use crate::gui::{LIST, LIST_TITLE};
use crate::theme::{self, Palette};

/// The drawing's tag in the window.
pub const CODE_TREE: WidgetTag<CodeTree> = WidgetTag::named("tw-code-tree");

/// The smallest cell, in pixels: a node is never a smaller target than 24
/// pixels across.
pub const MIN_CELL: f64 = 32.0;

/// The largest cell, in pixels.
pub const MAX_CELL: f64 = 56.0;

/// What the drawing tells the driver.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CodeTreeAction {
    /// A move, for [`App::cw_tree_do`].
    Move(CwTreeMove),
    /// Escape in the drawing: the dialog closes.
    Close,
}

/// The only two inks the drawing uses, both from the theme.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ink {
    /// The theme's text color.
    Text,
    /// The theme's background color.
    Background,
}

/// A node's shape.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shape {
    /// A node that holds an entry.
    Circle,
    /// An empty node, or one not in the lesson.
    SmallCircle,
    /// The start.
    Square,
}

/// What `paint` draws, in order, as a test reads it.
#[derive(Clone, Debug, PartialEq)]
pub enum Drawn {
    /// The line to node `to` from its parent.
    Edge {
        /// The node the line leads to.
        to: usize,
        /// The line leads to a dah child.
        dah: bool,
        /// The line is dotted.
        dotted: bool,
        /// Its width in pixels.
        width: f64,
        /// Its ink.
        ink: Ink,
    },
    /// A node.
    Node {
        /// The node, by index.
        node: usize,
        /// Its shape.
        shape: Shape,
        /// What the shape is filled with.
        fill: Ink,
        /// The ink of the character inside, if any.
        glyph: Option<Ink>,
        /// Rings around it: one for the place, one more for the last keyed.
        rings: u8,
        /// Its outline's ink.
        outline: Ink,
    },
}

/// One node as drawn and as a tree item.
#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    /// Its code.
    pub code: Code,
    /// What its circle holds: its first entry, or nothing.
    pub mark: String,
    /// Its line, as said: the tree item's name.
    pub name: String,
    /// "Dit branch from N.": the tree item's description; empty for the
    /// start.
    pub description: String,
    /// Its level as AccessKit takes it: its depth from 0, the start at 0.
    /// AccessKit's level is zero-based and the Windows adapter adds one,
    /// so UI Automation reports the start as level 1.
    pub level: usize,
    /// Its parent, by index.
    pub parent: Option<usize>,
    /// True when it has a child either way.
    pub has_children: bool,
    /// Its place among its parent's children, from 0, and their count.
    pub position: usize,
    /// How many children its parent has.
    pub siblings: usize,
    /// Its column (its depth from 0) and its row, in cells.
    pub at: (usize, f64),
}

/// The drawing's data, from the app.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Snapshot {
    /// The nodes, in walking order: a node, its dit side, its dah side.
    pub nodes: Vec<Item>,
    /// The node of the place, or the deepest node on a keyed path.
    pub place: Option<usize>,
    /// The node last reached by the Morse key.
    pub last: Option<usize>,
    /// The rows the drawing spans, in cells.
    pub rows: f64,
    /// The columns it spans.
    pub cols: usize,
}

/// Where each node of `tree` goes, in its walking order: its column (its
/// depth) and its row in cells. Each node without a child takes the next
/// row in walking order, so a dit side is above a dah side, and a parent
/// sits midway between its first and last child. Pure: no window.
pub fn place(tree: &textweaver_app::CodeTree) -> Vec<(usize, f64)> {
    fn visit(tree: &textweaver_app::CodeTree, i: usize, next: &mut f64, out: &mut [(usize, f64)]) {
        let n = &tree.nodes()[i];
        let kids: Vec<usize> = [n.dit, n.dah].into_iter().flatten().collect();
        let row = if kids.is_empty() {
            let r = *next;
            *next += 1.0;
            r
        } else {
            for &k in &kids {
                visit(tree, k, next, out);
            }
            let first = out[kids[0]].1;
            let last = out[kids[kids.len() - 1]].1;
            (first + last) / 2.0
        };
        out[i] = (n.code.elements(), row);
    }
    let mut out = vec![(0, 0.0); tree.nodes().len()];
    if !out.is_empty() {
        let mut next = 0.0;
        visit(tree, 0, &mut next, &mut out);
    }
    out
}

/// The drawing's data for the tree the app shows; `None` when the tree is
/// not the list shown.
pub fn snapshot(app: &App) -> Option<Snapshot> {
    let view = app.cw_tree_view()?;
    let tree = view.tree;
    let placed = place(tree);
    let mut nodes = Vec::with_capacity(tree.nodes().len());
    for (i, n) in tree.nodes().iter().enumerate() {
        let mark = match n.entries.first() {
            Some(Symbol::Char(c)) => c.to_uppercase().collect(),
            Some(Symbol::Prosign(p)) => (*p).to_owned(),
            None => String::new(),
        };
        let (position, siblings) = match n.parent.map(|p| &tree.nodes()[p]) {
            Some(p) => {
                let kids: Vec<usize> = [p.dit, p.dah].into_iter().flatten().collect();
                (kids.iter().position(|&k| k == i).unwrap_or(0), kids.len())
            }
            None => (0, 1),
        };
        nodes.push(Item {
            code: n.code,
            mark,
            name: app.cw_tree_line(n.code),
            description: app.cw_tree_branch(n.code),
            level: n.code.elements(),
            parent: n.parent,
            has_children: n.has_children(),
            position,
            siblings,
            at: placed[i],
        });
    }
    let place = Some(
        tree.index(view.at)
            .unwrap_or_else(|| tree.index(tree.deepest_on(view.at).code).unwrap_or(0)),
    );
    let last = view.last_keyed.and_then(|c| tree.index(c));
    let rows = placed.iter().map(|(_, r)| *r).fold(0.0, f64::max) + 1.0;
    Some(Snapshot {
        nodes,
        place,
        last,
        rows,
        cols: tree.depth() + 1,
    })
}

/// The drawing follows the tree the app shows, as the window's
/// `sync_list` runs it after the rows. Nothing when no drawing is open.
pub fn follow(app: &App, host: &mut impl crate::gui::Host) {
    let Some(s) = snapshot(app) else {
        return;
    };
    if host.id_of(CODE_TREE).is_none() {
        return;
    }
    host.edit(CODE_TREE, |mut w| CodeTree::set_snapshot(&mut w, s));
}

/// The drawing of the code tree.
pub struct CodeTree {
    snap: Snapshot,
    name: String,
    palette: Palette,
    /// Each node's accessibility node.
    ids: Vec<NodeId>,
    /// Each node's mark, laid out; rebuilt in `layout` when the cell
    /// changes or the data does.
    layouts: Vec<Option<Layout<BrushIndex>>>,
    /// A row's height and a column's width, in pixels.
    cell: f64,
    col_w: f64,
    /// The rows scrolled out of view at the top, in pixels.
    top: f64,
    /// The columns scrolled out of view at the left, in pixels.
    left: f64,
    focused: bool,
}

/// The smallest and largest cell at the interface text scale `scale`
/// (Windows' Text size, [`theme::text_scale`]), as every interface size
/// is scaled ([`theme::ui_size`]).
pub fn cells_at(scale: f64) -> (f64, f64) {
    (MIN_CELL * scale, MAX_CELL * scale)
}

/// The cells at the interface text scale in effect.
fn cells() -> (f64, f64) {
    cells_at(f64::from(theme::text_scale()))
}

impl CodeTree {
    /// The drawing of `snap`, named `name` for screen readers.
    pub fn new(snap: Snapshot, name: impl Into<String>, palette: Palette) -> Self {
        let n = snap.nodes.len();
        CodeTree {
            snap,
            name: name.into(),
            palette,
            ids: Vec::new(),
            layouts: vec![None; n],
            cell: cells().0,
            col_w: cells().0,
            top: 0.0,
            left: 0.0,
            focused: false,
        }
    }

    /// The data drawn.
    pub fn snapshot(&self) -> &Snapshot {
        &self.snap
    }

    /// Draws `snap` instead.
    pub fn set_snapshot(this: &mut WidgetMut<'_, Self>, snap: Snapshot) {
        if this.widget.snap == snap {
            return;
        }
        let n = snap.nodes.len();
        this.widget.snap = snap;
        this.widget.layouts = vec![None; n];
        this.ctx.request_layout();
        this.ctx.request_render();
        this.ctx.request_accessibility_update();
    }

    /// The center of node `i`, in the widget's own pixels.
    fn center(&self, i: usize) -> Point {
        let (col, row) = self.snap.nodes[i].at;
        Point::new(
            self.col_w / 2.0 + col as f64 * self.col_w - self.left,
            self.cell / 2.0 + row * self.cell - self.top,
        )
    }

    /// The node whose circle holds `p`, if any.
    pub fn node_at(&self, p: Point) -> Option<usize> {
        let r = self.cell * 0.45;
        (0..self.snap.nodes.len()).find(|&i| self.center(i).distance(p) <= r)
    }

    /// A dit line's width, and every outline's.
    fn thin(&self) -> f64 {
        (self.cell / 16.0).max(1.5)
    }

    /// What `paint` draws, in order: every line, under the nodes, then
    /// every node. A dit line is dotted and thin, a dah line solid and
    /// half again as wide; both in the text ink. The place is filled with
    /// the text ink, its character in the background ink, with one ring;
    /// the last keyed node has two rings. No mark is a hue.
    pub fn plan(&self) -> Vec<Drawn> {
        let thin = self.thin();
        let mut out = Vec::new();
        for (i, n) in self.snap.nodes.iter().enumerate() {
            if n.parent.is_none() {
                continue;
            }
            let dah = n.code.is_dah(n.code.elements() - 1);
            out.push(Drawn::Edge {
                to: i,
                dah,
                dotted: !dah,
                width: if dah { thin * 1.5 } else { thin },
                ink: Ink::Text,
            });
        }
        for (i, n) in self.snap.nodes.iter().enumerate() {
            let here = self.snap.place == Some(i);
            let shape = if n.parent.is_none() {
                Shape::Square
            } else if n.mark.is_empty() {
                Shape::SmallCircle
            } else {
                Shape::Circle
            };
            let (fill, fg) = if here {
                (Ink::Text, Ink::Background)
            } else {
                (Ink::Background, Ink::Text)
            };
            let rings = if self.snap.last == Some(i) {
                2
            } else {
                u8::from(here)
            };
            out.push(Drawn::Node {
                node: i,
                shape,
                fill,
                glyph: (!n.mark.is_empty()).then_some(fg),
                rings,
                outline: Ink::Text,
            });
        }
        out
    }

    /// The height of everything drawn.
    fn content_height(&self) -> f64 {
        self.snap.rows * self.cell
    }

    /// Keeps the place in view: with a cell of room around it, or, when
    /// the dialog leaves less than two cells, centered; and its column in
    /// view when the drawing is wider than its room.
    fn scroll_to_place(&mut self, size: Size) {
        let height = size.height;
        let max_left = (self.snap.cols as f64 * self.col_w - size.width).max(0.0);
        if let Some(i) = self.snap.place {
            let x = self.col_w / 2.0 + self.snap.nodes[i].at.0 as f64 * self.col_w;
            if x - self.col_w < self.left {
                self.left = (x - self.col_w).max(0.0);
            } else if x + self.col_w > self.left + size.width {
                self.left = x + self.col_w - size.width;
            }
        }
        self.left = self.left.clamp(0.0, max_left);
        let max_top = (self.content_height() - height).max(0.0);
        if let Some(i) = self.snap.place {
            let y = self.cell / 2.0 + self.snap.nodes[i].at.1 * self.cell;
            if height < self.cell * 2.0 {
                self.top = y - height / 2.0;
            } else if y - self.cell < self.top {
                self.top = (y - self.cell).max(0.0);
            } else if y + self.cell > self.top + height {
                self.top = y + self.cell - height;
            }
        }
        self.top = self.top.clamp(0.0, max_top);
    }
}

/// A key in the drawing, as a move: `None` for a key it leaves alone.
pub fn key_move(key: &Key) -> Option<CodeTreeAction> {
    use CodeTreeAction::{Close, Move};
    Some(match key {
        Key::Named(NamedKey::ArrowUp) => Move(CwTreeMove::Dit),
        Key::Named(NamedKey::ArrowDown) => Move(CwTreeMove::Dah),
        Key::Named(NamedKey::ArrowLeft | NamedKey::Backspace) => Move(CwTreeMove::Back),
        Key::Named(NamedKey::Home) => Move(CwTreeMove::Start),
        Key::Named(NamedKey::Enter) => Move(CwTreeMove::Again),
        Key::Named(NamedKey::Escape) => Close,
        Key::Character(s) => match s.chars().next()? {
            '[' => Move(CwTreeMove::Dit),
            ']' => Move(CwTreeMove::Dah),
            ' ' => Move(CwTreeMove::Again),
            c if !c.is_control() => Move(CwTreeMove::Find(c)),
            _ => return None,
        },
        _ => return None,
    })
}

impl Widget for CodeTree {
    type Action = CodeTreeAction;

    fn accepts_focus(&self) -> bool {
        true
    }

    fn register_children(&mut self, _ctx: &mut RegisterCtx<'_>) {}

    fn update(&mut self, ctx: &mut UpdateCtx<'_>, _props: &mut PropertiesMut<'_>, event: &Update) {
        if let Update::FocusChanged(f) = event {
            self.focused = *f;
            ctx.request_render();
        }
    }

    fn on_text_event(
        &mut self,
        ctx: &mut EventCtx<'_>,
        _props: &mut PropertiesMut<'_>,
        event: &TextEvent,
    ) {
        let TextEvent::Keyboard(k) = event else {
            return;
        };
        if k.state != KeyState::Down
            || k.modifiers.ctrl()
            || k.modifiers.alt()
            || k.modifiers.meta()
        {
            return;
        }
        if let Some(action) = key_move(&k.key) {
            ctx.submit_action::<CodeTreeAction>(action);
            ctx.set_handled();
        }
    }

    fn on_pointer_event(
        &mut self,
        ctx: &mut EventCtx<'_>,
        _props: &mut PropertiesMut<'_>,
        event: &PointerEvent,
    ) {
        match event {
            PointerEvent::Down(PointerButtonEvent { state, .. }) => {
                ctx.request_focus();
                let local = ctx.local_position(state.position);
                if let Some(i) = self.node_at(local) {
                    let code = self.snap.nodes[i].code;
                    ctx.submit_action::<CodeTreeAction>(CodeTreeAction::Move(CwTreeMove::To(code)));
                }
                ctx.set_handled();
            }
            PointerEvent::Scroll(PointerScrollEvent { delta, .. }) => {
                let scale = ctx.scale_factor();
                let px = delta.to_pixel_delta(
                    PhysicalPosition::new(self.cell * scale, self.cell * scale),
                    PhysicalPosition::new(self.cell * 8.0 * scale, self.cell * 8.0 * scale),
                );
                let LogicalPosition { y, .. } = px.to_logical::<f64>(scale);
                let height = ctx.content_box().height();
                let max_top = (self.content_height() - height).max(0.0);
                self.top = (self.top - y).clamp(0.0, max_top);
                ctx.request_render();
                ctx.request_accessibility_update();
                ctx.set_handled();
            }
            _ => {}
        }
    }

    fn on_access_event(
        &mut self,
        ctx: &mut EventCtx<'_>,
        _props: &mut PropertiesMut<'_>,
        event: &AccessEvent,
    ) {
        let Some(node) = event.node else {
            return;
        };
        let Some(i) = self.ids.iter().position(|id| *id == node) else {
            return;
        };
        let Some(n) = self.snap.nodes.get(i) else {
            return;
        };
        // A screen reader focusing the place itself moves nothing.
        let moves = match event.action {
            Action::Click => true,
            Action::Focus => self.snap.place != Some(i),
            _ => false,
        };
        if moves {
            ctx.submit_action::<CodeTreeAction>(CodeTreeAction::Move(CwTreeMove::To(n.code)));
            ctx.set_handled();
        }
    }

    fn measure(
        &mut self,
        _ctx: &mut MeasureCtx<'_>,
        _props: &PropertiesRef<'_>,
        axis: Axis,
        len_req: LenReq,
        _cross: Option<Length>,
    ) -> Length {
        let (min, max) = cells();
        match axis {
            Axis::Horizontal => match len_req {
                LenReq::FitContent(space) => space,
                _ => Length::px(self.snap.cols as f64 * max),
            },
            Axis::Vertical => Length::px((self.snap.rows * min).min(min * 10.0)),
        }
    }

    fn layout(&mut self, ctx: &mut LayoutCtx<'_>, _props: &PropertiesRef<'_>, size: Size) {
        let rows = self.snap.rows.max(1.0);
        let (min, max) = cells();
        let cell = (size.height / rows).clamp(min, max);
        let col_w = (size.width / self.snap.cols.max(1) as f64).clamp(cell, cell * 3.0);
        if (cell - self.cell).abs() > 0.5 {
            self.layouts.iter_mut().for_each(|l| *l = None);
        }
        self.cell = cell;
        self.col_w = col_w;
        self.scroll_to_place(size);
        let (fcx, lcx) = ctx.text_contexts();
        for (i, n) in self.snap.nodes.iter().enumerate() {
            if self.layouts[i].is_some() || n.mark.is_empty() {
                continue;
            }
            // A prosign's letters in smaller type.
            let size = if n.mark.chars().count() > 1 {
                cell * 0.28
            } else {
                cell * 0.45
            };
            let mut b = lcx.ranged_builder(fcx, &n.mark, 1.0, true);
            b.push_default(StyleProperty::FontFamily(FontFamily::Source(
                crate::fonts::DEFAULT_STACK.into(),
            )));
            b.push_default(StyleProperty::FontSize(size as f32));
            b.push_default(StyleProperty::FontWeight(masonry::parley::FontWeight::BOLD));
            b.push_default(StyleProperty::Brush(BrushIndex(0)));
            let mut l = b.build(&n.mark);
            l.break_all_lines(None);
            self.layouts[i] = Some(l);
        }
        ctx.set_clip_path(size.to_rect());
    }

    fn paint(
        &mut self,
        ctx: &mut PaintCtx<'_>,
        _props: &PropertiesRef<'_>,
        painter: &mut Painter<'_>,
    ) {
        let p = &self.palette;
        let ink = |i: Ink| match i {
            Ink::Text => theme::color(p.text),
            Ink::Background => theme::color(p.background),
        };
        let size = ctx.content_box().size();
        let thin = self.thin();
        for d in self.plan() {
            match d {
                Drawn::Edge {
                    to,
                    dotted,
                    width,
                    ink: i,
                    ..
                } => {
                    let Some(parent) = self.snap.nodes[to].parent else {
                        continue;
                    };
                    let line = Line::new(self.center(parent), self.center(to));
                    let stroke = if dotted {
                        Stroke::new(width).with_dashes(0.0, [width, width * 2.5])
                    } else {
                        Stroke::new(width)
                    };
                    painter.stroke(line, &stroke, ink(i)).draw();
                }
                Drawn::Node {
                    node,
                    shape,
                    fill,
                    glyph,
                    rings,
                    outline,
                } => {
                    let c = self.center(node);
                    if c.y < -self.cell || c.y > size.height + self.cell {
                        continue;
                    }
                    let r = match shape {
                        Shape::SmallCircle => self.cell * 0.22,
                        _ => self.cell * 0.38,
                    };
                    if shape == Shape::Square {
                        let sq = Rect::from_center_size(c, Size::new(r * 1.6, r * 1.6));
                        painter.fill(sq, ink(fill)).draw();
                        painter.stroke(sq, &Stroke::new(thin), ink(outline)).draw();
                    } else {
                        let circle = Circle::new(c, r);
                        painter.fill(circle, ink(fill)).draw();
                        painter
                            .stroke(circle, &Stroke::new(thin), ink(outline))
                            .draw();
                    }
                    for k in 1..=rings {
                        let ring = Circle::new(c, r + thin * 2.0 * f64::from(k));
                        painter
                            .stroke(ring, &Stroke::new(thin), ink(outline))
                            .draw();
                    }
                    if let (Some(g), Some(l)) = (glyph, &self.layouts[node]) {
                        let at = Vec2::new(
                            c.x - f64::from(l.width()) / 2.0,
                            c.y - f64::from(l.height()) / 2.0,
                        );
                        render_text(painter, Affine::translate(at), l, &[ink(g).into()], true);
                    }
                }
            }
        }
        if self.focused {
            theme::paint_ring_inside(painter, size.to_rect(), theme::RADIUS, p);
        }
    }

    fn accessibility_role(&self) -> Role {
        Role::Tree
    }

    fn accessibility(
        &mut self,
        ctx: &mut AccessCtx<'_>,
        _props: &PropertiesRef<'_>,
        node: &mut Node,
    ) {
        node.set_label(self.name.as_str());
        node.clear_clips_children();
        let n = self.snap.nodes.len();
        while self.ids.len() < n {
            self.ids.push(AccessCtx::next_node_id());
        }
        let r = self.cell * 0.45;
        for (i, d) in self.snap.nodes.iter().enumerate() {
            let mut item = Node::new(Role::TreeItem);
            item.set_label(d.name.as_str());
            if !d.description.is_empty() {
                item.set_description(d.description.as_str());
            }
            item.set_level(d.level);
            if d.has_children {
                // Nothing in the drawing collapses.
                item.set_expanded(true);
            }
            item.set_position_in_set(d.position);
            item.set_size_of_set(d.siblings);
            item.set_selected(self.snap.place == Some(i));
            item.add_action(Action::Focus);
            item.add_action(Action::Click);
            let c = self.center(i);
            item.set_bounds(masonry::accesskit::Rect::new(
                c.x - r,
                c.y - r,
                c.x + r,
                c.y + r,
            ));
            ctx.tree_update().nodes.push((self.ids[i], item));
        }
        node.set_children(self.ids[..n].to_vec());
        if let Some(id) = self.snap.place.and_then(|i| self.ids.get(i)) {
            node.set_active_descendant(*id);
        }
    }

    fn children_ids(&self) -> ChildrenIds {
        ChildrenIds::new()
    }

    fn get_debug_text(&self) -> Option<String> {
        Some(self.name.clone())
    }
}

/// The tree's dialog: the six rows (focused, on `selected`), the legend,
/// the drawing, Close. `None` when the tree is not the list shown.
pub fn card(
    p: &Palette,
    app: &App,
    title: &str,
    items: Vec<String>,
    selected: usize,
) -> Option<(NewWidget<dyn Widget>, WidgetId)> {
    let snap = snapshot(app)?;
    let c = app.catalog();
    let list = NewWidget::new(
        ChoiceList::new(title, items, p.clone())
            .with_selected(selected)
            .with_app_keys(true),
    )
    .with_tag(LIST);
    let list_id = list.id();
    let legend = NewWidget::new(crate::gui::label(
        &c.tr("cw-tree-legend"),
        theme::UI_TEXT + 1.0,
        false,
    ))
    .with_props(LineBreaking::WordWrap);
    let drawing =
        NewWidget::new(CodeTree::new(snap, c.tr("cw-tree-drawing"), p.clone())).with_tag(CODE_TREE);
    let card = Flex::column()
        .cross_axis_alignment(CrossAxisAlignment::Stretch)
        .with_fixed(crate::gui::dialog_title(title).with_tag(LIST_TITLE))
        .with_fixed(list)
        .with_fixed_spacer(Length::px(dialog::FOOTER_GAP))
        .with_fixed(legend)
        .with(drawing, 1.0)
        .with_fixed_spacer(Length::px(dialog::FOOTER_GAP))
        .with_fixed(crate::gui::dialog_footer(
            &c.tr("gui-list-hint"),
            vec![crate::gui::close_button(&c, None)],
        ));
    let card = NewWidget::new(card).with_props(dialog::card_props(p));
    let modal = NewWidget::new(Modal::new(card, title, p.clone())).erased();
    Some((modal, list_id))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn code(p: &str) -> Code {
        Code::parse(p).unwrap()
    }

    #[test]
    fn a_dit_child_is_above_a_dah_child_and_a_parent_between() {
        let t = textweaver_app::CodeTree::new();
        let at = place(&t);
        for (i, n) in t.nodes().iter().enumerate() {
            assert_eq!(at[i].0, n.code.elements(), "one column per element");
            if let (Some(d), Some(h)) = (n.dit, n.dah) {
                assert!(at[d].1 < at[h].1, "{}: dit above dah", n.code);
                assert!((at[i].1 - (at[d].1 + at[h].1) / 2.0).abs() < 1e-9);
            }
        }
    }

    #[test]
    fn no_two_nodes_meet() {
        let t = textweaver_app::CodeTree::new();
        let at = place(&t);
        for i in 0..at.len() {
            for j in i + 1..at.len() {
                let same = at[i].0 == at[j].0 && (at[i].1 - at[j].1).abs() < 0.5;
                assert!(!same, "{} and {}", t.nodes()[i].code, t.nodes()[j].code);
            }
        }
    }

    #[test]
    fn the_place_column_scrolls_into_view_sideways() {
        // Ten columns at the smallest cell need 240 pixels; at the largest
        // text scale, more than any window. A drawing 100 pixels wide
        // keeps the place's column in view.
        let item = |col: usize| Item {
            code: Code::EMPTY,
            mark: String::new(),
            name: String::new(),
            description: String::new(),
            level: col,
            parent: None,
            has_children: false,
            position: 0,
            siblings: 1,
            at: (col, 0.0),
        };
        let snap = Snapshot {
            nodes: (0..10).map(item).collect(),
            place: Some(9),
            last: None,
            rows: 1.0,
            cols: 10,
        };
        let mut t = CodeTree::new(snap, "tree", Palette::galaxy());
        t.cell = MIN_CELL;
        t.col_w = MIN_CELL;
        let size = Size::new(100.0, 100.0);
        t.scroll_to_place(size);
        let x = t.center(9).x;
        assert!(x > 0.0 && x < size.width, "deepest column at {x}");
        // Back to the start: the first column in view again.
        t.snap.place = Some(0);
        t.scroll_to_place(size);
        let x = t.center(0).x;
        assert!(x > 0.0 && x < size.width, "first column at {x}");
    }

    #[test]
    fn the_cells_follow_the_text_scale() {
        // As fonts.rs tests the default size: the pure function at each
        // scale, since the scale itself is one global for the process.
        assert_eq!(cells_at(1.0), (MIN_CELL, MAX_CELL));
        assert_eq!(cells_at(2.0), (MIN_CELL * 2.0, MAX_CELL * 2.0));
        let (small, large) = cells_at(2.25);
        assert!(small > MIN_CELL && large > MAX_CELL);
    }

    #[test]
    fn the_keys_of_the_drawing() {
        let k = |s: &str| Key::Character(s.into());
        assert_eq!(
            key_move(&Key::Named(NamedKey::ArrowUp)),
            Some(CodeTreeAction::Move(CwTreeMove::Dit))
        );
        assert_eq!(
            key_move(&Key::Named(NamedKey::ArrowDown)),
            Some(CodeTreeAction::Move(CwTreeMove::Dah))
        );
        assert_eq!(
            key_move(&k("[")),
            Some(CodeTreeAction::Move(CwTreeMove::Dit))
        );
        assert_eq!(
            key_move(&k("]")),
            Some(CodeTreeAction::Move(CwTreeMove::Dah))
        );
        assert_eq!(
            key_move(&Key::Named(NamedKey::Backspace)),
            Some(CodeTreeAction::Move(CwTreeMove::Back))
        );
        assert_eq!(
            key_move(&Key::Named(NamedKey::ArrowLeft)),
            Some(CodeTreeAction::Move(CwTreeMove::Back))
        );
        assert_eq!(
            key_move(&Key::Named(NamedKey::Home)),
            Some(CodeTreeAction::Move(CwTreeMove::Start))
        );
        assert_eq!(
            key_move(&k(" ")),
            Some(CodeTreeAction::Move(CwTreeMove::Again))
        );
        assert_eq!(
            key_move(&Key::Named(NamedKey::Enter)),
            Some(CodeTreeAction::Move(CwTreeMove::Again))
        );
        assert_eq!(
            key_move(&k("k")),
            Some(CodeTreeAction::Move(CwTreeMove::Find('k')))
        );
        assert_eq!(
            key_move(&Key::Named(NamedKey::Escape)),
            Some(CodeTreeAction::Close)
        );
        assert_eq!(key_move(&Key::Named(NamedKey::ArrowRight)), None);
        assert_eq!(key_move(&Key::Named(NamedKey::Tab)), None);
        let _ = code("-.-");
    }
}
